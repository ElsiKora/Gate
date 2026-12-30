//! `typescript/tsconfig-parts`: a type check split into parts covers each file once.
//!
//! One tsconfig, the project, names the files of the whole; each `*.json` of one folder is a part
//! that a separate `tsc` checks. A file of the project in no part is never checked (`#uncovered`),
//! and one in two parts is checked twice (`#covered-twice`), except below a shared folder, whose
//! files every part holds (`#shared-missing`). The rule computes each list of files from the tracked
//! files as the compiler does, without running it; when it cannot, that is a finding (`#config`)
//! and no list is compared.

mod config;
mod list;
mod pattern;

use std::collections::BTreeSet;

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Error, Location, Result, Rule, Run};
use gate_typescript::call::TypeScriptCall;

use self::config::{Config, Fault, Paths, Reader, folder_of};
use self::list::{Files, files};

/// How many files a finding about a part names.
const NAMED_FILES: usize = 5;

/// The rule.
#[derive(Debug, Default)]
pub struct TsconfigParts;

/// The options of `typescript/tsconfig-parts`. `parts` is required.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// The tsconfig that names the files of the whole, relative to the project root.
    #[serde(default = "default_project")]
    pub project: String,
    /// The folder whose own `*.json` files are the parts, relative to the project root.
    #[schemars(length(min = 1))]
    pub parts: String,
    /// The folders whose files every part holds, relative to the project root.
    #[serde(default)]
    #[schemars(extend("uniqueItems" = true))]
    pub shared: Vec<String>,
    /// The top-level keys a part may hold beside `extends`, which it always holds.
    #[serde(default = "default_allowed_keys")]
    #[schemars(extend("uniqueItems" = true))]
    pub allowed_keys: Vec<String>,
}

fn default_project() -> String {
    "tsconfig.json".to_owned()
}

fn default_allowed_keys() -> Vec<String> {
    ["include", "exclude"].map(str::to_owned).to_vec()
}

impl Rule<TypeScriptCall> for TsconfigParts {
    type Options = Options;

    const NAME: &'static str = "tsconfig-parts";
    const TITLE: &'static str = "A type check split into parts covers each file once";
    const ASPECTS: &'static [&'static str] = &[
        "config",
        "part-keys",
        "part-extends",
        "uncovered",
        "covered-twice",
        "outside-project",
        "shared-missing",
    ];
    const LANGUAGES: &'static [&'static str] = &["typescript"];

    fn check(&self, run: &mut Run<'_, Options, TypeScriptCall>) -> Result<()> {
        validate(run.options())?;
        let found = check(run);
        for finding in found {
            run.report()
                .finding(finding.aspect, finding.location, finding.message)
                .target(finding.target)
                .key(finding.key)
                .help(finding.help);
        }
        Ok(())
    }
}

/// One finding before it is reported.
struct Found {
    aspect: &'static str,
    location: Option<Location>,
    message: String,
    target: String,
    key: String,
    help: String,
}

/// One part: its path and the files it names.
struct Part {
    path: String,
    files: Files,
}

/// The findings of the split.
fn check(run: &Run<'_, Options, TypeScriptCall>) -> Vec<Found> {
    let options = run.options();
    let reader = Reader {
        tree: run.tree(),
        paths: Paths::new(run.project()),
    };
    // The files of the project; one it was granted from outside is another project's.
    let tracked: BTreeSet<String> = reader
        .tree
        .paths()
        .into_iter()
        .filter(|path| !path.starts_with("../"))
        .map(|path| reader.paths.in_repository(&path))
        .collect();

    let mut found = Vec::new();
    let mut faults = Vec::new();
    let whole = match whole(&reader, options, &tracked) {
        Ok(files) => Some(files),
        Err(fault) => {
            faults.push(fault);
            None
        }
    };
    let mut parts = Vec::new();
    let paths = part_paths(&reader, &options.parts);
    if paths.is_empty() {
        faults.push(Fault {
            site: None,
            target: options.parts.clone(),
            key: options.parts.clone(),
            message: format!("parts names {}, which holds no *.json file", options.parts),
            help: "correct the folder to where the parts are, relative to the project root"
                .to_owned(),
        });
    }
    for path in paths {
        match part(&reader, options, &path, &tracked, &mut found) {
            Ok(files) => parts.push(Part { path, files }),
            // A fault of a shared base is found again below each tsconfig that extends it.
            Err(fault) if faults.contains(&fault) => {}
            Err(fault) => faults.push(fault),
        }
    }

    if faults.is_empty() {
        if let Some(whole) = whole {
            cover(options, &whole, &parts, &mut found);
        }
        return found;
    }
    let options_file = run
        .options_file()
        .or_else(|| run.config_file())
        .map(Location::file);
    faults
        .into_iter()
        .map(|fault| Found {
            aspect: "config",
            location: fault
                .site
                .map(Location::file)
                .or_else(|| options_file.clone()),
            message: fault.message,
            target: fault.target,
            key: fault.key,
            help: fault.help,
        })
        .chain(found)
        .collect()
}

