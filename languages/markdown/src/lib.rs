//! Markdown for Gate rule plugins that read a file line by line: its fenced code blocks and HTML
//! comments blanked in place, and the first of them that nothing closes.
//!
//! The blocks come from a `CommonMark` parser, so every plugin sees the same ones. The text keeps its
//! length and its lines, so an offset or a line number of the result is one of the original.

use std::borrow::Cow;
use std::ops::Range;

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

/// Blanks fenced code blocks, and optionally HTML comments, with spaces of the same byte length,
/// so offsets and line numbers stay those of the original text.
///
/// The fences are those of `CommonMark` with GitHub's footnotes: a fence belongs to its list item,
/// block quote or footnote and ends with it. What stands before the opening marker on its line, such
/// as a list marker, stays. One thing differs: without `blank_comments` a comment is text to the
/// caller, so its inside is read as Markdown of its own and a fence there is blanked too.
#[must_use]
pub fn blank_fenced(content: &str, blank_comments: bool) -> String {
    read(content, blank_comments).text
}

/// The fenced code blocks of `text`, each from its opening marker to the end of its last line, those
/// inside its comments included.
#[must_use]
pub fn fences(text: &str) -> Vec<Range<usize>> {
    if has_marker(text) {
        blocks(&without_trailing_tabs(text), true).fences
    } else {
        Vec::new()
    }
}

/// A text as [`blank_fenced`] gives it, and the first of its fences and comments that nothing
/// closes.
#[derive(Debug)]
pub struct Reading {
    /// The blanked text.
    pub text: String,
    /// The first fence or comment that nothing closes.
    pub unclosed: Option<Unclosed>,
}

/// A fence or a comment that nothing closes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Unclosed {
    /// The byte offset of its opening marker.
    pub start: usize,
    /// What it hides.
    pub kind: Kind,
}

/// What a missing end hides.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// A fence that runs to the end of the text.
    Fence,
    /// A fence that ends with its list item, block quote or footnote.
    NestedFence,
    /// A comment that runs to the end of the text, for Markdown too.
    Comment,
    /// A `<!--` that Markdown reads as text, in a text whose comments are blanked: the blanking runs
    /// to the end all the same.
    CommentMark,
}

/// Blanks `content` as [`blank_fenced`] does and finds what nothing closes. A fence inside a comment
/// hides nothing outside of it and is left out.
#[must_use]
pub fn read(content: &str, blank_comments: bool) -> Reading {
    let blocks = if has_marker(content) || open_comment(content).is_some() {
        blocks(&without_trailing_tabs(content), !blank_comments)
    } else {
        Blocks::default()
    };
    let blanked = blank(content, &blocks.fences);

    if !blank_comments {
        return Reading {
            text: blanked,
            unclosed: blocks.unclosed,
        };
    }

    let comments = comments(&blanked);
    let mark = comments
        .last()
        .filter(|comment| !blanked[(*comment).clone()].ends_with("-->"))
        .map(|comment| Unclosed {
            start: comment.start,
            kind: Kind::CommentMark,
        });
    Reading {
        text: blank(&blanked, &comments),
        // At one offset the first wins, and that is what Markdown reads.
        unclosed: blocks
            .unclosed
            .into_iter()
            .chain(mark)
            .min_by_key(|unclosed| unclosed.start),
    }
}

/// Whether `text` can hold a fence: it has three equal markers in a row.
fn has_marker(text: &str) -> bool {
    text.contains("```") || text.contains("~~~")
}

/// `text` with every byte of `ranges` but line feeds as a space. A range that starts before the end
/// of one already blanked counts from there.
fn blank(text: &str, ranges: &[Range<usize>]) -> String {
    let mut blanked = String::with_capacity(text.len());
    let mut kept = 0;

    for range in ranges {
        let start = range.start.max(kept);

        if range.end <= start {
            continue;
        }

        blanked.push_str(&text[kept..start]);
        blanked.extend(
            text[start..range.end]
                .bytes()
                .map(|byte| if byte == b'\n' { '\n' } else { ' ' }),
        );
        kept = range.end;
    }

    blanked.push_str(&text[kept..]);
    blanked
}

/// What one parse of a text finds.
#[derive(Debug, Default)]
struct Blocks {
    /// The fenced code blocks, each from its opening marker to the end of its last line.
    fences: Vec<Range<usize>>,
    /// The first fence or comment that nothing closes.
    unclosed: Option<Unclosed>,
}

