//! The elements a file draws, as JSX or through `createElement`, with their attributes; the texts an
//! attribute's value holds; and the module a component's name comes from.

use gate_typescript::SourceFile;
use gate_typescript::oxc_ast::AstKind;
use gate_typescript::oxc_ast::ast::{
    Argument, ArrowFunctionBody, CallExpression, ChainElement, Expression, IdentifierReference,
    JSXAttribute, JSXAttributeItem, JSXAttributeName, JSXAttributeValue, JSXElementName,
    JSXMemberExpression, JSXMemberExpressionObject, JSXOpeningElement, ObjectPropertyKind,
    Statement, TemplateLiteral, VariableDeclarationKind,
};
use gate_typescript::oxc_span::{GetSpan, Span};
use gate_typescript::oxc_syntax::operator::{BinaryOperator, LogicalOperator};
use gate_typescript::oxc_syntax::symbol::SymbolId;
use gate_typescript::value::unwrap;

use crate::code::line_within;

/// The function that makes an element without JSX.
const CREATE: &str = "createElement";

/// How many `const` bindings a name is followed through.
const ALIASES: usize = 8;

/// One element a file draws.
#[derive(Debug)]
pub struct Element<'a> {
    /// Its name.
    pub tag: Tag<'a>,
    /// Where it starts.
    pub start: u32,
    /// Its attributes, or the properties `createElement` gets, in source order; what is spread is
    /// left out.
    pub attributes: Vec<Attribute<'a>>,
}

/// The name of an element.
#[derive(Debug)]
pub enum Tag<'a> {
    /// An element of the browser: `div`; the names of a choice in `createElement(open ? "a" : "b")`.
    /// At least one.
    Native(Vec<String>),
    /// A component: `Button`, `Dialog.Content`.
    Component {
        /// The name as written.
        name: String,
        /// The name before the first dot, when it is one.
        root: Option<&'a IdentifierReference<'a>>,
    },
}

impl Tag<'_> {
    /// The name as written; the first of a choice.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Native(names) => names.first().map_or("", String::as_str),
            Self::Component { name, .. } => name,
        }
    }
}

/// One attribute of an element.
#[derive(Debug)]
pub struct Attribute<'a> {
    /// Its name.
    pub name: String,
    /// Where it starts.
    pub start: u32,
    /// Its value.
    pub value: Value<'a>,
}

/// The value of an attribute.
#[derive(Clone, Copy, Debug)]
pub enum Value<'a> {
    /// The text of `name="text"` and where it stands.
    Text(&'a str, Span),
    /// An expression.
    Expression(&'a Expression<'a>),
    /// No value, or an element.
    None,
}

/// The elements `file` draws, in source order.
#[must_use]
pub fn elements<'a>(file: &SourceFile<'a>) -> Vec<Element<'a>> {
    let mut found: Vec<Element<'a>> = file
        .semantic()
        .nodes()
        .iter()
        .filter_map(|node| match node.kind() {
            AstKind::JSXOpeningElement(element) => drawn(element),
            AstKind::CallExpression(call) => created(file, call),
            _ => None,
        })
        .collect();
    found.sort_by_key(|element| element.start);
    found
}

/// The element a JSX tag draws; `None` for a name with a namespace.
fn drawn<'a>(element: &'a JSXOpeningElement<'a>) -> Option<Element<'a>> {
    let tag = match &element.name {
        JSXElementName::Identifier(name) => Tag::Native(vec![name.name.as_str().to_owned()]),
        JSXElementName::IdentifierReference(name) => Tag::Component {
            name: name.name.as_str().to_owned(),
            root: Some(name),
        },
        JSXElementName::MemberExpression(member) => {
            let (name, root) = member_tag(member);
            Tag::Component { name, root }
        }
        JSXElementName::NamespacedName(_) | JSXElementName::ThisExpression(_) => return None,
    };
    let attributes = element
        .attributes
        .iter()
        .filter_map(|item| {
            let JSXAttributeItem::Attribute(attribute) = item else {
                return None;
            };
            let JSXAttributeName::Identifier(name) = &attribute.name else {
                return None;
            };
            Some(Attribute {
                name: name.name.as_str().to_owned(),
                start: attribute.span.start,
                value: attribute_value(attribute),
            })
        })
        .collect();

    Some(Element {
        tag,
        start: element.span.start,
        attributes,
    })
}

