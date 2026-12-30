//! `nestjs/typeorm-read-order`: the order of a database read does not hang on the order of object
//! keys.
//!
//! `TypeORM` sorts by the keys of `order` as the object holds them, so whatever sorts the keys of
//! an object literal changes the read. The rule knows a read by its method's name and the place of
//! its options, follows the options and their `order` through constants, imports, conditionals and
//! spreads ([`Context::resolve`]), and counts the columns one object names ([`Columns`]). Two or
//! more are a finding, unless a value in the object says that it is no order ([`Direction::No`]).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Location, Run};
use gate_typescript::owners::{
    Identity, SourceContext, Sources, call_expression, export_name, property_access, top_level,
    unwrap,
};
use gate_typescript::oxc_ast::AstKind;
use gate_typescript::oxc_ast::ast::{
    Argument, ArrayExpressionElement, CallExpression, Expression, ObjectExpression, ObjectProperty,
    ObjectPropertyKind, PropertyKind, Statement, UnaryOperator,
};
use gate_typescript::oxc_span::{GetSpan, Span};
use gate_typescript::oxc_syntax::node::NodeId;
use gate_typescript::syntax::key_name;
use gate_typescript::value::string_like;

use super::typeorm_lock_owner::sites::{label, member_start, named};
use super::typeorm_lock_owner::values::{Binding, binding};
use crate::layout::PluginOptions;
use crate::shared::paths::{self, Form};

/// How deep constants, conditionals, spreads and nested objects are followed.
const DEPTH: usize = 8;

/// The methods whose first or second argument is a find-options object with an `order`: those of a
/// repository and an entity manager, and those of the services the automator builds. `count` and
/// `exists` take the same options, but their answer has no order.
const READ_METHODS: [&str; 7] = [
    "find",
    "findAndCount",
    "findOne",
    "findOneOrFail",
    "get",
    "getList",
    "getMany",
];

/// The keys of the object that is the value of one column in a find's `order`.
const FIND_VALUE: &[&str] = &["direction", "nulls"];

/// The keys of the object that is the value of one column in a query builder's `orderBy`.
const BUILDER_VALUE: &[&str] = &["order", "nulls"];

/// The rule.
#[derive(Debug, Default)]
pub struct Rule;

/// The options of `nestjs/typeorm-read-order`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    default,
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// The folders whose tracked `.ts` files are read; by default `layout.source-root`.
    pub roots: Option<Vec<String>>,
    /// More methods whose first or second argument is a find-options object, besides the built-in
    /// ones.
    pub read_methods: Vec<String>,
}

impl Options {
    /// Rejects a path that is not normal, an empty list of roots and an empty method name.
    fn validate(&self) -> gate_sdk::Result<()> {
        paths::check_all("roots", self.roots.iter().flatten(), Form::Folder)?;

        if matches!(&self.roots, Some(roots) if roots.is_empty()) {
            return Err(gate_sdk::Error::config(
                "the option `roots` is empty; list at least one folder, or leave the option out to read layout.source-root",
            ));
        }

        if self.read_methods.iter().any(String::is_empty) {
            return Err(gate_sdk::Error::config(
                "the option `read-methods` has an empty entry; remove it, or name a method there",
            ));
        }

        Ok(())
    }
}

/// What a finding is about.
#[derive(Clone, Copy, Debug)]
enum Case {
    /// The `order` of a read is one object of several columns.
    Object,
    /// An argument of the call that builds the `order` is.
    Step,
    /// The argument of a query builder's `orderBy` is.
    Builder,
}

impl Case {
    fn message(self, at: &str) -> String {
        match self {
            Self::Object => format!(
                "{at} gives the order of a read as one object of several columns, so sorting its keys changes the read."
            ),
            Self::Step => format!(
                "{at} builds the order of a read from an object of several columns, so sorting its keys changes the read."
            ),
            Self::Builder => format!(
                "{at} gives orderBy one object of several columns, so sorting its keys changes the read."
            ),
        }
    }

    fn help(self) -> &'static str {
        match self {
            Self::Object => {
                "pass a list of steps with one key each to a function that builds the object, such as orderSteps([{ createdAt: \"ASC\" }, { id: \"ASC\" }])"
            }
            Self::Step => "give each step one key",
            Self::Builder => "call orderBy for the first column and addOrderBy for each next one",
        }
    }
}

