//! Decision entries: where a canonical file writes a decision and the status line below it. An
//! entry is a top-level list item that starts with the backticked identifier, or a heading that
//! starts with the identifier, with or without backticks.

use std::collections::HashMap;

use regex::Regex;

use crate::records::compile;
use crate::text::{blank_fenced, is_space, trim};

/// The entry of one decision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entry {
    /// The 1-based line the entry starts at.
    pub line: u32,
    /// Its status line; `None` when no child line starts with the prefix.
    pub status: Option<StatusLine>,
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

/// The patterns of an entry.
#[derive(Debug)]
pub struct Entries {
    item: Regex,
    heading: Regex,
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
            any_heading: compile(r"^#{1,6}(?:\s|$)")?,
        })
    }

    /// The entries of `text` by identifier, outside fenced code and HTML comments; the first entry
    /// of an identifier wins. An item's entry ends at the next top-level `- ` item or heading, a
    /// heading's at the next heading of any level. The status line is the first child line that
    /// starts with `prefix`: the children of an item are its lines at the smallest indentation
    /// below it, those of a heading its lines without indentation.
    #[must_use]
    pub fn read(&self, text: &str, prefix: &str) -> HashMap<String, Entry> {
        let blanked = blank_fenced(text, true);
        let lines: Vec<&str> = blanked.split('\n').collect();
        let mut entries = HashMap::new();

        for (index, line) in lines.iter().enumerate() {
            let Some((id, form)) = self.start(line) else {
                continue;
            };
            if entries.contains_key(id) {
                continue;
            }

            let below = index + 1;
            let length = lines[below..]
                .iter()
                .take_while(|line| !self.ends(form, line))
                .count();
            let status =
                status_line(&lines[below..below + length], form, prefix).map(|(offset, value)| {
                    StatusLine {
                        line: number(below + offset),
                        value: value.to_owned(),
                    }
                });
            entries.insert(
                id.to_owned(),
                Entry {
                    line: number(index),
                    status,
                },
            );
        }

        entries
    }

    /// The identifier and form of the entry `line` starts.
    fn start<'l>(&self, line: &'l str) -> Option<(&'l str, Form)> {
        if let Some(captures) = self.item.captures(line) {
            return captures.get(1).map(|id| (id.as_str(), Form::Item));
        }
        let captures = self.heading.captures(line)?;
        captures
            .get(1)
            .or_else(|| captures.get(2))
            .map(|id| (id.as_str(), Form::Heading))
    }

    /// Whether `line` ends an entry of `form` above it.
    fn ends(&self, form: Form, line: &str) -> bool {
        self.any_heading.is_match(line) || (form == Form::Item && line.starts_with("- "))
    }
}

/// The first of the child lines in `body` that starts with `prefix`: its offset and the trimmed
/// text after the prefix.
fn status_line<'l>(body: &[&'l str], form: Form, prefix: &str) -> Option<(usize, &'l str)> {
    let depth = match form {
        Form::Heading => 0,
        Form::Item => body
            .iter()
            .filter(|line| !trim(line).is_empty())
            .map(|line| indentation(line))
            .filter(|depth| *depth > 0)
            .min()?,
    };
    body.iter().enumerate().find_map(|(offset, line)| {
        if indentation(line) != depth {
            return None;
        }
        line[depth..]
            .strip_prefix(prefix)
            .map(|value| (offset, trim(value)))
    })
}

/// The leading spaces and tabs of `line`.
fn indentation(line: &str) -> usize {
    line.bytes()
        .take_while(|byte| matches!(byte, b' ' | b'\t'))
        .count()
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

/// Whether `prefix` can start a status line: it is not empty and does not start with white space,
/// which the indentation takes.
#[must_use]
pub fn is_prefix(prefix: &str) -> bool {
    prefix.chars().next().is_some_and(|first| !is_space(first))
}

#[cfg(test)]
mod tests {
    use super::{Entries, status};

    /// The line and the value of an entry's status.
    type Status = Option<(u32, String)>;

    fn read(text: &str) -> Vec<(String, u32, Status)> {
        let mut entries: Vec<_> = Entries::new()
            .expect("patterns")
            .read(text, "- Status:")
            .into_iter()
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
    fn an_identifier_matches_whole_and_its_first_entry_wins() {
        assert_eq!(
            read("## D-A-0010\n\n- Status: one\n\n## D-A-001\n\n- Status: two\n\n## D-A-001\n"),
            [
                ("D-A-001".to_owned(), 5, Some((7, "two".to_owned()))),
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
            "## D-A-001\n- Date: x\n  - Status: b\n",
            "## D-A-001\n### Notes\n- Status: b\n",
        ] {
            assert_eq!(one(text), None, "{text}");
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