/// The blocks of `text`. With `in_comments` the fences include those inside the comments of its HTML
/// blocks.
fn blocks(text: &str, in_comments: bool) -> Blocks {
    let mut found = Blocks::default();
    let last = text.trim_end().len();
    // The end of what the fence being read holds so far, its opening line included.
    let mut held: Option<usize> = None;

    for (event, range) in Parser::new_ext(text, Options::ENABLE_FOOTNOTES).into_offset_iter() {
        match event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(_))) => {
                held = Some(
                    text[range.start..]
                        .find('\n')
                        .map_or(text.len(), |length| range.start + length + 1),
                );
                found.fences.push(range.start..line_end(text, range.end));
            }
            Event::Text(_) => {
                if let Some(end) = held.as_mut() {
                    *end = range.end.max(*end);
                }
            }
            Event::End(TagEnd::CodeBlock) => {
                // The text of a fence covers its lines, so only a closing marker stands after it.
                if let Some(end) = held.take()
                    && !text[end.min(range.end)..range.end].contains(['`', '~'])
                {
                    found.unclosed.get_or_insert(Unclosed {
                        start: range.start,
                        kind: if range.end >= last {
                            Kind::Fence
                        } else {
                            Kind::NestedFence
                        },
                    });
                }
            }
            Event::Start(Tag::HtmlBlock) => {
                let html = &text[range.clone()];

                if range.end >= last
                    && let Some(start) = open_comment(html)
                {
                    found.unclosed.get_or_insert(Unclosed {
                        start: range.start + start,
                        kind: Kind::Comment,
                    });
                }
                if in_comments {
                    for comment in comments(html) {
                        let comment = range.start + comment.start..range.start + comment.end;
                        found.fences.extend(comment_fences(text, &comment));
                    }
                }
            }
            _ => {}
        }
    }

    found
}

/// The fenced code blocks inside the comment at `comment`, read as Markdown of its own. Its lines
/// lose the indentation of the comment, which is that of the list item it stands in.
fn comment_fences(text: &str, comment: &Range<usize>) -> Vec<Range<usize>> {
    let start = comment.start + "<!--".len();
    let inside = &text[start..comment.end];
    let inside = inside.strip_suffix("-->").unwrap_or(inside);

    if !has_marker(inside) {
        return Vec::new();
    }

    let line = text[..comment.start]
        .rfind('\n')
        .map_or(0, |offset| offset + 1);
    let depth = columns(&text[line..comment.start]);
    let mut shifted = String::with_capacity(inside.len());
    // Where each line starts in `shifted`, and where that text stands in `text`.
    let mut lines: Vec<(usize, usize)> = Vec::new();
    let mut from = start;

    for (index, line) in inside.split_inclusive('\n').enumerate() {
        // The first piece goes on after `<!--`, so it has no indentation of its own.
        let indent = if index == 0 {
            0
        } else {
            line.bytes()
                .enumerate()
                .take_while(|(offset, byte)| {
                    matches!(byte, b' ' | b'\t') && columns(&line[..*offset]) < depth
                })
                .count()
        };
        lines.push((shifted.len(), from + indent));
        shifted.push_str(&line[indent..]);
        from += line.len();
    }

    let original = |offset: usize| {
        let after = lines.partition_point(|(start, _)| *start <= offset);
        lines
            .get(after.saturating_sub(1))
            .map_or(start, |(shifted, original)| original + offset - shifted)
    };
    blocks(&shifted, false)
        .fences
        .into_iter()
        // The end follows the last byte, so it takes no indentation of the line after the fence.
        .map(|fence| original(fence.start)..original(fence.end - 1) + 1)
        .collect()
}

/// The width of `text` in columns; a tab goes on to the next multiple of four.
fn columns(text: &str) -> usize {
    text.chars().fold(0, |column, character| match character {
        '\t' => column + 4 - column % 4,
        _ => column + 1,
    })
}

/// The end of the line that `end`, the end of a block, stands in; `end` itself when the block takes
/// its last line ending with it. A line ends at a line feed or at a lone carriage return; the
/// carriage return of a Windows line ending belongs to its line.
fn line_end(text: &str, end: usize) -> usize {
    let bytes = text.as_bytes();
    let ends_line = |at: usize| match bytes.get(at) {
        Some(b'\n') => true,
        Some(b'\r') => bytes.get(at + 1) != Some(&b'\n'),
        _ => false,
    };

    if end > 0 && ends_line(end - 1) {
        return end;
    }
    (end..text.len())
        .find(|at| ends_line(*at))
        .unwrap_or(text.len())
}