/// What the value of a column says about the object that holds it.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
enum Direction {
    /// It is written as a direction.
    #[default]
    Written,
    /// It can be one: a name, a call.
    Unknown,
    /// It is none, so the object is no order.
    No,
}

/// The columns an object names, as they are written, and the least its values say.
#[derive(Debug, Default)]
struct Columns {
    names: Vec<String>,
    direction: Direction,
}

impl Columns {
    fn one(name: String, direction: Direction) -> Self {
        Self {
            names: vec![name],
            direction,
        }
    }

    /// Adds the columns of one property; a name that is there already keeps its place, as a key
    /// written twice does.
    fn add(&mut self, part: Self) {
        self.direction = self.direction.max(part.direction);

        for name in part.names {
            if !self.names.contains(&name) {
                self.names.push(name);
            }
        }
    }

    /// The columns below the property `name` of the object that holds this one, if it is one's
    /// value and not spread.
    fn below(mut self, name: Option<&str>) -> Self {
        if let Some(name) = name {
            for column in &mut self.names {
                *column = format!("{name}.{column}");
            }
        }

        self
    }
}

/// An expression and the file it stands in.
#[derive(Clone, Copy)]
struct Value<'w, 'a> {
    source: &'w SourceContext<'a>,
    expression: &'a Expression<'a>,
}

impl<'a> Value<'_, 'a> {
    /// Another expression of the same file.
    fn with(self, expression: &'a Expression<'a>) -> Self {
        Self { expression, ..self }
    }
}

/// The call of a read: its file, its node and the start of the method's name.
#[derive(Clone, Copy)]
struct Read<'w, 'a> {
    source: &'w SourceContext<'a>,
    node: NodeId,
    start: u32,
}

/// A finding of one file before it is reported.
struct Site {
    node: NodeId,
    case: Case,
    columns: Vec<String>,
}

/// The findings of one file by their offset: one place is reported once, however many reads use it.
type Sites = BTreeMap<u32, Site>;

/// A finding: its line, its key and its case.
struct Pending {
    path: String,
    line: u32,
    key: String,
    case: Case,
}

/// Where an export is declared: the file, and the name of its top-level `const`, or `default` for
/// a default export.
#[derive(Clone)]
struct Export {
    path: String,
    name: String,
}

impl Export {
    fn new(path: &str, name: &str) -> Self {
        Self {
            path: path.to_owned(),
            name: name.to_owned(),
        }
    }
}

/// What the checks of one run share.
struct Context<'o, 'a> {
    /// The sources of each root.
    roots: Vec<Rc<Sources<'a>>>,
    /// The project's own read methods.
    read_methods: &'o [String],
    /// Where each export (file and name) asked for so far is declared.
    exports: RefCell<BTreeMap<(String, String), Option<Export>>>,
}

