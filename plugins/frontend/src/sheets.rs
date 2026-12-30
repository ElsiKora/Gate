//! What the color rule reads of a stylesheet: its declarations, in `.css`, `.scss` and `.less`,
//! without comments, strings and addresses. Every position stays that of the file.

use crate::colors::Names;

/// One declaration, or an at-rule or a mixin call that takes values as a declaration does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Declaration<'t> {
    /// The property, a variable (`$main`, `@main`), the at-rule (`@apply`) or the mixin (`.tone`).
    pub property: &'t str,
    /// The value.
    pub value: &'t str,
    /// Where the value starts, in bytes.
    pub start: usize,
    /// Which names in the value can be colors: all in a declaration; in an at-rule or a call, whose
    /// text names mixins and classes too, those inside parentheses or brackets.
    pub names: Names,
}

/// The at-rules whose text holds values, as a statement and as the head of a block.
const VALUES: [&str; 12] = [
    "@apply",
    "@each",
    "@else",
    "@forward",
    "@function",
    "@if",
    "@include",
    "@mixin",
    "@return",
    "@use",
    "@while",
    "@debug",
];

/// `text` with each comment, string and address in `url(…)` blanked, so that every other byte stays
/// in its place. `//` starts a comment only with `line_comments`.
#[must_use]
pub fn blanked(text: &str, line_comments: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;

    while let Some(character) = rest.chars().next() {
        let length = if let Some(comment) = rest.strip_prefix("/*") {
            comment.find("*/").map_or(rest.len(), |end| end + 4)
        } else if line_comments && rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if character == '"' || character == '\'' {
            string_length(rest, character)
        } else if address(rest) && !out.ends_with(|before: char| before.is_alphanumeric()) {
            // The name and its parenthesis stay, so that the value keeps its form.
            out.push_str(&rest[..4]);
            rest = &rest[4..];
            if rest.trim_start().starts_with(['"', '\'']) {
                continue;
            }
            rest.find(')').unwrap_or(rest.len())
        } else {
            out.push(character);
            rest = &rest[character.len_utf8()..];
            continue;
        };
        out.extend(
            rest[..length]
                .bytes()
                .map(|byte| if byte == b'\n' { '\n' } else { ' ' }),
        );
        rest = &rest[length..];
    }

    out
}

/// Whether `text` starts with `url(`, in any case.
fn address(text: &str) -> bool {
    text.get(..4)
        .is_some_and(|start| start.eq_ignore_ascii_case("url("))
}

/// The length of the string `text` starts with, its quotes included; one that is not closed ends with
/// its line.
fn string_length(text: &str, quote: char) -> usize {
    let mut escaped = false;
    for (index, character) in text.char_indices().skip(1) {
        match character {
            // Before a Windows line ending the backslash takes both of its characters.
            _ if escaped => escaped = character == '\r',
            '\\' => escaped = true,
            '\n' => return index,
            _ if character == quote => return index + 1,
            _ => {}
        }
    }
    text.len()
}

/// The declarations of the blanked stylesheet `text`, in their order, those of nested rules and of
/// at-rules' blocks among them. The head of a block is one only when it holds values: that of a mixin,
/// a function, a loop or a condition of SCSS, and of a mixin of Less. A selector and the condition of
/// `@media` or `@supports` are none.
#[must_use]
pub fn declarations(text: &str) -> Vec<Declaration<'_>> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut start = 0;
    let mut inserted = 0_usize;
    // Less separates the arguments of a mixin with `;`, which ends a statement only outside them. A
    // brace starts anew, so that a parenthesis no one closes does not take the rest of the file.
    let mut depth = 0_usize;

    for (index, byte) in bytes.iter().enumerate() {
        match byte {
            // `#{$name}` and `@{name}` insert a value and open no block.
            b'{' if index > 0 && matches!(bytes[index - 1], b'#' | b'@') => inserted += 1,
            b'}' if inserted > 0 => inserted -= 1,
            b'{' => {
                found.extend(head(text, start, index));
                start = index + 1;
                depth = 0;
            }
            b';' if depth > 0 => {}
            b';' | b'}' => {
                found.extend(statement(text, start, index));
                start = index + 1;
                depth = 0;
            }
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    found.extend(statement(text, start, bytes.len()));

    found
}

/// `start..end` of `text` without the white space around it and a byte order mark, and where it
/// starts.
fn trimmed(text: &str, start: usize, end: usize) -> (&str, usize) {
    let whole = text[start..end]
        .trim_start_matches(|character: char| character.is_whitespace() || character == '\u{feff}');
    (whole.trim_end(), end - whole.len())
}

/// The values in the head `start..end` of a block.
fn head(text: &str, start: usize, end: usize) -> Option<Declaration<'_>> {
    let (head, begin) = trimmed(text, start, end);
    at_rule(head, begin).or_else(|| call(head, begin))
}

