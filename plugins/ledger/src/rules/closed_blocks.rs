//! `ledger/closed-blocks`: every code fence and comment in a ledger file is closed, so none hides the
//! records below it.

use std::collections::BTreeMap;

use gate_markdown::{Kind, Unclosed, read};
use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Location, Rule, Run, Tree};

use crate::catalog::Catalog;
use crate::index::{Table, parse};
use crate::input::{self, INPUT, Input};
use crate::records::compile;
use crate::settings::{Settings, check_path};
use crate::text::{LineIndex, extension, join};

/// The rule.
#[derive(Debug, Default)]
pub struct ClosedBlocks;

/// The options of `ledger/closed-blocks`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    default,
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// Files, and directories whose Markdown files are read at any depth, besides the files
    /// `[plugins.ledger] options` names; absent, it is `docs/ledger`.
    pub paths: Option<Vec<String>>,
    /// The directory of the ADRs. Its numbered files but the template are read without their
    /// comments, as `ledger/decisions` reads them, and its other Markdown files with them; absent, it
    /// is `docs/adr`.
    pub adr_directory: Option<String>,
    /// The file name of the ADR template, which is not an ADR; absent, it is `0000-template.md`.
    pub adr_template: Option<String>,
    /// The other files that `ledger/decisions` reads without their comments, and directories of such
    /// files; absent, it is `docs/ledger/decisions` and `docs/adr/decision-coverage.md`. The decision
    /// index and the canonical files it names are always read so.
    pub decision_paths: Option<Vec<String>>,
}

const PATHS: [&str; 1] = ["docs/ledger"];
const ADR_DIRECTORY: [&str; 1] = ["docs/adr"];
const DECISION_PATHS: [&str; 2] = ["docs/ledger/decisions", "docs/adr/decision-coverage.md"];
const ADR_TEMPLATE: &str = "0000-template.md";

impl Rule<crate::LedgerCall> for ClosedBlocks {
    type Options = Options;

    const NAME: &'static str = "closed-blocks";
    const TITLE: &'static str = "Every code fence and comment in a ledger file is closed";
    const ASPECTS: &'static [&'static str] = &["comment", "fence", INPUT];

    fn check(&self, run: &mut Run<'_, Options, crate::LedgerCall>) -> gate_sdk::Result<()> {
        run.with_call(|run, shared| {
            let settings = Settings::read(run)?;
            let tree = run.tree();
            let catalog = shared.catalog();
            let Files { files, missing } = Files::new(run.options(), &settings, catalog)?;

            if files.is_empty() && missing.is_empty() {
                let inputs = [Input::shared("implementation", &settings.implementation)];
                input::tracked(run.report(), &tree, Self::NAME, &inputs);
                return Ok(());
            }

            for (path, option) in missing {
                run.report()
                    .finding(
                        INPUT,
                        Location::file(path.clone()),
                        format!(
                            "{path} holds no tracked Markdown file, and ledger/closed-blocks reads it (its option {option}); correct the path, or turn the input off with a decision: \"ledger/closed-blocks\" = {{ levels = {{ input = \"off\" }}, decision = \"<record>\" }}"
                        ),
                    )
                    .target(path.clone())
                    .key(path);
            }

            for (path, ignores_comments) in files {
                let Some((line, kind)) = unclosed(catalog, &path, ignores_comments) else {
                    continue;
                };
                let (aspect, message) = describe(kind);
                run.report()
                    .finding(aspect, Location::line(path.clone(), line), message)
                    .target(path)
                    .key("unclosed");
            }
            Ok(())
        })
    }
}

/// What the rule reads.
#[derive(Default)]
struct Files {
    /// The files by path, each with whether the rules read it without its comments.
    files: BTreeMap<String, bool>,
    /// The paths the project wrote that hold no file, each with the option that names it.
    missing: Vec<(String, &'static str)>,
}

impl Files {
    fn new(
        options: &Options,
        settings: &Settings,
        catalog: &Catalog<'_>,
    ) -> gate_sdk::Result<Self> {
        let tree = catalog.tree();
        let adr = compile(r"/[0-9]{4}-.+\.md$")?;
        let mut found = Self::default();

        for path in found.take(&tree, "paths", options.paths.as_deref(), &PATHS)? {
            found.files.insert(path, false);
        }
        found.records(settings, catalog);

        // A file that one rule reads without its comments and another with them counts as the first.
        let template = format!(
            "/{}",
            options.adr_template.as_deref().unwrap_or(ADR_TEMPLATE)
        );
        let written = options.adr_directory.as_ref().map(std::slice::from_ref);
        for path in found.take(&tree, "adr-directory", written, &ADR_DIRECTORY)? {
            let is_adr = adr.is_match(&path) && !path.ends_with(&template);
            found.files.insert(path, is_adr);
        }
        let written = options.decision_paths.as_deref();
        for path in found.take(&tree, "decision-paths", written, &DECISION_PATHS)? {
            found.files.insert(path, true);
        }
        found.index(settings, catalog)?;
        Ok(found)
    }