/// The value of a JSX attribute.
#[must_use]
pub fn attribute_value<'a>(attribute: &'a JSXAttribute<'a>) -> Value<'a> {
    match &attribute.value {
        Some(JSXAttributeValue::StringLiteral(literal)) => {
            Value::Text(literal.value.as_str(), literal.span)
        }
        Some(JSXAttributeValue::ExpressionContainer(container)) => container
            .expression
            .as_expression()
            .map_or(Value::None, Value::Expression),
        _ => Value::None,
    }
}

/// The name of a member tag as written, and what stands before its first dot.
fn member_tag<'a>(
    member: &'a JSXMemberExpression<'a>,
) -> (String, Option<&'a IdentifierReference<'a>>) {
    let (object, root) = match &member.object {
        JSXMemberExpressionObject::IdentifierReference(name) => {
            (name.name.as_str().to_owned(), Some(&**name))
        }
        JSXMemberExpressionObject::MemberExpression(inner) => member_tag(inner),
        JSXMemberExpressionObject::ThisExpression(_) => ("this".to_owned(), None),
    };
    (format!("{object}.{}", member.property.name), root)
}

/// The element `createElement(name, properties)` makes, on any receiver and also imported under
/// another name; `None` for another call and for a name that is computed.
fn created<'a>(file: &SourceFile<'a>, call: &'a CallExpression<'a>) -> Option<Element<'a>> {
    let creates = match unwrap(&call.callee) {
        Expression::Identifier(name) => name.name == CREATE || imported_as_create(file, name),
        Expression::StaticMemberExpression(member) => member.property.name == CREATE,
        _ => false,
    };
    if !creates {
        return None;
    }
    let mut arguments = call.arguments.iter();
    let name = unwrap(arguments.next()?.as_expression()?);
    let names: Vec<String> = texts(Value::Expression(name), Reach::Choice)
        .into_iter()
        .filter(|text| !text.cut && !text.continued)
        .map(|text| text.content)
        .collect();
    let tag = if names.is_empty() {
        Tag::Component {
            name: component_name(name)?,
            root: root(name),
        }
    } else {
        Tag::Native(names)
    };
    let properties = arguments
        .next()
        .and_then(Argument::as_expression)
        .map(unwrap);
    let attributes = match properties {
        Some(Expression::ObjectExpression(object)) => object
            .properties
            .iter()
            .filter_map(|property| {
                let ObjectPropertyKind::ObjectProperty(property) = property else {
                    return None;
                };
                Some(Attribute {
                    name: property.key.static_name()?.into_owned(),
                    start: property.span.start,
                    value: Value::Expression(&property.value),
                })
            })
            .collect(),
        _ => Vec::new(),
    };

    Some(Element {
        tag,
        start: call.span.start,
        attributes,
    })
}

/// Whether `name` is `createElement` imported under another name.
fn imported_as_create(file: &SourceFile<'_>, name: &IdentifierReference<'_>) -> bool {
    symbol_of(file, name).is_some_and(|symbol| {
        matches!(
            file.semantic().symbol_declaration(symbol).kind(),
            AstKind::ImportSpecifier(import) if import.imported.name() == CREATE
        )
    })
}

/// The name of a component in an expression: `Button`, `Dialog.Content`.
fn component_name(expression: &Expression<'_>) -> Option<String> {
    match unwrap(expression) {
        Expression::Identifier(name) => Some(name.name.as_str().to_owned()),
        Expression::StaticMemberExpression(member) => Some(format!(
            "{}.{}",
            component_name(&member.object)?,
            member.property.name
        )),
        _ => None,
    }
}

/// The identifier a chain of members starts with.
fn root<'e, 'a>(expression: &'e Expression<'a>) -> Option<&'e IdentifierReference<'a>> {
    match unwrap(expression) {
        Expression::Identifier(name) => Some(name),
        Expression::StaticMemberExpression(member) => root(&member.object),
        Expression::ComputedMemberExpression(member) => root(&member.object),
        _ => None,
    }
}

