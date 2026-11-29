//! `nestjs/process-clock`: every read of the process clock lies below a registered clock owner.
//!
//! A read in a `.ts` file below the source root (not `.d.ts`, outside the skipped folders, matching
//! no glob of `exempt`) is a
//! reference to the member `now` of the global `Date`, called or not; `new Date` with no argument;
//! a call of the global `Date`, with any arguments; or a reference to one of the global paths of
//! `reads`. The global `Date` is the name no binding in scope shadows, read as a value, bare or as
//! a member of the unshadowed `globalThis`.
//!
//! A file belongs to the owner with the deepest root that contains it. A read below no owner, an
//! owner that owns no read and an owner class outside `owner-classes` are findings; a malformed
//! set of options or an unaccepted decision stops the run.

mod scan;

use std::collections::BTreeSet;

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Rule, Run};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

use self::scan::Scan;
use crate::layout::{PluginOptions, folder_prefix};
use crate::shared::decisions;
use crate::shared::json_lines::element_lines;
use crate::shared::paths::{self, Form};
use crate::shared::report::Findings;

/// The options of `nestjs/process-clock`. `owner-classes` and `owners` are required.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// The closed set of owner classes.
    #[schemars(length(min = 1), extend("uniqueItems" = true))]
    pub owner_classes: Vec<String>,
    /// The owners of the process clock.
    pub owners: Vec<OwnerEntry>,
    /// Further reads beside the built-in ones, each a dotted path of a global whose last segment
    /// may be `*`, any member: `performance.now`, `Temporal.Now.*`.
    #[serde(default)]
    pub reads: Vec<String>,
    /// The decision index; without it every decision counts as accepted.
    #[serde(default)]
    pub decisions: Option<String>,
    /// Globs of the files the rule does not scan, relative to the project root, whose `*` does
    /// not cross `/`. By default the test files beside the sources, which do not run in the
    /// product; an empty list scans every file.
    #[serde(default = "default_exempt")]
    #[schemars(extend("uniqueItems" = true))]
    pub exempt: Vec<String>,
}

fn default_exempt() -> Vec<String> {
    vec!["**/*.spec.ts".to_owned(), "**/*.test.ts".to_owned()]
}

/// One owner of the process clock.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(crate = "gate_sdk::serde", deny_unknown_fields)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct OwnerEntry {
    /// Its root, ending with a slash.
    pub root: String,
    /// Its classes, from `owner-classes`.
    pub classes: Vec<String>,
    /// The accepted decision that admits it.
    pub decision: String,
}

/// The rule.
#[derive(Debug, Default)]
pub struct ProcessClock;

impl Rule<crate::Nest> for ProcessClock {
    type Options = Options;

    const NAME: &'static str = "process-clock";
    const TITLE: &'static str = "Every read of the process clock lies below a registered owner";
    const ASPECTS: &'static [&'static str] = &["unknown-class", "unowned-read", "unused-owner"];
    const LANGUAGES: &'static [&'static str] = &["typescript"];

    fn check(&self, run: &mut Run<'_, Options, crate::Nest>) -> gate_sdk::Result<()> {
        run.with_call(|run, shared| {
            let layout = PluginOptions::read(run)?.layout;
            let options = run.options();
            options.check_paths()?;
            let options_file = run.options_file().map(str::to_owned);
            let label = options_file
                .clone()
                .unwrap_or_else(|| "the options in gate.toml".to_owned());
            let decisions = match &options.decisions {
                Some(path) => Some(decisions::accepted(&shared.text(path).ok_or_else(|| {
                    gate_sdk::Error::config(format!(
                        "{label}: the decision index {path} is not tracked; correct `decisions` \
                         or add the index"
                    ))
                })?)),
                None => None,
            };
            validate(options, &layout.source_root, decisions.as_ref(), &label)?;
            let exempt = exempt_globs(&options.exempt, &label)?;

            let (located, text) = match &options_file {
                Some(file) => (file.clone(), shared.text(file).unwrap_or_default()),
                None => ("gate.toml".to_owned(), String::new()),
            };
            let owner_lines = element_lines(&text, "owners");
            let sources = shared.contexts(&layout.source_root)?;
            let mut findings = Findings::default();
            let scan = Scan {
                sources: &sources,
                options,
                exempt: &exempt,
            };
            let reads = scan.reads();
            scan.unknown_classes((&located, &owner_lines), &mut findings);
            scan.unowned_reads(&reads, &mut findings);
            scan.unused_owners(&reads, (&located, &owner_lines), &mut findings);
            findings.report(run, help);
            Ok(())
        })
    }
}

