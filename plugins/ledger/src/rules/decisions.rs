//! `ledger/decisions`: ADRs have their sections and linked decisions, and the decision index agrees
//! with the ADR coverage table, with the status each decision has in its canonical file and with the
//! decisions the decision files hold.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use gate_markdown::blank_fenced;
use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Error, Rule, Run};
use regex::Regex;

use crate::catalog::{At, Catalog, Findings};
use crate::entry::{self, Entries, Entry, Found};
use crate::index::{Line, Table};
use crate::input::{self, INPUT, Input};
use crate::records::compile;
use crate::settings::{Settings, check_path};
use crate::text::join;

/// The rule.
#[derive(Debug, Default)]
pub struct Decisions;

/// The options of `ledger/decisions`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    default,
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// The directory the canonical file of a coverage row is relative to.
    pub ledger_root: String,
    /// The directory whose Markdown files hold decisions, relative to the project; absent, it is
    /// `decisions` in `ledger-root`. The canonical files the index names are read wherever they are.
    #[schemars(length(min = 1))]
    pub decision_directory: Option<String>,
    /// The directory of the ADRs, `NNNN-title.md`.
    pub adr_directory: String,
    /// The ADR coverage table; while it is not tracked, the rule reports it as `#input`.
    pub coverage: String,
    /// The headings every ADR has, each exactly once, outside fenced code and comments.
    pub adr_sections: Vec<String>,
    /// The statuses a decision row may have.
    pub statuses: Vec<String>,
    /// The file name of the ADR template, which is not an ADR.
    pub adr_template: String,
    /// The start of the ADR line that links the decision identifiers.
    pub linked_ids_prefix: String,
    /// The start of the line that holds a decision's status in its canonical file, below the list
    /// item or heading that starts with its identifier.
    pub status_prefix: String,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            ledger_root: "docs/ledger".to_owned(),
            decision_directory: None,
            adr_directory: "docs/adr".to_owned(),
            coverage: "docs/adr/decision-coverage.md".to_owned(),
            adr_sections: [
                "## Context",
                "## Decision",
                "## Consequences",
                "## Alternatives Considered",
                "## Verification",
            ]
            .map(str::to_owned)
            .to_vec(),
            statuses: ["accepted", "deferred", "proposed", "rejected", "superseded"]
                .map(str::to_owned)
                .to_vec(),
            adr_template: "0000-template.md".to_owned(),
            linked_ids_prefix: "- Linked ledger IDs:".to_owned(),
            status_prefix: "- Status:".to_owned(),
        }
    }
}

impl Rule<crate::LedgerCall> for Decisions {
    type Options = Options;

    const NAME: &'static str = "decisions";
    const TITLE: &'static str = "ADRs have their sections and linked decisions, and the decision index agrees with the ADR coverage and the canonical files";
    const ASPECTS: &'static [&'static str] = &[
        "adr-linked-ids",
        "adr-sections",
        "decision-body-status",
        "decision-canonical-file",
        "decision-coverage",
        "decision-status",
        "decision-unlisted",
        INPUT,
        "record-shape",
        "record-unique",
    ];

    fn check(&self, run: &mut Run<'_, Options, crate::LedgerCall>) -> gate_sdk::Result<()> {
        run.with_call(|run, shared| {
            let settings = Settings::read(run)?;
            let options = run.options();
            let tree = run.tree();
            let entries = Entries::new()?;
            check_options(options, &entries)?;

            let inputs = [
                Input::shared("decisions", &settings.decisions),
                Input::own("coverage", &options.coverage),
            ];
            if !input::tracked(run.report(), &tree, Self::NAME, &inputs) {
                return Ok(());
            }

            let options = run.options();
            let catalog = shared.catalog();
            let patterns = Patterns::new()?;
            let mut findings = Findings::default();
            let index_path = settings.decisions.as_str();
            let coverage_path = options.coverage.as_str();
            let reader = Reader {
                patterns: &patterns,
                statuses: &options.statuses,
            };
            let index = reader.rows(&catalog.read(index_path), index_path, false, &mut findings);
            let coverage = reader.rows(
                &catalog.read(coverage_path),
                coverage_path,
                true,
                &mut findings,
            );
            let linked = linked_ids(catalog, options, &patterns, &mut findings);
            let mut ids: Vec<&String> = Vec::new();

            for id in index.order.iter().chain(&coverage.order) {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }

            for id in ids {
                let (Some(indexed), Some(covered)) = (index.by_id.get(id), coverage.by_id.get(id)) else {
                    let missing = if index.by_id.contains_key(id) {
                        coverage_path
                    } else {
                        index_path
                    };
                    findings.emit_keyed(
                        "decision-coverage",
                        &At::file(missing),
                        format!("{id}#missing"),
                        format!("{missing} is missing decision {id}"),
                    );
                    continue;
                };

                if indexed.status != covered.status || indexed.canonical != covered.canonical {
                    findings.emit(
                        "decision-coverage",
                        &covered.location,
                        format!(
                            "{id} has inconsistent status or canonical file in decision index/ADR coverage"
                        ),
                    );
                }

                if !tree.contains(&join(&[&options.ledger_root, &covered.canonical])) {
                    findings.emit_keyed(
                        "decision-canonical-file",
                        &covered.location,
                        id.clone(),
                        format!(
                            "{id} references missing canonical file {}",
                            covered.canonical
                        ),
                    );
                }

                adr_references(id, covered, options, &linked, &mut findings);
            }

            let tables = Tables {
                index_path,
                index: &index,
                coverage_path,
                coverage: &coverage,
            };
            check_entries(catalog, options, &entries, &tables, &mut findings);
            findings.write_all(run.report());
            Ok(())
        })
    }
}

