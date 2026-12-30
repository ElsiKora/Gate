//! Decision entries: where a canonical file writes a decision and the status line below it. An
//! entry is a top-level `- ` item that starts with the backticked identifier, or a heading that
//! starts with the identifier, with or without backticks.

use std::collections::HashMap;

use gate_markdown::blank_fenced;
use regex::Regex;

use crate::records::compile;
use crate::text::{is_space, trim};

/// The entry of one decision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entry {
    /// The 1-based line the entry starts at.
    pub line: u32,
    /// Its status line; `None` when no child line starts with the prefix.
    pub status: Option<StatusLine>,
    /// Whether the identifier stands in backticks.
    pub quoted: bool,
}

impl Entry {
    /// Whether `id`, the identifier of the entry, is one for certain: it stands in backticks, or its
    /// last part starts with a digit, as in `D-API-001` and `D-API-001B`. A heading without
    /// backticks may also name an area, as `# D-API decisions` does.
    #[must_use]
    pub fn is_whole(&self, id: &str) -> bool {
        self.quoted
            || id
                .rsplit('-')
                .next()
                .is_some_and(|part| part.starts_with(|first: char| first.is_ascii_digit()))
    }
}

/// The status line of an entry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StatusLine {
    /// The 1-based line.
    pub line: u32,
    /// The text after the prefix, trimmed.
    pub value: String,
}

/// Which line starts an entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Form {
    Item,
    Heading,
}

/// The entries of a file by identifier, those of one identifier in the order of the file.
pub type Found = HashMap<String, Vec<Entry>>;

/// The patterns of an entry.
#[derive(Debug)]
pub struct Entries {
    item: Regex,
    heading: Regex,
    any_item: Regex,
    any_heading: Regex,
}

impl Entries {
    /// The patterns, compiled.
    ///
    /// # Errors
    /// Never in practice: the patterns are constants.
    pub fn new() -> gate_sdk::Result<Self> {
        Ok(Self {
            item: compile(r"^- `(D-[^`]+)`")?,
            heading: compile(r"^#{1,6}[ \t]+(?:`(D-[^`]+)`|(D-[A-Za-z0-9._-]*[A-Za-z0-9]))")?,
            any_item: compile(r"^(?:[-*+]|[0-9]{1,9}[.)])(?:\s|$)")?,
            any_heading: compile(r"^#{1,6}(?:\s|$)")?,
        })
    }

    /// Whether `prefix` can start a status line: it is not empty, does not start with white space,
    /// which the indentation takes, and is no heading, which ends the entry.
    #[must_use]
    pub fn is_prefix(&self, prefix: &str) -> bool {
        prefix.chars().next().is_some_and(|first| !is_space(first))
            && !self.any_heading.is_match(prefix)
    }

    /// The entries of `text`, outside fenced code and HTML comments. An item's entry ends at the
    /// next top-level list item or heading, a heading's at the next heading of any level. The status
    /// line is the first child line that starts with `prefix`. The children of a heading are its
    /// lines without indentation. Those of an item are the lines at the smallest indentation of a
    /// list item below it, or of any line when `prefix` does not start a list item.
    #[must_use]
    pub fn read(&self, text: &str, prefix: &str) -> Found {
        let blanked = blank_fenced(text, true);
        let lines: Vec<&str> = blanked.split('\n').collect();
        let mut entries = Found::new();

        for (index, line) in lines.iter().enumerate() {
            let Some((id, form, quoted)) = self.start(line) else {
                continue;
            };
            let below = index + 1;
            let length = lines[below..]
                .iter()
                .take_while(|line| !self.ends(form, line))
                .count();
            let status = self
                .status_line(&lines[below..below + length], form, prefix)
                .map(|(offset, value)| StatusLine {
                    line: number(below + offset),
                    value: value.to_owned(),
                });
            entries.entry(id.to_owned()).or_default().push(Entry {
                line: number(index),
                status,
                quoted,
            });
        }

        entries
    }

