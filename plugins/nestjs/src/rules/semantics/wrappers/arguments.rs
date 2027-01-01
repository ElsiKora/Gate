//! The values a message factory call is given that are not static: that the source does not name.
//!
//! Static is a literal, an enum member, a class, and an object or array literal, a conditional or a
//! `Object.freeze` of static values, each also when constants, imports and re-exports lead to it.
//! Everything else is not: a parameter, a `let`, a call, a property of `this`, a template with a
//! substitution, and whatever [`Provenance`] cannot follow.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gate_sdk::Result;
use gate_typescript::oxc_ast::ast::{
    Argument, ArrayExpression, ArrayExpressionElement, Expression, ObjectExpression,
    ObjectProperty, ObjectPropertyKind,
};
use gate_typescript::oxc_span::GetSpan;
use gate_typescript::oxc_syntax::operator::UnaryOperator;
use gate_typescript::value::unwrap;
use gate_typescript::{SourceFile, TypeScript};

use super::exception::{Message, field, frozen};
use super::packages::Packages;
use super::provenance::{Declared, Provenance, Resolution, Value};
use crate::canonical::{print_expression, print_key};

/// How deep values are read into each other, through literals, conditionals and constants
/// together. A deeper value is not static. With [`STEPS`] this bounds the stack, whatever the
/// source holds.
const DEPTH: usize = 128;

/// How many bindings and exports one name is followed through; a name that needs more is not
/// static.
const STEPS: usize = 64;

/// A value of a file, by its path, start and end, and the properties read from it.
type Key = (String, u32, u32, Vec<String>);

/// Judges the arguments of message factory calls, each call once in a run.
pub struct Arguments<'t, 'a> {
    provenance: Provenance<'t, 'a>,
    /// The calls judged, by file and start.
    judged: RefCell<HashSet<(String, u32)>>,
    /// Whether each value reached through a name is static.
    known: RefCell<HashMap<Key, bool>>,
}

/// What a finding calls a value: itself, and what stands before the name of a part of it.
struct Place {
    own: String,
    prefix: String,
}

/// Where the reading of a value stands.
#[derive(Default)]
struct Path {
    /// How deep the value is.
    depth: usize,
    /// The values reached through names that are being read on the way to it.
    active: Vec<Key>,
    /// Whether [`DEPTH`] or [`STEPS`] ended the reading of a value reached through a name. All the
    /// values being read are then not static, and nothing more of them is read. They may be static
    /// when they are asked for from less deep, so this answer is not remembered.
    cut: bool,
}

impl Path {
    /// Whether nothing deeper is read, because this value or one before it is too deep.
    fn ends(&mut self) -> bool {
        if self.depth >= DEPTH && !self.active.is_empty() {
            self.cut = true;
        }

        self.cut || self.depth >= DEPTH
    }
}

impl Place {
    /// The argument at `index`. The parts of the first one go by their keys alone.
    fn argument(index: usize) -> Self {
        let own = format!("argument {}", index + 1);
        let prefix = if index == 0 {
            String::new()
        } else {
            format!("{own}.")
        };

        Self { own, prefix }
    }

    fn part(own: String) -> Self {
        let prefix = format!("{own}.");

        Self { own, prefix }
    }

    /// The property `property` of an object literal in this place.
    fn property(&self, file: &SourceFile<'_>, property: &ObjectProperty<'_>) -> Self {
        let key = print_key(file.source(), &property.key, property.computed);
        let prefix = if property.computed {
            self.prefix.strip_suffix('.').unwrap_or_default()
        } else {
            self.prefix.as_str()
        };

        Self::part(format!("{prefix}{key}"))
    }

    /// The element at `index` of an array literal in this place.
    fn element(&self, index: usize) -> Self {
        Self::part(format!("{}[{index}]", self.own))
    }
}

impl<'t, 'a> Arguments<'t, 'a> {
    pub fn new(typescript: &'t TypeScript<'a>, packages: &'t Packages, source_root: &str) -> Self {
        Self {
            provenance: Provenance::naming(typescript, packages, source_root, STEPS),
            judged: RefCell::new(HashSet::new()),
            known: RefCell::new(HashMap::new()),
        }
    }