/// The module `identifier` comes from: that of its import, default, named or whole, followed through
/// `const` bindings of the name or of a member of it. `None` for a name the file makes itself.
#[must_use]
pub fn module_of(file: &SourceFile<'_>, identifier: &IdentifierReference<'_>) -> Option<String> {
    let semantic = file.semantic();
    let nodes = semantic.nodes();
    let mut symbol = symbol_of(file, identifier)?;

    for _ in 0..ALIASES {
        let node = semantic.symbol_declaration(symbol);
        match node.kind() {
            AstKind::ImportSpecifier(_)
            | AstKind::ImportDefaultSpecifier(_)
            | AstKind::ImportNamespaceSpecifier(_) => {
                return match nodes.parent_kind(node.id()) {
                    AstKind::ImportDeclaration(import) => {
                        Some(import.source.value.as_str().to_owned())
                    }
                    _ => None,
                };
            }
            AstKind::VariableDeclarator(declarator)
                if matches!(
                    nodes.parent_kind(node.id()),
                    AstKind::VariableDeclaration(list) if list.kind == VariableDeclarationKind::Const
                ) =>
            {
                symbol = symbol_of(file, root(declarator.init.as_ref()?)?)?;
            }
            _ => return None,
        }
    }
    None
}

/// The symbol `identifier` names; `None` for a global.
fn symbol_of(file: &SourceFile<'_>, identifier: &IdentifierReference<'_>) -> Option<SymbolId> {
    // References exist only once the semantic model is built.
    let semantic = file.semantic();
    identifier
        .reference_id
        .get()
        .and_then(|reference| semantic.scoping().get_reference(reference).symbol_id())
}

/// One piece of text of an attribute's value.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Text {
    /// The text itself.
    pub content: String,
    /// Where its literal stands.
    pub span: Span,
    /// Whether a computed piece stands right before it, so that its first word may be the end of
    /// another.
    pub cut: bool,
    /// Whether another piece stands right after it, so that its last word may go on.
    pub continued: bool,
}

impl Text {
    /// The words of the text that are whole: without a first one that may be the end of another, and
    /// without a last one that may go on.
    #[must_use]
    pub fn whole(&self) -> Vec<&str> {
        let mut words: Vec<&str> = self.content.split_whitespace().collect();
        if self.continued && !ends_apart(&self.content) {
            words.pop();
        }
        if self.cut && !starts_apart(&self.content) && !words.is_empty() {
            words.remove(0);
        }
        words
    }

    /// The words of the text, each with the one-based line it is on in `file`. The first is left
    /// out when it may be the end of another word.
    #[must_use]
    pub fn words(&self, file: &SourceFile<'_>) -> Vec<(&str, u32)> {
        let mut words = Vec::new();
        let mut at = 0;
        for (index, piece) in self
            .content
            .split_inclusive(char::is_whitespace)
            .enumerate()
        {
            let word = piece.trim_end();
            if !word.is_empty() && (index > 0 || !self.cut) {
                words.push((word, line_within(file, self.span, &self.content, at)));
            }
            at += piece.len();
        }
        words
    }
}

/// Whether `text` starts with white space, which keeps its first word apart from what stands before.
fn starts_apart(text: &str) -> bool {
    text.starts_with(char::is_whitespace)
}

/// Whether `text` ends with white space, which keeps its last word apart from what follows.
fn ends_apart(text: &str) -> bool {
    text.ends_with(char::is_whitespace)
}

/// Whether a tagged template holds CSS and no classes: a declaration has a `:` before white space and
/// ends in `;`, a block starts with `{`, and a class has none of them.
fn holds_css(template: &TemplateLiteral<'_>) -> bool {
    template.quasis.iter().any(|quasi| {
        let text = quasi.value.raw.as_str();
        text.contains([';', '{'])
            || text
                .split(':')
                .skip(1)
                .any(|after| after.starts_with(char::is_whitespace))
    })
}

/// Which texts of an expression count.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reach {
    /// What the expression may be: a string, a template, either side of a choice.
    Choice,
    /// Also the values of an object or a list that is written out where a key takes one of them:
    /// `{ open: "dialog", shut: "group" }[state]`.
    Keyed,
    /// What the expression may be, and what a list of classes is put together from: the arguments of a
    /// call, the elements of a list, the keys of an object, what a function returns.
    Classes,
    /// What the expression may be, and what a call gets: its arguments, the elements of a list and the
    /// values of an object among them.
    Calls,
    /// `Keyed` and `Calls` together, also one inside the other.
    KeyedCalls,
}

