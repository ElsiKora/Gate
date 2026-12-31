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

/// Which color names of a text count.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Names {
    /// None: the text holds names of another kind.
    None,
    /// Those inside parentheses or brackets, as in `tone(red)` and `bg-[red]`.
    Inside,
    /// All.
    All,
}

/// How a `#` in a text is read.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Hash {
    /// In the value of a stylesheet, where it starts a color also right after a word (`solid#fff`).
    Value,
    /// In a text of the code, where the end of an address (`page#add`) is none. `cut` says that a
    /// computed piece stands right before the text.
    Text {
        /// Whether a computed piece stands right before the text.
        cut: bool,
    },
    /// In the place of an address or an id: never a color.
    Place,
}

/// The literal colors of `text`, in their order.
#[must_use]
pub fn literal_colors(text: &str, names: Names, hash: Hash) -> Vec<Written<'_>> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    let mut depth = 0_usize;

    while at < bytes.len() {
        let end = if bytes[at] == b'#' {
            hexadecimal(text, at, hash)
        } else if starts_word(bytes, at) {
            let word = word_end(bytes, at);
            let counts = names == Names::All || (names == Names::Inside && depth > 0);
            let color = color_word(text, at, word, counts);
            if color.is_none() {
                at = word;
                continue;
            }
            color
        } else {
            match bytes[at] {
                b'(' | b'[' => depth += 1,
                b')' | b']' => depth = depth.saturating_sub(1),
                _ => {}
            }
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

/// The colors of `text` that are made from another one, `hsl(var(--main))` or
/// `color-mix(in srgb, …)`, in their order; of one inside another the outer. `continued` says that a
/// computed piece stands right after the text, which may then be the first argument: `hsl(${hue} …)`.
#[must_use]
pub fn made_colors(text: &str, continued: bool) -> Vec<Written<'_>> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;

    while at < bytes.len() {
        if !starts_word(bytes, at) {
            at += 1;
            continue;
        }
        let end = word_end(bytes, at);
        let made = bytes.get(end) == Some(&b'(')
            && is_made(
                &text[at..end].to_ascii_lowercase(),
                &text[end + 1..],
                continued,
            );
        if made {
            let close = closing(text, end);
            found.push(Written {
                start: at,
                text: &text[at..close],
            });
            at = close;
        } else {
            at = end;
        }
    }

    found
}

/// Whether `function` with these arguments makes a color from another one, or from what is computed.
/// One that holds a value of its own is a literal color. A color function that gets another one,
/// `rgba(hsl($h, 50%, 50%), 0.5)`, is followed to what the inner is made of.
fn is_made(function: &str, arguments: &str, continued: bool) -> bool {
    let mut function = function.to_owned();
    let mut arguments = arguments;
    for _ in 0..DEPTH {
        let first = unspaced(arguments);
        if function == "color-mix" {
            return (first.is_empty() && continued)
                || first.starts_with(|next: char| {
                    next.is_ascii_alphanumeric() || "$@#-".contains(next)
                });
        }
        // `color($name)` is a function of the project's own in SCSS.
        let wide = function == "color";
        if !(wide || FUNCTIONS.contains(&function.as_str())) || holds_value(&function, arguments) {
            return false;
        }
        let from = first
            .strip_prefix("from")
            .is_some_and(|rest| rest.starts_with(|next: char| next.is_whitespace() || next == '_'));
        // `hsl(-${turn}deg …)`; a color space starts with no sign.
        let unsigned = if wide { first } else { past_sign(first) };
        if (unsigned.is_empty() && continued) || from {
            return true;
        }
        if wide {
            return false;
        }
        if variable(first) || variable(unsigned) {
            return true;
        }
        let end = word_end(first.as_bytes(), 0);
        let Some(inner) = first[end..].strip_prefix('(') else {
            return false;
        };
        function = first[..end].to_ascii_lowercase();
        arguments = inner;
    }
    false
}

/// Whether `text` starts with a variable: of CSS, SCSS or Less, or that of a module of SCSS,
/// `theme.$main`.
fn variable(text: &str) -> bool {
    ["var(", "$", "@", "#{", "--", "theme("]
        .iter()
        .any(|start| text.starts_with(start))
        || text
            .bytes()
            .position(|byte| !name_byte(byte))
            .is_some_and(|end| text[end..].starts_with(".$"))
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

/// Whether a `#` right after `character` ends an address or a word: `page#add`, `/#add`, `?a#add`.
#[must_use]
pub fn joins(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '&' | '/' | '#' | '?' | '.')
}

/// Where the color `#…` at `at` ends; `None` when it is none: a wrong number of digits, a reference
/// (`url(#add)`), the start of a longer name (`#add-item`), or in the code the end of an address.
fn hexadecimal(text: &str, at: usize, hash: Hash) -> Option<usize> {
    let bytes = text.as_bytes();
    let joined = match hash {
        Hash::Value => false,
        Hash::Text { cut } if at == 0 => cut,
        Hash::Text { .. } => joins(char::from(bytes[at - 1])),
        Hash::Place => true,
    };
    if joined || text[..at].trim_end_matches(['"', '\'']).ends_with("url(") {
        return None;
    }
    let end = (at + 1..bytes.len())
        .find(|index| !bytes[*index].is_ascii_hexdigit())
        .unwrap_or(bytes.len());
    let goes_on = bytes
        .get(end)
        .is_some_and(|byte| word_byte(*byte) || (*byte == b'/' && hash != Hash::Value));
    (matches!(end - at - 1, 3 | 4 | 6 | 8) && !goes_on).then_some(end)
}

/// Where the color ends that the word `start..end` begins: a function with its arguments, or with
/// `names` a name. `None` when the word is no color.
fn color_word(text: &str, start: usize, end: usize, names: bool) -> Option<usize> {
    let word = text[start..end].to_ascii_lowercase();
    match text.as_bytes().get(end) {
        Some(b'(') => holds_value(&word, &text[end + 1..]).then(|| closing(text, end)),
        // The key of a map, and the name of a file.
        Some(b':' | b'.') => None,
        _ => (names && NAMES.binary_search(&word.as_str()).is_ok()).then_some(end),
    }
}

/// `text` without the spaces it starts with; a class writes them as `_`.
fn unspaced(text: &str) -> &str {
    text.trim_start_matches(|character: char| character.is_whitespace() || character == '_')
}

/// How many colors, each made `from` the next, are followed to find out what the first is made of.
const DEPTH: usize = 32;

/// Whether `function` is a color function whose arguments hold its value: a number, a color space of
/// `color()`, or `from` a literal color. They do not when the first is a variable (`var(--main)`,
/// `$main`) or computed: the color is then made from a named one.
fn holds_value(function: &str, arguments: &str) -> bool {
    let mut function = function.to_owned();
    let mut arguments = arguments;
    for _ in 0..DEPTH {
        let first = unspaced(arguments);
        if function == "color" {
            let space = &first[..word_end(first.as_bytes(), 0)];
            if SPACES.contains(&space.to_ascii_lowercase().as_str()) {
                return true;
            }
        } else if !FUNCTIONS.contains(&function.as_str()) {
            return false;
        } else if number(first) {
            return true;
        }

        let Some(made_from) = first
            .strip_prefix("from")
            .filter(|rest| rest.starts_with(|next: char| next.is_whitespace() || next == '_'))
            .map(unspaced)
        else {
            return false;
        };
        if made_from.starts_with('#') {
            return hexadecimal(made_from, 0, Hash::Value).is_some();
        }
        let end = word_end(made_from.as_bytes(), 0);
        function = made_from[..end].to_ascii_lowercase();
        match made_from[end..].strip_prefix('(') {
            Some(inner) => arguments = inner,
            None => return NAMES.binary_search(&function.as_str()).is_ok(),
        }
    }
    false
}

/// `text` without what stands before the first digit of a number: a sign, a dot, or both.
fn past_sign(text: &str) -> &str {
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    unsigned.strip_prefix('.').unwrap_or(unsigned)
}

/// Whether `text` starts with a number, `none` or `calc(`.
fn number(text: &str) -> bool {
    past_sign(text).starts_with(|character: char| character.is_ascii_digit())
        || text.starts_with("none")
        || text.starts_with("calc(")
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
        literal_colors(text, Names::All, Hash::Text { cut: false })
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
        let text = Hash::Text { cut: false };
        assert_eq!(literal_colors("é red", Names::All, text)[0].start, 3);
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
            "use rgb(...)",
            "rgb(-)",
            "color-mix(in oklab, var(--a) 50%, transparent)",
        ] {
            assert_eq!(found(text), Vec::<&str>::new(), "{text}");
        }
    }

    #[test]
    fn a_name_counts_where_the_reader_says() {
        let of = |names| -> Vec<&str> {
            literal_colors("red tone(tan) bg-[teal] #fff", names, Hash::Value)
                .into_iter()
                .map(|color| color.text)
                .collect()
        };
        assert_eq!(of(Names::None), ["#fff"]);
        assert_eq!(of(Names::Inside), ["tan", "teal", "#fff"]);
        assert_eq!(of(Names::All), ["red", "tan", "teal", "#fff"]);
    }

    #[test]
    fn a_hash_is_read_as_its_place_wants_it() {
        let of = |text, hash| literal_colors(text, Names::None, hash).len();
        let whole = Hash::Text { cut: false };
        let after = Hash::Text { cut: true };
        assert_eq!(of("solid#fff", Hash::Value), 1);
        assert_eq!(of("solid#fff", whole), 0);
        assert_eq!(of("#fff", whole), 1);
        assert_eq!(of("#fff", after), 0);
        assert_eq!(of(" #fff", after), 1);
        assert_eq!(of("#fff", Hash::Place), 0);
        // A place still shows a color of another form.
        assert_eq!(of("rgb(0 0 0)", Hash::Place), 1);
    }

    #[test]
    fn a_color_made_from_many_others_is_read_in_no_time() {
        let nested =
            |inner: &str| format!("{}{inner}{}", "rgb(from ".repeat(40), " r g b)".repeat(40));
        assert_eq!(found(&nested("var(--main)")), Vec::<&str>::new());
        assert_eq!(found(&nested("red")).len(), 1);
        // A text no one closes, and longer than any stack.
        assert_eq!(found(&"rgb(from ".repeat(20_000)), Vec::<&str>::new());
        let open = "hsl(".repeat(20_000);
        assert_eq!(made_colors(&open, false), vec![]);
    }

    #[test]
    fn a_color_made_from_another_is_found_as_a_whole() {
        let of = |text, continued| -> Vec<&str> {
            made_colors(text, continued)
                .into_iter()
                .map(|color| color.text)
                .collect()
        };
        for text in [
            "hsl(var(--main))",
            "hsl( var(--main) / 50%)",
            "RGB(from var(--main) r g b)",
            "rgb(from currentcolor r g b)",
            "color(from var(--main) srgb r g b)",
            "rgba($main, 0.5)",
            "rgba(@main, 0.5)",
            "rgb(#{$red}, 0, 0)",
            "rgb(--alpha(var(--main) / 50%))",
            "color-mix(in oklab, var(--main) 50%, transparent)",
            "color-mix(in srgb, #fff 10%, hsl(var(--main)))",
            "color-mix(var(--a), var(--b))",
            "rgba(theme.$main, 0.5)",
            "rgba(my_theme.$main, 0.5)",
            "rgba(hsl($h, 50%, 50%), 0.5)",
            "rgba(rgba(rgba(var(--main), 1), 1), 1)",
            "hsl(-$turn, 50%, 50%)",
            "hsl(-@turn, 50%, 50%)",
            "hsl( +#{$turn}deg 50% 50%)",
            "rgba(hsl(-$turn, 50%, 50%), 0.5)",
            "rgba(color-mix(in srgb, var(--a), var(--b)), 0.5)",
        ] {
            assert_eq!(of(text, false), [text], "{text}");
        }
        assert_eq!(
            of("bg-[color-mix(in_oklab,var(--a)_50%,red)] mt-2", false),
            ["color-mix(in_oklab,var(--a)_50%,red)"]
        );
        assert_eq!(
            of("0 1px hsl(var(--a)), 0 2px rgb(from var(--b) r g b)", false),
            ["hsl(var(--a))", "rgb(from var(--b) r g b)"]
        );
        assert_eq!(of("hsl(", true), ["hsl("]);
        assert_eq!(of("color-mix(", true), ["color-mix("]);
        // What starts a number before the computed rest of it.
        for text in [
            "hsl(-",
            "hsl(+",
            "oklch(.",
            "lab(-.",
            "bg-[hsl(_-",
            "rgba(hsl(-",
        ] {
            assert_eq!(of(text, true), [text.trim_start_matches("bg-[")], "{text}");
            assert_eq!(of(text, false), Vec::<&str>::new(), "{text}");
        }
        assert_eq!(of("color(-", true), Vec::<&str>::new());
        assert_eq!(of("hsl(- ", true), Vec::<&str>::new());
        for text in [
            "hsl(0 100% 50%)",
            "hsl(calc(var(--h) + 1) 50% 50%)",
            "rgb(from red r g b)",
            "rgb(from #f00 r g b)",
            "color(display-p3 1 0 0)",
            "color($main)",
            "color-mix()",
            "rgba(#fff, 0.5)",
            "rgba(hsl(0 0% 0%), 0.5)",
            "rgba(map.get($colors, main), 0.5)",
            "light-dark(var(--a), var(--b))",
            "var(--hsl)",
            "a color(s)",
            "lab(results)",
            "hsl(",
            "--hsl(var(--a))",
        ] {
            assert_eq!(of(text, false), Vec::<&str>::new(), "{text}");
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