    /// The names of the values of `message` that are not static, in source order; none when the
    /// call was judged before.
    pub fn dynamic(&self, message: &Message<'a>) -> Result<Vec<String>> {
        let Message { file, call } = message;
        let call = *call;

        if !self
            .judged
            .borrow_mut()
            .insert((file.path().to_owned(), call.span.start))
        {
            return Ok(Vec::new());
        }

        let mut path = Path::default();
        let mut names = Vec::new();

        for (index, argument) in call.arguments.iter().enumerate() {
            match argument {
                Argument::SpreadElement(spread) => {
                    names.extend(self.spread(file, &spread.argument, &mut path)?);
                }
                argument => {
                    let place = Place::argument(index);

                    match argument.as_expression() {
                        Some(value) => {
                            names.extend(self.value(file, value, &place, &mut path)?);
                        }
                        None => names.push(place.own),
                    }
                }
            }
        }

        // A computed key and its value have one name.
        names.dedup();
        Ok(names)
    }

    /// The names of what is not static in `expression`, which stands at `place`.
    fn value(
        &self,
        file: &Rc<SourceFile<'a>>,
        expression: &'a Expression<'a>,
        place: &Place,
        path: &mut Path,
    ) -> Result<Vec<String>> {
        if path.ends() {
            return Ok(vec![place.own.clone()]);
        }

        path.depth += 1;
        let names = self.parts(file, unwrap(expression), place, path);
        path.depth -= 1;
        names
    }

    fn parts(
        &self,
        file: &Rc<SourceFile<'a>>,
        value: &'a Expression<'a>,
        place: &Place,
        path: &mut Path,
    ) -> Result<Vec<String>> {
        let is_static = match value {
            Expression::ObjectExpression(literal) => {
                return self.object(file, literal, place, path);
            }
            Expression::ArrayExpression(literal) => return self.array(file, literal, place, path),
            Expression::CallExpression(call) => match frozen(file, call) {
                Some(argument) => return self.value(file, argument, place, path),
                None => false,
            },
            // Either result is written in the source, so the set of messages is closed.
            Expression::ConditionalExpression(choice) => {
                self.is_static(file, &choice.consequent, path)?
                    && self.is_static(file, &choice.alternate, path)?
            }
            Expression::LogicalExpression(choice) => {
                self.is_static(file, &choice.left, path)?
                    && self.is_static(file, &choice.right, path)?
            }
            Expression::Identifier(_)
            | Expression::StaticMemberExpression(_)
            | Expression::ComputedMemberExpression(_)
            | Expression::PrivateFieldExpression(_)
            | Expression::ChainExpression(_) => {
                is_undefined(file, value) || self.follow(file, value, &[], path)?
            }
            value => is_literal(value),
        };

        Ok(if is_static {
            Vec::new()
        } else {
            vec![place.own.clone()]
        })
    }

    /// Whether `expression` is static as a whole.
    fn is_static(
        &self,
        file: &Rc<SourceFile<'a>>,
        expression: &'a Expression<'a>,
        path: &mut Path,
    ) -> Result<bool> {
        let whole = Place::part(String::new());

        Ok(self.value(file, expression, &whole, path)?.is_empty())
    }

    /// The name of a spread of `expression` when it is not static.
    fn spread(
        &self,
        file: &Rc<SourceFile<'a>>,
        expression: &'a Expression<'a>,
        path: &mut Path,
    ) -> Result<Option<String>> {
        Ok((!self.is_static(file, expression, path)?)
            .then(|| format!("...{}", print_expression(file.source(), expression))))
    }

    fn object(
        &self,
        file: &Rc<SourceFile<'a>>,
        literal: &'a ObjectExpression<'a>,
        place: &Place,
        path: &mut Path,
    ) -> Result<Vec<String>> {
        let mut names = Vec::new();

        for property in &literal.properties {
            match property {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    names.extend(self.spread(file, &spread.argument, path)?);
                }
                ObjectPropertyKind::ObjectProperty(property) => {
                    let place = place.property(file, property);

                    if property.computed
                        && let Some(key) = property.key.as_expression()
                        && !self.is_static(file, key, path)?
                    {
                        names.push(place.own.clone());
                    }

                    // The value of a method or an accessor is a function, which is not static.
                    names.extend(self.value(file, &property.value, &place, path)?);
                }
            }
        }

