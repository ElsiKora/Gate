//! Literal colors in a text: `#ff0000`, `rgb(255 0 0)` and the names of CSS, as a stylesheet, a class
//! and a string of the code write them.

/// The color names of CSS, sorted. `transparent`, `currentcolor` and the system colors are no
/// literal colors and not among them.
const NAMES: [&str; 148] = [
    "aliceblue",
    "antiquewhite",
    "aqua",
    "aquamarine",
    "azure",
    "beige",
    "bisque",
    "black",
    "blanchedalmond",
    "blue",
    "blueviolet",
    "brown",
    "burlywood",
    "cadetblue",
    "chartreuse",
    "chocolate",
    "coral",
    "cornflowerblue",
    "cornsilk",
    "crimson",
    "cyan",
    "darkblue",
    "darkcyan",
    "darkgoldenrod",
    "darkgray",
    "darkgreen",
    "darkgrey",
    "darkkhaki",
    "darkmagenta",
    "darkolivegreen",
    "darkorange",
    "darkorchid",
    "darkred",
    "darksalmon",
    "darkseagreen",
    "darkslateblue",
    "darkslategray",
    "darkslategrey",
    "darkturquoise",
    "darkviolet",
    "deeppink",
    "deepskyblue",
    "dimgray",
    "dimgrey",
    "dodgerblue",
    "firebrick",
    "floralwhite",
    "forestgreen",
    "fuchsia",
    "gainsboro",
    "ghostwhite",
    "gold",
    "goldenrod",
    "gray",
    "green",
    "greenyellow",
    "grey",
    "honeydew",
    "hotpink",
    "indianred",
    "indigo",
    "ivory",
    "khaki",
    "lavender",
    "lavenderblush",
    "lawngreen",
    "lemonchiffon",
    "lightblue",
    "lightcoral",
    "lightcyan",
    "lightgoldenrodyellow",
    "lightgray",
    "lightgreen",
    "lightgrey",
    "lightpink",
    "lightsalmon",
    "lightseagreen",
    "lightskyblue",
    "lightslategray",
    "lightslategrey",
    "lightsteelblue",
    "lightyellow",
    "lime",
    "limegreen",
    "linen",
    "magenta",
    "maroon",
    "mediumaquamarine",
    "mediumblue",
    "mediumorchid",
    "mediumpurple",
    "mediumseagreen",
    "mediumslateblue",
    "mediumspringgreen",
    "mediumturquoise",
    "mediumvioletred",
    "midnightblue",
    "mintcream",
    "mistyrose",
    "moccasin",
    "navajowhite",
    "navy",
    "oldlace",
    "olive",
    "olivedrab",
    "orange",
    "orangered",
    "orchid",
    "palegoldenrod",
    "palegreen",
    "paleturquoise",
    "palevioletred",
    "papayawhip",
    "peachpuff",
    "peru",
    "pink",
    "plum",
    "powderblue",
    "purple",
    "rebeccapurple",
    "red",
    "rosybrown",
    "royalblue",
    "saddlebrown",
    "salmon",
    "sandybrown",
    "seagreen",
    "seashell",
    "sienna",
    "silver",
    "skyblue",
    "slateblue",
    "slategray",
    "slategrey",
    "snow",
    "springgreen",
    "steelblue",
    "tan",
    "teal",
    "thistle",
    "tomato",
    "turquoise",
    "violet",
    "wheat",
    "white",
    "whitesmoke",
    "yellow",
    "yellowgreen",
];

/// The functions of CSS that write a color by its numbers; `color()` is read on its own.
const FUNCTIONS: [&str; 9] = [
    "hsl", "hsla", "hwb", "lab", "lch", "oklab", "oklch", "rgb", "rgba",
];

/// The color spaces `color()` takes.
const SPACES: [&str; 9] = [
    "a98-rgb",
    "display-p3",
    "prophoto-rgb",
    "rec2020",
    "srgb",
    "srgb-linear",
    "xyz",
    "xyz-d50",
    "xyz-d65",
];

/// One color or name found in a text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Written<'t> {
    /// Where it starts, in bytes.
    pub start: usize,
    /// The text as written.
    pub text: &'t str,
}

/// The literal colors of `text`, in their order; the names among them only with `names`.
#[must_use]
pub fn literal_colors(text: &str, names: bool) -> Vec<Written<'_>> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;

    while at < bytes.len() {
        let end = if bytes[at] == b'#' {
            hexadecimal(text, at)
        } else if starts_word(bytes, at) {
            let word = word_end(bytes, at);
            let color = color_word(text, at, word, names);
            if color.is_none() {
                at = word;
                continue;
            }
            color
        } else {
            None
        };
        if let Some(end) = end {
            found.push(Written {
                start: at,
                text: &text[at..end],
            });
            at = end;
        } else {
            // One byte on; a byte inside a character starts neither a color nor a word.
            at += 1;
        }
    }

    found
}

