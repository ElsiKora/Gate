//! `frontend/colors`: a literal color stands in the files of values alone, in stylesheets and in
//! code, and a raw value, a custom property with the configured prefix, is read by the files of
//! meanings alone.

use std::borrow::Cow;
use std::collections::HashSet;

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Rule, Run};
use gate_typescript::call::TypeScriptCall;
use gate_typescript::oxc_ast::AstKind;
use gate_typescript::oxc_ast::ast::JSXAttributeName;
use gate_typescript::{LineIndex, SourceFile};
use globset::GlobMatcher;

use crate::code::Project;
use crate::colors::{literal_colors, prefixed};
use crate::elements::{Reach, Value, attribute_value, texts};
use crate::kit::{INPUT, globs, input};
use crate::options::{PACK, Pack};
use crate::rules::{Found, report};
use crate::sheets::{blanked, declarations};
use crate::standard::{NEXT_APP, SOURCE_ROOT, extension_of, within};

/// The rule.
#[derive(Debug, Default)]
pub struct Colors;

/// The options of `frontend/colors`. `values` is required.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// Globs of the files that hold the literal colors, relative to the project root, whose `*` does
    /// not cross `/`; at least one. An app with several themes has one for each.
    #[schemars(length(min = 1), extend("uniqueItems" = true))]
    pub values: Vec<String>,
    /// Globs of the files that alone read a raw value beside `values`. Only with `raw-prefix`.
    #[serde(default)]
    #[schemars(extend("uniqueItems" = true))]
    pub meanings: Vec<String>,
    /// How the name of a raw value starts: `--raw-`. Only with `meanings`.
    #[serde(default)]
    pub raw_prefix: Option<String>,
}

/// The stylesheets the rule reads. The indented syntax of `.sass` has no braces to read it by.
const SHEETS: [&str; 3] = ["css", "less", "scss"];

/// The properties whose value holds names the author makes up, where the name of a color is none.
/// `animation` stands for `animation-name` too.
const NAMING: [&str; 21] = [
    "--animate",
    "--font",
    "anchor",
    "animation",
    "composes",
    "container",
    "counter",
    "font",
    "grid",
    "page",
    "position-anchor",
    "quotes",
    "scroll-timeline",
    "src",
    "timeline-scope",
    "transition",
    "view-timeline",
    "view-transition",
    "will-change",
    "@apply",
    "@include",
];

/// The attributes and properties whose text is a place on a page or a name, where `#add` is no color.
const PLACES: [&str; 6] = ["hash", "href", "htmlFor", "id", "to", "xlinkHref"];

impl Rule<TypeScriptCall> for Colors {
    type Options = Options;

    const NAME: &'static str = "colors";
    const TITLE: &'static str = "Literal colors stand in the files of values alone";
    const ASPECTS: &'static [&'static str] = &["literal", "raw", INPUT];
    const LANGUAGES: &'static [&'static str] = &["typescript"];
    const NEEDS: &'static [gate_sdk::Need] = &[PACK];

    fn check(&self, run: &mut Run<'_, Options, TypeScriptCall>) -> gate_sdk::Result<()> {
        let places = Places::new(run.options())?;
        run.with_call(|run, shared| {
            let project = Project::new(run, shared)?;
            let files = files(&project);
            let mut found = unread(run, &places, &files);
            // Without a file of values every color would stand in a wrong place.
            if files.iter().any(|path| places.holds_values(path)) {
                found.extend(check(&project, run.options(), &places, &files)?);
            }
            report(run, found);
            Ok(())
        })
    }
}

/// Where the options let a literal color and a raw value stand.
struct Places {
    values: Vec<GlobMatcher>,
    meanings: Vec<GlobMatcher>,
    /// How a raw value starts; `None` when the project has none.
    prefix: Option<String>,
}

