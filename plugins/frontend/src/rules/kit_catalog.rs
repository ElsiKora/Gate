//! `frontend/kit-catalog`: the catalog of the UI kit has one row for each part, and the row names the
//! part's stories: no part and no story without its row, and no row without them.

use std::collections::{BTreeMap, BTreeSet};

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Rule, Run};
use gate_typescript::LineIndex;
use gate_typescript::call::TypeScriptCall;
use pulldown_cmark::{Event, Parser, Tag, TagEnd};

use crate::code::Project;
use crate::kit::{INPUT, Kit, input};
use crate::options::{KIT, PACK};
use crate::rules::{Found, report};
use crate::standard::name_of;
use crate::stories::{Part, Stories, parts};

/// The rule.
#[derive(Debug, Default)]
pub struct KitCatalog;

/// The options of `frontend/kit-catalog`. `catalog` is required.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// The Markdown file with one table row for each part of the kit, relative to the project root.
    #[schemars(length(min = 1))]
    pub catalog: String,
}

impl Rule<TypeScriptCall> for KitCatalog {
    type Options = Options;

    const NAME: &'static str = "kit-catalog";
    const TITLE: &'static str =
        "The catalog of the UI kit has one row for each part, which names its stories";
    const ASPECTS: &'static [&'static str] = &["part", "story", INPUT];
    const LANGUAGES: &'static [&'static str] = &["typescript"];
    const NEEDS: &'static [gate_sdk::Need] = &[PACK, KIT];

    fn check(&self, run: &mut Run<'_, Options, TypeScriptCall>) -> gate_sdk::Result<()> {
        run.with_call(|run, shared| {
            let project = Project::new(run, shared)?;
            let catalog = run.options().catalog.as_str();
            let found = match Kit::read(run, &project)? {
                Ok(kit) => match rows(run, &project, catalog)? {
                    Ok(rows) => check(&kit, catalog, &parts(&project, &kit)?, &rows),
                    Err(input) => vec![*input],
                },
                Err(input) => vec![*input],
            };
            report(run, found);
            Ok(())
        })
    }
}

/// One row of the catalog.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Row {
    /// The part its first cell names.
    part: String,
    /// The one-based line.
    line: u32,
    /// The stories its last cell names, each once.
    stories: BTreeSet<String>,
}

/// The rows of the catalog, or the finding that says it has none.
fn rows(
    run: &Run<'_, Options, TypeScriptCall>,
    project: &Project<'_, '_>,
    catalog: &str,
) -> gate_sdk::Result<Result<Vec<Row>, Box<Found>>> {
    let missing = |message: String| {
        Ok(Err(Box::new(input(
            run,
            catalog,
            message,
            "write the catalog there: a table with one row for each part, | `button` | what it is for | `Rest`, `Busy` |",
        ))))
    };
    let Some(text) = project.text(catalog)? else {
        return missing(format!("catalog names {catalog}, which is not tracked"));
    };
    let rows = read(&text);
    if rows.is_empty() {
        return missing(format!(
            "catalog names {catalog}, which has no table row that starts with a part's name in backquotes"
        ));
    }
    Ok(Ok(rows))
}

/// One cell of a table row: the names in backquotes, and whether it holds anything else.
#[derive(Clone, Debug, Default)]
struct Cell {
    names: Vec<String>,
    other: bool,
}

/// The rows of the tables of `text` whose first cell is one name in backquotes and nothing else.
fn read(text: &str) -> Vec<Row> {
    let lines = LineIndex::new(text);
    let mut rows = Vec::new();
    let mut cells: Vec<Cell> = Vec::new();
    let mut open = false;

    for (event, range) in
        Parser::new_ext(text, pulldown_cmark::Options::ENABLE_TABLES).into_offset_iter()
    {
        match event {
            Event::Start(Tag::TableRow) => cells.clear(),
            Event::Start(Tag::TableCell) => {
                cells.push(Cell::default());
                open = true;
            }
            Event::End(TagEnd::TableCell) => open = false,
            Event::End(TagEnd::TableRow) => {
                let [first, rest @ ..] = cells.as_slice() else {
                    continue;
                };
                let ([part], false) = (first.names.as_slice(), first.other) else {
                    continue;
                };
                rows.push(Row {
                    part: part.clone(),
                    line: lines.line(u32::try_from(range.start).unwrap_or(u32::MAX)),
                    stories: rest
                        .last()
                        .map(|cell| cell.names.iter().cloned().collect())
                        .unwrap_or_default(),
                });
            }
            Event::Code(name) if open => {
                if let Some(cell) = cells.last_mut() {
                    cell.names.push(name.trim().to_owned());
                }
            }
            Event::Text(part) if open && !part.trim().is_empty() => {
                if let Some(cell) = cells.last_mut() {
                    cell.other = true;
                }
            }
            _ => {}
        }
    }

    rows
}

/// The lines `lines` as a message names them: `line 4`, `lines 4, 9`.
fn lines_of(lines: &[u32]) -> String {
    let numbers: Vec<String> = lines.iter().map(u32::to_string).collect();
    let word = if numbers.len() == 1 { "line" } else { "lines" };
    format!("{word} {}", numbers.join(", "))
}