    /// The files of the `written` paths of the option `name`, or of its `default`. A written path
    /// without a file is missing.
    fn take(
        &mut self,
        tree: &Tree<'_>,
        name: &'static str,
        written: Option<&[String]>,
        default: &[&str],
    ) -> gate_sdk::Result<Vec<String>> {
        let paths: Vec<&str> = match written {
            Some(written) => written.iter().map(String::as_str).collect(),
            None => default.to_vec(),
        };
        let mut files = Vec::new();

        for path in paths {
            check_path(&format!("ledger/closed-blocks option {name}"), path)?;
            let found = markdown(tree, path);

            if found.is_empty() && written.is_some() {
                self.missing.push((path.to_owned(), name));
            }
            files.extend(found);
        }

        Ok(files)
    }

    /// Adds the files of the record collections, which every rule reads with their comments.
    fn records(&mut self, settings: &Settings, catalog: &Catalog<'_>) {
        let plan = settings.parity.as_ref().map(|parity| &parity.plan);

        for entry in [
            &settings.implementation,
            &settings.verification,
            &settings.follow_ups,
            &settings.blockers,
        ]
        .into_iter()
        .chain(plan)
        {
            for document in catalog.collection(entry) {
                self.files.insert(document.path.clone(), false);
            }
        }
    }

    /// Adds the decision index and the canonical files it names, relative to its directory.
    fn index(&mut self, settings: &Settings, catalog: &Catalog<'_>) -> gate_sdk::Result<()> {
        let Some(index) = catalog.document(&settings.decisions) else {
            return Ok(());
        };
        let root = settings
            .decisions
            .rsplit_once('/')
            .map_or("", |(directory, _)| directory);

        for row in parse(&Table::new()?, &index.content).rows() {
            let path = join(&[root, &row.canonical]);

            if self.files.get(&path) != Some(&true) && catalog.tree().contains(&path) {
                self.files.insert(path, true);
            }
        }
        self.files.insert(settings.decisions.clone(), true);
        Ok(())
    }
}

/// The tracked file `path`, or the tracked Markdown files below the directory `path`.
fn markdown(tree: &Tree<'_>, path: &str) -> Vec<String> {
    if tree.contains(path) {
        return vec![path.to_owned()];
    }
    tree.under(path)
        .into_iter()
        .filter(|file| extension(file) == ".md")
        .collect()
}

/// The line and the kind of the first fence or comment of a file that nothing closes. The catalog
/// keeps the reading with comments, which the record rules share.
fn unclosed(catalog: &Catalog<'_>, path: &str, ignores_comments: bool) -> Option<(usize, Kind)> {
    let document = catalog.document(path)?;
    let first = if ignores_comments {
        read(&document.content, true).unclosed
    } else {
        document.unclosed()
    };
    let Unclosed { start, kind } = first?;
    Some((line(&document.content, start), kind))
}

/// The 1-based line of a byte offset of `text`.
fn line(text: &str, offset: usize) -> usize {
    usize::try_from(LineIndex::new(text).line(offset)).unwrap_or(usize::MAX)
}

/// The aspect and the message of a finding.
fn describe(kind: Kind) -> (&'static str, &'static str) {
    match kind {
        Kind::Fence => (
            "fence",
            "the code fence that opens here is never closed, so the rest of the file is code and no ledger rule reads it; close it with its marker on a line of its own, or, if this line was to close a fence, see why the one above did not open",
        ),
        Kind::NestedFence => (
            "fence",
            "the code fence that opens here is not closed before its list item, block quote or footnote ends, so the rest of that block is code and no ledger rule reads it; indent the closing marker like the opening one, because further out it opens a fence of its own",
        ),
        Kind::Comment => (
            "comment",
            "the comment that opens here is never closed, so the rest of the file is a comment: Markdown does not show it, and the rules that ignore comments do not read it; close it with -->",
        ),
        Kind::CommentMark => (
            "comment",
            "the <!-- on this line is never closed, so the rules that ignore comments do not read the rest of the file, although Markdown shows it; close it with -->, or take it out",
        ),
    }
}