impl Places {
    /// # Errors
    /// When `values` is empty, a glob is not valid, `raw-prefix` starts no custom property, or one of
    /// `meanings` and `raw-prefix` stands without the other.
    fn new(options: &Options) -> gate_sdk::Result<Self> {
        if options.values.is_empty() {
            return Err(gate_sdk::Error::config(
                "option values lists nothing; name the file that holds the literal colors, such as \"src/app/styles/palette.css\"",
            ));
        }
        match (options.meanings.is_empty(), &options.raw_prefix) {
            (true, None) => {}
            (false, Some(prefix)) => {
                let name = prefix.strip_prefix("--").unwrap_or_default();
                if name.is_empty()
                    || !name
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
                {
                    return Err(gate_sdk::Error::config(format!(
                        "option raw-prefix is {prefix:?}; write how the name of a raw value starts, such as \"--raw-\""
                    )));
                }
            }
            _ => {
                return Err(gate_sdk::Error::config(
                    "options meanings and raw-prefix belong together: meanings names the files that read a raw value, raw-prefix how its name starts; write both or neither",
                ));
            }
        }
        Ok(Self {
            values: globs("values", &options.values)?,
            meanings: globs("meanings", &options.meanings)?,
            prefix: options.raw_prefix.clone(),
        })
    }

    /// Whether `path` is a file of values, which may hold any color.
    fn holds_values(&self, path: &str) -> bool {
        self.values.iter().any(|glob| glob.is_match(path))
    }

    /// How a raw value starts that `path` may not name; `None` when it may, or when there is none.
    fn closed_prefix(&self, path: &str) -> Option<&str> {
        self.prefix
            .as_deref()
            .filter(|_| !self.meanings.iter().any(|glob| glob.is_match(path)))
    }
}

/// The stylesheets and the code of the app, without the generated API client.
fn files<'o>(project: &Project<'_, 'o>) -> Vec<&'o str> {
    project
        .paths
        .iter()
        .copied()
        .filter(|path| {
            sheet(path)
                && (within(path, SOURCE_ROOT)
                    || (project.pack == Pack::Nextjs && within(path, NEXT_APP)))
        })
        .chain(project.all_code())
        .filter(|path| !within(path, project.pack.generated_folder()))
        .collect()
}

/// Whether `path` is a stylesheet the rule reads.
fn sheet(path: &str) -> bool {
    SHEETS.contains(&extension_of(path))
}

/// The globs that match none of `files`, each as a finding.
fn unread(run: &Run<'_, Options, TypeScriptCall>, places: &Places, files: &[&str]) -> Vec<Found> {
    [("values", &places.values), ("meanings", &places.meanings)]
        .into_iter()
        .flat_map(|(option, globs)| globs.iter().map(move |glob| (option, glob)))
        .filter(|(_, glob)| !files.iter().any(|path| glob.is_match(path)))
        .map(|(option, glob)| {
            let glob = glob.glob().glob();
            input(
                run,
                glob,
                format!("{option} names {glob}, which matches no stylesheet or code file"),
                "correct the glob to where the file is, relative to the project root, or remove it",
            )
        })
        .collect()
}

/// A literal color or a raw value a file writes.
struct Written {
    raw: bool,
    text: String,
    line: u32,
}

fn check(
    project: &Project<'_, '_>,
    options: &Options,
    places: &Places,
    files: &[&str],
) -> gate_sdk::Result<Vec<Found>> {
    let values = options.values.join(", ");
    let meanings = options.meanings.join(", ");
    let mut found = Vec::new();

    for path in files
        .iter()
        .copied()
        .filter(|path| !places.holds_values(path))
    {
        let prefix = places.closed_prefix(path);
        let written = if sheet(path) {
            project
                .text(path)?
                .map(|text| in_sheet(&text, extension_of(path) != "css", prefix))
        } else {
            project.parse(path)?.map(|file| in_code(&file, prefix))
        };
        for Written { raw, text, line } in written.into_iter().flatten() {
            let (aspect, message, help) = if raw {
                (
                    "raw",
                    format!("{path} names the raw value {text}, which only {meanings} reads"),
                    format!("use the meaning of the value from {meanings}, or add one there"),
                )
            } else {
                (
                    "literal",
                    format!("{path} writes the color {text}; literal colors stand in {values}"),
                    format!("give the value a name in {values} and use the name"),
                )
            };
            found.push(
                Found::at(aspect, path, message, help)
                    .line(line)
                    .named(&text),
            );
        }
    }

    Ok(found)
}

/// The color or name `text` as a finding shows it: its white space folded, at most 60 characters.
fn shown(text: &str) -> String {
    let folded = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if folded.chars().count() > 60 {
        folded.chars().take(60).collect::<String>() + "…"
    } else {
        folded
    }
}

