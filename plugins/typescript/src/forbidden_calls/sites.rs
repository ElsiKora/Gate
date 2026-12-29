//! The sites of one file where a member is called, or read without being called.

use gate_typescript::SourceFile;
use gate_typescript::oxc_ast::AstKind;
use gate_typescript::oxc_ast::ast::{
    AssignmentTarget, AssignmentTargetMaybeDefault, AssignmentTargetProperty, BindingPattern,
    ChainElement, Expression, JSXMemberExpressionObject, ObjectAssignmentTarget, ObjectPattern,
    PropertyKey, TSTypeName,
};
use gate_typescript::oxc_semantic::AstNodes;
use gate_typescript::oxc_span::{GetSpan, Span};
use gate_typescript::oxc_syntax::node::NodeId;
use gate_typescript::oxc_syntax::operator::UnaryOperator;
use gate_typescript::value::{string_like, unwrap};

/// The members of a function that call it, or bind it for a later call.
const ADAPTERS: [&str; 3] = ["call", "apply", "bind"];

/// One place that calls a member or reads it as a value.
#[derive(Debug)]
pub(super) struct Site {
    /// The last name of the expression the member is taken from; `None` when it has none.
    pub(super) receiver: Option<String>,
    /// The member's name.
    pub(super) member: String,
    /// Whether the member is called; otherwise it is read without being called.
    pub(super) called: bool,
    /// The offset of the member's name.
    pub(super) offset: u32,
}

impl Site {
    /// The aspect that reports the site.
    pub(super) fn aspect(&self) -> &'static str {
        if self.called { "call" } else { "reference" }
    }

    /// `receiver.member`, or `member` when the receiver has no name.
    pub(super) fn name(&self) -> String {
        match &self.receiver {
            Some(receiver) => format!("{receiver}.{}", self.member),
            None => self.member.clone(),
        }
    }
}

/// Every site of `file`, in source order.
pub(super) fn sites(file: &SourceFile<'_>) -> Vec<Site> {
    let nodes = file.semantic().nodes();
    let mut sites = Vec::new();

    for node in nodes.iter() {
        match node.kind() {
            AstKind::ObjectPattern(pattern) => {
                destructured(
                    pattern,
                    pattern_receiver(nodes, node.id()).as_deref(),
                    &mut sites,
                );
            }
            AstKind::ObjectAssignmentTarget(target) => {
                assigned(
                    target,
                    pattern_receiver(nodes, node.id()).as_deref(),
                    &mut sites,
                );
            }
            // `import run = x.query` binds the member to a name, and `<x.query />` hands it to the
            // runtime. Elsewhere a qualified name is a type, and a closing tag repeats its opening.
            AstKind::TSQualifiedName(name)
                if matches!(
                    nodes.parent_kind(node.id()),
                    AstKind::TSImportEqualsDeclaration(_)
                ) =>
            {
                sites.push(Site {
                    receiver: Some(qualifier(&name.left)),
                    member: name.right.name.to_string(),
                    called: false,
                    offset: name.right.span.start,
                });
            }
            AstKind::JSXMemberExpression(tag)
                if matches!(nodes.parent_kind(node.id()), AstKind::JSXOpeningElement(_)) =>
            {
                sites.push(Site {
                    receiver: Some(tag_receiver(&tag.object)),
                    member: tag.property.name.to_string(),
                    called: false,
                    offset: tag.property.span.start,
                });
            }
            kind => {
                let Some((object, member, offset)) = member(kind) else {
                    continue;
                };
                if let Some(called) = usage(nodes, node.id()) {
                    sites.push(Site {
                        receiver: receiver(object),
                        member,
                        called,
                        offset,
                    });
                }
            }
        }
    }

    sites.sort_by_key(|site| site.offset);
    sites
}

/// The object, the name and the name's offset of a member expression, static or by a literal key.
fn member(kind: AstKind<'_>) -> Option<(&Expression<'_>, String, u32)> {
    match kind {
        AstKind::StaticMemberExpression(member) => Some((
            &member.object,
            member.property.name.to_string(),
            member.property.span.start,
        )),
        AstKind::ComputedMemberExpression(member) => Some((
            &member.object,
            string_like(unwrap(&member.expression))?,
            member.expression.span().start,
        )),
        _ => None,
    }
}