/// `text` with the tabs at the end of a line as spaces. The parser closes a fence at a marker that
/// spaces follow but, against `CommonMark`, not at one that a tab follows.
#[must_use]
pub fn without_trailing_tabs(text: &str) -> Cow<'_, str> {
    if !text.contains('\t') {
        return Cow::Borrowed(text);
    }
    let mut spaced = String::with_capacity(text.len());

    for line in text.split_inclusive('\n') {
        let kept = line.trim_end_matches([' ', '\t', '\r', '\n']);
        spaced.push_str(kept);
        spaced.push_str(&line[kept.len()..].replace('\t', " "));
    }

    Cow::Owned(spaced)
}

/// The HTML comments of `text`, each from `<!--` to the next `-->`, or to the end of the text.
fn comments(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut from = 0;

    while let Some(offset) = text[from..].find("<!--") {
        let start = from + offset;
        let inside = start + "<!--".len();
        from = text[inside..]
            .find("-->")
            .map_or(text.len(), |length| inside + length + "-->".len());
        found.push(start..from);
    }

    found
}

/// Where the comment starts that `text` leaves open, as Markdown reads it: `<!-->` and `<!--->` are
/// whole comments there.
fn open_comment(text: &str) -> Option<usize> {
    let mut from = 0;

    while let Some(offset) = text[from..].find("<!--") {
        let start = from + offset;
        let inside = start + "<!".len();
        let Some(length) = text[inside..].find("-->") else {
            return Some(start);
        };
        from = inside + length + "-->".len();
    }

    None
}

#[cfg(test)]
mod tests {
    use super::{Kind, blank, blank_fenced, fences, read};

    #[test]
    fn blanking_keeps_offsets_and_closes_only_a_matching_fence() {
        let text = "a\n````md\n```\nx\n````\nb <!-- c\nd --> e\n";
        let blanked = blank_fenced(text, true);
        assert_eq!(blanked.len(), text.len());
        assert_eq!(blanked, "a\n      \n   \n \n    \nb       \n      e\n");
    }

    #[test]
    fn a_fence_closes_at_a_line_with_a_windows_line_ending() {
        assert_eq!(
            blank_fenced(
                "```text\r\na\r\n```\r\nb\r\n~~~\r\nc\r\n~~~ \r\nd\r\n",
                true
            ),
            "        \n  \n    \nb\r\n    \n  \n     \nd\r\n"
        );
    }

    /// `text` with its one-based `lines` blanked.
    fn without(text: &str, lines: &[usize]) -> String {
        let kept: Vec<String> = text
            .split('\n')
            .enumerate()
            .map(|(index, line)| {
                if lines.contains(&(index + 1)) {
                    " ".repeat(line.len())
                } else {
                    line.to_owned()
                }
            })
            .collect();
        kept.join("\n")
    }

    #[test]
    fn a_fence_belongs_to_its_list_item() {
        let cases: [(&str, &[usize]); 8] = [
            // Indented by four, as a child of an item.
            (
                "- a\n    ```\n    - Status: x\n    ```\nb\n",
                &[2, 3, 4][..],
            ),
            (
                "- a\n  - b\n\n      ```\n      x\n      ```\n- c\n",
                &[4, 5, 6],
            ),
            ("1. a\n\n   ~~~\n   x\n   ~~~\nb\n", &[3, 4, 5]),
            // The closing marker may stand up to three columns further in.
            ("- a\n    ```\n    x\n     ```\nb\n", &[2, 3, 4]),
            // The item ends while its fence is open, and the fence with it.
            ("- a\n  ```\n  x\n- b\n", &[2, 3]),
            ("- a\n\n  ```\n  x\nb\n", &[3, 4]),
            // An unindented marker ends the item and opens a fence of its own.
            ("- a\n\n  ```\n  x\n```\nb\n", &[3, 4, 5, 6]),
            // A footnote takes four columns.
            ("[^1]: a\n\n    ```\n    x\n    ```\n\nb\n", &[3, 4, 5]),
        ];

        for (text, lines) in cases {
            for comments in [false, true] {
                assert_eq!(blank_fenced(text, comments), without(text, lines), "{text}");
            }
        }
    }

