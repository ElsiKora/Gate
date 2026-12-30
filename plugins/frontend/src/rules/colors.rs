//! `frontend/colors`: a literal color stands in the files of values alone, in stylesheets and in
//! code, and a raw value, a custom property with the configured prefix, is read by the files of
//! meanings alone.

use std::collections::HashSet;

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Rule, Run};
use gate_typescript::call::TypeScriptCall;
use gate_typescript::oxc_ast::AstKind;
use gate_typescript::oxc_ast::ast::{
    AssignmentTarget, BindingPattern, Expression, JSXAttributeItem, JSXAttributeName,
    ObjectPropertyKind,
};
use gate_typescript::oxc_span::{GetSpan, Span};
use gate_typescript::oxc_syntax::node::NodeId;
use gate_typescript::oxc_syntax::operator::BinaryOperator;
use gate_typescript::value::{string_like, unwrap};
use gate_typescript::{LineIndex, SourceFile};
use globset::GlobMatcher;

use crate::code::{Project, line_within};
use crate::colors::{Hash, Names, joins, literal_colors, made_colors, prefixed};
use crate::elements::{Reach, Value, attribute_value, texts};
use crate::kit::{INPUT, globs, input};
use crate::options::{PACK, Pack};
use crate::rules::kit_look::utility;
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
    /// Whether the name of a color counts in the arguments of a call too that stands in the place of a
    /// color: `fill={pick("red")}`.
    #[serde(default)]
    pub names_in_calls: bool,
    /// Whether a color made from another one is reported outside `values`: `hsl(var(--main))`,
    /// `color-mix(…)`.
    #[serde(default)]
    pub forbid_made_colors: bool,
}

/// The stylesheets the rule reads. The indented syntax of `.sass` has no braces to read it by.
const SHEETS: [&str; 3] = ["css", "less", "scss"];

/// The properties whose value holds names the author makes up, where the name of a color is none.
/// `animation` stands for `animation-name` too.
const NAMING: [&str; 19] = [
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
];

/// The attributes and properties whose text is a place on a page or a name, where `#add` is no color.
const PLACES: [&str; 7] = [
    "hash",
    "href",
    "htmlFor",
    "id",
    "to",
    "xlink:href",
    "xlinkHref",
];

impl Rule<TypeScriptCall> for Colors {
    type Options = Options;

    const NAME: &'static str = "colors";
    const TITLE: &'static str = "Literal colors stand in the files of values alone";
    const ASPECTS: &'static [&'static str] = &["literal", "raw", "made", INPUT];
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

/// What a file writes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Kind {
    /// A literal color.
    Literal,
    /// The name of a raw value.
    Raw,
    /// A color made from another one.
    Made,
}