impl<'a> Context<'_, 'a> {
    /// The sources of the root that holds `path`.
    fn root(&self, path: &str) -> Option<&Sources<'a>> {
        self.roots
            .iter()
            .map(Rc::as_ref)
            .find(|sources| sources.get(path).is_some())
    }

    /// The value of the export `name` of the file at `path`: the initializer of a top-level
    /// `const`, or a default-exported expression.
    fn exported(&self, path: &str, name: &str) -> Option<Value<'_, 'a>> {
        let key = (path.to_owned(), name.to_owned());
        let known = self.exports.borrow().get(&key).cloned();
        let export = known.unwrap_or_else(|| {
            let export = self.chase(path, name, &mut BTreeSet::new());
            self.exports.borrow_mut().insert(key, export.clone());
            export
        })?;
        let source = self.root(&export.path)?.get(&export.path)?;
        let expression = match source.variables.get(&export.name) {
            Some(declarator) => declarator.init.as_ref()?,
            None => default_expression(source)?,
        };

        Some(Value { source, expression })
    }

    /// Where the export `name` of the file at `path` is declared, through named, imported and star
    /// re-exports. Star exports decide only when exactly one file declares the name; `visited`
    /// holds what the chase has asked, so barrels that export one another end.
    ///
    /// `Sources::owner` does not serve here: it answers for classes, functions and aliases, and
    /// has no owner for a `const` that holds an object.
    fn chase(
        &self,
        path: &str,
        name: &str,
        visited: &mut BTreeSet<(String, String)>,
    ) -> Option<Export> {
        if !visited.insert((path.to_owned(), name.to_owned())) {
            return None;
        }

        let source = self.root(path)?.get(path)?;

        if let Some(flags) = source.variable_flags.get(name)
            && flags.exported
        {
            return flags.constant.then(|| Export::new(path, name));
        }

        let mut stars = Vec::new();

        for statement in top_level(&source.file) {
            match statement {
                Statement::ExportDefaultDeclaration(_) if name == "default" => {
                    return Some(Export::new(path, name));
                }
                Statement::ExportNamedDeclaration(export) => {
                    if let Some(specifier) = export
                        .specifiers
                        .iter()
                        .find(|specifier| export_name(&specifier.exported) == name)
                    {
                        let local = export_name(&specifier.local);

                        return match source.imports.get(&local) {
                            Some(import) => {
                                self.chase(import.source.as_deref()?, &import.imported, visited)
                            }
                            None => source
                                .variable_flags
                                .get(&local)?
                                .constant
                                .then(|| Export::new(path, &local)),
                        };
                    }
                }
                Statement::ExportFromDeclaration(export) => {
                    if let Some(specifier) = export
                        .specifiers
                        .iter()
                        .find(|specifier| export_name(&specifier.exported) == name)
                    {
                        let target = source.specifier(&export.source.value)?;

                        return self.chase(&target, &export_name(&specifier.local), visited);
                    }
                }
                Statement::ExportAllDeclaration(export)
                    if export.exported.is_none() && name != "default" =>
                {
                    stars.extend(source.specifier(&export.source.value));
                }
                _ => {}
            }
        }

        let mut found = stars
            .iter()
            .filter_map(|target| self.chase(target, name, visited));

        match (found.next(), found.next()) {
            (Some(only), None) => Some(only),
            _ => None,
        }
    }

    /// The value an import denotes.
    fn imported(&self, identity: &Identity) -> Option<Value<'_, 'a>> {
        self.exported(identity.source.as_deref()?, &identity.name)
    }

    /// What a value is behind assertions, `const` bindings, imports and members of object
    /// literals: the last expression that can be followed.
    fn resolve<'w>(&'w self, value: Value<'w, 'a>, depth: usize) -> Value<'w, 'a> {
        let expression = unwrap(value.expression);
        let here = value.with(expression);

        if depth >= DEPTH {
            return here;
        }

        let next = match expression {
            Expression::Identifier(identifier) => match binding(&value.source.file, identifier) {
                Some(Binding::Variable {
                    constant: true,
                    whole: true,
                    init: Some(init),
                    ..
                }) => Some(value.with(init)),
                Some(Binding::Import) => {
                    self.imported(&value.source.name_identity(&identifier.name))
                }
                _ => None,
            },
            _ => property_access(expression)
                .and_then(|(object, name)| self.member(value.with(object), name, depth + 1)),
        };

        next.map_or(here, |next| self.resolve(next, depth + 1))
    }

    /// The value of the member `name` of `object`: an export of a namespace import, or the last
    /// property of that name in an object literal, when no later spread or computed key can
    /// replace it.
    fn member<'w>(
        &'w self,
        object: Value<'w, 'a>,
        name: &str,
        depth: usize,
    ) -> Option<Value<'w, 'a>> {
        let written = unwrap(object.expression);

        if let Expression::Identifier(identifier) = written
            && matches!(
                binding(&object.source.file, identifier),
                Some(Binding::Import)
            )
            && let Some(identity) = object.source.member_identity(written, name, written.span())
        {
            return self.imported(&identity);
        }

        let holder = self.resolve(object, depth);
        let Expression::ObjectExpression(literal) = holder.expression else {
            return None;
        };

        for property in literal.properties.iter().rev() {
            match property {
                ObjectPropertyKind::ObjectProperty(property) if named(property, name) => {
                    return Some(holder.with(&property.value));
                }
                ObjectPropertyKind::ObjectProperty(property) if !property.computed => {}
                _ => return None,
            }
        }

        None
    }

    /// What a value can be: itself behind its constants, or each side of a conditional or a
    /// logical expression.
    fn alternatives<'w>(&'w self, value: Value<'w, 'a>) -> Vec<Value<'w, 'a>> {
        let mut found = Vec::new();
        self.collect(value, 0, &mut found);
        found
    }

    fn collect<'w>(&'w self, value: Value<'w, 'a>, depth: usize, found: &mut Vec<Value<'w, 'a>>) {
        let value = self.resolve(value, 0);
        let sides = match value.expression {
            Expression::ConditionalExpression(conditional) if depth < DEPTH => {
                [&conditional.consequent, &conditional.alternate]
            }
            Expression::LogicalExpression(logical) if depth < DEPTH => {
                [&logical.left, &logical.right]
            }
            _ => {
                found.push(value);
                return;
            }
        };

        for side in sides {
            self.collect(value.with(side), depth + 1, found);
        }
    }

    /// The columns of an object literal; `value_keys` are the keys of an object that is the value
    /// of one column.
    fn columns(
        &self,
        source: &SourceContext<'a>,
        object: &'a ObjectExpression<'a>,
        value_keys: &[&str],
        depth: usize,
    ) -> Columns {
        let mut columns = Columns::default();

        for property in &object.properties {
            columns.add(match property {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    let value = Value {
                        source,
                        expression: &spread.argument,
                    };
                    self.part(value, None, value_keys, depth)
                }
                ObjectPropertyKind::ObjectProperty(property)
                    if property.method || property.kind != PropertyKind::Init =>
                {
                    Columns {
                        names: Vec::new(),
                        direction: Direction::No,
                    }
                }
                ObjectPropertyKind::ObjectProperty(property) => {
                    let value = Value {
                        source,
                        expression: &property.value,
                    };
                    self.part(
                        value,
                        Some(&column_name(source, property)),
                        value_keys,
                        depth,
                    )
                }
            });
        }

        columns
    }

    /// The columns of one property: a column `name`, those of the relation `name`, or, without a
    /// name, those of a spread. A value with alternatives gives the longest.
    fn part(
        &self,
        value: Value<'_, 'a>,
        name: Option<&str>,
        value_keys: &[&str],
        depth: usize,
    ) -> Columns {
        let mut longest = Columns::default();

        for alternative in self.alternatives(value) {
            let found = match (alternative.expression, name) {
                (Expression::ObjectExpression(object), Some(name))
                    if is_column_value(object, value_keys) =>
                {
                    Columns::one(name.to_owned(), Direction::Written)
                }
                (Expression::ObjectExpression(object), _) if depth < DEPTH => self
                    .columns(alternative.source, object, value_keys, depth + 1)
                    .below(name),
                (expression, Some(name)) => Columns::one(name.to_owned(), direction(expression)),
                (expression, None) if spreads_nothing(expression) => Columns::default(),
                (_, None) => Columns::one(
                    format!(
                        "...{}",
                        compact(value.source, unwrap(value.expression).span())
                    ),
                    Direction::Unknown,
                ),
            };

            longest.direction = longest.direction.max(found.direction);

            if found.names.len() >= longest.names.len() {
                longest.names = found.names;
            }
        }

        longest
    }

    /// The columns of an object literal that is an order of several.
    fn several(
        &self,
        source: &SourceContext<'a>,
        object: &'a ObjectExpression<'a>,
        value_keys: &[&str],
    ) -> Option<Columns> {
        let columns = self.columns(source, object, value_keys, 0);

        (columns.names.len() > 1 && columns.direction != Direction::No).then_some(columns)
    }

    /// What is wrong with the `order` of a read, and the columns of the object that is.
    fn order(&self, value: Value<'_, 'a>) -> Option<(Case, Vec<String>)> {
        self.alternatives(value).into_iter().find_map(|value| {
            if let Expression::ObjectExpression(object) = value.expression {
                return self
                    .several(value.source, object, FIND_VALUE)
                    .map(|columns| (Case::Object, columns.names));
            }

            call_expression(value.expression)?
                .arguments
                .iter()
                .filter_map(argument)
                .find_map(|argument| self.step(value.with(argument), 0))
                .map(|columns| (Case::Step, columns))
        })
    }

    /// The columns of the first object of several, with every value written as a direction, that an
    /// argument is or that a list in it holds.
    fn step(&self, value: Value<'_, 'a>, depth: usize) -> Option<Vec<String>> {
        self.alternatives(value)
            .into_iter()
            .find_map(|value| match value.expression {
                Expression::ObjectExpression(object) => self
                    .several(value.source, object, FIND_VALUE)
                    .filter(|columns| columns.direction == Direction::Written)
                    .map(|columns| columns.names),
                Expression::ArrayExpression(list) if depth < DEPTH => list
                    .elements
                    .iter()
                    .filter_map(element)
                    .find_map(|element| self.step(value.with(element), depth + 1)),
                _ => None,
            })
    }

    /// The sites of a find-options object: its last `order`, and those of the spreads after it. An
    /// `order` in the read's file is a site itself; for one in another file the read is.
    fn options(&self, value: Value<'_, 'a>, read: Read<'_, 'a>, depth: usize, sites: &mut Sites) {
        for value in self.alternatives(value) {
            let Expression::ObjectExpression(object) = value.expression else {
                continue;
            };

            for property in object.properties.iter().rev() {
                match property {
                    ObjectPropertyKind::SpreadProperty(spread) if depth < DEPTH => {
                        self.options(value.with(&spread.argument), read, depth + 1, sites);
                    }
                    ObjectPropertyKind::ObjectProperty(property) if named(property, "order") => {
                        if let Some((case, columns)) = self.order(value.with(&property.value)) {
                            let (start, node) = if value.source.path == read.source.path {
                                (property.span.start, property.node_id.get())
                            } else {
                                (read.start, read.node)
                            };
                            sites.entry(start).or_insert(Site {
                                node,
                                case,
                                columns,
                            });
                        }

                        break;
                    }
                    _ => {}
                }
            }
        }
    }

    /// The sites of a call: the `order` of a read's options, or the object given to a query
    /// builder's `orderBy`.
    fn call(
        &self,
        source: &SourceContext<'a>,
        node: NodeId,
        call: &'a CallExpression<'a>,
        sites: &mut Sites,
    ) {
        let Some((_, method)) = property_access(unwrap(&call.callee)) else {
            return;
        };
        let read = Read {
            source,
            node,
            start: member_start(&call.callee),
        };

        if method == "orderBy" {
            let columns = call
                .arguments
                .first()
                .and_then(argument)
                .and_then(|expression| {
                    self.alternatives(Value { source, expression })
                        .into_iter()
                        .find_map(|value| match value.expression {
                            Expression::ObjectExpression(object) => {
                                self.several(value.source, object, BUILDER_VALUE)
                            }
                            _ => None,
                        })
                });

            if let Some(columns) = columns {
                sites.entry(read.start).or_insert(Site {
                    node,
                    case: Case::Builder,
                    columns: columns.names,
                });
            }

            return;
        }

        let places = if method == "setFindOptions" {
            1
        } else if READ_METHODS.contains(&method)
            || self.read_methods.iter().any(|known| known == method)
        {
            2
        } else {
            0
        };

        for expression in call.arguments.iter().take(places).filter_map(argument) {
            self.options(Value { source, expression }, read, 0, sites);
        }
    }

    /// The findings of one file, in the order of their places.
    fn check(&self, source: &SourceContext<'a>) -> Vec<Pending> {
        let nodes = source.file.semantic().nodes();
        let mut sites = Sites::new();

        for node in nodes.iter() {
            if let AstKind::CallExpression(call) = node.kind() {
                self.call(source, node.id(), call, &mut sites);
            }
        }

        sites
            .into_iter()
            .map(|(start, site)| Pending {
                path: source.path.clone(),
                line: source.file.line(start),
                key: format!("{}:{}", label(nodes, site.node), site.columns.join(",")),
                case: site.case,
            })
            .collect()
    }
}

