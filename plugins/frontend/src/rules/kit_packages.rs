//! `frontend/kit-packages`: the packages the UI kit is built on are imported by the kit alone, and by
//! the files the project names beside it.

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::serde_json::Value;
use gate_sdk::{Rule, Run};
use gate_typescript::call::TypeScriptCall;
use globset::GlobMatcher;

use crate::code::{Import, Load, Project, imports};
use crate::config::{PACKAGE_JSON, json};
use crate::kit::{INPUT, Kit, covers, globs, input, packages};
use crate::options::{KIT, PACK};
use crate::rules::{Found, report};

/// The rule.
#[derive(Debug, Default)]
pub struct KitPackages;

/// The options of `frontend/kit-packages`. `packages` is required.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// The packages the kit is built on; at least one. A name stands for its subpaths too, and
    /// `@scope/*` for every package of a scope.
    #[schemars(length(min = 1), extend("uniqueItems" = true))]
    pub packages: Vec<String>,
    /// The files outside the kit that may import them too: a glob for all of the packages, or a table
    /// that names the files, the packages and whether a late import is allowed.
    #[serde(default)]
    #[schemars(extend("uniqueItems" = true))]
    pub importers: Vec<Importer>,
}

/// An entry of `importers`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(crate = "gate_sdk::serde", untagged)]
#[schemars(crate = "gate_sdk::schemars")]
pub enum Importer {
    /// A glob of files that may import every package, relative to the project root, whose `*` does
    /// not cross `/`.
    Glob(String),
    /// Files that may import some of them, or none late.
    Table(Entry),
}

/// Files that may import packages of the kit, and which and how.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Entry {
    /// Globs of the files, relative to the project root, whose `*` does not cross `/`.
    #[schemars(length(min = 1), extend("uniqueItems" = true))]
    pub files: Vec<String>,
    /// The packages they may import, in the forms of the rule's `packages`; every one of those when
    /// it is not set.
    #[serde(default)]
    #[schemars(length(min = 1), extend("uniqueItems" = true))]
    pub packages: Option<Vec<String>>,
    /// Whether they may import them late too, by `import()` or `require()`.
    #[serde(default = "allowed")]
    pub late: bool,
}

/// The default of [`Entry::late`]: a glob allows a late import too.
fn allowed() -> bool {
    true
}

/// The sections of `package.json` that name packages.
const SECTIONS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
];

impl Rule<TypeScriptCall> for KitPackages {
    type Options = Options;

    const NAME: &'static str = "kit-packages";
    const TITLE: &'static str = "Only the UI kit imports the packages it is built on";
    const ASPECTS: &'static [&'static str] = &["import", INPUT];
    const LANGUAGES: &'static [&'static str] = &["typescript"];
    const NEEDS: &'static [gate_sdk::Need] = &[PACK, KIT];

    fn check(&self, run: &mut Run<'_, Options, TypeScriptCall>) -> gate_sdk::Result<()> {
        if run.options().packages.is_empty() {
            return Err(gate_sdk::Error::config(
                "option packages lists nothing; name at least one package the kit is built on, or leave the rule off",
            ));
        }
        packages("packages", &run.options().packages)?;
        let importers = permissions(run.options())?;
        run.with_call(|run, shared| {
            let project = Project::new(run, shared)?;
            let found = match Kit::read(run, &project)? {
                Ok(kit) => {
                    let mut found = unread(run, &project, &kit, &importers)?;
                    found.extend(check(&project, &kit, &run.options().packages, &importers)?);
                    found
                }
                Err(input) => vec![*input],
            };
            report(run, found);
            Ok(())
        })
    }
}

/// What one entry of `importers` permits.
struct Permission {
    files: Vec<GlobMatcher>,
    /// The packages; `None` for every one of the rule's.
    packages: Option<Vec<String>>,
    late: bool,
}

impl Permission {
    /// Whether the entry is for the file `path`.
    fn covers(&self, path: &str) -> bool {
        self.files.iter().any(|glob| glob.is_match(path))
    }

    /// Whether the entry permits all the rule reports.
    fn whole(&self) -> bool {
        self.packages.is_none() && self.late
    }

    /// Whether the entry gives its files the package of `specifier`.
    fn gives(&self, specifier: &str) -> bool {
        self.packages
            .as_ref()
            .is_none_or(|packages| packages.iter().any(|entry| covers(entry, specifier)))
    }
}