/// One color or raw value a file writes.
struct Written {
    kind: Kind,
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
                .map(|text| in_sheet(&text, extension_of(path) != "css", prefix, options))
        } else {
            project
                .parse(path)?
                .map(|file| in_code(&file, prefix, options))
        };
        for Written { kind, text, line } in written.into_iter().flatten() {
            let (aspect, message, help) = match kind {
                Kind::Raw => (
                    "raw",
                    format!("{path} names the raw value {text}, which only {meanings} reads"),
                    format!("use the meaning of the value from {meanings}, or add one there"),
                ),
                Kind::Literal => (
                    "literal",
                    format!("{path} writes the color {text}; literal colors stand in {values}"),
                    format!("give the value a name in {values} and use the name"),
                ),
                Kind::Made => (
                    "made",
                    format!(
                        "{path} makes the color {text} from another one; colors stand in {values}"
                    ),
                    format!("give the shade a name in {values} and use the name"),
                ),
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

/// The made color `text` as a finding shows it; one a computed piece cuts ends in `…`.
fn shown_made(text: &str) -> String {
    let shown = shown(text);
    if shown.ends_with([')', '…']) {
        shown
    } else {
        shown + "…"
    }
}

/// What the stylesheet `text` writes: the literal colors in the values of its declarations, those made
/// from another when `options` forbid them, and each name that starts with `prefix`, wherever it stands
/// outside comments and strings.
fn in_sheet(
    text: &str,
    line_comments: bool,
    prefix: Option<&str>,
    options: &Options,
) -> Vec<Written> {
    let lines = LineIndex::new(text);
    let text = blanked(text, line_comments);
    let written = |kind: Kind, start: usize, text: String| Written {
        kind,
        text,
        line: lines.line(u32::try_from(start).unwrap_or(u32::MAX)),
    };
    let mut found = Vec::new();

    for declaration in declarations(&text) {
        let names = if naming(declaration.property) {
            Names::None
        } else {
            declaration.names
        };
        found.extend(
            literal_colors(declaration.value, names, Hash::Value)
                .into_iter()
                .filter(|color| {
                    declaration.property != "@apply" || !named_by_class(declaration.value, color)
                })
                .map(|color| {
                    written(
                        Kind::Literal,
                        declaration.start + color.start,
                        shown(color.text),
                    )
                }),
        );
        if options.forbid_made_colors {
            found.extend(
                made_colors(declaration.value, false)
                    .into_iter()
                    .map(|color| {
                        written(
                            Kind::Made,
                            declaration.start + color.start,
                            shown_made(color.text),
                        )
                    }),
            );
        }
    }
    if let Some(prefix) = prefix {
        found.extend(
            prefixed(&text, prefix)
                .into_iter()
                .map(|name| written(Kind::Raw, name.start, shown(name.text))),
        );
    }

    found
}

/// Whether the value of `property` holds names the author makes up. A property whose name ends in
/// `color` holds a color, `--font-color` too.
fn naming(property: &str) -> bool {
    if property.to_ascii_lowercase().ends_with("color") {
        return false;
    }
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

/// Whether `color`, found in the classes `classes` of an `@apply`, is a name the class makes up: that
/// of an animation, a font or a line of a grid, as in `animate-[snow_2s]`.
fn named_by_class(classes: &str, color: &crate::colors::Written<'_>) -> bool {
    if color.text.starts_with('#') || color.text.contains('(') {
        return false;
    }
    let before = classes[..color.start]
        .rsplit(char::is_whitespace)
        .next()
        .unwrap_or("");
    let class = classes[color.start - before.len()..]
        .split_whitespace()
        .next()
        .unwrap_or("");
    let (_, name) = utility(class);
    ["animate-", "font-", "grid-"]
        .iter()
        .any(|start| name.starts_with(start))
}

/// The texts of a file, by where they start, that stand in the place of a color, and those that stand
/// in the place of an address or an id.
#[derive(Default)]
struct Marks {
    colors: HashSet<u32>,
    addresses: HashSet<u32>,
    /// Those a call gets that stands in the place of a color; `None` when they do not count.
    given: Option<HashSet<u32>>,
}

impl Marks {
    /// Marks the texts `value` may be, by the name of what takes it. `to` beside a `from` is the end of
    /// a range, as of a gradient, and no address.
    fn note(&mut self, name: &str, value: Value<'_>, beside_from: bool) {
        if let Some(given) = &mut self.given
            && color_name(name)
        {
            given.extend(
                texts(value, Reach::Calls)
                    .iter()
                    .map(|text| text.span.start),
            );
        }
        let marked = if PLACES.contains(&name) && !(name == "to" && beside_from) {
            &mut self.addresses
        } else if color_name(name) {
            &mut self.colors
        } else {
            return;
        };
        marked.extend(
            texts(value, Reach::Choice)
                .iter()
                .map(|text| text.span.start),
        );
    }

    /// Marks the values of the properties or attributes `named` of one object or element. A `from` that
    /// is a path is that of a link, whose `to` is an address.
    fn note_all(&mut self, named: &[(String, Value<'_>)]) {
        let beside_from = named.iter().any(|(name, value)| {
            name == "from"
                && !texts(*value, Reach::Choice)
                    .iter()
                    .any(|text| text.content.starts_with('/'))
        });
        for (name, value) in named {
            self.note(name, *value, beside_from);
        }
    }
}

/// The marks of `file`: from the properties of objects and classes, the attributes of elements, the
/// defaults of destructured properties, and what is assigned to a member. `calls` says that what a call
/// gets counts too.
fn marks(file: &SourceFile<'_>, calls: bool) -> Marks {
    let mut marks = Marks {
        given: calls.then(HashSet::new),
        ..Marks::default()
    };
    for node in file.semantic().nodes().iter() {
        match node.kind() {
            AstKind::ObjectExpression(object) => {
                let named: Vec<(String, Value<'_>)> = object
                    .properties
                    .iter()
                    .filter_map(|property| {
                        let ObjectPropertyKind::ObjectProperty(property) = property else {
                            return None;
                        };
                        Some((
                            property.key.static_name()?.into_owned(),
                            Value::Expression(&property.value),
                        ))
                    })
                    .collect();
                marks.note_all(&named);
            }
            AstKind::JSXOpeningElement(element) => {
                let named: Vec<(String, Value<'_>)> = element
                    .attributes
                    .iter()
                    .filter_map(|item| {
                        let JSXAttributeItem::Attribute(attribute) = item else {
                            return None;
                        };
                        let name = match &attribute.name {
                            JSXAttributeName::Identifier(name) => name.name.as_str().to_owned(),
                            JSXAttributeName::NamespacedName(name) => {
                                format!("{}:{}", name.namespace.name, name.name.name)
                            }
                        };
                        Some((name, attribute_value(attribute)))
                    })
                    .collect();
                marks.note_all(&named);
            }
            AstKind::BindingProperty(property) => {
                if let BindingPattern::AssignmentPattern(default) = &property.value
                    && let Some(name) = property.key.static_name()
                {
                    marks.note(&name, Value::Expression(&default.right), false);
                }
            }
            AstKind::PropertyDefinition(field) => {
                if let Some(value) = &field.value
                    && let Some(name) = field.key.static_name()
                {
                    marks.note(&name, Value::Expression(value), false);
                }
            }
            AstKind::AssignmentExpression(assignment) => {
                let name = match &assignment.left {
                    AssignmentTarget::StaticMemberExpression(member) => {
                        Some(member.property.name.as_str().to_owned())
                    }
                    AssignmentTarget::ComputedMemberExpression(member) => {
                        string_like(&member.expression)
                    }
                    _ => None,
                };
                if let Some(name) = name {
                    marks.note(&name, Value::Expression(&assignment.right), false);
                }
            }
            _ => {}
        }
    }
    marks
}

/// One string of a file, or one piece of a template.
struct Piece<'t> {
    text: &'t str,
    span: Span,
    /// Whether a computed piece, or a text that joins a `#` to it, stands right before it.
    cut: bool,
    /// Whether another piece stands right after it.
    continued: bool,
}

/// Whether a `#` right after the text `expression` makes would be joined to it: by its last character,
/// or because what stands there is computed.
fn ends_joined(expression: &Expression<'_>) -> bool {
    match unwrap(expression) {
        Expression::BinaryExpression(sum) if sum.operator == BinaryOperator::Addition => {
            let nothing = string_like(&sum.right).is_some_and(|text| text.is_empty());
            ends_joined(if nothing { &sum.left } else { &sum.right })
        }
        Expression::TemplateLiteral(template) => {
            let last = template.quasis.last().map_or("", |quasi| {
                quasi
                    .value
                    .cooked
                    .as_ref()
                    .unwrap_or(&quasi.value.raw)
                    .as_str()
            });
            last.ends_with(joins) || (last.is_empty() && !template.expressions.is_empty())
        }
        Expression::StringLiteral(literal) => literal.value.as_str().ends_with(joins),
        _ => true,
    }
}

/// Whether another piece of a sum stands right after the string or template at `span`, the node `id`: on the right of
/// its own sum, or of one around it, `width + " hsl(" + hue`.
fn goes_on(file: &SourceFile<'_>, id: NodeId, span: Span) -> bool {
    let nodes = file.semantic().nodes();
    let mut inner = span;
    let mut id = id;
    loop {
        id = nodes.parent_id(id);
        match nodes.kind(id) {
            AstKind::ParenthesizedExpression(outer) => inner = outer.span,
            AstKind::BinaryExpression(sum) if sum.operator == BinaryOperator::Addition => {
                if sum.left.span() == inner {
                    return true;
                }
                inner = sum.span;
            }
            _ => return false,
        }
    }
}

/// The strings and the pieces of the templates of `file`.
fn pieces<'a>(file: &SourceFile<'a>) -> Vec<Piece<'a>> {
    let nodes = file.semantic().nodes();
    let mut found = Vec::new();
    for node in nodes.iter() {
        match node.kind() {
            AstKind::StringLiteral(literal) => found.push(Piece {
                text: literal.value.as_str(),
                span: literal.span,
                cut: matches!(
                    nodes.parent_kind(node.id()),
                    AstKind::BinaryExpression(sum)
                        if sum.operator == BinaryOperator::Addition
                            && sum.right.span() == literal.span
                            && ends_joined(&sum.left)
                ),
                continued: goes_on(file, node.id(), literal.span),
            }),
            AstKind::TemplateLiteral(template) => {
                found.extend(template.quasis.iter().enumerate().map(|(index, quasi)| {
                    let text = quasi.value.cooked.as_ref().unwrap_or(&quasi.value.raw);
                    Piece {
                        text: text.as_str(),
                        span: quasi.span,
                        cut: index > 0,
                        continued: index < template.expressions.len()
                            || goes_on(file, node.id(), template.span),
                    }
                }));
            }
            _ => {}
        }
    }
    found
}

/// What the strings and templates of `file` write. The name of a color counts only where a color
/// stands: in the value of a property, an attribute or a member whose name says so, also inside a
/// choice and as a default, and with `names-in-calls` in what a call gets there.
fn in_code(file: &SourceFile<'_>, prefix: Option<&str>, options: &Options) -> Vec<Written> {
    let marks = marks(file, options.names_in_calls);
    let mut found = Vec::new();

    for Piece {
        text,
        span,
        cut,
        continued,
    } in pieces(file)
    {
        let line = |at: usize| line_within(file, span, text, at);
        let colored = marks.colors.contains(&span.start);
        let hash = if marks.addresses.contains(&span.start) {
            Hash::Place
        } else {
            Hash::Text { cut }
        };
        let given = marks
            .given
            .as_ref()
            .is_some_and(|given| given.contains(&span.start));
        // The value of a color is read as a stylesheet's: an address in it names a file.
        let blank = (colored || given).then(|| blanked(text, false));
        let mut colors = match &blank {
            Some(blank) if colored => literal_colors(blank, Names::All, hash),
            _ => literal_colors(text, Names::None, hash),
        };
        // What a call gets is read both ways, so that the option takes no finding away.
        if let Some(blank) = blank.as_ref().filter(|_| !colored) {
            for color in literal_colors(blank, Names::All, hash) {
                if !colors.iter().any(|known| known.start == color.start) {
                    colors.push(color);
                }
            }
        }
        for color in colors {
            found.push(Written {
                kind: Kind::Literal,
                text: shown(color.text),
                line: line(color.start),
            });
        }
        if options.forbid_made_colors {
            for color in made_colors(text, continued) {
                found.push(Written {
                    kind: Kind::Made,
                    text: shown_made(color.text),
                    line: line(color.start),
                });
            }
        }
        for name in prefix.map_or_else(Vec::new, |prefix| prefixed(text, prefix)) {
            found.push(Written {
                kind: Kind::Raw,
                text: shown(name.text),
                line: line(name.start),
            });
        }
    }

    found
}

/// Whether a property, an attribute or a member named `name` takes a color: its name ends in `color`,
/// `background`, `fill` or `stroke`.
fn color_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["color", "colour", "background", "fill", "stroke"]
        .iter()
        .any(|end| name.ends_with(end))
}