/// The expression a file exports as its default.
fn default_expression<'a>(source: &SourceContext<'a>) -> Option<&'a Expression<'a>> {
    top_level(&source.file).find_map(|statement| match statement {
        Statement::ExportDefaultDeclaration(export) => export.declaration.as_expression(),
        _ => None,
    })
}

/// The expression an argument is or spreads.
fn argument<'a>(argument: &'a Argument<'a>) -> Option<&'a Expression<'a>> {
    match argument {
        Argument::SpreadElement(spread) => Some(&spread.argument),
        _ => argument.as_expression(),
    }
}

/// The expression an element of a list is or spreads.
fn element<'a>(element: &'a ArrayExpressionElement<'a>) -> Option<&'a Expression<'a>> {
    match element {
        ArrayExpressionElement::SpreadElement(spread) => Some(&spread.argument),
        _ => element.as_expression(),
    }
}

/// The name of a column as it is written: the key's text, or `[…]` of a computed one that is no
/// string.
fn column_name(source: &SourceContext<'_>, property: &ObjectProperty<'_>) -> String {
    if let Some(name) = key_name(&property.key, property.computed)
        .or_else(|| property.key.as_expression().and_then(string_like))
    {
        return name;
    }

    let text = compact(source, property.key.span());

    if property.computed {
        format!("[{text}]")
    } else {
        text
    }
}

