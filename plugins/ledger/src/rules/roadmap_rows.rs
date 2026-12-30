//! `ledger/roadmap-rows`: every row of a roadmap's feature table names an implementation record that
//! exists or is marked as not built, and a row that names a record carries no state of its own.

use std::collections::{BTreeMap, HashSet};

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Error, Rule, Run};
use regex::Regex;

use crate::catalog::{At, Findings};
use crate::input::{self, INPUT, Input};
use crate::records::{ID, compile};
use crate::settings::{Settings, check_path};
use crate::text::{blank_fenced, pattern, trim};

/// The rule.
#[derive(Debug, Default)]
pub struct RoadmapRows;

/// The options of `ledger/roadmap-rows`. `path` is required: the roadmap is the project's own, and
/// without it the rule would check nothing.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// The plan file that holds the roadmap, relative to the project.
    #[schemars(length(min = 1))]
    pub path: String,
    /// The heading line of the section whose tables are read, up to the next heading of its level
    /// or above.
    #[serde(default = "default_heading")]
    pub heading: String,
    /// The header of the column that names the implementation record.
    #[serde(default = "default_record_column")]
    pub record_column: String,
    /// Heading lines inside the section: the rows below one are not built and need no record.
    #[serde(default)]
    pub not_built_headings: Vec<String>,
    /// By column header, the cell values that mark a row as not built, compared as written, with or
    /// without markup.
    #[serde(default)]
    pub not_built_cells: BTreeMap<String, Vec<String>>,
    /// The headers of the columns that hold a state written by hand.
    #[serde(default = "default_state_columns")]
    pub state_columns: Vec<String>,
    /// Patterns that find a state written by hand in any cell of a row; `\d`, `\w` and `\b` are
    /// ASCII, and `\s` is the white space set of the rule pages.
    #[serde(default)]
    pub state_patterns: Vec<String>,
}

fn default_heading() -> String {
    "## Features".to_owned()
}

fn default_record_column() -> String {
    "Record".to_owned()
}

fn default_state_columns() -> Vec<String> {
    vec!["State".to_owned(), "Status".to_owned()]
}

impl Rule<crate::LedgerCall> for RoadmapRows {
    type Options = Options;

    const NAME: &'static str = "roadmap-rows";
    const TITLE: &'static str = "Every roadmap row names its implementation record or is marked as not built, and leaves the state to the record";
    const ASPECTS: &'static [&'static str] = &[
        INPUT,
        "roadmap-shape",
        "row-record",
        "row-state",
        "unknown-record",
    ];

    fn check(&self, run: &mut Run<'_, Options, crate::LedgerCall>) -> gate_sdk::Result<()> {
        run.with_call(|run, shared| {
            let settings = Settings::read(run)?;
            let tree = run.tree();
            let patterns = Patterns::new(run.options())?;
            let path = run.options().path.clone();

            let inputs = [
                Input::own("path", &path),
                Input::shared("implementation", &settings.implementation),
            ];
            if !input::tracked(run.report(), &tree, Self::NAME, &inputs) {
                return Ok(());
            }

            let ledger = shared.ledger(&settings)?;
            let known: HashSet<&str> = ledger
                .implementation
                .iter()
                .map(|record| record.id.as_str())
                .collect();
            let options = run.options();
            let reader = Reader {
                options,
                patterns: &patterns,
            };
            let text = shared.catalog().read(&path);
            let section = reader.read(&blank_fenced(&text, true));
            let mut findings = Findings::default();
            let judge = Judge {
                options,
                patterns: &patterns,
                known: &known,
                implementation: &settings.implementation,
            };

            judge.shape(&section, &mut findings);
            for row in &section.rows {
                judge.row(row, &mut findings);
            }
            findings.write_all(run.report());
            Ok(())
        })
    }
}

/// The patterns of a roadmap and the level of its heading.
struct Patterns {
    level: usize,
    heading: Regex,
    delimiter: Regex,
    link: Regex,
    record: Regex,
    states: Vec<Regex>,
}

/// Reads the rows of the section.
struct Reader<'o> {
    options: &'o Options,
    patterns: &'o Patterns,
}

/// What the section holds.
#[derive(Debug, Default)]
struct Section {
    /// The 1-based line of its heading; `None` when the file has no such heading.
    heading: Option<u32>,
    /// Whether one of its tables has the record column.
    has_table: bool,
    rows: Vec<Row>,
}

/// One row of a table with the record column.
#[derive(Debug)]
struct Row {
    line: u32,
    /// The first cell that is not empty, without markup.
    name: String,
    /// The cells by column header, both without markup, in the order of the columns.
    cells: Vec<(String, String)>,
    /// The records the record cell names, each once.
    records: Vec<String>,
    /// The "not built" heading the row stands under.
    not_built: Option<String>,
}