        Ok(names)
    }

    fn array(
        &self,
        file: &Rc<SourceFile<'a>>,
        literal: &'a ArrayExpression<'a>,
        place: &Place,
        path: &mut Path,
    ) -> Result<Vec<String>> {
        let mut names = Vec::new();

        for (index, element) in literal.elements.iter().enumerate() {
            match element {
                ArrayExpressionElement::SpreadElement(spread) => {
                    names.extend(self.spread(file, &spread.argument, path)?);
                }
                ArrayExpressionElement::Elision(_) => {}
                element => {
                    let place = place.element(index);

                    match element.as_expression() {
                        Some(value) => names.extend(self.value(file, value, &place, path)?),
                        None => names.push(place.own),
                    }
                }
            }
        }

        Ok(names)
    }

    /// Whether what `expression` leads to, read through `properties`, is static.
    fn follow(
        &self,
        file: &Rc<SourceFile<'a>>,
        expression: &'a Expression<'a>,
        properties: &[String],
        path: &mut Path,
    ) -> Result<bool> {
        Ok(
            match self.provenance.reference(file, expression, properties)? {
                Resolution::Found(Value::Expression {
                    file: found,
                    expression: value,
                    properties: remaining,
                    ..
                }) => self.found(&found, value, remaining, path)?,
                Resolution::Found(Value::Package { .. }) => true,
                // `Name` or `Name.MEMBER`: a class or an enum, as far as the rule can tell.
                Resolution::Found(Value::Closed {
                    properties: remaining,
                }) => remaining.len() <= 1,
                Resolution::Found(Value::Declared {
                    kind,
                    properties: remaining,
                    ..
                }) => match kind {
                    Declared::Class => remaining.is_empty(),
                    Declared::Enum => remaining.len() == 1,
                },
                Resolution::Unresolved | Resolution::Missing => {
                    path.cut |= self.provenance.is_cut() && !path.active.is_empty();
                    false
                }
            },
        )
    }

    /// Whether `value` of `file`, which a name leads to, is static when read through `properties`.
    /// Each is read once in a run, and a value that leads back to itself is not static.
    fn found(
        &self,
        file: &Rc<SourceFile<'a>>,
        value: &'a Expression<'a>,
        properties: Vec<String>,
        path: &mut Path,
    ) -> Result<bool> {
        let span = value.span();
        let key = (file.path().to_owned(), span.start, span.end, properties);

        if let Some(known) = self.known.borrow().get(&key) {
            return Ok(*known);
        }

        // Properties can grow on the way round a cycle, so that no value repeats: the depth ends it.
        if path.active.contains(&key) || path.ends() {
            return Ok(false);
        }

        path.active.push(key.clone());
        path.depth += 1;
        let is_static = self.read(file, value, &key.3, path);
        path.depth -= 1;
        path.active.pop();
        let is_static = is_static?;

        if !path.cut {
            self.known.borrow_mut().insert(key, is_static);
        }

        // The next value of the call is read anew.
        if path.active.is_empty() {
            path.cut = false;
        }

        Ok(is_static)
    }

    fn read(
        &self,
        file: &Rc<SourceFile<'a>>,
        value: &'a Expression<'a>,
        properties: &[String],
        path: &mut Path,
    ) -> Result<bool> {
        let Some((property, remaining)) = properties.split_first() else {
            return self.is_static(file, value, path);
        };
        // Constants are read whether or not they are frozen.
        let literal = match value {
            Expression::CallExpression(call) => frozen(file, call).map(unwrap),
            value => Some(value),
        };
        let Some(Expression::ObjectExpression(literal)) = literal else {
            return Ok(false);
        };

        match field(literal, property) {
            Some(value) if remaining.is_empty() => self.is_static(file, value, path),
            Some(value) => self.follow(file, value, remaining, path),
            None => Ok(false),
        }
    }
}

/// Whether a value is the global `undefined`, which no local binding shadows.
fn is_undefined(file: &SourceFile<'_>, value: &Expression<'_>) -> bool {
    matches!(
        value,
        Expression::Identifier(identifier)
            if identifier.name == "undefined" && Provenance::symbol(file, identifier).is_none()
    )
}

/// Whether a value is a literal, a number with a sign, a template without a substitution or a class.
fn is_literal(value: &Expression<'_>) -> bool {
    match value {
        Expression::StringLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_)
        | Expression::BigIntLiteral(_)
        | Expression::RegExpLiteral(_)
        | Expression::ClassExpression(_) => true,
        Expression::TemplateLiteral(template) => template.expressions.is_empty(),
        Expression::UnaryExpression(unary) => {
            matches!(
                unary.operator,
                UnaryOperator::UnaryPlus | UnaryOperator::UnaryNegation
            ) && matches!(
                unwrap(&unary.argument),
                Expression::NumericLiteral(_) | Expression::BigIntLiteral(_)
            )
        }
        _ => false,
    }
}