/// The text of a node on one line.
fn compact(source: &SourceContext<'_>, span: Span) -> String {
    source
        .text(span)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether an object is the value of one column: it has only the keys of one.
fn is_column_value(object: &ObjectExpression<'_>, value_keys: &[&str]) -> bool {
    !object.properties.is_empty()
        && object.properties.iter().all(|property| match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                key_name(&property.key, property.computed)
                    .is_some_and(|name| value_keys.contains(&name.as_str()))
            }
            ObjectPropertyKind::SpreadProperty(_) => false,
        })
}

/// Whether spreading a value adds no key: `undefined`, `null` or a boolean.
fn spreads_nothing(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::NullLiteral(_) | Expression::BooleanLiteral(_) => true,
        Expression::Identifier(identifier) => identifier.name == "undefined",
        _ => false,
    }
}

/// What a column's value says. An object that is the value of a column, or a relation's, is read
/// before this.
fn direction(expression: &Expression<'_>) -> Direction {
    let when = |written: bool| {
        if written {
            Direction::Written
        } else {
            Direction::No
        }
    };

    if let Some(text) = string_like(expression) {
        return when(is_direction(&text));
    }

    if let Some((_, name)) = property_access(expression) {
        return if is_direction(name) {
            Direction::Written
        } else {
            Direction::Unknown
        };
    }

    match expression {
        Expression::NumericLiteral(literal) => when(is_one(literal.value)),
        Expression::UnaryExpression(unary) => match unary.operator {
            UnaryOperator::UnaryNegation => match unwrap(&unary.argument) {
                Expression::NumericLiteral(literal) => when(is_one(literal.value)),
                _ => Direction::Unknown,
            },
            UnaryOperator::Void => Direction::Unknown,
            _ => Direction::No,
        },
        Expression::ArrayExpression(_)
        | Expression::ArrowFunctionExpression(_)
        | Expression::BigIntLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::ClassExpression(_)
        | Expression::FunctionExpression(_)
        | Expression::NewExpression(_)
        | Expression::NullLiteral(_)
        | Expression::RegExpLiteral(_)
        | Expression::TemplateLiteral(_) => Direction::No,
        _ => Direction::Unknown,
    }
}