    /// The identifier and form of the entry `line` starts, and whether the identifier stands in
    /// backticks.
    fn start<'l>(&self, line: &'l str) -> Option<(&'l str, Form, bool)> {
        if let Some(captures) = self.item.captures(line) {
            return captures.get(1).map(|id| (id.as_str(), Form::Item, true));
        }
        let captures = self.heading.captures(line)?;
        let quoted = captures.get(1);
        quoted
            .or_else(|| captures.get(2))
            .map(|id| (id.as_str(), Form::Heading, quoted.is_some()))
    }

    /// Whether `line` ends an entry of `form` above it.
    fn ends(&self, form: Form, line: &str) -> bool {
        self.any_heading.is_match(line) || (form == Form::Item && self.any_item.is_match(line))
    }

    /// The first of the child lines in `body` that starts with `prefix`: its offset and the trimmed
    /// text after the prefix.
    fn status_line<'l>(
        &self,
        body: &[&'l str],
        form: Form,
        prefix: &str,
    ) -> Option<(usize, &'l str)> {
        let depth = match form {
            Form::Heading => 0,
            Form::Item => {
                let items_only = self.any_item.is_match(prefix);
                body.iter()
                    .map(|line| indented(line))
                    .filter(|(column, text)| {
                        *column > 0
                            && !trim(text).is_empty()
                            && (!items_only || self.any_item.is_match(text))
                    })
                    .map(|(column, _)| column)
                    .min()?
            }
        };
        body.iter().enumerate().find_map(|(offset, line)| {
            let (column, text) = indented(line);
            if column != depth {
                return None;
            }
            text.strip_prefix(prefix).map(|value| (offset, trim(value)))
        })
    }
}

/// The column the text of `line` starts at and that text. A tab goes on to the next multiple of
/// four, as in Markdown.
fn indented(line: &str) -> (usize, &str) {
    let text = line.trim_start_matches([' ', '\t']);
    let column = line[..line.len() - text.len()]
        .bytes()
        .fold(0, |column, byte| match byte {
            b'\t' => column + 4 - column % 4,
            _ => column + 1,
        });
    (column, text)
}

/// The 1-based number of the line at `index`.
fn number(index: usize) -> u32 {
    u32::try_from(index + 1).unwrap_or(u32::MAX)
}

/// The longest of `statuses` that `value` starts with, after an optional opening backtick, and that
/// is not cut out of a longer word (letters, digits, `-` and `_`).
#[must_use]
pub fn status<'s>(value: &str, statuses: &'s [String]) -> Option<&'s str> {
    let text = value.strip_prefix('`').unwrap_or(value);
    statuses
        .iter()
        .map(String::as_str)
        .filter(|status| {
            text.strip_prefix(status).is_some_and(|rest| {
                !rest
                    .chars()
                    .next()
                    .is_some_and(|next| next.is_alphanumeric() || matches!(next, '-' | '_'))
            })
        })
        .max_by_key(|status| status.len())
}

/// The status as `value` writes it: the text between its backticks, or all of it.
#[must_use]
pub fn written(value: &str) -> &str {
    value.strip_prefix('`').map_or(value, |rest| {
        rest.split_once('`').map_or(rest, |(quoted, _)| quoted)
    })
}

#[cfg(test)]
mod tests {
    use super::{Entries, status, written};

    /// The line and the value of an entry's status.
    type Status = Option<(u32, String)>;

    fn read(text: &str) -> Vec<(String, u32, Status)> {
        let mut entries: Vec<_> = Entries::new()
            .expect("patterns")
            .read(text, "- Status:")
            .into_iter()
            .flat_map(|(id, found)| found.into_iter().map(move |entry| (id.clone(), entry)))
            .map(|(id, entry)| {
                (
                    id,
                    entry.line,
                    entry.status.map(|status| (status.line, status.value)),
                )
            })
            .collect();
        entries.sort();
        entries
    }

    fn one(text: &str) -> Status {
        let mut entries = read(text);
        assert_eq!(entries.len(), 1, "{text}");
        entries.remove(0).2
    }

    #[test]
    fn an_entry_is_a_top_level_item_or_a_heading() {
        for start in [
            "- `D-A-001`: One",
            "- `D-A-001`",
            "# D-A-001",
            "## D-A-001: One",
            "### `D-A-001` One",
            "## D-A-001. One\r",
        ] {
            assert_eq!(
                read(&format!("{start}\n")),
                [("D-A-001".to_owned(), 1, None)],
                "{start}"
            );
        }
        for other in [
            "- D-A-001: One",
            "- See `D-A-001`",
            "  - `D-A-001`: One",
            "| `D-A-001` | `accepted` |",
            "## About D-A-001",
            "```\n## D-A-001\n```",
            "<!--\n- `D-A-001`: One\n-->",
        ] {
            assert_eq!(read(&format!("{other}\n")), [], "{other}");
        }
    }