    #[test]
    fn what_stands_before_an_opening_marker_stays() {
        for (text, expected) in [
            ("- ```\n  x\n  ```\nb\n", "-    \n   \n     \nb\n"),
            ("- a\n\t```\n\tx\n\t```\nb\n", "- a\n\t   \n  \n    \nb\n"),
            ("> ```\n> x\nb\n", ">    \n   \nb\n"),
        ] {
            assert_eq!(blank_fenced(text, false), expected, "{text}");
        }
    }

    #[test]
    fn a_line_of_text_opens_no_fence() {
        for text in [
            "```x``` y\nb\n",
            "```a`b\nb\n",
            "a\n    ```\nb\n",
            "a\n\n    ```\n    x\n\nb\n",
            "``x``\n~~x~~\n",
        ] {
            assert_eq!(blank_fenced(text, true), text);
        }
        let tildes = "~~~ a`b\nx\n~~~\nb\n";
        assert_eq!(blank_fenced(tildes, true), without(tildes, &[1, 2, 3]));
    }

    #[test]
    fn a_fence_closes_only_at_a_marker_of_its_own_and_else_runs_to_the_end() {
        let cases: [(&str, &[usize]); 6] = [
            ("```\nx\n    ```\ny\n```\nb\n", &[1, 2, 3, 4, 5]),
            ("```\nx\n``` y\n```\nb\n", &[1, 2, 3, 4]),
            ("```\nx\n```\t\nb\n", &[1, 2, 3]),
            ("```\nx\n``` \t\r\nb\n", &[1, 2, 3]),
            ("a\n```\nx\n\ny", &[2, 3, 5]),
            ("```\n\u{e9}\u{4e16}\n```\n\u{e9}\n", &[1, 2, 3]),
        ];

        for (text, lines) in cases {
            assert_eq!(blank_fenced(text, false), without(text, lines), "{text}");
        }
    }

    #[test]
    fn the_fences_are_those_of_the_text_and_of_its_comments() {
        assert_eq!(fences("a\n"), Vec::<std::ops::Range<usize>>::new());
        assert_eq!(fences("```\nx\n```\nb\n- ~~~\n"), [0..9, 14..18]);
        assert_eq!(fences("<!--\n```\nx\n```\n-->\n~~~\n"), [5..14, 19..23]);
    }

    /// The line and the kind of what `text` leaves open first.
    fn open(text: &str, blank_comments: bool) -> Option<(usize, Kind)> {
        read(text, blank_comments).unclosed.map(|unclosed| {
            (
                text[..unclosed.start].matches('\n').count() + 1,
                unclosed.kind,
            )
        })
    }

    #[test]
    fn a_fence_without_a_closing_marker_is_found() {
        for (text, expected) in [
            ("a\n```\nx\n", Some((2, Kind::Fence))),
            ("```", Some((1, Kind::Fence))),
            ("```\n", Some((1, Kind::Fence))),
            ("```\r\nx\r\n", Some((1, Kind::Fence))),
            ("~~~ a~b`c\n", Some((1, Kind::Fence))),
            // The marker does not close: too short, of the other character, with text, too far in.
            ("````\nx\n```\n", Some((1, Kind::Fence))),
            ("```\nx\n~~~\n", Some((1, Kind::Fence))),
            ("```\nx\n``` y\n", Some((1, Kind::Fence))),
            ("```\nx\n    ```\n", Some((1, Kind::Fence))),
            // The item, the quote or the footnote ends first.
            ("- a\n  ```\n  x\n- b\n", Some((2, Kind::NestedFence))),
            ("> ```\n> x\n\nb\n", Some((1, Kind::NestedFence))),
            (
                "[^1]: a\n\n    ```\n    x\n\nb\n",
                Some((3, Kind::NestedFence)),
            ),
            // The marker outside of the item opens a fence of its own; the first one is found.
            ("- a\n\n  ```\n  x\n```\nb\n", Some((3, Kind::NestedFence))),
            // The item runs to the end of the file, and the fence with it.
            ("- a\n\n  ```\n  x\n\n", Some((3, Kind::Fence))),
            ("```\nx\n```\n~~~\ny\n", Some((4, Kind::Fence))),
            ("```\nx\n```", None),
            ("```\nx\n```\n", None),
            ("```\n```\n", None),
            ("```\n\n```\n", None),
            ("```\r\nx\r\n```\r\nb\r\n", None),
            ("```\nx\n```\t\nb\n", None),
            ("~~~ a~b\nx\n~~~\nb\n", None),
            ("- a\n  ```\n  x\n  ```\n- b\n", None),
            ("> ```\n> x\n> ```\nb\n", None),
            ("[^1]: a\n\n    ```\n    x\n    ```\n\nb\n", None),
            ("a ```x``` b\n", None),
            // An indented code block has no marker of its own.
            ("a\n\n    ```\n    x\n\nb\n", None),
        ] {
            for comments in [false, true] {
                assert_eq!(open(text, comments), expected, "{text:?} {comments}");
            }
        }
    }