impl Reader<'_> {
    /// The section of `text`, whose fenced code and comments are blanked.
    fn read(&self, text: &str) -> Section {
        let lines: Vec<&str> = text.split('\n').collect();
        let mut section = Section::default();
        let mut inside = false;
        let mut not_built: Option<(usize, &str)> = None;
        let mut index = 0;

        while let Some(line) = lines.get(index).copied() {
            if let Some(level) = heading_level(&self.patterns.heading, line) {
                let heading = trim(line);

                if not_built.is_some_and(|(above, _)| level <= above) {
                    not_built = None;
                }
                if heading == self.options.heading {
                    inside = true;
                    section.heading = section.heading.or(Some(number(index)));
                } else if level <= self.patterns.level {
                    inside = false;
                } else if not_built.is_none()
                    && self
                        .options
                        .not_built_headings
                        .iter()
                        .any(|own| own == heading)
                {
                    not_built = Some((level, heading));
                }
            }

            let header = if inside {
                self.header(line, lines.get(index + 1).copied())
            } else {
                None
            };
            let Some(header) = header else {
                index += 1;
                continue;
            };
            let record = header
                .iter()
                .position(|name| *name == self.options.record_column);
            section.has_table |= record.is_some();
            index += 2;

            while let Some(cells) = lines.get(index).copied().and_then(split_cells) {
                if let Some(record) = record {
                    section.rows.push(self.row(
                        number(index),
                        &header,
                        &cells,
                        record,
                        not_built.map(|(_, heading)| heading.to_owned()),
                    ));
                }
                index += 1;
            }
        }

        section
    }

    /// The column headers when `line` and the one `below` it start a table.
    fn header(&self, line: &str, below: Option<&str>) -> Option<Vec<String>> {
        let names = split_cells(line)?;
        let delimiters = split_cells(below?)?;
        (names.len() == delimiters.len()
            && delimiters
                .iter()
                .all(|cell| self.patterns.delimiter.is_match(cell)))
        .then(|| names.iter().map(|name| self.patterns.plain(name)).collect())
    }

    fn row(
        &self,
        line: u32,
        header: &[String],
        cells: &[String],
        record: usize,
        not_built: Option<String>,
    ) -> Row {
        let cells: Vec<(String, String)> = header
            .iter()
            .cloned()
            .zip(cells.iter().map(|cell| self.patterns.plain(cell)))
            .collect();
        let mut records: Vec<String> = Vec::new();

        if let Some((_, cell)) = cells.get(record) {
            for captures in self.patterns.record.captures_iter(cell) {
                let id = captures[1].to_owned();

                if !records.contains(&id) {
                    records.push(id);
                }
            }
        }

        Row {
            line,
            name: cells
                .iter()
                .map(|(_, cell)| cell)
                .find(|cell| !cell.is_empty())
                .cloned()
                .unwrap_or_default(),
            cells,
            records,
            not_built,
        }
    }
}

impl Patterns {
    /// The patterns of `options`, checked.
    ///
    /// # Errors
    /// When the path is empty or not in normal form, a heading option is no heading line or stands
    /// above the section, or a state pattern does not compile.
    fn new(options: &Options) -> gate_sdk::Result<Self> {
        check_path("ledger/roadmap-rows option path", &options.path)?;

        if options.path.is_empty() {
            return Err(Error::config(
                "ledger/roadmap-rows option path is empty; name the plan file that holds the roadmap",
            ));
        }

        let heading = compile(r"^(#{1,6})\s+\S")?;
        let level = heading_level(&heading, &options.heading).ok_or_else(|| {
            Error::config(format!(
                "ledger/roadmap-rows option heading {:?} is no heading line; write it as the file does, such as \"## Features\"",
                options.heading
            ))
        })?;

        if let Some(own) = options
            .not_built_headings
            .iter()
            .find(|own| heading_level(&heading, own).is_none_or(|own| own <= level))
        {
            return Err(Error::config(format!(
                "ledger/roadmap-rows option not-built-headings has {own:?}, which is no heading line below {:?}; write a heading of the section, such as \"{}# Later\"",
                options.heading,
                "#".repeat(level)
            )));
        }

        Ok(Self {
            level,
            heading,
            delimiter: compile(r"^:?-+:?$")?,
            link: compile(r"\[([^\]]+)\]\([^)]*\)")?,
            record: compile(&format!(r"(?:^|[^0-9A-Za-z_-])(I-{ID})\b"))?,
            states: options
                .state_patterns
                .iter()
                .map(|source| {
                    pattern(source).map_err(|error| {
                        Error::config(format!(
                            "ledger/roadmap-rows option state-patterns has the invalid pattern {source:?}: {error}; fix or remove it"
                        ))
                    })
                })
                .collect::<gate_sdk::Result<Vec<_>>>()?,
        })
    }

    /// `cell` with its links reduced to their text and without backticks, asterisks and tildes.
    fn plain(&self, cell: &str) -> String {
        let text = self
            .link
            .replace_all(cell, "$1")
            .replace(['`', '*', '~'], "");
        trim(&text).to_owned()
    }
}

/// Judges the section and its rows.
struct Judge<'j> {
    options: &'j Options,
    patterns: &'j Patterns,
    /// The identifiers of the implementation records.
    known: &'j HashSet<&'j str>,
    implementation: &'j str,
}