    #[test]
    fn an_identifier_matches_whole_and_keeps_every_entry() {
        assert_eq!(
            read("## D-A-0010\n\n- Status: one\n\n## D-A-001\n\n- Status: two\n\n## D-A-001\n"),
            [
                ("D-A-001".to_owned(), 5, Some((7, "two".to_owned()))),
                ("D-A-001".to_owned(), 9, None),
                ("D-A-0010".to_owned(), 1, Some((3, "one".to_owned()))),
            ]
        );
    }

    #[test]
    fn a_status_line_is_a_direct_child_wherever_it_stands() {
        for (text, line) in [
            ("- `D-A-001`: One\n  - Date: x\n  - Status: a\n", 3),
            ("- `D-A-001`: One\n\n    - Date: x\n    - Status: a\n", 4),
            ("- `D-A-001`: One\n\t- Status: a\r\n", 2),
            (
                "- `D-A-001`: One\n  - Date: x\n    - Status: b\n  - Status: a\n",
                4,
            ),
            (
                "- `D-A-001`: A long title that\n  wraps.\n    - Status: a\n",
                3,
            ),
            ("- `D-A-001`: One\n\t- Date: x\n    - Status: a\n", 3),
            ("- `D-A-001`: One\n    - Date: x\n  \t- Status: a\n", 3),
            ("## D-A-001\n\nText.\n- Date: x\n- Status: a\n", 5),
            ("## D-A-001\n- Date: x\n  - Status: b\n- Status: a\n", 4),
            ("## D-A-001\n```\n- Status: b\n```\n- Status: a\n", 5),
        ] {
            assert_eq!(one(text), Some((line, "a".to_owned())), "{text}");
        }
        for text in [
            "- `D-A-001`: One\n",
            "- `D-A-001`: One\n  - Date: x\n    - Status: b\n",
            "- `D-A-001`: One\n- Status: b\n",
            "- `D-A-001`: One\n# Next\n  - Status: b\n",
            "- `D-A-001`: One\n* Two\n  - Status: b\n",
            "- `D-A-001`: One\n  1. Date\n     - Status: b\n",
            "## D-A-001\n- Date: x\n  - Status: b\n",
            "## D-A-001\n### Notes\n- Status: b\n",
        ] {
            assert_eq!(one(text), None, "{text}");
        }
    }

    #[test]
    fn an_entry_after_a_fence_is_read_with_windows_line_endings() {
        assert_eq!(
            read(
                "- `D-A-001`: One\r\n  - Status: a\r\n\r\n```text\r\nx\r\n```\r\n\r\n- `D-A-002`: Two\r\n  - Status: b\r\n"
            ),
            [
                ("D-A-001".to_owned(), 1, Some((2, "a".to_owned()))),
                ("D-A-002".to_owned(), 8, Some((9, "b".to_owned()))),
            ]
        );
    }

    #[test]
    fn a_prefix_that_is_no_list_item_is_read_among_all_lines() {
        let found = Entries::new()
            .expect("patterns")
            .read("- `D-A-001`: One\n  Status: a\n    - Date: x\n", "Status:");
        let status = found["D-A-001"][0].status.as_ref().expect("a status line");
        assert_eq!((status.line, status.value.as_str()), (2, "a"));
    }

    #[test]
    fn the_written_status_is_the_quoted_text_or_the_whole_value() {
        for (value, expected) in [
            ("`settled`.", "settled"),
            ("`settled", "settled"),
            ("Accepted for now", "Accepted for now"),
            ("``", ""),
            ("", ""),
        ] {
            assert_eq!(written(value), expected, "{value}");
        }
    }

    #[test]
    fn a_status_is_the_longest_one_the_value_starts_with() {
        let statuses = ["accepted", "on", "on hold", "superseded"].map(str::to_owned);
        for (value, expected) in [
            ("`accepted`.", Some("accepted")),
            ("accepted", Some("accepted")),
            ("`accepted` for the first release", Some("accepted")),
            ("accepted; dated later", Some("accepted")),
            ("`superseded by D-A-002`", Some("superseded")),
            ("`on hold`", Some("on hold")),
            ("acceptedish", None),
            ("accepted-in-part", None),
            ("Accepted", None),
            ("not accepted", None),
            ("", None),
        ] {
            assert_eq!(status(value, &statuses), expected, "{value}");
        }
    }
}