/// Checks the paths and the status prefix.
fn check_options(options: &Options, entries: &Entries) -> gate_sdk::Result<()> {
    if let Some(directory) = &options.decision_directory {
        if directory.is_empty() {
            return Err(Error::config(
                "ledger/decisions option decision-directory is empty; name the directory that holds the decisions, or remove the option to read \"decisions\" in ledger-root",
            ));
        }
        check_path("ledger/decisions option decision-directory", directory)?;
    }
    for (name, path) in [
        ("ledger-root", &options.ledger_root),
        ("adr-directory", &options.adr_directory),
        ("coverage", &options.coverage),
    ] {
        check_path(&format!("ledger/decisions option {name}"), path)?;
    }
    if !entries.is_prefix(&options.status_prefix) {
        return Err(Error::config(format!(
            "ledger/decisions option status-prefix {:?} is empty, starts with white space or is a heading; write the start of the status line without its indentation, such as \"- Status:\"",
            options.status_prefix
        )));
    }
    Ok(())
}

/// Checks that every ADR the coverage row `covered` names for the decision `id` exists and links it.
/// `linked` holds the decision identifiers each ADR links.
fn adr_references(
    id: &str,
    covered: &Row,
    options: &Options,
    linked: &HashMap<String, BTreeSet<String>>,
    findings: &mut Findings,
) {
    for reference in &covered.references {
        let adr = join(&[&options.adr_directory, reference]);

        match linked.get(&adr) {
            None => findings.emit_keyed(
                "decision-coverage",
                &covered.location,
                format!("{id}/{reference}#missing-adr"),
                format!("{id} references missing ADR {adr}"),
            ),
            Some(linked) if !linked.contains(id) => findings.emit_keyed(
                "decision-coverage",
                &At::file(&adr),
                format!("{id}#unlinked"),
                format!("{adr} must link {id}"),
            ),
            Some(_) => {}
        }
    }
}

/// The decision index and the ADR coverage, with their paths.
struct Tables<'t> {
    index_path: &'t str,
    index: &'t Rows,
    coverage_path: &'t str,
    coverage: &'t Rows,
}

/// Reads the entries of every decision file once and compares them with the index, both ways.
fn check_entries(
    catalog: &Catalog<'_>,
    options: &Options,
    reader: &Entries,
    tables: &Tables<'_>,
    findings: &mut Findings,
) {
    let directory = options
        .decision_directory
        .clone()
        .unwrap_or_else(|| join(&[&options.ledger_root, "decisions"]));
    let mut paths: BTreeSet<String> = catalog.owner_files(&directory).into_iter().collect();
    paths.extend(
        tables
            .index
            .by_id
            .values()
            .map(|row| join(&[&options.ledger_root, &row.canonical])),
    );
    let files: BTreeMap<String, Found> = paths
        .into_iter()
        .filter_map(|path| {
            let document = catalog.document(&path)?;
            let found = reader.read(&document.content, &options.status_prefix);
            Some((path, found))
        })
        .collect();

    body_statuses(options, &files, tables, findings);
    unlisted(&files, tables, findings);
}