/// How the member expression `id` is used: `Some(true)` when it is called, itself or through
/// `call`, `apply` or `bind`; `Some(false)` when its value is read; `None` when it is written,
/// deleted, or read further, as data is. A type names a member without a member expression.
fn usage(nodes: &AstNodes<'_>, id: NodeId) -> Option<bool> {
    let mut child = id;
    // Through what leaves the value as it is.
    let parent = loop {
        let parent = nodes.parent_id(child);
        match nodes.kind(parent) {
            AstKind::ParenthesizedExpression(_)
            | AstKind::ChainExpression(_)
            | AstKind::TSAsExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::TSTypeAssertion(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSInstantiationExpression(_) => child = parent,
            _ => break parent,
        }
    };
    let span = nodes.kind(child).span();
    let kind = nodes.kind(parent);

    let called = match kind {
        AstKind::CallExpression(call) => call.callee.span() == span,
        AstKind::NewExpression(new) => new.callee.span() == span,
        AstKind::TaggedTemplateExpression(tagged) => tagged.tag.span() == span,
        // `@x.query` calls the member with what it decorates.
        AstKind::Decorator(_) => true,
        _ => false,
    };
    if called {
        return Some(true);
    }

    match kind {
        AstKind::StaticMemberExpression(_) => further(nodes, parent, kind),
        AstKind::ComputedMemberExpression(member) if member.object.span() == span => {
            further(nodes, parent, kind)
        }
        AstKind::PrivateFieldExpression(_) => None,
        _ if written(kind, span) => None,
        _ => Some(false),
    }
}

/// How a member is used whose own member `kind`, the node `id`, is taken: as that member is, when it
/// calls or binds the function; otherwise the first member holds data, and not a function.
fn further(nodes: &AstNodes<'_>, id: NodeId, kind: AstKind<'_>) -> Option<bool> {
    let (_, name, _) = member(kind)?;
    if ADAPTERS.contains(&name.as_str()) {
        usage(nodes, id)
    } else {
        None
    }
}

/// Whether `parent` writes or deletes its child at `span` rather than reading it.
fn written(parent: AstKind<'_>, span: Span) -> bool {
    match parent {
        AstKind::AssignmentExpression(assignment) => assignment.left.span() == span,
        AstKind::AssignmentTargetWithDefault(target) => target.binding.span() == span,
        AstKind::AssignmentTargetPropertyProperty(property) => property.binding.span() == span,
        AstKind::ForInStatement(statement) => statement.left.span() == span,
        AstKind::ForOfStatement(statement) => statement.left.span() == span,
        AstKind::UpdateExpression(_)
        | AstKind::ArrayAssignmentTarget(_)
        | AstKind::AssignmentTargetRest(_) => true,
        AstKind::UnaryExpression(unary) => unary.operator == UnaryOperator::Delete,
        _ => false,
    }
}

/// The members a declaration or a parameter takes out of `receiver` by destructuring.
fn destructured(pattern: &ObjectPattern<'_>, receiver: Option<&str>, sites: &mut Vec<Site>) {
    for property in &pattern.properties {
        let value = match &property.value {
            BindingPattern::AssignmentPattern(with_default) => &with_default.left,
            value => value,
        };
        // A pattern in the property's place reads the member further, as data.
        if matches!(value, BindingPattern::BindingIdentifier(_)) {
            taken(&property.key, receiver, sites);
        }
    }
}

/// The members an assignment takes out of `receiver` by destructuring.
fn assigned(target: &ObjectAssignmentTarget<'_>, receiver: Option<&str>, sites: &mut Vec<Site>) {
    for property in &target.properties {
        match property {
            AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(property) => {
                sites.push(Site {
                    receiver: receiver.map(str::to_owned),
                    member: property.binding.name.to_string(),
                    called: false,
                    offset: property.binding.span.start,
                });
            }
            AssignmentTargetProperty::AssignmentTargetPropertyProperty(property) => {
                let further = match &property.binding {
                    AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(with_default) => {
                        matches!(
                            with_default.binding,
                            AssignmentTarget::ArrayAssignmentTarget(_)
                                | AssignmentTarget::ObjectAssignmentTarget(_)
                        )
                    }
                    AssignmentTargetMaybeDefault::ArrayAssignmentTarget(_)
                    | AssignmentTargetMaybeDefault::ObjectAssignmentTarget(_) => true,
                    _ => false,
                };
                if !further {
                    taken(&property.name, receiver, sites);
                }
            }
        }
    }
}

/// Adds the member `key` names, read out of `receiver`; nothing for a key that is not a literal.
fn taken(key: &PropertyKey<'_>, receiver: Option<&str>, sites: &mut Vec<Site>) {
    if let Some(member) = key_name(key) {
        sites.push(Site {
            receiver: receiver.map(str::to_owned),
            member,
            called: false,
            offset: key.span().start,
        });
    }
}

/// The name a pattern's key gives, through the parentheses and assertions of a computed one; `None`
/// for a key that is not a literal.
fn key_name(key: &PropertyKey<'_>) -> Option<String> {
    match key.static_name() {
        Some(name) => Some(name.into_owned()),
        None => string_like(unwrap(key.as_expression()?)),
    }
}

/// The name of what the object pattern `id` takes apart: the value of the declaration or the
/// assignment, or the key that holds the pattern in an outer one. A parameter has none.
fn pattern_receiver(nodes: &AstNodes<'_>, id: NodeId) -> Option<String> {
    let mut parent = nodes.parent_id(id);
    while matches!(
        nodes.kind(parent),
        AstKind::AssignmentPattern(_) | AstKind::AssignmentTargetWithDefault(_)
    ) {
        parent = nodes.parent_id(parent);
    }

    match nodes.kind(parent) {
        AstKind::VariableDeclarator(declarator) => receiver(declarator.init.as_ref()?),
        AstKind::AssignmentExpression(assignment) => receiver(&assignment.right),
        AstKind::BindingProperty(property) => key_name(&property.key),
        AstKind::AssignmentTargetPropertyProperty(property) => key_name(&property.name),
        _ => None,
    }
}

/// The last name of `expression`: of a variable, a member, the function a call calls or the class
/// `new` constructs, through parentheses, assertions, `await` and optional chaining.
fn receiver(expression: &Expression<'_>) -> Option<String> {
    match unwrap(expression) {
        Expression::Identifier(identifier) => Some(identifier.name.to_string()),
        Expression::ThisExpression(_) => Some("this".to_owned()),
        Expression::Super(_) => Some("super".to_owned()),
        Expression::StaticMemberExpression(member) => Some(member.property.name.to_string()),
        Expression::ComputedMemberExpression(member) => string_like(unwrap(&member.expression)),
        Expression::PrivateFieldExpression(member) => Some(member.field.name.to_string()),
        Expression::CallExpression(call) => receiver(&call.callee),
        Expression::NewExpression(new) => receiver(&new.callee),
        Expression::AwaitExpression(awaited) => receiver(&awaited.argument),
        Expression::TSInstantiationExpression(inner) => receiver(&inner.expression),
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::CallExpression(call) => receiver(&call.callee),
            ChainElement::TSNonNullExpression(inner) => receiver(&inner.expression),
            ChainElement::StaticMemberExpression(member) => Some(member.property.name.to_string()),
            ChainElement::ComputedMemberExpression(member) => {
                string_like(unwrap(&member.expression))
            }
            ChainElement::PrivateFieldExpression(member) => Some(member.field.name.to_string()),
        },
        _ => None,
    }
}

/// The last name of what an `import name = ...` takes the member from.
fn qualifier(name: &TSTypeName<'_>) -> String {
    match name {
        TSTypeName::IdentifierReference(identifier) => identifier.name.to_string(),
        TSTypeName::QualifiedName(name) => name.right.name.to_string(),
        TSTypeName::ThisExpression(_) => "this".to_owned(),
    }
}

/// The last name of what a JSX tag takes the member from.
fn tag_receiver(object: &JSXMemberExpressionObject<'_>) -> String {
    match object {
        JSXMemberExpressionObject::IdentifierReference(identifier) => identifier.name.to_string(),
        JSXMemberExpressionObject::MemberExpression(member) => member.property.name.to_string(),
        JSXMemberExpressionObject::ThisExpression(_) => "this".to_owned(),
    }
}
