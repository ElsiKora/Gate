//! `frontend/kit-look`: from outside the UI kit, a part of it gets a place and a width, not a look: no
//! class of ground, text, line, corner, shadow, ring, type or filter, no forced class and no property
//! in brackets. `style` is written on no element at all.

use std::collections::BTreeSet;
use std::fmt;

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Rule, Run};
use gate_typescript::SourceFile;
use gate_typescript::call::TypeScriptCall;

use crate::code::{Project, joined};
use crate::elements::{Element, Reach, Tag, elements, module_of, texts};
use crate::kit::{INPUT, Kit, distinct};
use crate::options::{KIT, PACK};
use crate::rules::{Found, report};

/// The rule.
#[derive(Debug, Default)]
pub struct KitLook;

/// The options of `frontend/kit-look`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    default,
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// The project's own utilities that are a look too, beside the built-in list: `headline`, or
    /// `glow-*` for every class that starts with `glow-`.
    #[schemars(extend("uniqueItems" = true))]
    pub looks: Vec<String>,
    /// Whether the classes of every component are judged, wherever it comes from, and not only those
    /// of a part of the kit.
    pub every_component: bool,
    /// Whether a class is reported when one of its variants selects something inside or beside the
    /// part, whatever it sets: `[&>svg]:mt-2`, `*:mt-2`, `before:mt-2`.
    pub reach_inside: bool,
}

/// The classes that are a look, by what they set: a name, or `name-*` for every class that starts
/// with it.
const LOOKS: &[(&str, &[&str])] = &[
    (
        "ground",
        &[
            "accent-*",
            "bg-*",
            "fill-*",
            "from-*",
            "mask-*",
            "opacity-*",
            "to-*",
            "via-*",
        ],
    ),
    (
        "text",
        &[
            "caret-*",
            "decoration-*",
            "line-through",
            "no-underline",
            "overline",
            "placeholder-*",
            "text-*",
            "underline",
            "underline-*",
        ],
    ),
    (
        "line",
        &[
            "border",
            "border-*",
            "divide-*",
            "outline",
            "outline-*",
            "stroke-*",
        ],
    ),
    ("corner", &["rounded", "rounded-*"]),
    (
        "shadow",
        &[
            "drop-shadow",
            "drop-shadow-*",
            "inset-shadow-*",
            "shadow",
            "shadow-*",
        ],
    ),
    ("ring", &["inset-ring", "inset-ring-*", "ring", "ring-*"]),
    (
        "type",
        &[
            "antialiased",
            "capitalize",
            "diagonal-fractions",
            "font-*",
            "italic",
            "leading-*",
            "lining-nums",
            "lowercase",
            "normal-case",
            "normal-nums",
            "not-italic",
            "oldstyle-nums",
            "ordinal",
            "proportional-nums",
            "slashed-zero",
            "stacked-fractions",
            "subpixel-antialiased",
            "tabular-nums",
            "tracking-*",
            "uppercase",
        ],
    ),
    (
        "filter",
        &[
            "backdrop-*",
            "blur",
            "blur-*",
            "brightness-*",
            "contrast-*",
            "grayscale",
            "grayscale-*",
            "hue-rotate-*",
            "invert",
            "invert-*",
            "mix-blend-*",
            "saturate-*",
            "sepia",
            "sepia-*",
        ],
    ),
];

/// The variants that select what the browser draws of an element, and no longer the element.
const DRAWN: [&str; 10] = [
    "after",
    "backdrop",
    "before",
    "details-content",
    "file",
    "first-letter",
    "first-line",
    "marker",
    "placeholder",
    "selection",
];

/// The classes that start like a look and set a place: alignment, wrapping, and how the lines of a
/// table lie.
const PLACES: &[&str] = &[
    "border-collapse",
    "border-separate",
    "border-spacing-*",
    "text-balance",
    "text-center",
    "text-clip",
    "text-ellipsis",
    "text-end",
    "text-justify",
    "text-left",
    "text-nowrap",
    "text-pretty",
    "text-right",
    "text-start",
    "text-wrap",
];