/// Reports every decision that has an entry with a status line in one of `files` and no row in the
/// index. An entry without a status line only mentions the decision, and a heading such as
/// `# D-API decisions` names an area ([`Entry::is_whole`]). A malformed row of the index is left to
/// `record-shape`, a decision that the coverage lists to `decision-coverage`.
fn unlisted(files: &BTreeMap<String, Found>, tables: &Tables<'_>, findings: &mut Findings) {
    let Tables {
        index_path,
        index,
        coverage_path,
        coverage,
    } = *tables;

    for (path, found) in files {
        let mut missing: Vec<(u32, &str)> = found
            .iter()
            .filter(|(id, _)| {
                !index.by_id.contains_key(*id)
                    && !index.malformed.contains(*id)
                    && !coverage.by_id.contains_key(*id)
            })
            .filter_map(|(id, entries)| {
                let entry = entries
                    .iter()
                    .find(|entry| entry.status.is_some() && entry.is_whole(id))?;
                Some((entry.line, id.as_str()))
            })
            .collect();
        missing.sort_unstable();

        for (line, id) in missing {
            findings.emit_targeted(
                "decision-unlisted",
                &At::line(path, line),
                format!("{id}#unlisted"),
                format!("{path}:{id}"),
                format!(
                    "{id} has an entry here and no row in {index_path}; add its row there and in {coverage_path}, or remove the entry"
                ),
            );
        }
    }
}

/// Compares the status of every decision of the index with the one in its canonical file. A
/// canonical file that is not tracked is left to `decision-canonical-file` and
/// `decision-coverage`, an index status outside `statuses` to `decision-status`.
fn body_statuses(
    options: &Options,
    files: &BTreeMap<String, Found>,
    tables: &Tables<'_>,
    findings: &mut Findings,
) {
    const ASPECT: &str = "decision-body-status";
    let index_path = tables.index_path;

    for (id, row) in &tables.index.by_id {
        let path = join(&[&options.ledger_root, &row.canonical]);
        let Some(found) = files.get(&path) else {
            continue;
        };
        let target = format!("{path}:{id}");

        let Some(entries) = found.get(id) else {
            findings.emit_targeted(
                ASPECT,
                &At::file(&path),
                format!("{id}#entry"),
                target,
                format!(
                    "{path} has no entry for {id}, although {index_path} names it as the canonical file; start one with a \"- `{id}`: <title>\" item or a \"## `{id}`\" heading"
                ),
            );
            continue;
        };

        if let Some(Wrong {
            kind,
            line,
            message,
        }) = wrong_status(id, entries, options, index_path, &row.status)
        {
            findings.emit_targeted(
                ASPECT,
                &At::line(&path, line),
                format!("{id}#{kind}"),
                target,
                message,
            );
        }
    }
}

/// What is wrong with the status of a decision in its canonical file.
struct Wrong {
    /// The end of the finding's key.
    kind: &'static str,
    line: u32,
    message: String,
}

/// The first status in `entries`, the entries of `id`, that is not `indexed`, the one in the
/// index. An entry without a status line only mentions the decision, unless no entry has one.
fn wrong_status(
    id: &str,
    entries: &[Entry],
    options: &Options,
    index_path: &str,
    indexed: &str,
) -> Option<Wrong> {
    let statuses = &options.statuses;
    let comparable = statuses.iter().any(|status| status == indexed);
    let missing = |line: u32| Wrong {
        kind: "status",
        line,
        message: format!(
            "{id} has no status in its entry; write \"{} `<status>`\" directly below the entry's first line or beside its other fields, with the status {index_path} gives it (one of {})",
            options.status_prefix,
            statuses.join(", ")
        ),
    };

    if entries.iter().all(|entry| entry.status.is_none()) {
        return entries.first().map(|entry| missing(entry.line));
    }

    entries
        .iter()
        .filter_map(|entry| entry.status.as_ref())
        .find_map(|status| {
            let line = status.line;

            match entry::status(&status.value, statuses) {
                None => {
                    let written = entry::written(&status.value);

                    if written.is_empty() {
                        return Some(missing(line));
                    }
                    Some(Wrong {
                        kind: "status",
                        line,
                        message: format!(
                            "{id} has the status \"{written}\" in its entry, which is not one of {}; write the status {index_path} gives it",
                            statuses.join(", ")
                        ),
                    })
                }
                Some(written) if comparable && written != indexed => Some(Wrong {
                    kind: "differs",
                    line,
                    message: format!(
                        "{id} is {written} in its entry and {indexed} in {index_path}; write the same status in both"
                    ),
                }),
                Some(_) => None,
            }
        })
}