/// Whether a text is `ASC` or `DESC` in any case.
fn is_direction(text: &str) -> bool {
    text.eq_ignore_ascii_case("asc") || text.eq_ignore_ascii_case("desc")
}

/// Whether a number is 1, which `TypeORM` reads as ascending and its negation as descending.
fn is_one(value: f64) -> bool {
    (value - 1.0).abs() < f64::EPSILON
}

impl gate_sdk::Rule<crate::Nest> for Rule {
    type Options = Options;

    const NAME: &'static str = "typeorm-read-order";
    const TITLE: &'static str =
        "The order of a database read does not hang on the order of object keys";
    const LANGUAGES: &'static [&'static str] = &["typescript"];

    fn check(&self, run: &mut Run<'_, Options, crate::Nest>) -> gate_sdk::Result<()> {
        run.with_call(|run, shared| {
            let layout = PluginOptions::read(run)?.layout;
            run.options().validate()?;
            let options = run.options();
            let roots = options
                .roots
                .clone()
                .unwrap_or_else(|| vec![layout.source_root.clone()]);
            let context = Context {
                roots: roots
                    .iter()
                    .map(|root| shared.contexts(root))
                    .collect::<gate_sdk::Result<Vec<_>>>()?,
                read_methods: &options.read_methods,
                exports: RefCell::default(),
            };
            let mut seen = BTreeSet::new();
            let mut pending = Vec::new();

            for sources in &context.roots {
                for source in sources.iter() {
                    if seen.insert(source.path.as_str()) {
                        pending.extend(context.check(source));
                    }
                }
            }

            for finding in pending {
                let at = format!("{}:{}", finding.path, finding.line);
                let line = usize::try_from(finding.line).unwrap_or(usize::MAX);

                run.report()
                    .finding(
                        "",
                        Location::line(finding.path, line),
                        finding.case.message(&at),
                    )
                    .help(finding.case.help())
                    .key(finding.key);
            }

            Ok(())
        })
    }
}
