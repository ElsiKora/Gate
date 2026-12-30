//! What the color rule reads of a stylesheet: its declarations, in `.css`, `.scss` and `.less`,
//! without comments, strings and addresses. Every position stays that of the file.

/// One declaration, or an at-rule that takes classes or values as a declaration does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Declaration<'t> {
    /// The property, a variable (`$main`, `@main`), or the at-rule (`@apply`).
    pub property: &'t str,
    /// The value.
    pub value: &'t str,
    /// Where the value starts, in bytes.
    pub start: usize,
}

/// The at-rules whose text is read as a value.
const VALUES: [&str; 3] = ["@apply", "@include", "@return"];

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
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '\n' => return index,
            _ if character == quote => return index + 1,
            _ => {}
        }
    }
    text.len()
}

/// The declarations of the blanked stylesheet `text`, in their order, those of nested rules and of
/// at-rules' blocks among them. A selector, a condition and the head of a block are none.
#[must_use]
pub fn declarations(text: &str) -> Vec<Declaration<'_>> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut start = 0;
    let mut inserted = 0_usize;

    for (index, byte) in bytes.iter().enumerate() {
        match byte {
            // `#{$name}` and `@{name}` insert a value and open no block.
            b'{' if index > 0 && matches!(bytes[index - 1], b'#' | b'@') => inserted += 1,
            b'}' if inserted > 0 => inserted -= 1,
            b'{' => start = index + 1,
            b';' | b'}' => {
                found.extend(declaration(text, start, index));
                start = index + 1;
            }
            _ => {}
        }
    }
    found.extend(declaration(text, start, bytes.len()));

    found
}

/// The declaration the statement `start..end` of `text` is.
fn declaration(text: &str, start: usize, end: usize) -> Option<Declaration<'_>> {
    let statement = &text[start..end];
    let begin = start + statement.len() - statement.trim_start().len();
    let statement = statement.trim();

    if let Some(rule) = VALUES.into_iter().find(|rule| {
        statement
            .strip_prefix(rule)
            .is_some_and(|rest| rest.starts_with(char::is_whitespace))
    }) {
        return Some(Declaration {
            property: &statement[..rule.len()],
            value: &statement[rule.len()..],
            start: begin + rule.len(),
        });
    }

    let (property, value) = statement.split_once(':')?;
    let named = property.trim_end();
    (!named.is_empty() && !named.contains(char::is_whitespace)).then_some(Declaration {
        property: named,
        value,
        start: begin + property.len() + 1,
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
                ("@return", "#111"),
            ])
        );
    }
}