/// The decision identifiers each numbered ADR links, after reporting its missing sections.
fn linked_ids(
    catalog: &Catalog<'_>,
    options: &Options,
    patterns: &Patterns,
    findings: &mut Findings,
) -> HashMap<String, BTreeSet<String>> {
    let mut linked: HashMap<String, BTreeSet<String>> = HashMap::new();
    let template = format!("/{}", options.adr_template);

    for path in catalog.tree().under(&options.adr_directory) {
        if !patterns.adr_file.is_match(&path) || path.ends_with(&template) {
            continue;
        }

        let blanked = blank_fenced(&catalog.read(&path), true);
        let lines: Vec<&str> = blanked.split('\n').collect();

        for section in &options.adr_sections {
            if lines.iter().filter(|line| **line == section).count() != 1 {
                findings.emit_keyed(
                    "adr-sections",
                    &At::file(&path),
                    section.clone(),
                    format!("{path} must contain exactly one {section}"),
                );
            }
        }

        let linked_line = lines
            .iter()
            .find(|line| line.starts_with(options.linked_ids_prefix.as_str()))
            .copied()
            .unwrap_or("");
        let ids: BTreeSet<String> = patterns
            .linked_id
            .captures_iter(linked_line)
            .map(|captures| captures[1].to_owned())
            .collect();

        if ids.is_empty() {
            findings.emit_keyed(
                "adr-linked-ids",
                &At::file(&path),
                "linked-ids".to_owned(),
                format!("{path} must link ledger decision IDs"),
            );
        }

        linked.insert(path, ids);
    }

    linked
}

struct Patterns {
    table: Table,
    references: Regex,
    quoted: Regex,
    adr_file: Regex,
    linked_id: Regex,
    /// The identifier in the first cell of a row, with or without its closing backtick.
    first_id: Regex,
}

impl Patterns {
    fn new() -> gate_sdk::Result<Self> {
        Ok(Self {
            table: Table::new()?,
            references: compile(r"^`[^`]+`(?:,\s*`[^`]+`)*$")?,
            quoted: compile(r"`([^`]+)`")?,
            adr_file: compile(r"/[0-9]{4}-.+\.md$")?,
            linked_id: compile(r"`(D-[^`]+)`")?,
            first_id: compile(r"^\|\s*`(D-[^`|]*[^`|\s])")?,
        })
    }
}

#[derive(Debug)]
struct Row {
    status: String,
    canonical: String,
    location: At,
    references: Vec<String>,
}

/// Rows by identifier, with the first-seen order of the identifiers.
#[derive(Debug, Default)]
struct Rows {
    by_id: BTreeMap<String, Row>,
    order: Vec<String>,
    /// The identifiers of the malformed rows.
    malformed: BTreeSet<String>,
}

struct Reader<'r> {
    patterns: &'r Patterns,
    statuses: &'r [String],
}

impl Reader<'_> {
    fn rows(&self, content: &str, path: &str, coverage: bool, findings: &mut Findings) -> Rows {
        let patterns = self.patterns;
        let mut rows = Rows::default();
        let middle = |cell: &str| {
            if coverage {
                patterns.references.is_match(cell)
            } else {
                !cell.is_empty()
            }
        };

        for line in patterns.table.lines(content, middle) {
            let row = match line {
                Line::Row(row) => row,
                Line::Malformed(number, text) => {
                    malformed(findings, &At::line(path, number), path, &text);
                    if let Some(captures) = patterns.first_id.captures(&text) {
                        rows.malformed.insert(captures[1].to_owned());
                    }
                    continue;
                }
            };
            let location = At::line(path, row.line);
            let id = row.id;

            if !self.statuses.contains(&row.status) {
                findings.emit_keyed(
                    "decision-status",
                    &location,
                    id.clone(),
                    format!(
                        "{path} contains invalid decision status {} for {id}",
                        row.status
                    ),
                );
            }

            if rows.by_id.contains_key(&id) {
                findings.emit_keyed(
                    "record-unique",
                    &location,
                    id.clone(),
                    format!("{path} contains duplicate decision {id}"),
                );
            } else {
                rows.order.push(id.clone());
            }

            rows.by_id.insert(
                id,
                Row {
                    status: row.status,
                    canonical: row.canonical,
                    location,
                    references: patterns
                        .quoted
                        .captures_iter(&row.middle)
                        .map(|captures| captures[1].to_owned())
                        .collect(),
                },
            );
        }

        rows
    }
}

fn malformed(findings: &mut Findings, location: &At, path: &str, line: &str) {
    findings.emit_keyed(
        "record-shape",
        location,
        line.to_owned(),
        format!("{path} contains malformed decision row: {line}"),
    );
}