/// The permissions of `importers`, that of its plain globs first.
///
/// # Errors
/// When a glob or a package is not valid or stands twice in its list, a list of a table is empty, or a
/// table names a package that the rule's `packages` do not have, so that it permits nothing.
fn permissions(options: &Options) -> gate_sdk::Result<Vec<Permission>> {
    let mut plain = Vec::new();
    let mut tables = Vec::new();
    for (index, importer) in options.importers.iter().enumerate() {
        match importer {
            Importer::Glob(glob) => plain.push(glob.clone()),
            Importer::Table(entry) => tables.push((index, entry)),
        }
    }
    let mut found = vec![Permission {
        files: globs("importers", &plain)?,
        packages: None,
        late: true,
    }];

    for (index, entry) in tables {
        let option = |key: &str| format!("importers[{index}].{key}");
        let empty = |key: &str| {
            gate_sdk::Error::config(format!(
                "option {} lists nothing; name at least one, or remove it",
                option(key)
            ))
        };
        if entry.files.is_empty() {
            return Err(empty("files"));
        }
        if let Some(listed) = &entry.packages {
            if listed.is_empty() {
                return Err(empty("packages"));
            }
            packages(&option("packages"), listed)?;
            let other = listed.iter().find(|name| {
                !options
                    .packages
                    .iter()
                    .any(|known| covers(known, name) || covers(name, known))
            });
            if let Some(other) = other {
                return Err(gate_sdk::Error::config(format!(
                    "option {} names {other:?}, which is none of the option packages, so the entry permits nothing by it; correct the name, or add it to packages",
                    option("packages")
                )));
            }
        }
        found.push(Permission {
            files: globs(&option("files"), &entry.files)?,
            packages: entry.packages.clone(),
            late: entry.late,
        });
    }

    Ok(found)
}

/// The options that name nothing: a glob of `importers` without a file outside the kit, and
/// `packages` when `package.json` has none of them. A single package it does not have is no
/// finding: a project may close one to its screens before the kit takes it.
fn unread(
    run: &Run<'_, Options, TypeScriptCall>,
    project: &Project<'_, '_>,
    kit: &Kit,
    importers: &[Permission],
) -> gate_sdk::Result<Vec<Found>> {
    let mut found: Vec<Found> = importers
        .iter()
        .flat_map(|permission| &permission.files)
        .filter(|glob| !kit.outside(project, true).any(|path| glob.is_match(path)))
        .map(|glob| {
            let glob = glob.glob().glob();
            input(
                run,
                glob,
                format!("importers names {glob}, which matches no source file outside the kit"),
                "correct the glob to where the files are, relative to the project root, or remove it",
            )
        })
        .collect();

    let listed = &run.options().packages;
    if let Some(manifest) = json(project, PACKAGE_JSON)? {
        let known = SECTIONS
            .iter()
            .filter_map(|section| manifest.get(section).and_then(Value::as_object))
            .flat_map(|section| section.keys().map(String::as_str))
            .any(|name| {
                listed
                    .iter()
                    .any(|entry| covers(entry, name) || covers(name, entry))
            });
        if !known {
            found.push(input(
                run,
                "packages",
                format!(
                    "packages names {}, and {PACKAGE_JSON} has none of them",
                    listed.join(", ")
                ),
                "name the packages the kit is built on as package.json does",
            ));
        }
    }
    Ok(found)
}

fn check(
    project: &Project<'_, '_>,
    kit: &Kit,
    packages: &[String],
    importers: &[Permission],
) -> gate_sdk::Result<Vec<Found>> {
    let mut found = Vec::new();

    for path in kit.outside(project, true) {
        let permissions: Vec<&Permission> = importers
            .iter()
            .filter(|permission| permission.covers(path))
            .collect();
        if permissions.iter().any(|permission| permission.whole()) {
            continue;
        }
        let Some(file) = project.parse(path)? else {
            continue;
        };
        for import in imports(&file) {
            let specifier = import.specifier.as_str();
            if !packages.iter().any(|entry| covers(entry, specifier)) {
                continue;
            }
            let Some((message, help)) = refused(kit, path, &import, &permissions) else {
                continue;
            };
            found.push(
                Found::at("import", path, message, help)
                    .line(import.line)
                    .named(specifier),
            );
        }
    }

    Ok(found)
}

/// What is wrong with `import` in the file `path`, for which `permissions` are, and what to do; `None`
/// when one of them allows it as it stands.
fn refused(
    kit: &Kit,
    path: &str,
    import: &Import,
    permissions: &[&Permission],
) -> Option<(String, String)> {
    let specifier = import.specifier.as_str();
    let folder = &kit.folder;
    if permissions.is_empty() {
        return Some((
            format!("{path} imports {specifier}, a package of the kit {folder}/"),
            format!("use the part of the kit that stands on it, or add one to {folder}/"),
        ));
    }
    let mut given = permissions
        .iter()
        .filter(|permission| permission.gives(specifier))
        .peekable();
    if given.peek().is_none() {
        return Some((
            format!(
                "{path} imports {specifier}, a package of the kit {folder}/ that importers does not give it"
            ),
            "use a part of the kit, or add the package to the file's entry of importers".to_owned(),
        ));
    }
    (import.load == Load::Late && !given.any(|permission| permission.late)).then(|| {
        (
            format!("{path} imports {specifier} late, and importers gives it no late import"),
            "import it at the top of the file, or inside a part of the kit".to_owned(),
        )
    })
}