/// The paths of the parts: the `*.json` files of `folder` itself.
fn part_paths(reader: &Reader<'_>, folder: &str) -> Vec<String> {
    reader
        .tree
        .under(folder)
        .into_iter()
        .filter(|path| {
            path.strip_prefix(folder)
                .and_then(|name| name.strip_prefix('/'))
                .is_some_and(|name| !name.contains('/') && name.strip_suffix(".json").is_some())
        })
        .collect()
}

/// The files of the project's tsconfig.
fn whole(
    reader: &Reader<'_>,
    options: &Options,
    tracked: &BTreeSet<String>,
) -> std::result::Result<Files, Fault> {
    let path = &options.project;
    if !reader.tree.contains(path) {
        return Err(Fault {
            site: None,
            target: path.clone(),
            key: path.clone(),
            message: format!("project names {path}, which is not tracked"),
            help: "correct the path to the tsconfig of the whole, relative to the project root"
                .to_owned(),
        });
    }
    let config = reader.read(path)?;
    listed(reader, &config, path, path, tracked)
}

/// The files of the part at `path`; what is wrong with its own text goes into `found`.
fn part(
    reader: &Reader<'_>,
    options: &Options,
    path: &str,
    tracked: &BTreeSet<String>,
    found: &mut Vec<Found>,
) -> std::result::Result<Files, Fault> {
    let project = &options.project;
    let config = reader.read(path)?;
    for key in &config.keys {
        if key != "extends" && !options.allowed_keys.contains(key) {
            let allowed: Vec<&str> = std::iter::once("extends")
                .chain(options.allowed_keys.iter().map(String::as_str))
                .collect();
            found.push(Found {
                aspect: "part-keys",
                location: Some(Location::file(path)),
                message: format!(
                    "{path} holds the key {key}; a part holds only {}",
                    allowed.join(", ")
                ),
                target: format!("{path}:{key}"),
                key: key.clone(),
                help: format!(
                    "move {key} to {project}, so that every part checks its files the same way"
                ),
            });
        }
    }

    let extends_project = match config.extends.as_slice() {
        [base] => reader.names(&config, base, project),
        _ => false,
    };
    if !extends_project {
        let message = if config.extends.is_empty() {
            format!("{path} extends nothing; a part extends the project {project}")
        } else {
            let bases: Vec<String> = config
                .extends
                .iter()
                .map(|base| format!("{base:?}"))
                .collect();
            format!(
                "{path} extends {}, not the project {project} alone",
                bases.join(", ")
            )
        };
        found.push(Found {
            aspect: "part-extends",
            location: Some(Location::file(path)),
            message,
            target: path.to_owned(),
            key: "extends".to_owned(),
            help: format!("extend {project}, by its path from the part, and nothing else"),
        });
    }
    // A project that is not there is one finding, and not one more for each part that extends it.
    if !reader.tree.contains(project) {
        return Ok(Files::new());
    }
    // What a part leaves open, the project it extends has to settle.
    let owner = if extends_project { project } else { path };
    listed(reader, &config, path, owner, tracked)
}

/// The files `config`, the tsconfig at `path`, names; a fault when there are none.
fn listed(
    reader: &Reader<'_>,
    config: &Config,
    path: &str,
    owner: &str,
    tracked: &BTreeSet<String>,
) -> std::result::Result<Files, Fault> {
    let files = files(reader, config, owner, tracked)?;
    if files.is_empty() {
        return Err(Fault {
            site: Some(path.to_owned()),
            target: path.to_owned(),
            key: "empty".to_owned(),
            message: format!("{path} names no tracked file"),
            help: "correct its include, exclude and files; a tsconfig that only refers to others \
                   names none"
                .to_owned(),
        });
    }
    Ok(files)
}

