//! References to the globals of a file: a name no binding in scope shadows, read as a value, bare
//! or as a member of the unshadowed `globalThis`, static or by a string key.

use gate_typescript::SourceFile;
use gate_typescript::owners::unwrap;
use gate_typescript::oxc_ast::AstKind;
use gate_typescript::oxc_ast::ast::{Expression, IdentifierReference};

/// Whether `identifier` reads the global `name`: it has that name, no binding in scope declares
/// it, and it is read as a value, so `typeof name` in a type is no read.
#[must_use]
pub fn is_global(file: &SourceFile<'_>, identifier: &IdentifierReference<'_>, name: &str) -> bool {
    identifier.name == name
        && identifier.reference_id.get().is_some_and(|reference| {
            let reference = file.semantic().scoping().get_reference(reference);

            reference.symbol_id().is_none() && reference.is_value()
        })
}

/// Whether `object`, looked through parentheses, assertions and `!`, is the global `globalThis`.
#[must_use]
pub fn is_global_this(file: &SourceFile<'_>, object: &Expression<'_>) -> bool {
    matches!(unwrap(object), Expression::Identifier(object) if is_global(file, object, "globalThis"))
}

/// The start of a reference to the global `name` at the node `kind`: the bare name, or the
/// member `name` of the global `globalThis`, static or by a string key. Every other node is none.
#[must_use]
pub fn reference_start(file: &SourceFile<'_>, kind: AstKind<'_>, name: &str) -> Option<u32> {
    match kind {
        AstKind::IdentifierReference(identifier) if is_global(file, identifier, name) => {
            Some(identifier.span.start)
        }
        AstKind::StaticMemberExpression(member)
            if member.property.name == name && is_global_this(file, &member.object) =>
        {
            Some(member.span.start)
        }
        AstKind::ComputedMemberExpression(member)
            if matches!(unwrap(&member.expression), Expression::StringLiteral(key) if key.value == name)
                && is_global_this(file, &member.object) =>
        {
            Some(member.span.start)
        }
        _ => None,
    }
}

/// Whether `expression`, looked through parentheses, assertions and `!`, is the global `name`:
/// the bare name, or the member `name` of the global `globalThis`, static or by a string key.
#[must_use]
pub fn is_global_value(file: &SourceFile<'_>, expression: &Expression<'_>, name: &str) -> bool {
    match unwrap(expression) {
        Expression::Identifier(identifier) => is_global(file, identifier, name),
        Expression::StaticMemberExpression(member) => {
            member.property.name == name && is_global_this(file, &member.object)
        }
        Expression::ComputedMemberExpression(member) => {
            matches!(unwrap(&member.expression), Expression::StringLiteral(key) if key.value == name)
                && is_global_this(file, &member.object)
        }
        _ => false,
    }
}