/// The texts of `value`, in source order. A condition, a comparison, a computed key and what a
/// variable holds are none.
#[must_use]
pub fn texts(value: Value<'_>, reach: Reach) -> Vec<Text> {
    let mut reader = Reader {
        reach,
        calls: 0,
        texts: Vec::new(),
    };
    match value {
        Value::Text(text, span) => {
            reader.push(text, span, false);
        }
        Value::Expression(expression) => {
            reader.expression(expression, false);
        }
        Value::None => {}
    }
    reader.texts
}

/// Collects the texts of one value. Each method takes whether a piece stands right before what it
/// reads, and answers whether what follows would stand right after it: a text that ends in white
/// space keeps the next one apart, and what is computed may end in anything.
struct Reader {
    reach: Reach,
    /// How many calls stand around what is read.
    calls: usize,
    texts: Vec<Text>,
}

impl Reader {
    fn push(&mut self, text: &str, span: Span, cut: bool) -> bool {
        if text.is_empty() {
            return cut;
        }
        self.texts.push(Text {
            content: text.to_owned(),
            span,
            cut,
            continued: false,
        });
        !ends_apart(text)
    }

    /// Marks the texts from the index `from` on as followed by another piece.
    fn join(&mut self, from: usize) {
        for text in &mut self.texts[from..] {
            text.continued = true;
        }
    }

    fn expression(&mut self, expression: &Expression<'_>, cut: bool) -> bool {
        match unwrap(expression) {
            Expression::StringLiteral(literal) => {
                self.push(literal.value.as_str(), literal.span, cut)
            }
            Expression::TemplateLiteral(template) => self.template(template, cut, false),
            Expression::ConditionalExpression(choice) => {
                let first = self.expression(&choice.consequent, cut);
                self.expression(&choice.alternate, cut) || first
            }
            Expression::LogicalExpression(choice) => {
                let first =
                    choice.operator != LogicalOperator::And && self.expression(&choice.left, cut);
                self.expression(&choice.right, cut) || first
            }
            other => match self.reach {
                Reach::Choice => true,
                Reach::Keyed => self.keyed(other, cut),
                Reach::Classes => self.classes(other, cut),
                Reach::Calls => self.given(other, cut),
                Reach::KeyedCalls => match other {
                    Expression::ComputedMemberExpression(_) => self.keyed(other, cut),
                    _ => self.given(other, cut),
                },
            },
        }
    }

    /// The pieces of a template in their order, those of its substitutions between them. A tag gets the
    /// text as it is written, so that of a `tagged` one keeps its backslashes.
    fn template(&mut self, template: &TemplateLiteral<'_>, cut: bool, tagged: bool) -> bool {
        let mut cut = cut;
        let mut piece = self.texts.len();
        for (index, quasi) in template.quasis.iter().enumerate() {
            let text = quasi
                .value
                .cooked
                .as_ref()
                .filter(|_| !tagged)
                .unwrap_or(&quasi.value.raw)
                .as_str();
            if !text.is_empty() {
                if !starts_apart(text) {
                    self.join(piece);
                }
                piece = self.texts.len();
                cut = self.push(text, quasi.span, cut);
            }
            if let Some(inner) = template.expressions.get(index) {
                self.join(piece);
                piece = self.texts.len();
                cut = self.expression(inner, cut);
            }
        }
        cut
    }

    /// The texts a key in brackets takes one of. It may also take none, so that what follows never
    /// stands apart.
    fn keyed(&mut self, expression: &Expression<'_>, cut: bool) -> bool {
        if let Expression::ComputedMemberExpression(member) = expression {
            self.values(unwrap(&member.object), cut);
        }
        true
    }