/// The names in `text` that start with `prefix` (`--raw-`), in their order, each to its end.
#[must_use]
pub fn prefixed<'t>(text: &'t str, prefix: &str) -> Vec<Written<'t>> {
    let bytes = text.as_bytes();
    text.match_indices(prefix)
        .filter(|(start, _)| {
            *start == 0 || !name_byte(bytes[start - 1]) || bytes[start - 1] == b'_'
        })
        .map(|(start, _)| {
            let end = (start + prefix.len()..bytes.len())
                .find(|index| !name_byte(bytes[*index]))
                .unwrap_or(bytes.len());
            Written {
                start,
                text: &text[start..end],
            }
        })
        .collect()
}

/// Whether `byte` is part of a name of CSS. The bytes of characters outside ASCII are.
fn name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_') || !byte.is_ascii()
}

/// Whether `byte` is part of a word as a color is one: not `_`, which stands for a space in a class
/// (`shadow-[0_0_4px_red]`).
fn word_byte(byte: u8) -> bool {
    name_byte(byte) && byte != b'_'
}

/// Whether a word starts at `at`: a letter that follows no other byte of a word, no `.`, `$` or `@`,
/// which make it a member or a variable, and no `#`.
fn starts_word(bytes: &[u8], at: usize) -> bool {
    bytes[at].is_ascii_alphabetic()
        && (at == 0
            || !(word_byte(bytes[at - 1]) || matches!(bytes[at - 1], b'.' | b'$' | b'@' | b'#')))
}

/// Where the word that starts at `at` ends.
fn word_end(bytes: &[u8], at: usize) -> usize {
    (at..bytes.len())
        .find(|index| !word_byte(bytes[*index]))
        .unwrap_or(bytes.len())
}

/// Where the color `#…` at `at` ends; `None` when it is none: a wrong number of digits, the end of an
/// address (`page#add`), a reference (`url(#add)`) or the start of a longer name (`#add-item`).
fn hexadecimal(text: &str, at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let before = text[..at].trim_end_matches(['"', '\'']);
    let joined = at > 0
        && (bytes[at - 1].is_ascii_alphanumeric()
            || matches!(bytes[at - 1], b'&' | b'/' | b'#' | b'?' | b'.'));
    if joined || before.ends_with("url(") {
        return None;
    }
    let end = (at + 1..bytes.len())
        .find(|index| !bytes[*index].is_ascii_hexdigit())
        .unwrap_or(bytes.len());
    let goes_on = bytes
        .get(end)
        .is_some_and(|byte| word_byte(*byte) || *byte == b'/');
    (matches!(end - at - 1, 3 | 4 | 6 | 8) && !goes_on).then_some(end)
}

/// Where the color ends that the word `start..end` begins: a function with its arguments, or with
/// `names` a name. `None` when the word is no color.
fn color_word(text: &str, start: usize, end: usize, names: bool) -> Option<usize> {
    let word = text[start..end].to_ascii_lowercase();
    match text.as_bytes().get(end) {
        Some(b'(') => {
            let arguments = &text[end + 1..];
            let literal = if word == "color" {
                space(arguments)
            } else {
                FUNCTIONS.contains(&word.as_str()) && numbers(arguments)
            };
            literal.then(|| closing(text, end))
        }
        // The key of a map, and the name of a file.
        Some(b':' | b'.') => None,
        _ => (names && NAMES.binary_search(&word.as_str()).is_ok()).then_some(end),
    }
}

/// `text` without the spaces it starts with; a class writes them as `_`.
fn unspaced(text: &str) -> &str {
    text.trim_start_matches(|character: char| character.is_whitespace() || character == '_')
}

/// Whether the arguments of a color function hold its value. They do not when the first is a variable
/// (`var(--main)`, `$main`) or computed: the color is then made from a named one.
fn numbers(arguments: &str) -> bool {
    let first = unspaced(arguments);
    let number = !first.starts_with("--")
        && first
            .starts_with(|character: char| character.is_ascii_digit() || "+-.".contains(character));
    number || first.starts_with("none") || first.starts_with("calc(") || other_color(first)
}

/// Whether the arguments of `color()` hold its value: a color space, or another literal color.
fn space(arguments: &str) -> bool {
    let first = unspaced(arguments);
    let word = &first[..word_end(first.as_bytes(), 0)];
    SPACES.contains(&word.to_ascii_lowercase().as_str()) || other_color(first)
}

