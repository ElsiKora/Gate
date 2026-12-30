//! `ledger/roadmap-rows`: every row of a roadmap's feature table names an implementation record that
//! exists or is marked as not built, and a row that names a record carries no state of its own.

use std::collections::{BTreeMap, HashSet};
use std::ops::Range;

use gate_markdown::without_trailing_tabs;
use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Error, Rule, Run};
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Parser, Tag, TagEnd};
use regex::Regex;

use crate::catalog::{At, Findings};
use crate::input::{self, INPUT, Input};
use crate::records::compile;
use crate::settings::{Settings, check_path};
use crate::text::{LineIndex, pattern, trim};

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
    /// By column header, the cell values that mark a row as not built, compared with the text of the
    /// cell, without its markup.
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
            let section = reader.read(&text);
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
    record: Regex,
    states: Vec<Regex>,
}

/// Reads the rows of the section.
struct Reader<'o> {
    options: &'o Options,
    patterns: &'o Patterns,
}

/// What the section holds. A heading that stands twice starts it twice.
#[derive(Debug, Default)]
struct Section {
    /// The 1-based line of its first heading; `None` when the file has no such heading.
    heading: Option<u32>,
    /// Whether one of its tables has the record column.
    has_table: bool,
    rows: Vec<Row>,
    /// The line and the first cell of each run of lines that start with `|` and stand in no table.
    unread: Vec<(u32, String)>,
}

/// One row of a table with the record column.
#[derive(Debug)]
struct Row {
    line: u32,
    /// The first cell that is not empty.
    name: String,
    /// The cells by column header, both without markup, in the order of the columns.
    cells: Vec<(String, String)>,
    /// The records the record cell names, each once.
    records: Vec<String>,
    /// The "not built" heading the row stands under.
    not_built: Option<String>,
}

/// Where the reader stands among the headings.
#[derive(Debug, Default)]
struct Scope {
    /// The parts of the file the section takes; the last one is open while `inside`.
    parts: Vec<Range<usize>>,
    inside: bool,
    /// The level and the text of the "not built" heading above.
    not_built: Option<(usize, String)>,
}

