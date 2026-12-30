//! The custom properties a stylesheet declares, found by a scan: comments, strings and values are
//! passed over, and selectors and media queries do not matter.

use std::collections::BTreeSet;

/// The names of the custom properties `text` declares (`--accent`), whatever the selector.
pub(crate) fn properties(text: &str) -> BTreeSet<&str> {
    let mut names = BTreeSet::new();
    let mut rest = text;
    // Whether a declaration can start here: at the start of the text and after `{`, `}` and `;`.
    let mut starts = true;
    loop {
        rest = without_blank(rest);
        let Some(first) = rest.chars().next() else {
            return names;
        };
        if !in_name(first) && first != '\\' {
            starts = matches!(first, '{' | '}' | ';');
            rest = match first {
                '"' | '\'' => after_string(rest, first),
                _ => &rest[first.len_utf8()..],
            };
            continue;
        }
        let (name, after) = rest.split_at(name_end(rest));
        if starts && name.starts_with("--") && without_blank(after).starts_with(':') {
            names.insert(name);
        }
        starts = false;
        rest = match after.strip_prefix('(') {
            Some(address) if name.eq_ignore_ascii_case("url") => after_address(address),
            _ => after,
        };
    }
}

/// Where the name `text` starts with ends: a backslash takes the character after it into the name.
fn name_end(text: &str) -> usize {
    let mut characters = text.char_indices();
    while let Some((at, character)) = characters.next() {
        if character == '\\' {
            characters.next();
        } else if !in_name(character) {
            return at;
        }
    }
    text.len()
}

fn in_name(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '-' | '_') || !character.is_ascii()
}

/// `text`, which follows `url(`, after the address when it has no quotes: a `/*` or a `;` in it is a
/// part of the address. A quoted address is a string like any other.
fn after_address(text: &str) -> &str {
    if text.trim_start().starts_with(['"', '\'']) {
        return text;
    }
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character == '\\' {
            characters.next();
        } else if character == ')' {
            break;
        }
    }
    characters.as_str()
}

/// `text` after the white space and the comments it starts with.
fn without_blank(text: &str) -> &str {
    let mut rest = text.trim_start();
    while let Some(comment) = rest.strip_prefix("/*") {
        rest = comment
            .split_once("*/")
            .map_or("", |(_, after)| after.trim_start());
    }
    rest
}

/// `text` after the string it starts with, which ends at `quote` or, unclosed, with its line.
fn after_string(text: &str, quote: char) -> &str {
    let mut characters = text.chars();
    characters.next();
    while let Some(character) = characters.next() {
        if character == '\\' {
            characters.next();
        } else if character == quote || character == '\n' {
            break;
        }
    }
    characters.as_str()
}

#[cfg(test)]
mod tests {
    use super::properties;

    #[test]
    fn declared_properties_are_found_and_nothing_else() {
        let text = r#"
            /* --in-comment: 1; */
            @import "a;--in-string: 1;";
            :root { --accent: red; --Gap :4px;/* x */--last/* y */: var(--used, 1px) }
            @media (min-width: 1px) { .dark { --in-media: { --nested: 1 }; color: var(--used); } }
            @property --registered { syntax: "<color>"; }
            a { content: '\'; --in-string: 1'; margin: --value; }
            .a\{b { --after-escape: 1 }
            .b { background: url(https://cdn.example/*/a;--in-address:b.png); --spacing-1\.5: 1px }
            .c { mask: URL( "a)b" ); --after-address: 1 }
        "#;
        let found: Vec<&str> = properties(text).into_iter().collect();
        assert_eq!(
            found,
            [
                "--Gap",
                "--accent",
                "--after-address",
                "--after-escape",
                "--in-media",
                "--last",
                "--nested",
                "--spacing-1\\.5",
            ]
        );
    }

    #[test]
    fn a_text_that_ends_early_ends_the_scan() {
        for text in [
            "",
            "/* open",
            "a { content: \"open",
            "--name",
            "\\",
            "{ --a",
            "a { b: url(--c: 1;--d: 1",
        ] {
            assert_eq!(properties(text).len(), 0, "{text:?}");
        }
        assert_eq!(properties("--a:").len(), 1);
        assert_eq!(properties("a {\r\n  --a: 1;\r\n  --b: 2\r\n}").len(), 2);
    }
}