/// What the stylesheet `text` writes: the literal colors in the values of its declarations, and each
/// name that starts with `prefix`, wherever it stands outside comments and strings.
fn in_sheet(text: &str, line_comments: bool, prefix: Option<&str>) -> Vec<Written> {
    let lines = LineIndex::new(text);
    let text = blanked(text, line_comments);
    let written = |raw: bool, start: usize, text: &str| Written {
        raw,
        text: shown(text),
        line: lines.line(u32::try_from(start).unwrap_or(u32::MAX)),
    };
    let mut found = Vec::new();

    for declaration in declarations(&text) {
        found.extend(
            literal_colors(declaration.value, !naming(declaration.property))
                .into_iter()
                .map(|color| written(false, declaration.start + color.start, color.text)),
        );
    }
    if let Some(prefix) = prefix {
        found.extend(
            prefixed(&text, prefix)
                .into_iter()
                .map(|name| written(true, name.start, name.text)),
        );
    }

    found
}

/// Whether the value of `property` holds names the author makes up.
fn naming(property: &str) -> bool {
    let property = ["-webkit-", "-moz-"]
        .into_iter()
        .find_map(|vendor| property.strip_prefix(vendor))
        .unwrap_or(property);
    NAMING.into_iter().any(|name| {
        property
            .strip_prefix(name)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
    })
}

/// What the strings and templates of `file` write. The name of a color counts only where a color
/// stands: in the value of a property or an attribute whose name says so, also inside a choice.
fn in_code(file: &SourceFile<'_>, prefix: Option<&str>) -> Vec<Written> {
    let nodes = file.semantic().nodes();
    // The texts, by where they start, that are the value of a color and those that are a place.
    let mut colored = HashSet::new();
    let mut places = HashSet::new();
    for node in nodes.iter() {
        let (name, value) = match node.kind() {
            AstKind::JSXAttribute(attribute) => {
                let JSXAttributeName::Identifier(name) = &attribute.name else {
                    continue;
                };
                (name.name.as_str().to_owned(), attribute_value(attribute))
            }
            AstKind::ObjectProperty(property) => {
                let Some(name) = property.key.static_name() else {
                    continue;
                };
                (name.into_owned(), Value::Expression(&property.value))
            }
            _ => continue,
        };
        let kept = if PLACES.contains(&name.as_str()) {
            &mut places
        } else if color_name(&name) {
            &mut colored
        } else {
            continue;
        };
        kept.extend(texts(value, Reach::Choice).iter().map(|text| text.start));
    }

    let mut found = Vec::new();
    let mut read = |text: &str, start: u32| {
        let written = |raw: bool, at: usize, name: &str| {
            let above = text[..at].matches('\n').count();
            Written {
                raw,
                text: shown(name),
                line: file.line(start) + u32::try_from(above).unwrap_or(u32::MAX),
            }
        };
        if !places.contains(&start) {
            let names = colored.contains(&start);
            // The value of a color is read as a stylesheet's: an address in it names a file.
            let value = if names {
                Cow::Owned(blanked(text, false))
            } else {
                Cow::Borrowed(text)
            };
            found.extend(
                literal_colors(&value, names)
                    .into_iter()
                    .map(|color| written(false, color.start, color.text)),
            );
        }
        if let Some(prefix) = prefix {
            found.extend(
                prefixed(text, prefix)
                    .into_iter()
                    .map(|name| written(true, name.start, name.text)),
            );
        }
    };
    for node in nodes.iter() {
        match node.kind() {
            AstKind::StringLiteral(literal) => read(literal.value.as_str(), literal.span.start),
            AstKind::TemplateLiteral(template) => {
                for quasi in &template.quasis {
                    let text = quasi.value.cooked.as_ref().unwrap_or(&quasi.value.raw);
                    read(text.as_str(), quasi.span.start);
                }
            }
            _ => {}
        }
    }

    found
}

/// Whether a property or an attribute named `name` takes a color: its name ends in `color`,
/// `background`, `fill` or `stroke`.
fn color_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["color", "colour", "background", "fill", "stroke"]
        .iter()
        .any(|end| name.ends_with(end))
}