    #[test]
    fn a_comment_without_an_end_is_found_where_it_hides_text() {
        // Markdown hides the rest of the file, whoever reads it.
        for (text, line) in [
            ("a\n\n<!-- b\n\nc\n", 3),
            ("<!-- a --> b\n\n<!-- c\nd\n", 3),
            ("<!--\n```\nx\n", 1),
            ("- a\n\n  <!-- b\n  c\n", 3),
        ] {
            for comments in [false, true] {
                assert_eq!(
                    open(text, comments),
                    Some((line, Kind::Comment)),
                    "{text:?} {comments}"
                );
            }
        }

        // Markdown reads on, and so does a rule that reads comments as text.
        for text in [
            "a <!-- b\n\nc\n",
            "`<!--` opens a comment\n\nc\n",
            "- a\n\n  <!-- b\n- c\n",
        ] {
            assert_eq!(open(text, false), None, "{text:?}");
            assert!(
                matches!(open(text, true), Some((_, Kind::CommentMark))),
                "{text:?}"
            );
        }

        for text in [
            "<!-- a -->\nb\n",
            "a <!-- b\nc --> d\n",
            "```\n<!--\n```\nb\n",
            "<!-- a\n```\nb -->\nc\n",
        ] {
            for comments in [false, true] {
                assert_eq!(open(text, comments), None, "{text:?} {comments}");
            }
        }
    }

    #[test]
    fn the_first_of_a_fence_and_a_comment_is_found() {
        assert_eq!(
            open("- a\n  ```\n  x\n- b\n\n<!-- c\n", true),
            Some((2, Kind::NestedFence))
        );
        assert_eq!(
            open("a <!-- b\n\n```\nx\n", true),
            Some((1, Kind::CommentMark))
        );
        assert_eq!(open("a <!-- b\n\n```\nx\n", false), Some((3, Kind::Fence)));
    }

    #[test]
    fn a_comment_and_a_fence_hide_each_other() {
        let opener = "```\n<!--\n```\nb\n";
        for comments in [false, true] {
            assert_eq!(
                blank_fenced(opener, comments),
                without(opener, &[1, 2, 3]),
                "a comment does not start in a fence"
            );
        }

        let example = "<!--\nA record:\n```\n- x\n```\n-->\nb\n";
        assert_eq!(
            blank_fenced(example, true),
            without(example, &[1, 2, 3, 4, 5, 6])
        );
        assert_eq!(
            blank_fenced(example, false),
            without(example, &[3, 4, 5]),
            "a comment that is read as text has fences"
        );

        // The example of a comment holds the end of the comment.
        let early = "<!--\n```\n-->\n```\n- b\n";
        assert_eq!(blank_fenced(early, false), without(early, &[2, 4, 5]));

        let open = "<!--\n```\n-->\nb\n";
        assert_eq!(blank_fenced(open, true), without(open, &[1, 2, 3]));
        assert_eq!(
            blank_fenced(open, false),
            without(open, &[2]),
            "a fence in a comment ends with it"
        );
    }

    #[test]
    fn a_fence_in_a_comment_is_read_at_the_indentation_of_the_comment() {
        let cases: [(&str, &[usize]); 5] = [
            (
                "- a\n    <!--\n    ```text\n  - Status: x\n    ```\n    -->\n  - Status: y\n",
                &[3, 4, 5],
            ),
            ("- <!--\n  ```\n  x\n  ```\n  -->\n- b\n", &[2, 3, 4]),
            (
                "<details>\n<!--\n```\n- x\n```\n-->\n</details>\nb\n",
                &[3, 4, 5],
            ),
            ("<!-- a -->\n<!--\n```\n- x\n```\n-->\nb\n", &[3, 4, 5]),
            // Less indented than the comment, and further in than a fence may be.
            ("  <!--\n```\nx\n```\n  -->\nb\n", &[2, 3, 4]),
        ];

        for (text, lines) in cases {
            assert_eq!(blank_fenced(text, false), without(text, lines), "{text}");
        }

        assert_eq!(
            blank_fenced("- a\n\t<!--\n\t```\n\tx\n\t```\n\t-->\n- b\n", false),
            "- a\n\t<!--\n\t   \n  \n    \n\t-->\n- b\n",
            "the tab before an opening marker stays"
        );
        assert_eq!(
            blank_fenced("- a\n\t<!--\n\t- ```\n\t  x\n\tb\n\t-->\n", false),
            "- a\n\t<!--\n\t-    \n    \n\tb\n\t-->\n",
            "the tab before the line after the fence stays"
        );
        let deeper = "<!--\n    ```\n    x\n-->\nb\n";
        assert_eq!(blank_fenced(deeper, false), deeper);
    }

