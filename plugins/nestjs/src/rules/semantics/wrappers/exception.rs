//! Nest exception and plain error constructions, and the message of the message factory that an
//! exception is given.

use std::rc::Rc;

use gate_sdk::Result;
use gate_typescript::SourceFile;
use gate_typescript::oxc_ast::ast::{
    CallExpression, Expression, NewExpression, ObjectExpression, ObjectPropertyKind, PropertyKind,
};
use gate_typescript::oxc_span::GetSpan;
use gate_typescript::value::unwrap;

use super::Config;
use super::provenance::{Provenance, Resolution, Value, static_name};
use super::shape::{call, member};

/// The Nest exception a construction names, through any alias, namespace or re-export: an export
/// of one of the exception packages whose name ends with the exception suffix.
pub fn nest_exception<'a>(
    config: &Config,
    provenance: &Provenance<'_, 'a>,
    file: &Rc<SourceFile<'a>>,
    construction: &'a NewExpression<'a>,
) -> Result<Option<String>> {
    Ok(
        match provenance.reference(file, &construction.callee, &[])? {
            Resolution::Found(Value::Package { module, name })
                if config.options.exception_packages.contains(&module)
                    && name.ends_with(config.options.exception_suffix.as_str()) =>
            {
                Some(name)
            }
            _ => None,
        },
    )
}

/// Whether a construction is of a plain error, a built-in error that no local binding shadows.
pub fn plain_error(
    config: &Config,
    file: &SourceFile<'_>,
    construction: &NewExpression<'_>,
) -> bool {
    matches!(
        unwrap(&construction.callee),
        Expression::Identifier(identifier)
            if config.options.plain_errors.iter().any(|plain| plain == identifier.name.as_str())
                && Provenance::symbol(file, identifier).is_none()
    )
}

/// A message of the message factory: the factory's call and the file it is written in.
pub struct Message<'a> {
    pub file: Rc<SourceFile<'a>>,
    pub call: &'a CallExpression<'a>,
}

/// The message of the message factory that is the first argument of a construction, if it is one.
pub fn factory_message<'a>(
    config: &Config,
    provenance: &Provenance<'_, 'a>,
    file: &Rc<SourceFile<'a>>,
    construction: &'a NewExpression<'a>,
) -> Result<Option<Message<'a>>> {
    match construction
        .arguments
        .first()
        .and_then(|argument| argument.as_expression())
    {
        Some(message) => canonical(config, provenance, file, message, &[], &mut Vec::new()),
        None => Ok(None),
    }
}

/// What a call freezes: the one argument of the built-in `Object.freeze`, which no local binding
/// shadows.
pub fn frozen<'a>(
    file: &SourceFile<'_>,
    invocation: &'a CallExpression<'a>,
) -> Option<&'a Expression<'a>> {
    let (owner, access) = member(unwrap(&invocation.callee))?;
    let built_in = matches!(
        unwrap(owner),
        Expression::Identifier(owner) if owner.name == "Object" && Provenance::symbol(file, owner).is_none()
    );

    match invocation.arguments.as_slice() {
        [argument] if built_in && access.as_deref() == Some("freeze") => argument.as_expression(),
        _ => None,
    }
}

/// The value of the last property of an object literal named `name`; `None` when it has none, when
/// a later spread or computed key may replace it, or when it is a method or an accessor.
pub fn field<'a>(literal: &'a ObjectExpression<'a>, name: &str) -> Option<&'a Expression<'a>> {
    for property in literal.properties.iter().rev() {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return None;
        };

        if static_name(&property.key, property.computed)? == name {
            return (!property.method && property.kind == PropertyKind::Init)
                .then_some(&property.value);
        }
    }

    None
}

/// The call of the message factory that `expression` read through `properties` is, kept directly
/// or as a field of a frozen object literal.
fn canonical<'a>(
    config: &Config,
    provenance: &Provenance<'_, 'a>,
    file: &Rc<SourceFile<'a>>,
    expression: &'a Expression<'a>,
    properties: &[String],
    active: &mut Vec<(String, u32, u32)>,
) -> Result<Option<Message<'a>>> {
    let Resolution::Found(Value::Expression {
        file: found,
        expression: node,
        properties: remaining,
        ..
    }) = provenance.reference(file, expression, properties)?
    else {
        return Ok(None);
    };
    let span = node.span();
    let key = (found.path().to_owned(), span.start, span.end);

    if active.contains(&key) {
        return Ok(None);
    }

    let Some(invocation) = call(node) else {
        return Ok(None);
    };
    active.push(key);
    let result = canonical_call(config, provenance, &found, invocation, &remaining, active);
    active.pop();
    result
}

fn canonical_call<'a>(
    config: &Config,
    provenance: &Provenance<'_, 'a>,
    file: &Rc<SourceFile<'a>>,
    invocation: &'a CallExpression<'a>,
    properties: &[String],
    active: &mut Vec<(String, u32, u32)>,
) -> Result<Option<Message<'a>>> {
    let Some((property, remaining)) = properties.split_first() else {
        let is_factory = matches!(
            provenance.reference(file, &invocation.callee, &[])?,
            Resolution::Found(Value::Package { module, name })
                if module == config.factory_package && name == config.options.message_factory.name
        );

        return Ok(is_factory.then(|| Message {
            file: file.clone(),
            call: invocation,
        }));
    };
    let Some(Expression::ObjectExpression(literal)) = frozen(file, invocation).map(unwrap) else {
        return Ok(None);
    };

    match field(literal, property) {
        Some(value) => canonical(config, provenance, file, value, remaining, active),
        None => Ok(None),
    }
}