impl Judge<'_> {
    /// Reports a file without the heading, or a section without a table that has the record column.
    fn shape(&self, section: &Section, findings: &mut Findings) {
        let Options {
            path,
            heading,
            record_column,
            ..
        } = self.options;
        let (at, key, message) = match section.heading {
            None => (
                At::file(path),
                "heading",
                format!(
                    "{path} has no heading \"{heading}\"; write it above the feature table, or set the option heading"
                ),
            ),
            Some(line) if !section.has_table => (
                At::line(path, line),
                "record-column",
                format!(
                    "{path} has no table with the column \"{record_column}\" under \"{heading}\"; add the column, or set the option record-column"
                ),
            ),
            Some(_) => return,
        };
        findings.emit_targeted("roadmap-shape", &at, key.to_owned(), path.clone(), message);
    }

    fn row(&self, row: &Row, findings: &mut Findings) {
        let name = &row.name;
        let at = At::line(&self.options.path, row.line);
        let mut emit = |aspect: &str, key: String, message: String| {
            let target = format!("{}:{name}", self.options.path);
            findings.emit_targeted(aspect, &at, format!("{name}{key}"), target, message);
        };
        let marks = self.marks(row);

        if row.records.is_empty() {
            if marks.is_empty() && row.not_built.is_none() {
                emit(
                    "row-record",
                    "#record".to_owned(),
                    format!(
                        "row \"{name}\" names no implementation record in \"{}\"; name the record that builds it, or mark the row as not built the way not-built-headings or not-built-cells says",
                        self.options.record_column
                    ),
                );
            }
            return;
        }

        for id in &row.records {
            if !self.known.contains(id.as_str()) {
                emit(
                    "unknown-record",
                    format!("/{id}#unknown"),
                    format!(
                        "row \"{name}\" names {id}, which has no record in {}; correct the identifier or write the record",
                        self.implementation
                    ),
                );
            }
        }

        let records = row.records.join(", ");

        if let Some(heading) = &row.not_built {
            emit(
                "row-state",
                format!("/{heading}#state"),
                format!(
                    "row \"{name}\" names {records} and stands under \"{heading}\", which marks it as not built; move the row out from under that heading, or remove the record from the row"
                ),
            );
        }
        for (index, (column, cell)) in row.cells.iter().enumerate() {
            let message = if marks.contains(&index) {
                format!(
                    "row \"{name}\" names {records} and is marked as not built by \"{cell}\" in \"{column}\"; remove the mark, or remove the record from the row"
                )
            } else if self.has_state(column, cell) {
                format!(
                    "row \"{name}\" names {records} and also has a state of its own in \"{column}\": \"{cell}\"; the record holds the state, so remove it here"
                )
            } else {
                continue;
            };
            emit("row-state", format!("/{column}#state"), message);
        }
    }

    /// The positions of the cells that mark the row as not built.
    fn marks(&self, row: &Row) -> Vec<usize> {
        row.cells
            .iter()
            .enumerate()
            .filter(|(_, (column, cell))| {
                self.options
                    .not_built_cells
                    .get(column)
                    .is_some_and(|values| {
                        values
                            .iter()
                            .any(|value| self.patterns.plain(value) == *cell)
                    })
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// Whether `cell` of `column` holds a state: any text but dashes in a state column, or a match
    /// of a state pattern.
    fn has_state(&self, column: &str, cell: &str) -> bool {
        let filled = !cell
            .chars()
            .all(|character| matches!(character, '-' | '\u{2013}' | '\u{2014}'));
        (filled && self.options.state_columns.iter().any(|own| own == column))
            || self
                .patterns
                .states
                .iter()
                .any(|state| state.is_match(cell))
    }
}

/// The level of `line` when `heading` reads it as a heading with a text.
fn heading_level(heading: &Regex, line: &str) -> Option<usize> {
    heading.captures(line).map(|captures| captures[1].len())
}

/// The trimmed cells of a table line: one that starts with `|` after at most three spaces. An
/// escaped `\|` belongs to its cell. `None` for any other line and for one without a cell.
fn split_cells(line: &str) -> Option<Vec<String>> {
    let row = line.trim_start_matches(' ');

    if line.len() - row.len() > 3 {
        return None;
    }

    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut characters = row.strip_prefix('|')?.chars().peekable();

    while let Some(character) = characters.next() {
        match character {
            '\\' if characters.next_if_eq(&'|').is_some() => cell.push('|'),
            '|' => cells.push(trim(&std::mem::take(&mut cell)).to_owned()),
            other => cell.push(other),
        }
    }

    // What follows the last `|` is a cell only when it has a text.
    let last = trim(&cell);
    if !last.is_empty() {
        cells.push(last.to_owned());
    }
    (!cells.is_empty()).then_some(cells)
}

/// The 1-based number of the line at `index`.
fn number(index: usize) -> u32 {
    u32::try_from(index + 1).unwrap_or(u32::MAX)
}