/// Compares the files of the `whole` with those of its `parts`.
fn cover(options: &Options, whole: &Files, parts: &[Part], found: &mut Vec<Found>) {
    let Options {
        project,
        parts: folder,
        ..
    } = options;
    let shared = |file: &str| options.shared.iter().any(|folder| is_below(file, folder));

    for file in whole.iter().filter(|file| !shared(file)) {
        let holders: Vec<&str> = parts
            .iter()
            .filter(|part| part.files.contains(file))
            .map(|part| part.path.rsplit('/').next().unwrap_or(&part.path))
            .collect();
        let (aspect, message, help) = match holders.as_slice() {
            [_] => continue,
            [] => (
                "uncovered",
                format!("{file} is in {project} and in no part of {folder}, so no part checks it"),
                format!("add the file to the include of one part, or take it out of {project}"),
            ),
            holders => (
                "covered-twice",
                format!(
                    "{file} is in {} parts of {folder}: {}",
                    holders.len(),
                    holders.join(", ")
                ),
                "leave the file in one part, or name its folder in shared if every part needs it"
                    .to_owned(),
            ),
        };
        found.push(Found {
            aspect,
            location: Some(Location::file(file.as_str())),
            message,
            target: file.clone(),
            key: file.clone(),
            help,
        });
    }

    for Part { path, files } in parts {
        let outside: Vec<&str> = files.difference(whole).map(String::as_str).collect();
        if !outside.is_empty() {
            found.push(Found {
                aspect: "outside-project",
                location: Some(Location::file(path.as_str())),
                message: format!(
                    "{path} holds {} that {project} does not: {}",
                    count(&outside),
                    some(&outside)
                ),
                target: path.clone(),
                key: "outside-project".to_owned(),
                help: format!("narrow the include of {path}, or add the files to {project}"),
            });
        }
        for folder in &options.shared {
            let missing: Vec<&str> = whole
                .difference(files)
                .map(String::as_str)
                .filter(|file| is_below(file, folder))
                .collect();
            if !missing.is_empty() {
                found.push(Found {
                    aspect: "shared-missing",
                    location: Some(Location::file(path.as_str())),
                    message: format!(
                        "{path} lacks {} of {project} below {folder}: {}",
                        count(&missing),
                        some(&missing)
                    ),
                    target: format!("{path}:{folder}"),
                    key: folder.clone(),
                    help: format!(
                        "include {folder} in {path}, or take it out of shared if the parts split it"
                    ),
                });
            }
        }
    }
}

/// Whether `file` lies below `folder`.
fn is_below(file: &str, folder: &str) -> bool {
    file.strip_prefix(folder)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// `1 file` or `7 files`.
fn count(files: &[&str]) -> String {
    match files.len() {
        1 => "1 file".to_owned(),
        count => format!("{count} files"),
    }
}

/// The first files of `files`, and how many more there are.
fn some(files: &[&str]) -> String {
    match files.split_at_checked(NAMED_FILES) {
        Some((named, more)) if !more.is_empty() => {
            format!("{} and {} more", named.join(", "), more.len())
        }
        _ => files.join(", "),
    }
}

/// Stops the run on a path that is not one of the project, an entry listed twice, or a project that
/// would be one of its own parts.
fn validate(options: &Options) -> Result<()> {
    path("project", &options.project, "tsconfig.json")?;
    path("parts", &options.parts, "test/tsconfig")?;
    for folder in &options.shared {
        path("shared", folder, "src")?;
    }
    for folder in &options.shared {
        if let Some(above) = options.shared.iter().find(|above| is_below(folder, above)) {
            return Err(Error::config(format!(
                "shared names {folder:?}, which lies below {above:?}; list only {above:?}"
            )));
        }
    }
    if folder_of(&options.project) == options.parts {
        return Err(Error::config(format!(
            "project names {:?}, a file of the parts folder {:?}, so the whole would be one of its \
             own parts; give the parts a folder of their own",
            options.project, options.parts
        )));
    }
    if options.allowed_keys.iter().any(|key| key == "extends") {
        return Err(Error::config(
            "allowed-keys names \"extends\", which every part holds; remove it",
        ));
    }
    if options.allowed_keys.iter().any(|key| key.trim().is_empty()) {
        return Err(Error::config(
            "allowed-keys holds an empty name; write a top-level key of a tsconfig, such as \
             \"include\", or remove it",
        ));
    }
    unique("shared", &options.shared)?;
    unique("allowed-keys", &options.allowed_keys)
}

/// Checks that `value`, given to `option`, is a path relative to the project root, as git writes it.
fn path(option: &str, value: &str, example: &str) -> Result<()> {
    let plain = !value.contains('\\')
        && value
            .split('/')
            .all(|name| !matches!(name.trim(), "" | "." | ".."));
    if plain {
        return Ok(());
    }
    Err(Error::config(format!(
        "{option} names {value:?}, which is not a path relative to the project root; write it \
         without a leading ./ or / and without a / at the end, such as {example:?}"
    )))
}

/// Checks that `option` lists each of `values` once.
fn unique(option: &str, values: &[String]) -> Result<()> {
    let mut seen = BTreeSet::new();
    match values.iter().find(|value| !seen.insert(*value)) {
        None => Ok(()),
        Some(value) => Err(Error::config(format!(
            "{option} names {value:?} twice; list it once"
        ))),
    }
}

#[cfg(test)]
mod tests;
