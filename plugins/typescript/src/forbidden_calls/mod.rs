//! `typescript/forbidden-calls`: no call of a named member below a path.
//!
//! Each entry of `calls` covers the source files its `paths` match and names the members nobody may
//! call there, on any receiver or on the receivers it names. The match is by name, because the
//! library parses and does not type-check. A call is a finding (`#call`), and so is reading the
//! member without calling it (`#reference`), which is how a call escapes the first aspect. One site
//! is one finding, by the first entry that matches it. A glob that matches no source file is
//! `#unused-path`, judged against every tracked file and never against the changed ones.

mod sites;

use std::collections::{BTreeSet, HashMap};

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Error, Location, Result, Rule, Run};
use gate_typescript::call::TypeScriptCall;
use gate_typescript::{SOURCE_EXTENSIONS, TypeScript};
use globset::{GlobBuilder, GlobMatcher};

use self::sites::{Site, sites};

/// The rule.
#[derive(Debug, Default)]
pub struct ForbiddenCalls;

/// The options of `typescript/forbidden-calls`. `calls` is required.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// The forbidden calls; at least one entry. The first entry that matches a call reports it.
    #[schemars(length(min = 1))]
    pub calls: Vec<Entry>,
}

/// The members nobody may call in some files.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Entry {
    /// Globs of the files the entry covers, relative to the project root, whose `*` does not cross
    /// `/`.
    #[schemars(length(min = 1), extend("uniqueItems" = true))]
    pub paths: Vec<String>,
    /// The names of the members nobody may call there.
    #[schemars(length(min = 1), extend("uniqueItems" = true))]
    pub members: Vec<String>,
    /// The names of the receivers whose members are meant; empty for any receiver.
    #[serde(default)]
    #[schemars(extend("uniqueItems" = true))]
    pub receivers: Vec<String>,
    /// What to do instead, printed as the finding's help.
    #[schemars(length(min = 1))]
    pub help: String,
}

impl Entry {
    /// Whether the entry forbids calling `site`'s member on its receiver. A receiver without a name
    /// is matched only by an entry that names none.
    fn forbids(&self, site: &Site) -> bool {
        self.members.contains(&site.member)
            && (self.receivers.is_empty()
                || site
                    .receiver
                    .as_ref()
                    .is_some_and(|receiver| self.receivers.contains(receiver)))
    }
}

impl Rule<TypeScriptCall> for ForbiddenCalls {
    type Options = Options;