impl Reader<'_> {
    /// The section of `text`, read as GitHub reads Markdown.
    fn read(&self, text: &str) -> Section {
        let lines = LineIndex::new(text);
        let mut section = Section::default();
        let mut scope = Scope::default();
        // What holds lines that may start with `|`: tables, fenced code and comments.
        let mut blocks: Vec<Range<usize>> = Vec::new();
        let mut nested = 0_usize;
        let mut header: Vec<String> = Vec::new();
        let mut cells: Vec<String> = Vec::new();
        let mut in_cell = false;

        let source = without_trailing_tabs(text);

        for (event, range) in Parser::new_ext(&source, syntax()).into_offset_iter() {
            match event {
                Event::Start(Tag::BlockQuote(_) | Tag::Item | Tag::FootnoteDefinition(_)) => {
                    nested += 1;
                }
                Event::End(TagEnd::BlockQuote(_) | TagEnd::Item | TagEnd::FootnoteDefinition) => {
                    nested = nested.saturating_sub(1);
                }
                Event::Start(Tag::Heading { level, .. }) if nested == 0 => {
                    let heading = trim(&text[range.clone()]);

                    if self.enter(&mut scope, number(level), heading, &range) {
                        let line = lines.line(range.start);
                        section.heading = section.heading.or(Some(line));
                    }
                }
                Event::Start(Tag::Table(_) | Tag::CodeBlock(CodeBlockKind::Fenced(_))) => {
                    blocks.push(range);
                }
                // A table right below another tag, such as `<details>`, is part of the HTML and is
                // reported as unread.
                Event::Start(Tag::HtmlBlock)
                    if text[range.clone()].trim_start().starts_with("<!--") =>
                {
                    blocks.push(range);
                }
                Event::Start(Tag::TableHead | Tag::TableRow) => cells.clear(),
                Event::Start(Tag::TableCell) => {
                    cells.push(String::new());
                    in_cell = true;
                }
                Event::Text(part) | Event::Code(part) if in_cell => {
                    if let Some(cell) = cells.last_mut() {
                        cell.push_str(&part);
                    }
                }
                // Such as the `<br>` between two records.
                Event::InlineHtml(_) if in_cell => {
                    if let Some(cell) = cells.last_mut() {
                        cell.push(' ');
                    }
                }
                Event::End(TagEnd::TableCell) => in_cell = false,
                Event::End(TagEnd::TableHead) => {
                    header = cells.iter().map(|cell| trim(cell).to_owned()).collect();
                    section.has_table |=
                        scope.inside && header.contains(&self.options.record_column);
                }
                Event::End(TagEnd::TableRow)
                    if scope.inside && header.contains(&self.options.record_column) =>
                {
                    let not_built = scope.not_built.as_ref().map(|(_, heading)| heading.clone());
                    section.rows.push(self.row(
                        lines.line(range.start),
                        &header,
                        &cells,
                        not_built,
                    ));
                }
                _ => {}
            }
        }

        if scope.inside
            && let Some(part) = scope.parts.last_mut()
        {
            part.end = text.len();
        }
        section.unread = unread(text, &scope.parts, &blocks);
        section
    }

    /// Moves `scope` to the heading of `level` that stands at `range`; whether it starts the section.
    fn enter(&self, scope: &mut Scope, level: usize, heading: &str, range: &Range<usize>) -> bool {
        if scope
            .not_built
            .as_ref()
            .is_some_and(|(above, _)| level <= *above)
        {
            scope.not_built = None;
        }
        if level <= self.patterns.level {
            if scope.inside
                && let Some(part) = scope.parts.last_mut()
            {
                part.end = range.start;
            }
            scope.inside = heading == self.options.heading;

            if scope.inside {
                scope.parts.push(range.end..range.end);
            }
            return scope.inside;
        }
        if scope.not_built.is_none()
            && self
                .options
                .not_built_headings
                .iter()
                .any(|own| own == heading)
        {
            scope.not_built = Some((level, heading.to_owned()));
        }
        false
    }

    fn row(
        &self,
        line: u32,
        header: &[String],
        cells: &[String],
        not_built: Option<String>,
    ) -> Row {
        let cells: Vec<(String, String)> = header
            .iter()
            .cloned()
            .zip(cells.iter().map(|cell| trim(cell).to_owned()))
            .collect();
        let mut records: Vec<String> = Vec::new();

        for (_, cell) in cells
            .iter()
            .filter(|(column, _)| *column == self.options.record_column)
        {
            for captures in self.patterns.record.captures_iter(cell) {
                let id = captures[1].trim_end_matches(['-', '_']).to_owned();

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
                .unwrap_or_else(|| "(empty)".to_owned()),
            cells,
            records,
            not_built,
        }
    }
}

/// The Markdown extensions a roadmap is read with.
fn syntax() -> pulldown_cmark::Options {
    pulldown_cmark::Options::ENABLE_TABLES
        | pulldown_cmark::Options::ENABLE_STRIKETHROUGH
        | pulldown_cmark::Options::ENABLE_FOOTNOTES
}

/// The runs of lines of `text` that start with `|`, after white space and quote markers, inside one
/// of `parts` and outside `blocks`: each with its 1-based line and its first cell that is not empty.
fn unread(text: &str, parts: &[Range<usize>], blocks: &[Range<usize>]) -> Vec<(u32, String)> {
    let mut runs = Vec::new();
    let mut in_run = false;
    let mut start = 0;

    for (index, line) in text.split_inclusive('\n').enumerate() {
        let row = line.trim_start_matches([' ', '\t', '>']);
        let at = start + line.len() - row.len();
        start += line.len();
        let is_unread = row.starts_with('|')
            && parts.iter().any(|part| part.contains(&at))
            && !blocks.iter().any(|block| block.contains(&at));

        if is_unread && !in_run {
            let first = row
                .split('|')
                .map(trim)
                .find(|cell| !cell.is_empty())
                .unwrap_or("(empty)");
            runs.push((
                u32::try_from(index + 1).unwrap_or(u32::MAX),
                first.to_owned(),
            ));
        }
        in_run = is_unread;
    }

    runs
}