/// The declaration, at-rule or call the statement `start..end` of `text` is.
fn statement(text: &str, start: usize, end: usize) -> Option<Declaration<'_>> {
    let (statement, begin) = trimmed(text, start, end);
    if let Some(found) = at_rule(statement, begin).or_else(|| call(statement, begin)) {
        return Some(found);
    }
    // `@value main: #fff` of CSS modules is a declaration behind its word.
    let word = statement
        .strip_prefix("@value")
        .filter(|rest| rest.starts_with(char::is_whitespace))
        .map_or(0, |rest| statement.len() - rest.trim_start().len());
    let (property, value) = statement[word..].split_once(':')?;
    let name = property.trim_end();
    (!name.is_empty() && !name.contains(char::is_whitespace)).then_some(Declaration {
        property: name,
        value,
        start: begin + word + property.len() + 1,
        names: Names::All,
    })
}

/// The at-rule of [`VALUES`] that `text` starts with.
fn at_rule(text: &str, begin: usize) -> Option<Declaration<'_>> {
    let rule = VALUES.into_iter().find(|rule| {
        text.strip_prefix(rule)
            .is_some_and(|rest| rest.starts_with(|next: char| next.is_whitespace() || next == '('))
    })?;
    Some(Declaration {
        property: &text[..rule.len()],
        value: &text[rule.len()..],
        start: begin + rule.len(),
        names: if rule == "@return" {
            Names::All
        } else {
            Names::Inside
        },
    })
}