    /// The elements of a list and the values of an object that are written out, each as `cut` as the
    /// whole; not what is spread into them.
    fn values(&mut self, expression: &Expression<'_>, cut: bool) {
        match expression {
            Expression::ArrayExpression(list) => {
                for item in &list.elements {
                    if let Some(item) = item.as_expression() {
                        self.expression(item, cut);
                    }
                }
            }
            Expression::ObjectExpression(object) => {
                for property in &object.properties {
                    if let ObjectPropertyKind::ObjectProperty(property) = property {
                        self.expression(&property.value, cut);
                    }
                }
            }
            _ => {}
        }
    }

    /// The texts a call gets. A list or an object counts only inside one.
    fn given(&mut self, expression: &Expression<'_>, cut: bool) -> bool {
        match expression {
            Expression::CallExpression(call) => self.call(call, cut),
            Expression::ChainExpression(chain) => {
                if let ChainElement::CallExpression(call) = &chain.expression {
                    self.call(call, cut);
                }
            }
            other if self.calls > 0 => self.values(other, false),
            _ => {}
        }
        true
    }

    /// The texts of an expression that puts classes together.
    fn classes(&mut self, expression: &Expression<'_>, cut: bool) -> bool {
        match expression {
            Expression::CallExpression(call) => self.call(call, cut),
            Expression::ChainExpression(chain) => {
                if let ChainElement::CallExpression(call) = &chain.expression {
                    self.call(call, cut);
                }
            }
            Expression::ArrayExpression(list) => {
                for (index, item) in list.elements.iter().enumerate() {
                    if let Some(item) = item.as_expression() {
                        self.expression(item, cut && index == 0);
                    }
                }
            }
            Expression::ObjectExpression(object) => {
                for (index, property) in object.properties.iter().enumerate() {
                    if let ObjectPropertyKind::ObjectProperty(property) = property
                        && let Some(key) = property.key.static_name()
                    {
                        self.push(&key, property.key.span(), cut && index == 0);
                    }
                }
            }
            Expression::TaggedTemplateExpression(tagged) if !holds_css(&tagged.quasi) => {
                self.template(&tagged.quasi, cut, true);
            }
            Expression::BinaryExpression(sum) if sum.operator == BinaryOperator::Addition => {
                let left = self.texts.len();
                let cut = self.expression(&sum.left, cut);
                self.join(left);
                return self.expression(&sum.right, cut);
            }
            Expression::ArrowFunctionExpression(function) => match &function.body {
                ArrowFunctionBody::FunctionBody(body) => self.returned(&body.statements),
                body => {
                    if let Some(expression) = body.as_expression() {
                        self.expression(expression, false);
                    }
                }
            },
            Expression::FunctionExpression(function) => {
                if let Some(body) = &function.body {
                    self.returned(&body.statements);
                }
            }
            _ => {}
        }
        true
    }

    /// The arguments of a call, whatever it calls, and what it is called on: the list of
    /// `[…].join(" ")`, the classes of `look("…")()`. A helper puts a space between its arguments, so
    /// only the first can touch what stands before the call; so it is with a list and an object.
    fn call(&mut self, call: &CallExpression<'_>, cut: bool) {
        self.calls += 1;
        match unwrap(&call.callee) {
            Expression::StaticMemberExpression(member) => {
                self.expression(&member.object, cut);
            }
            callee @ Expression::CallExpression(_) => {
                self.expression(callee, cut);
            }
            _ => {}
        }
        for (index, argument) in call.arguments.iter().enumerate() {
            if let Some(argument) = argument.as_expression() {
                self.expression(argument, cut && index == 0);
            }
        }
        self.calls -= 1;
    }

    /// What the statements of a function return, also from a branch.
    fn returned(&mut self, statements: &[Statement<'_>]) {
        for statement in statements {
            match statement {
                Statement::ReturnStatement(statement) => {
                    if let Some(value) = &statement.argument {
                        self.expression(value, false);
                    }
                }
                Statement::BlockStatement(block) => self.returned(&block.body),
                Statement::IfStatement(branch) => {
                    self.returned(std::slice::from_ref(&branch.consequent));
                    if let Some(other) = &branch.alternate {
                        self.returned(std::slice::from_ref(other));
                    }
                }
                Statement::SwitchStatement(choice) => {
                    for case in &choice.cases {
                        self.returned(&case.consequent);
                    }
                }
                _ => {}
            }
        }
    }
}