impl Patterns {
    /// The patterns of `options`, checked.
    ///
    /// # Errors
    /// When the path is empty or not in normal form, a heading option is no heading line or stands
    /// above the section, a value of `not-built-cells` can be no cell, or a state pattern does not
    /// compile.
    fn new(options: &Options) -> gate_sdk::Result<Self> {
        check_path("ledger/roadmap-rows option path", &options.path)?;

        if options.path.is_empty() {
            return Err(Error::config(
                "ledger/roadmap-rows option path is empty; name the plan file that holds the roadmap",
            ));
        }

        let level = heading_level(&options.heading).ok_or_else(|| {
            Error::config(format!(
                "ledger/roadmap-rows option heading {:?} is no heading line; write it as the file does, such as \"## Features\"",
                options.heading
            ))
        })?;

        if let Some(own) = options
            .not_built_headings
            .iter()
            .find(|own| heading_level(own).is_none_or(|own| own <= level))
        {
            return Err(Error::config(format!(
                "ledger/roadmap-rows option not-built-headings has {own:?}, which is no heading line below {:?}; write a heading of the section as the file does, with more # than that",
                options.heading
            )));
        }
        if let Some(value) = options
            .not_built_cells
            .values()
            .flatten()
            .find(|value| value.contains('`') || trim(value) != value.as_str())
        {
            return Err(Error::config(format!(
                "ledger/roadmap-rows option not-built-cells has {value:?}; write the text of the cell without backticks and without white space around it, such as \"later\""
            )));
        }

        Ok(Self {
            level,
            record: compile("(?:^|[^0-9A-Za-z_-])(I-[0-9A-Z][0-9A-Za-z_-]*)")?,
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
}

/// The level of an option that names a heading: one to six `#`, white space and a text, with no
/// white space around the line.
fn heading_level(line: &str) -> Option<usize> {
    let text = line.trim_start_matches('#');
    let level = line.len() - text.len();
    ((1..=6).contains(&level)
        && text.starts_with([' ', '\t'])
        && !trim(text).is_empty()
        && trim(line) == line)
        .then_some(level)
}

/// The number of `#` of a heading level.
fn number(level: HeadingLevel) -> usize {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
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
    /// Reports a file without the heading, a section without a table that has the record column or
    /// without a row in one, and every line of the section that looks like a row and is in no table.
    fn shape(&self, section: &Section, findings: &mut Findings) {
        let Options {
            path,
            heading,
            record_column,
            ..
        } = self.options;
        for (line, first) in &section.unread {
            findings.emit_targeted(
                "roadmap-shape",
                &At::line(path, *line),
                format!("unread/{first}"),
                path.clone(),
                format!(
                    "the line looks like the table row \"{first}\", but it stands in no table and is not read; remove what separates it from the table above, put a blank line between an HTML tag and the table, or write a header and a delimiter line with the same number of cells; if it is no row, move the | off the start of the line"
                ),
            );
        }

        let (at, key, message) = match section.heading {
            None => (
                At::file(path),
                "heading",
                format!(
                    "{path} has no heading \"{heading}\"; write it above the feature table, or set the option heading"
                ),
            ),
            Some(line) if !section.has_table && section.unread.is_empty() => (
                At::line(path, line),
                "record-column",
                format!(
                    "{path} has no table with the column \"{record_column}\" under \"{heading}\"; add the column, or set the option record-column"
                ),
            ),
            Some(line) if section.rows.is_empty() && section.unread.is_empty() => (
                At::line(path, line),
                "rows",
                format!(
                    "{path} has no row in the table with the column \"{record_column}\" under \"{heading}\"; write a row for each feature, or turn the rule off"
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
                // The heading marks the row already, and removing the record clears both.
                if row.not_built.is_some() {
                    continue;
                }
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
                    .is_some_and(|values| values.contains(cell))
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