impl Rule<TypeScriptCall> for KitLook {
    type Options = Options;

    const NAME: &'static str = "kit-look";
    const TITLE: &'static str = "From outside, a part of the UI kit gets a place and no look";
    const ASPECTS: &'static [&'static str] = &["class", "style", INPUT];
    const LANGUAGES: &'static [&'static str] = &["typescript"];
    const NEEDS: &'static [gate_sdk::Need] = &[PACK, KIT];

    fn check(&self, run: &mut Run<'_, Options, TypeScriptCall>) -> gate_sdk::Result<()> {
        own(&run.options().looks)?;
        run.with_call(|run, shared| {
            let project = Project::new(run, shared)?;
            let found = match Kit::read(run, &project)? {
                Ok(kit) => check(&project, &kit, run.options())?,
                Err(input) => vec![*input],
            };
            report(run, found);
            Ok(())
        })
    }
}

/// Checks that each of the project's own looks is a class without variants, or `name-*`.
fn own(looks: &[String]) -> gate_sdk::Result<()> {
    distinct("looks", looks)?;
    let wrong = |look: &&String| {
        let name = look.strip_suffix("-*").unwrap_or(look);
        name.is_empty()
            || name.starts_with('-')
            || name.contains(|character: char| {
                character.is_whitespace() || "*:!/[]()".contains(character)
            })
    };
    match looks.iter().find(wrong) {
        Some(look) => Err(gate_sdk::Error::config(format!(
            "option looks holds {look:?}; write a class without variants, such as \"headline\", or \"glow-*\" for every class that starts with glow-"
        ))),
        None => Ok(()),
    }
}

fn check(project: &Project<'_, '_>, kit: &Kit, options: &Options) -> gate_sdk::Result<Vec<Found>> {
    let mut found = Vec::new();

    for path in kit.outside(project, false) {
        let Some(file) = project.parse(path)? else {
            continue;
        };
        for element in elements(&file) {
            let tag = element.tag.name();
            for attribute in &element.attributes {
                if attribute.name == "style" {
                    found.push(
                        Found::at(
                            "style",
                            path,
                            format!("{path} gives the element {tag} a style of its own"),
                            "write the place and the width as classes, and a value known only at run time inside a part of the kit",
                        )
                        .line(file.line(attribute.start))
                        .named(&format!("{tag}:style")),
                    );
                }
            }
            if carries_classes(&element) {
                let part = part(project, kit, path, &file, &element.tag)?;
                if part || (options.every_component && component(&element.tag)) {
                    found.extend(classes(path, &file, &element, options, part));
                }
            }
        }
    }

    Ok(found)
}

/// Whether an attribute named `name` carries classes: `className`, or one that ends in it.
fn class_attribute(name: &str) -> bool {
    name == "className" || name.ends_with("ClassName")
}

/// Whether `element` has an attribute with classes.
fn carries_classes(element: &Element<'_>) -> bool {
    element
        .attributes
        .iter()
        .any(|attribute| class_attribute(&attribute.name))
}

/// Whether `tag` is a component: its last name does not start with a small letter, as that of an
/// element of the browser does that a library draws (`motion.div`).
fn component(tag: &Tag<'_>) -> bool {
    match tag {
        Tag::Native(_) => false,
        Tag::Component { name, .. } => !name
            .rsplit('.')
            .next()
            .unwrap_or(name)
            .starts_with(char::is_lowercase),
    }
}