    #[test]
    fn a_fence_right_below_an_html_tag_is_part_of_the_html() {
        let html = "<details>\n```\n- x\n```\n</details>\n\nb\n";
        let markdown = "<details>\n\n```\n- x\n```\n\n</details>\n\nb\n";
        for comments in [false, true] {
            assert_eq!(blank_fenced(html, comments), html);
            assert_eq!(
                blank_fenced(markdown, comments),
                without(markdown, &[3, 4, 5])
            );
        }

        // The HTML ends at the blank line in the example, so the closing marker opens a fence.
        let cut = "<details>\n```\n- a\n\n  - b\n```\n</details>\n\n- c\n";
        for comments in [false, true] {
            assert_eq!(blank_fenced(cut, comments), without(cut, &[6, 7, 8, 9]));
        }
    }

    #[test]
    fn a_lone_carriage_return_ends_a_line() {
        for (text, expected) in [
            (
                "```\nx\n```\r~~~\ny\n~~~\nb\n",
                "   \n \n   \r   \n \n   \nb\n",
            ),
            (
                "```\nx\n```\r```\ny\n```\nb\n",
                "   \n \n   \r   \n \n   \nb\n",
            ),
            ("```\nx\n```\r- a\nb\n", "   \n \n   \r- a\nb\n"),
        ] {
            assert_eq!(blank_fenced(text, true), expected, "{text:?}");
        }
    }

    #[test]
    fn blanking_accepts_ranges_that_overlap_or_stand_in_no_order() {
        for (ranges, expected) in [
            (vec![1..4, 2..6], "a     g"),
            (vec![1..6, 2..3], "a     g"),
            (vec![4..6, 1..2], "abcd  g"),
        ] {
            assert_eq!(blank("abcdefg", &ranges), expected, "{ranges:?}");
        }
    }

    /// Whether `blank_fenced` keeps every byte of `text` or makes it a space, line feeds excepted.
    fn keeps_its_place(text: &str) -> bool {
        [false, true].into_iter().all(|comments| {
            let blanked = blank_fenced(text, comments);
            blanked.len() == text.len()
                && blanked
                    .bytes()
                    .zip(text.bytes())
                    .all(|(new, old)| new == old || (new == b' ' && old != b'\n'))
        })
    }

    /// Every text of `length` out of `pieces`.
    fn texts(pieces: &[&str], length: u32) -> impl Iterator<Item = String> {
        (0..pieces.len().pow(length)).map(move |number| {
            (0..length)
                .map(|place| pieces[number / pieces.len().pow(place) % pieces.len()])
                .collect()
        })
    }

    #[test]
    fn no_text_moves_a_line_or_an_offset() {
        const PIECES: [&str; 16] = [
            "```",
            "~~~",
            "`",
            "\n",
            "\r",
            "\t",
            " ",
            "    ",
            "- ",
            "1. ",
            "> ",
            "<!--",
            "-->",
            "<details>",
            "[^1]: ",
            "\u{e9}\u{4e16}",
        ];

        // The pieces of two fences that a lone carriage return joins, in every order.
        const FENCES: [&str; 6] = ["```", "~~~", "\n", "\r", "- ", "<!--"];

        for text in texts(&PIECES, 4)
            .chain(texts(&FENCES, 5))
            .chain(texts(&FENCES, 6))
        {
            assert!(keeps_its_place(&text), "{text:?}");
        }

        // Longer ones, drawn by a fixed linear congruential generator.
        let mut state: usize = 1;
        for length in 5..45 {
            for _ in 0..500 {
                let text: String = (0..length)
                    .map(|_| {
                        state = (state * 1_103_515_245 + 12_345) % 2_147_483_648;
                        PIECES[(state >> 16) % PIECES.len()]
                    })
                    .collect();
                assert!(keeps_its_place(&text), "{text:?}");
            }
        }
    }
}