/// The mixin of Less that `text` calls or declares: `.tone(#fff)`, `#colors > .tone(#fff)`. In a
/// selector a parenthesis stands behind a colon.
fn call(text: &str, begin: usize) -> Option<Declaration<'_>> {
    let open = text.find('(')?;
    let name = text[..open].trim_end();
    let plain = name.starts_with(['.', '#'])
        && name.chars().all(|character| {
            character.is_alphanumeric()
                || character.is_whitespace()
                || matches!(character, '.' | '#' | '>' | '-' | '_')
        });
    plain.then_some(Declaration {
        property: name,
        value: &text[open..],
        start: begin + open,
        names: Names::Inside,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Vec<(String, String)> {
        let blank = blanked(text, true);
        assert_eq!(blank.len(), text.len(), "every byte keeps its place");
        declarations(&blank)
            .into_iter()
            .map(|found| {
                assert!(blank[found.start..].starts_with(found.value));
                (
                    found.property.to_owned(),
                    found.value.split_whitespace().collect::<Vec<_>>().join(" "),
                )
            })
            .collect()
    }

    fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
        expected
            .iter()
            .map(|(property, value)| ((*property).to_owned(), (*value).to_owned()))
            .collect()
    }

    #[test]
    fn declarations_are_read_in_every_block() {
        assert_eq!(
            read(
                "@import \"a.css\";\n#add { color: red; }\na:hover { color: blue }\n@theme inline {\n  --color-*: initial;\n  --a: #fff;\n}\n@media (color: red) { .b { &:focus { fill: tan; } } }\n.c { @apply bg-[#fff] mt-2; }\n"
            ),
            pairs(&[
                ("color", "red"),
                ("color", "blue"),
                ("--color-*", "initial"),
                ("--a", "#fff"),
                ("fill", "tan"),
                ("@apply", "bg-[#fff] mt-2"),
            ])
        );
    }

    #[test]
    fn comments_strings_and_addresses_are_blank() {
        assert_eq!(
            read(
                "/* color: red; { */\na {\n  // é color: red;\n  content: \"a; \\\" } color: red\";\n  background: url(data:image/png;base64,#fff) URL( '#add' ) red;\n}\n"
            ),
            pairs(&[("content", ""), ("background", "url( ) URL( ) red")])
        );
        // In plain CSS two slashes start nothing.
        assert!(blanked("a { b: c // red\n}", false).contains("red"));
    }

    #[test]
    fn variables_and_insertions_of_scss_and_less_are_read() {
        assert_eq!(
            read(
                "$main: #fff;\n@brand: red;\n.a-#{$b} { width: calc(#{$c} + 1px); color: $main; }\n.x-@{y} { @include tone(#000); }\n@function f() { @return #111; }\n"
            ),
            pairs(&[
                ("$main", "#fff"),
                ("@brand", "red"),
                ("width", "calc(#{$c} + 1px)"),
                ("color", "$main"),
                ("@include", "tone(#000)"),
                ("@function", "f()"),
                ("@return", "#111"),
            ])
        );
    }

    #[test]
    fn heads_and_calls_that_hold_values_are_read() {
        assert_eq!(
            read(
                "@use \"lib\" with ($main: #0d6efd);\n@mixin tone($c: #fff) { color: $c; }\n.a { @include tone(#eee) { margin: 0; } }\n@each $n, $c in (a: #ddd) { .b { color: $c; } }\n@if $c == #ccc { .c { margin: 0; } } @else if ($c == #bbb) { .d { margin: 0; } }\n"
            ),
            pairs(&[
                ("@use", "with ($main: #0d6efd)"),
                ("@mixin", "tone($c: #fff)"),
                ("color", "$c"),
                ("@include", "tone(#eee)"),
                ("margin", "0"),
                ("@each", "$n, $c in (a: #ddd)"),
                ("color", "$c"),
                ("@if", "$c == #ccc"),
                ("margin", "0"),
                ("@else", "if ($c == #bbb)"),
                ("margin", "0"),
            ])
        );
        // Less, and the values of CSS modules.
        assert_eq!(
            read(
                ".tone(@c: #fff) when (@c = #eee) { color: @c; }\n.a { .tone(#ddd); #ns > .tone(#ccc) !important; }\n@value main: #bbb;\n@value main from \"./x.css\";\n@value: #aaa;\n"
            ),
            pairs(&[
                (".tone", "(@c: #fff) when (@c = #eee)"),
                ("color", "@c"),
                (".tone", "(#ddd)"),
                ("#ns > .tone", "(#ccc) !important"),
                ("main", "#bbb"),
                ("@value", "#aaa"),
            ])
        );
    }

    #[test]
    fn a_semicolon_between_arguments_ends_nothing() {
        assert_eq!(
            read(
                ".tone(@c: #fff; @d: #eee) { color: @c; }\n.a { .tone(#ddd; #ccc); .tone(@c; #bbb); margin: 0; }\n"
            ),
            pairs(&[
                (".tone", "(@c: #fff; @d: #eee)"),
                ("color", "@c"),
                (".tone", "(#ddd; #ccc)"),
                (".tone", "(@c; #bbb)"),
                ("margin", "0"),
            ])
        );
        // A parenthesis no one closes takes no more than its block.
        assert_eq!(
            read("a { width: calc(1px; color: #fff; }\nb { color: #eee; }\n"),
            pairs(&[("width", "calc(1px; color: #fff;"), ("color", "#eee")])
        );
    }

    #[test]
    fn a_selector_and_a_condition_hold_no_values() {
        assert_eq!(
            read(
                "#fff { }\n.a:not(#fff) { }\n.a:is(.b, #fff) > .c { }\n@media (color: red) { }\n@supports (color: #fff) { }\n@container card (width > 1px) { }\n"
            ),
            pairs(&[])
        );
    }

    #[test]
    fn a_file_of_windows_and_an_unclosed_one_are_read() {
        assert_eq!(
            read(
                "\u{feff}$a: #fff;\r\na {\r\n  content: \"x\\\r\n#eee\";\r\n  color: #ddd;\r\n}\r\n"
            ),
            pairs(&[("$a", "#fff"), ("content", ""), ("color", "#ddd")])
        );
        // A string that is not closed ends with its line, a comment with the file.
        assert_eq!(
            read("a { content: \"x; color: #fff;\n  color: #eee; } /* color: #ddd;"),
            pairs(&[("content", "color: #eee")])
        );
        assert_eq!(read(""), pairs(&[]));
        assert_eq!(read("a { color: url("), pairs(&[("color", "url(")]));
    }
}