/// Whether `tag` is a part of the kit: a component whose name comes from a module of the kit.
fn part(
    project: &Project<'_, '_>,
    kit: &Kit,
    path: &str,
    file: &SourceFile<'_>,
    tag: &Tag<'_>,
) -> gate_sdk::Result<bool> {
    let Tag::Component {
        root: Some(root), ..
    } = tag
    else {
        return Ok(false);
    };
    let Some(module) = module_of(file, root) else {
        return Ok(false);
    };
    // The resolver reads the one tsconfig of the settings, which in a Vite app may only name the one
    // that has the alias; the path as written then tells the folder.
    Ok(project
        .resolve(path, &module)?
        .or_else(|| joined(path, &module))
        .is_some_and(|target| kit.holds(&target)))
}

/// The classes of the attributes of `element` that are no place, each once. The element is a `part` of
/// the kit, or another component. A finding has the same target and key for both, so that an import
/// that resolves one day changes its word alone.
fn classes(
    path: &str,
    file: &SourceFile<'_>,
    element: &Element<'_>,
    options: &Options,
    part: bool,
) -> Vec<Found> {
    let tag = element.tag.name();
    let mut seen = BTreeSet::new();
    let mut found = Vec::new();

    for attribute in element
        .attributes
        .iter()
        .filter(|attribute| class_attribute(&attribute.name))
    {
        for text in texts(attribute.value, Reach::Classes) {
            for (class, line) in text.words(file) {
                let Some(fault) = fault(class, options) else {
                    continue;
                };
                if !seen.insert(class.to_owned()) {
                    continue;
                }
                let kind = if part { "part" } else { "component" };
                found.push(
                    Found::at(
                        "class",
                        path,
                        format!("{path} gives the {kind} {tag} the class {class}, {fault}"),
                        fault.help(part),
                    )
                    .line(line)
                    .named(&format!("{tag}:{class}")),
                );
            }
        }
    }

    found
}

/// Why a class is no place.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Fault {
    /// It is a look of the group.
    Look(&'static str),
    /// It is one of the project's own looks.
    Own,
    /// It is forced over the part's own classes.
    Forced,
    /// It sets a property in brackets.
    Property,
    /// It is a place, but of something inside or beside the element.
    Inside,
}

impl Fault {
    /// What to do about it, on a `part` of the kit or on another component.
    fn help(self, part: bool) -> &'static str {
        match (self, part) {
            (Self::Inside, _) => {
                "let the part place what is inside it, by a property when the screen has to choose"
            }
            (_, true) => {
                "give a part a place and a width from outside; another look is a property of the part, such as a variant"
            }
            (_, false) => {
                "give a component a place and a width from outside; for another look use a part of the kit, or give the component a property for it"
            }
        }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Look(group) => write!(formatter, "a look ({group})"),
            Self::Own => formatter.write_str("a look of the option looks"),
            Self::Forced => formatter.write_str("which is forced"),
            Self::Property => formatter.write_str("a property in brackets"),
            Self::Inside => formatter.write_str("which reaches inside it"),
        }
    }
}

/// What is wrong with `class`; `None` for a place, and for a class the lists do not know. That it
/// reaches inside counts last, so that the option changes no finding there is without it.
fn fault(class: &str, options: &Options) -> Option<Fault> {
    let (forced, utility) = utility(class);
    if forced {
        return Some(Fault::Forced);
    }
    if utility.starts_with('[') {
        return Some(Fault::Property);
    }
    if options.looks.iter().any(|look| matches(look, utility)) {
        return Some(Fault::Own);
    }
    let place = PLACES.iter().any(|place| matches(place, utility));
    LOOKS
        .iter()
        .filter(|_| !place)
        .find(|(_, looks)| looks.iter().any(|look| matches(look, utility)))
        .map(|(group, _)| Fault::Look(group))
        .or_else(|| (options.reach_inside && reaches_inside(class)).then_some(Fault::Inside))
}