/// Whether `arguments` start with `from` and a color that is no variable: `from red`.
fn other_color(arguments: &str) -> bool {
    arguments
        .strip_prefix("from")
        .filter(|rest| rest.starts_with([' ', '_', '\n', '\t']))
        .is_some_and(|rest| !literal_colors(first_color(unspaced(rest)), true).is_empty())
}

/// The first color of the arguments after `from`: up to a space outside parentheses.
fn first_color(text: &str) -> &str {
    let mut depth = 0_usize;
    for (index, character) in text.char_indices() {
        match character {
            '(' => depth += 1,
            ')' if depth == 0 => return &text[..index],
            ')' => depth -= 1,
            _ if depth == 0 && (character == '_' || character.is_whitespace()) => {
                return &text[..index];
            }
            _ => {}
        }
    }
    text
}

/// Where the parenthesis that opens at `open` closes, past it; the end of `text` when it does not.
fn closing(text: &str, open: usize) -> usize {
    let mut depth = 0_usize;
    for (index, byte) in text.bytes().enumerate().skip(open) {
        match byte {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return index + 1;
                }
            }
            _ => {}
        }
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<&str> {
        literal_colors(text, true)
            .into_iter()
            .map(|color| color.text)
            .collect()
    }

    #[test]
    fn the_names_are_sorted_and_each_there_once() {
        assert!(NAMES.is_sorted_by(|one, next| one < next));
    }

    #[test]
    fn a_literal_color_is_found_in_each_form() {
        for (text, color) in [
            ("#fff", "#fff"),
            ("#FF0000", "#FF0000"),
            ("1px solid #ff000080", "#ff000080"),
            ("bg-[#fff]", "#fff"),
            ("shadow-[0_0_4px_#fff_inset]", "#fff"),
            ("shadow-[0_0_4px_red]", "red"),
            ("rgb(255 0 0)", "rgb(255 0 0)"),
            ("RGBA(0, 0, 0, .5)", "RGBA(0, 0, 0, .5)"),
            ("bg-[rgb(0_0_0/50%)]", "rgb(0_0_0/50%)"),
            ("hsl(-20deg 50% 50%)", "hsl(-20deg 50% 50%)"),
            ("lab(calc(1 + 2) 0 0)", "lab(calc(1 + 2) 0 0)"),
            ("oklch(none 0 0)", "oklch(none 0 0)"),
            ("color(display-p3 1 0 0)", "color(display-p3 1 0 0)"),
            ("rgb(from red r g b / 50%)", "rgb(from red r g b / 50%)"),
            ("rgb(from #f00 r g b)", "rgb(from #f00 r g b)"),
            ("linear-gradient(tomato, var(--b))", "tomato"),
            ("color-mix(in srgb, Red 50%, transparent)", "Red"),
            ("var(--main, red)", "red"),
            ("hsl(var(--main, red))", "red"),
            ("red!important", "red"),
        ] {
            assert_eq!(found(text), [color], "{text}");
        }
        assert_eq!(found("light-dark(#fff, black)"), ["#fff", "black"]);
        assert_eq!(literal_colors("red #fff", false).len(), 1);
        assert_eq!(literal_colors("é red", true)[0].start, 3);
    }

    #[test]
    fn what_is_no_literal_color_passes() {
        for text in [
            "var(--red)",
            "--red-500",
            "red-500",
            "bg-red",
            "$red",
            "colors.red",
            "transparent",
            "currentColor",
            "Canvas",
            "tan(45deg)",
            "#ab",
            "#abcde",
            "#fffffffff",
            "#add-item",
            "#adding",
            "page#add",
            "/page/#add",
            "&#123;",
            "url(#add)",
            "url('#add')",
            "#abc/icons",
            "hsl(var(--main))",
            "hsl(var(--main) / 50%)",
            "rgb(from var(--main) r g b / 50%)",
            "rgba($main, 0.5)",
            "rgb(",
            "color(from var(--main) srgb r g b)",
            "a color(s)",
            "lab(results)",
            "color-mix(in oklab, var(--a) 50%, transparent)",
        ] {
            assert_eq!(found(text), Vec::<&str>::new(), "{text}");
        }
    }

    #[test]
    fn a_name_with_the_prefix_is_found_to_its_end() {
        let of = |text| -> Vec<&str> {
            prefixed(text, "--raw-")
                .into_iter()
                .map(|name| name.text)
                .collect()
        };
        assert_eq!(
            of("light-dark(var(--raw-red-500), var(--raw-b))"),
            ["--raw-red-500", "--raw-b"]
        );
        assert_eq!(of("bg-(--raw-red-500)/50"), ["--raw-red-500"]);
        assert_eq!(of("var(--a--raw-b)"), Vec::<&str>::new());
        assert_eq!(of("var(--rawer)"), Vec::<&str>::new());
    }
}
