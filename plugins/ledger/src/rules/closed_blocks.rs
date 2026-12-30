//! `ledger/closed-blocks`: every code fence and comment in a ledger file is closed, so none hides the
//! records below it.

use std::collections::BTreeMap;
use std::rc::Rc;

use gate_markdown::{Kind, Unclosed, read};
use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Location, Rule, Run, Tree};

use crate::catalog::{Catalog, Document};
use crate::input::{self, INPUT, Input};
use crate::settings::{Settings, check_path};
use crate::text::{LineIndex, extension};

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
    /// Files and directories that `ledger/decisions` reads, without their comments; absent, it is
    /// `docs/adr` and `docs/ledger/decisions`. The decision index is always read so.
    pub decision_paths: Option<Vec<String>>,
}

/// The option that names the files without comments.
const DECISIONS: &str = "decision-paths";

const PATHS: [&str; 1] = ["docs/ledger"];
const DECISION_PATHS: [&str; 2] = ["docs/adr", "docs/ledger/decisions"];

/// How a file is read.
enum Source {
    /// A record file, which the call's catalog keeps.
    Record(Rc<Document>),
    /// Another file whose comments are text.
    Text,
    /// A file whose comments are ignored.
    Decisions,
}

impl Rule<crate::LedgerCall> for ClosedBlocks {
    type Options = Options;

    const NAME: &'static str = "closed-blocks";
    const TITLE: &'static str = "Every code fence and comment in a ledger file is closed";
    const ASPECTS: &'static [&'static str] = &["comment", "fence", INPUT];

    fn check(&self, run: &mut Run<'_, Options, crate::LedgerCall>) -> gate_sdk::Result<()> {
        run.with_call(|run, shared| {
            let settings = Settings::read(run)?;
            let tree = run.tree();
            let Named { mut files, missing } = named(run.options(), &tree)?;
            records(shared.catalog(), &settings, &mut files);
            if tree.contains(&settings.decisions) {
                files.insert(settings.decisions.clone(), Source::Decisions);
            }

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

            for (path, source) in files {
                let Some((line, kind)) = unclosed(&tree, &path, &source) else {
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

/// What the rule's own options name.
struct Named {
    /// The files by path, each with how it is read.
    files: BTreeMap<String, Source>,
    /// The written paths that hold no file, each with the option that names it.
    missing: Vec<(String, &'static str)>,
}

/// Reads the options `paths` and `decision-paths`.
fn named(options: &Options, tree: &Tree<'_>) -> gate_sdk::Result<Named> {
    let mut files = BTreeMap::new();
    let mut missing = Vec::new();

    // The decision files come last: they are among the files of `paths` too.
    for (name, written, default) in [
        ("paths", &options.paths, &PATHS[..]),
        (DECISIONS, &options.decision_paths, &DECISION_PATHS[..]),
    ] {
        let paths: Vec<&str> = match written {
            Some(written) => written.iter().map(String::as_str).collect(),
            None => default.to_vec(),
        };

        for path in paths {
            check_path(&format!("ledger/closed-blocks option {name}"), path)?;
            let found = markdown(tree, path);

            if found.is_empty() && written.is_some() {
                missing.push((path.to_owned(), name));
            }
            for file in found {
                let source = if name == DECISIONS {
                    Source::Decisions
                } else {
                    Source::Text
                };
                files.insert(file, source);
            }
        }
    }

    Ok(Named { files, missing })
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

/// Adds the files of the record collections, which every rule reads with their comments, to `files`.
/// They come from the call's catalog, so a file is read and parsed once for all rules.
fn records(catalog: &Catalog<'_>, settings: &Settings, files: &mut BTreeMap<String, Source>) {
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
            files.insert(document.path.clone(), Source::Record(document));
        }
    }
}

/// The line and the kind of the first fence or comment of a file that nothing closes.
fn unclosed(tree: &Tree<'_>, path: &str, source: &Source) -> Option<(usize, Kind)> {
    let ignores_comments = match source {
        Source::Record(document) => {
            let Unclosed { start, kind } = document.unclosed()?;
            return Some((line(&document.content, start), kind));
        }
        Source::Text => false,
        Source::Decisions => true,
    };
    let text = tree.text(path)?;
    let Unclosed { start, kind } = read(&text, ignores_comments).unclosed?;
    Some((line(&text, start), kind))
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