/// The differences between the kit and the catalog. Each finding stands in the kit: the catalog may
/// lie in another project, such as `docs/`, and a finding there is dropped.
fn check(kit: &Kit, catalog: &str, parts: &[Part], rows: &[Row]) -> Vec<Found> {
    let mut found = Vec::new();
    // The lines of the rows of each part the catalog names.
    let mut named: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    for row in rows {
        named.entry(&row.part).or_default().push(row.line);
    }

    for (part, lines) in named {
        let target = format!("{catalog}#{part}");
        let several = lines.len() > 1;
        let lines = lines_of(&lines);
        if !kit.parts.contains(part) {
            found.push(
                Found::at(
                    "part",
                    &kit.folder,
                    format!(
                        "{catalog} has a row for {part}, which is no part of {}/: {lines}",
                        kit.folder
                    ),
                    "delete the row, or write the name of the part's folder in it",
                )
                .about(target, part),
            );
        } else if several {
            // A key of its own: the part's folder is also where a missing row is reported.
            found.push(
                Found::at(
                    "part",
                    &format!("{}/{part}", kit.folder),
                    format!("{catalog} has more than one row for {part}: {lines}"),
                    "keep one row for each part",
                )
                .about(target, &format!("row:{part}")),
            );
        }
    }

    for part in parts {
        match rows.iter().find(|row| row.part == part.name) {
            Some(row) => found.extend(stories(catalog, part, row)),
            None => found.push(Found::at(
                "part",
                &part.folder,
                format!("{} has no row in {catalog}", part.folder),
                format!(
                    "add a row to {catalog} that starts with `{}` and names its stories in the last cell",
                    part.name
                ),
            )),
        }
    }

    found
}

/// The differences between the stories of `part` and those its `row` names. A stories file without a
/// syntax tree is `typescript/parse`'s to report. A row that names stories of a part without the file
/// is one finding.
fn stories(catalog: &str, part: &Part, row: &Row) -> Vec<Found> {
    let line = row.line;
    let known = match &part.stories {
        Stories::Unread => return Vec::new(),
        Stories::Missing if row.stories.is_empty() => return Vec::new(),
        Stories::Missing => {
            return vec![
                Found::at(
                    "story",
                    &part.folder,
                    format!(
                        "{catalog}:{line} names stories of {}, which has no {}",
                        part.name,
                        name_of(&part.file)
                    ),
                    format!(
                        "add {} with the stories, or take their names out of the row",
                        part.file
                    ),
                )
                .about(format!("{catalog}#{}", part.name), &part.name),
            ];
        }
        Stories::Read(stories) => stories,
    };
    let unnamed = known
        .iter()
        .filter(|story| !row.stories.contains(&story.name))
        .map(|story| {
            Found::at(
                "story",
                &part.file,
                format!(
                    "{} exports the story {}, which the row of {} in {catalog} does not name",
                    part.file, story.name, part.name
                ),
                format!("add `{}` to the last cell of the row", story.name),
            )
            .line(story.line)
            .named(&story.name)
        });
    let gone = row
        .stories
        .iter()
        .filter(|name| !known.iter().any(|story| story.name == **name))
        .map(|name| {
            let key = format!("{}:{name}", part.name);
            Found::at(
                "story",
                &part.file,
                format!(
                    "{catalog}:{line} names the story {name} of {}, which {} does not export",
                    part.name, part.file
                ),
                "take the name out of the row, or export the story",
            )
            .about(format!("{catalog}#{key}"), &key)
        });
    unnamed.chain(gone).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_pipes_and_windows_lines_are_read() {
        let text = "| Part | For | Stories |\r\n| --- | --- | --- |\r\n| [`button`](button/button.tsx) | `a \\| b` or not | `Rest` |\r\n| see [`icon`](icon.md) | a \\| b | `Rest` |\r\n| `field` | a \\| b | [`Rest`](#rest), `Busy` |\r\n";
        let found: Vec<(String, u32, Vec<String>)> = read(text)
            .into_iter()
            .map(|row| (row.part, row.line, row.stories.into_iter().collect()))
            .collect();
        assert_eq!(
            found,
            [
                ("button".to_owned(), 3, vec!["Rest".to_owned()]),
                (
                    "field".to_owned(),
                    5,
                    vec!["Busy".to_owned(), "Rest".to_owned()]
                ),
            ]
        );
    }

    #[test]
    fn a_row_starts_with_one_name_and_ends_with_the_stories() {
        let text = "# Parts\n\n| Part | For | Stories |\n| --- | --- | --- |\n| `button` | An act, `<button>`. | `Rest`, `Busy` and `Rest` |\n| `icon` | A sign. | none |\n| the `field` | no row | `Rest` |\n| dialog | no row | `Rest` |\n| `a` `b` | no row | `Rest` |\n| `short` |\n\n```md\n| `fenced` | x | `Rest` |\n```\n";
        let found: Vec<(String, u32, Vec<String>)> = read(text)
            .into_iter()
            .map(|row| (row.part, row.line, row.stories.into_iter().collect()))
            .collect();
        assert_eq!(
            found,
            [
                (
                    "button".to_owned(),
                    5,
                    vec!["Busy".to_owned(), "Rest".to_owned()]
                ),
                ("icon".to_owned(), 6, vec![]),
                ("short".to_owned(), 10, vec![]),
            ]
        );
    }
}