/// Whether a variant of `class` selects something inside or beside the element: its children (`*:`,
/// `**:`), what the browser draws of it (`before:`), or by a selector of its own (`[&>svg]:`).
fn reaches_inside(class: &str) -> bool {
    let mut depth = 0_usize;
    let mut start = 0;
    for (index, character) in class.char_indices() {
        match character {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => {
                let variant = &class[start..index];
                let selector = variant
                    .strip_prefix('[')
                    .and_then(|rest| rest.strip_suffix(']'));
                if matches!(variant, "*" | "**")
                    || DRAWN.contains(&variant)
                    || selector.is_some_and(selects_other)
                {
                    return true;
                }
                start = index + 1;
            }
            _ => {}
        }
    }
    false
}

/// Whether the selector of a variant goes on from the element, `&`, to another one, `&>svg`,
/// `&:hover_svg`, `&+p`, or to what the browser draws of it, `&::before`. A space is written as `_`,
/// and an underscore as `\_`.
fn selects_other(selector: &str) -> bool {
    let mut depth = 0_usize;
    let mut element = false;
    let mut escaped = false;
    let mut previous = ' ';
    for character in selector.chars() {
        let before = std::mem::replace(&mut previous, character);
        if escaped {
            escaped = false;
            continue;
        }
        match character {
            '\\' => escaped = true,
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.saturating_sub(1),
            '&' if depth == 0 => element = true,
            ',' if depth == 0 => element = false,
            '_' | ' ' | '>' | '+' | '~' if depth == 0 && element => return true,
            ':' if depth == 0 && element && before == ':' => return true,
            _ => {}
        }
    }
    false
}

/// Whether `pattern`, a name or `name-*`, covers the utility `name`.
fn matches(pattern: &str, name: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(start) => name.starts_with(start),
        None => name == pattern,
    }
}