    const NAME: &'static str = "forbidden-calls";
    const TITLE: &'static str = "No call of a named member below a path";
    const ASPECTS: &'static [&'static str] = &["call", "reference", "unused-path"];
    const LANGUAGES: &'static [&'static str] = &["typescript"];

    fn check(&self, run: &mut Run<'_, Options, TypeScriptCall>) -> Result<()> {
        run.with_call(|run, shared| check(run, shared.typescript()?))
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

/// The check of [`ForbiddenCalls`] over the call's TypeScript view.
fn check(run: &mut Run<'_, Options, TypeScriptCall>, typescript: &TypeScript<'_>) -> Result<()> {
    let globs = validate(run.options())?;
    let files: Vec<String> = run
        .tree()
        .with_extensions(&SOURCE_EXTENSIONS)
        .into_iter()
        // A path the project was granted outside its root is another project's to judge.
        .filter(|path| !path.starts_with("../") && !typescript.settings().skips(path))
        .collect();

    let mut found = unused_paths(run, &globs, &files);
    for path in &files {
        // The entries that cover the file, each with the glob that does, in their order.
        let covering: Vec<(&Entry, &str)> = run
            .options()
            .calls
            .iter()
            .zip(&globs)
            .filter_map(|(entry, globs)| {
                let glob = globs.iter().find(|glob| glob.is_match(path))?;
                Some((entry, glob.glob().glob()))
            })
            .collect();
        if covering.is_empty() {
            continue;
        }
        let Some(file) = typescript.parse(path)?.filter(|file| !file.fatal()) else {
            continue;
        };

        let mut seen: HashMap<(&'static str, String), usize> = HashMap::new();
        for site in sites(&file) {
            let Some((entry, glob)) = covering.iter().find(|(entry, _)| entry.forbids(&site))
            else {
                continue;
            };
            let name = site.name();
            let count = seen.entry((site.aspect(), name.clone())).or_default();
            *count += 1;
            found.push(Found {
                aspect: site.aspect(),
                location: Some(Location::line(
                    path,
                    usize::try_from(file.line(site.offset)).unwrap_or(usize::MAX),
                )),
                message: if site.called {
                    format!("{path} calls {name}, which is forbidden in {glob}")
                } else {
                    format!(
                        "{path} reads {name} without calling it, and its call is forbidden in {glob}"
                    )
                },
                target: format!("{path}:{name}"),
                key: format!("{name}#{count}"),
                help: entry.help.clone(),
            });
        }
    }

    for finding in found {
        run.report()
            .finding(finding.aspect, finding.location, finding.message)
            .target(finding.target)
            .key(finding.key)
            .help(finding.help);
    }
    Ok(())
}

/// A finding for each glob that matches none of `files`, once however many entries name it, at the
/// file the options came from.
fn unused_paths(
    run: &Run<'_, Options, TypeScriptCall>,
    globs: &[Vec<GlobMatcher>],
    files: &[String],
) -> Vec<Found> {
    let location = run
        .options_file()
        .or_else(|| run.config_file())
        .map(Location::file);
    let mut reported = BTreeSet::new();

    globs
        .iter()
        .flatten()
        .filter(|glob| !files.iter().any(|path| glob.is_match(path)))
        .map(|glob| glob.glob().glob())
        .filter(|glob| reported.insert(*glob))
        .map(|glob| Found {
            aspect: "unused-path",
            location: location.clone(),
            message: format!("paths names {glob}, which matches no source file"),
            target: glob.to_owned(),
            key: glob.to_owned(),
            help: "correct the glob to where the files are, relative to the project root, or \
                   remove it"
                .to_owned(),
        })
        .collect()
}

/// The globs of each entry. Stops the run on an empty list, an empty or repeated glob or name, a
/// name that is no identifier, a glob that does not parse, or a blank help.
fn validate(options: &Options) -> Result<Vec<Vec<GlobMatcher>>> {
    if options.calls.is_empty() {
        return Err(Error::config(
            "calls lists nothing; list at least one entry, or leave the rule off",
        ));
    }

    options
        .calls
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let option = |key: &str| format!("calls[{index}].{key}");
            if entry.help.trim().is_empty() {
                return Err(Error::config(format!(
                    "{} is empty; say what to do instead of the call",
                    option("help")
                )));
            }
            if entry.members.is_empty() {
                return Err(Error::config(format!(
                    "{} lists nothing; name at least one member, such as \"query\"",
                    option("members")
                )));
            }
            names(&option("members"), &entry.members)?;
            names(&option("receivers"), &entry.receivers)?;
            globs(&option("paths"), &entry.paths)
        })
        .collect()
}

/// Checks that `names`, the value of `option`, are identifiers, each listed once.
fn names(option: &str, names: &[String]) -> Result<()> {
    let mut seen = BTreeSet::new();
    for name in names {
        let identifier = !name.starts_with(|first: char| first.is_ascii_digit())
            && !name.is_empty()
            && name
                .chars()
                .all(|character| character.is_alphanumeric() || "_$".contains(character));
        if !identifier {
            return Err(Error::config(format!(
                "{option} names {name:?}, which is not an identifier; write one name, such as \
                 \"query\" for x.query or \"dataSource\" for this.dataSource"
            )));
        }
        if !seen.insert(name) {
            return Err(Error::config(format!(
                "{option} names {name:?} twice; list it once"
            )));
        }
    }
    Ok(())
}

/// The globs of `option`, whose `*` does not cross `/`.
fn globs(option: &str, patterns: &[String]) -> Result<Vec<GlobMatcher>> {
    if patterns.is_empty() {
        return Err(Error::config(format!(
            "{option} lists nothing; write at least one glob, such as \"src/reports/**\""
        )));
    }
    let mut seen = BTreeSet::new();
    patterns
        .iter()
        .map(|pattern| {
            if pattern.trim().is_empty() {
                return Err(Error::config(format!(
                    "{option} holds an empty glob; write a glob relative to the project root, such \
                     as \"src/reports/**\", or remove it"
                )));
            }
            if !seen.insert(pattern) {
                return Err(Error::config(format!(
                    "{option} holds the glob {pattern:?} twice; list it once"
                )));
            }
            GlobBuilder::new(pattern)
                .literal_separator(true)
                .build()
                .map(|glob| glob.compile_matcher())
                .map_err(|error| {
                    Error::config(format!(
                        "{option} glob {pattern:?} is not valid: {error}; write a glob relative \
                         to the project root, such as \"src/reports/**\""
                    ))
                })
        })
        .collect()
}
