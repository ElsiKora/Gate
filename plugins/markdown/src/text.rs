//! Text helpers shared by the rules: line numbers, front matter blanked in place, and the white
//! space of JavaScript's `\s`.

/// Maps byte offsets to one-based line numbers.
#[derive(Debug)]
pub(crate) struct Lines {
    starts: Vec<usize>,
}

impl Lines {
    pub(crate) fn new(text: &str) -> Self {
        let starts = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(offset, _)| offset + 1))
            .collect();
        Self { starts }
    }

    /// The line of the byte at `offset`.
    pub(crate) fn line(&self, offset: usize) -> usize {
        self.starts.partition_point(|start| *start <= offset)
    }
}

/// Replaces every byte of `range` but newlines with a space, so offsets and lines stay put.
fn blank(bytes: &mut [u8]) {
    for byte in bytes {
        if *byte != b'\n' {
            *byte = b' ';
        }
    }
}

/// `text` with its front matter blanked. Front matter, as prettier reads it, opens with `---` or
/// `+++` at the start of the document (after a byte order mark and blank lines), runs to the first
/// later line that starts with the same delimiter (for YAML, also `...`), and ends after that
/// delimiter's three characters.
pub(crate) fn without_front_matter(text: &str) -> String {
    let bom = if text.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    let start = bom
        + text[bom..]
            .split_inclusive('\n')
            .take_while(|line| line.ends_with('\n') && line.trim().is_empty())
            .map(str::len)
            .sum::<usize>();
    let rest = &text[start..];
    let Some(delimiter) = ["---", "+++"]
        .into_iter()
        .find(|mark| rest.starts_with(mark))
    else {
        return text.to_owned();
    };
    let Some(first_line_end) = rest.find('\n') else {
        return text.to_owned();
    };
    let info = rest[delimiter.len()..first_line_end].trim();
    let after = &rest[first_line_end..];
    let yaml = delimiter == "---" && (info.is_empty() || info == "yaml");
    let Some(closing) = after
        .find(&format!("\n{delimiter}"))
        .or_else(|| if yaml { after.find("\n...") } else { None })
    else {
        return text.to_owned();
    };
    let end = start + first_line_end + closing + 1 + delimiter.len();
    let mut bytes = text.as_bytes().to_vec();
    blank(&mut bytes[start..end]);
    String::from_utf8(bytes).unwrap_or_else(|_| text.to_owned())
}

/// Whether `character` is white space for JavaScript's `\s`.
pub(crate) fn is_js_space(character: char) -> bool {
    matches!(
        character,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// Whether `line` holds a JavaScript line terminator other than `\n`.
pub(crate) fn has_line_terminator(line: &str) -> bool {
    line.contains(['\r', '\u{2028}', '\u{2029}'])
}

#[cfg(test)]
mod tests {
    use super::{Lines, without_front_matter};

    #[test]
    fn front_matter_is_blanked_in_place() {
        let text = "\n---\ntitle: [x](a.md)\n---\n[y](b.md)\n";
        let blanked = without_front_matter(text);
        assert_eq!(blanked.len(), text.len());
        assert_eq!(blanked, "\n   \n                \n   \n[y](b.md)\n");
        assert_eq!(without_front_matter("--- \nopen\n"), "--- \nopen\n");
        assert_eq!(
            without_front_matter("---\na: 1\n...\nbody\n"),
            "   \n    \n   \nbody\n"
        );
        assert_eq!(
            without_front_matter("+++\na = 1\n...\n"),
            "+++\na = 1\n...\n"
        );
    }

    #[test]
    fn lines_are_one_based() {
        let lines = Lines::new("a\nb\n");
        assert_eq!([lines.line(0), lines.line(2), lines.line(4)], [1, 2, 3]);
    }
}