/// Whether the class `class` is forced (`!mt-2`, `mt-2!`), and its utility: the class without its variants, the
/// mark, a minus and what follows a slash.
#[must_use]
pub fn utility(class: &str) -> (bool, &str) {
    let mut depth = 0_usize;
    let mut start = 0;
    let mut slash = None;
    for (index, character) in class.char_indices() {
        match character {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => {
                start = index + 1;
                slash = None;
            }
            '/' if depth == 0 && slash.is_none() => slash = Some(index),
            _ => {}
        }
    }
    let forced = class.ends_with('!') || class[start..].starts_with('!') || class.starts_with('!');
    let name = class[start..slash.unwrap_or(class.len())]
        .trim_start_matches('!')
        .trim_end_matches('!');
    (forced, name.strip_prefix('-').unwrap_or(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_class_is_a_look_or_a_place() {
        let of = |class| fault(class, &Options::default());
        for (class, group) in [
            ("bg-card", "ground"),
            ("bg-", "ground"),
            ("hover:bg-card/50", "ground"),
            ("data-[state=open]:opacity-50", "ground"),
            ("text-main", "text"),
            ("text-[14px]", "text"),
            ("text-(--size)", "text"),
            ("underline-offset-2", "text"),
            ("border", "line"),
            ("border-t-2", "line"),
            ("outline-none", "line"),
            ("rounded-full", "corner"),
            ("shadow", "shadow"),
            ("inset-shadow-sm", "shadow"),
            ("ring-2", "ring"),
            ("font-strong", "type"),
            ("tabular-nums", "type"),
            ("grayscale", "filter"),
            ("[&>svg]:fill-current", "ground"),
        ] {
            assert_eq!(of(class), Some(Fault::Look(group)), "{class}");
        }
        for class in [
            "mt-2",
            "-mt-2",
            "w-1/2",
            "w-[27px]",
            "inset-0",
            "inset-x-2",
            "flex",
            "hidden",
            "h-full",
            "tablet:text-left",
            "bordered",
            "contents",
            "w-(--panel-width)",
            "",
        ] {
            assert_eq!(of(class), None, "{class}");
        }
    }

    #[test]
    fn a_class_that_starts_like_a_look_can_be_a_place() {
        for class in [
            "border-collapse",
            "border-separate",
            "border-spacing-2",
            "border-spacing-x-(--gap)",
            "text-balance",
            "text-center",
            "text-clip",
            "text-ellipsis",
            "text-end",
            "text-justify",
            "text-left",
            "text-nowrap",
            "text-pretty",
            "text-right",
            "text-start",
            "text-wrap",
        ] {
            assert_eq!(fault(class, &Options::default()), None, "{class}");
        }
        // Only the whole name: a color may start with it.
        assert_eq!(
            fault("text-center-tone", &Options::default()),
            Some(Fault::Look("text"))
        );
    }

    #[test]
    fn a_forced_class_and_a_property_in_brackets_are_no_place() {
        let of = |class| fault(class, &Options::default());
        for class in ["!mt-2", "mt-2!", "hover:!mt-2", "!-mt-2", "mt-2/3!", "!"] {
            assert_eq!(of(class), Some(Fault::Forced), "{class}");
        }
        for class in ["[color:inherit]", "hover:[margin:0]"] {
            assert_eq!(of(class), Some(Fault::Property), "{class}");
        }
    }

    #[test]
    fn a_project_adds_its_own_looks() {
        let options = Options {
            looks: vec!["headline".to_owned(), "glow-*".to_owned()],
            ..Options::default()
        };
        assert_eq!(fault("hover:headline", &options), Some(Fault::Own));
        assert_eq!(fault("glow-red", &options), Some(Fault::Own));
        assert_eq!(fault("glow", &options), None);
        assert!(own(&options.looks).is_ok());
        for wrong in ["", "a b", "hover:x", "!x", "-*", "x*", "[x]"] {
            assert!(own(&[wrong.to_owned()]).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_class_reaches_inside_by_a_variant_that_selects_something_else() {
        let strict = Options {
            reach_inside: true,
            ..Options::default()
        };
        for class in [
            "[&>svg]:mt-2",
            "[&_path]:mt-2",
            "[&_svg]:text-center",
            "[&:hover_svg]:mt-2",
            "[&:is(.a,.b)>svg]:mt-2",
            "[&+p]:mt-2",
            "[&::before]:mt-2",
            "[&:hover::after]:mt-2",
            "[&::-webkit-scrollbar]:w-2",
            "[&~p]:mt-2",
            "[&:hover,&_svg]:mt-2",
            "hover:[&>svg]:mt-2",
            "*:mt-2",
            "**:mt-2",
            "tablet:*:mt-2",
            "before:mt-2",
            "hover:after:-mt-2",
            "file:mr-2",
        ] {
            assert_eq!(fault(class, &strict), Some(Fault::Inside), "{class}");
            assert_eq!(fault(class, &Options::default()), None, "{class}");
        }
        // These say when the element itself is meant.
        for class in [
            "mt-2",
            "hover:mt-2",
            "group-hover:mt-2",
            "data-[open]:mt-2",
            "has-[>svg]:mt-2",
            "in-[.dark_nav]:mt-2",
            "[&:hover]:mt-2",
            "[&.is\\_open]:mt-2",
            "[&:not(.a_.b)]:mt-2",
            "[&:focus-visible:hover]:mt-2",
            "[&:is(::before)]:mt-2",
            "[.dark_&]:mt-2",
            "[.a_&,.b_&]:mt-2",
            "[@media(width>40rem)]:mt-2",
            "placeholder-shown:mt-2",
            "first:mt-2",
            "w-[calc(1px_+_2px)]",
        ] {
            assert_eq!(fault(class, &strict), None, "{class}");
        }
        // What is reported without the option keeps its fault.
        for (class, fault_of) in [
            ("[&>svg]:fill-current", Fault::Look("ground")),
            ("[&>svg]:!mt-2", Fault::Forced),
            ("*:[color:inherit]", Fault::Property),
        ] {
            assert_eq!(fault(class, &strict), Some(fault_of), "{class}");
            assert_eq!(fault(class, &Options::default()), Some(fault_of), "{class}");
        }
    }
}