impl Options {
    /// Checks that every path option is a normalized path relative to the project root.
    fn check_paths(&self) -> gate_sdk::Result<()> {
        if let Some(decisions) = &self.decisions {
            paths::check("decisions", decisions, Form::File)?;
        }
        for (index, owner) in self.owners.iter().enumerate() {
            paths::check(&format!("owners[{index}].root"), &owner.root, Form::Prefix)?;
        }
        Ok(())
    }
}

fn help(aspect: &str) -> &'static str {
    match aspect {
        "unknown-class" => "name a class of `owner-classes`, or add the class to `owner-classes`",
        "unowned-read" => {
            "take the time from the owner of the clock, or move the read under an owner root \
             registered with a class and an accepted decision"
        }
        _ => "remove the owner, or correct its root to where the clock is read",
    }
}

fn invalid(label: &str, message: &str) -> gate_sdk::Error {
    gate_sdk::Error::config(format!("{label}: {message}"))
}

/// The globs of `exempt`, whose `*` does not cross `/`. An empty or repeated glob, or one that
/// does not parse, stops the run.
fn exempt_globs(patterns: &[String], label: &str) -> gate_sdk::Result<GlobSet> {
    let mut seen = BTreeSet::new();
    let mut builder = GlobSetBuilder::new();

    for pattern in patterns {
        if pattern.trim().is_empty() || !seen.insert(pattern.as_str()) {
            return Err(invalid(
                label,
                "`exempt` must list each glob once, none empty",
            ));
        }

        builder.add(
            GlobBuilder::new(pattern)
                .literal_separator(true)
                .build()
                .map_err(|error| {
                    invalid(
                        label,
                        &format!(
                            "the exempt glob {pattern:?} is not valid: {error}; write a glob \
                             relative to the project root, such as \"**/*.spec.ts\""
                        ),
                    )
                })?,
        );
    }

    builder
        .build()
        .map_err(|error| invalid(label, &format!("the exempt globs do not build: {error}")))
}

/// Stops the run on an empty or repeated owner class, a root that is not a unique folder below
/// the source root ending with a slash, an owner without classes or with a repeated one, a
/// malformed or repeated read, or an unaccepted decision. A class outside `owner-classes` is the
/// finding `unknown-class`, not a stop.
fn validate(
    options: &Options,
    source_root: &str,
    decisions: Option<&BTreeSet<String>>,
    label: &str,
) -> gate_sdk::Result<()> {
    let classes: BTreeSet<&str> = options.owner_classes.iter().map(String::as_str).collect();

    if classes.is_empty()
        || classes.len() != options.owner_classes.len()
        || classes.iter().any(|class| class.trim().is_empty())
    {
        return Err(invalid(
            label,
            "`owner-classes` must list each class once, none empty",
        ));
    }

    let prefix = folder_prefix(source_root);
    let mut roots = BTreeSet::new();

    for owner in &options.owners {
        let root = &owner.root;

        if !root.starts_with(&prefix) || !root.ends_with('/') || !roots.insert(root.as_str()) {
            return Err(invalid(
                label,
                &format!(
                    "the root {root:?} is not a unique {prefix} directory ending with a slash"
                ),
            ));
        }

        let own: BTreeSet<&str> = owner.classes.iter().map(String::as_str).collect();

        if own.is_empty() || own.len() != owner.classes.len() {
            return Err(invalid(
                label,
                &format!(
                    "the owner {root} names the classes {:?}; give each class once, at least one",
                    owner.classes
                ),
            ));
        }
    }

    let mut reads = BTreeSet::new();

    for read in &options.reads {
        if let Err(problem) = scan::check_read(read) {
            return Err(invalid(label, &format!("the read {read:?} {problem}")));
        }

        if !reads.insert(read.as_str()) {
            return Err(invalid(
                label,
                &format!("the read {read:?} is listed twice"),
            ));
        }
    }

    if let Some(decision) = options
        .owners
        .iter()
        .map(|owner| &owner.decision)
        .find(|decision| decisions.is_some_and(|accepted| !accepted.contains(*decision)))
    {
        return Err(invalid(
            label,
            &format!("{decision} is not an accepted decision"),
        ));
    }

    Ok(())
}
