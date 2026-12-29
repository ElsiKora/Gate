//! Prettier's document printer, for the generators that write TypeScript as Prettier formats it.
//!
//! Prettier turns a file into a document of groups, indents and possible line breaks, and prints it
//! by breaking the groups that do not fit the print width. This is that algorithm, limited to the
//! kinds of node the generated files need. A [`Doc`] is built from the inside out, so whether a node
//! holds a break that is always taken is known when the node is made; Prettier finds the same in a
//! pass of its own before it prints.

use std::rc::Rc;

use rustc_hash::FxHashSet;

/// A node of a document, shared where several layouts hold the same content.
pub type Doc = Rc<Node>;

/// The group a [`indent_if_broken`] node follows; unique in its document.
pub type GroupId = usize;

/// A node and whether it holds a line break that is always taken.
#[derive(Debug)]
pub struct Node {
    kind: Kind,
    broken: bool,
}

#[derive(Debug)]
enum Kind {
    Text(String),
    Concat(Vec<Doc>),
    Indent(Doc),
    /// A possible line break: a space or nothing when its group stays on one line.
    Line {
        space: bool,
    },
    HardLine,
    Group(Doc, Option<GroupId>),
    /// Layouts of the same content, tried in order.
    Choice(Vec<Doc>),
    /// A text printed only where the group around it is broken.
    IfBroken(&'static str),
    IndentIfBroken(Doc, GroupId),
}

/// Whether the lines of a node are broken or stay on one line.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Mode {
    Flat,
    Broken,
}

fn node(kind: Kind, broken: bool) -> Doc {
    Rc::new(Node { kind, broken })
}

/// A text without a line break.
pub fn text(text: impl Into<String>) -> Doc {
    node(Kind::Text(text.into()), false)
}

/// The nodes one after another.
pub fn concat(parts: Vec<Doc>) -> Doc {
    let broken = parts.iter().any(|part| part.broken);
    node(Kind::Concat(parts), broken)
}

/// `contents`, one level deeper after each of its line breaks.
pub fn indent(contents: Doc) -> Doc {
    let broken = contents.broken;
    node(Kind::Indent(contents), broken)
}

/// A line break, or a space where the group stays on one line.
pub fn line() -> Doc {
    node(Kind::Line { space: true }, false)
}

/// A line break, or nothing where the group stays on one line.
pub fn softline() -> Doc {
    node(Kind::Line { space: false }, false)
}

/// A line break that is always taken, and breaks every group around it.
pub fn hardline() -> Doc {
    node(Kind::HardLine, true)
}

/// Nothing, in groups that are always broken.
pub fn break_parent() -> Doc {
    node(Kind::Concat(Vec::new()), true)
}

/// Contents that stay on one line when they fit, and break every line of their own when not.
pub fn group(contents: Doc) -> Doc {
    let broken = contents.broken;
    node(Kind::Group(contents, None), broken)
}

/// A group whose lines are always broken.
pub fn broken_group(contents: Doc) -> Doc {
    node(Kind::Group(contents, None), true)
}

/// A group an [`indent_if_broken`] node follows.
pub fn group_with_id(contents: Doc, id: GroupId) -> Doc {
    let broken = contents.broken;
    node(Kind::Group(contents, Some(id)), broken)
}

/// The first of `layouts` whose first line fits, or the last. A break inside a layout does not break
/// the groups around the choice; put [`break_parent`] beside it for that.
pub fn choice(layouts: Vec<Doc>) -> Doc {
    node(Kind::Choice(layouts), false)
}

/// `text` where the group around it is broken, and nothing where it is not.
pub fn if_broken(text: &'static str) -> Doc {
    node(Kind::IfBroken(text), false)
}

/// `contents`, one level deeper when the group `id`, printed before it, was broken.
pub fn indent_if_broken(contents: Doc, id: GroupId) -> Doc {
    let broken = contents.broken;
    node(Kind::IndentIfBroken(contents, id), broken)
}

/// `docs` with `separator` between each two.
pub fn join(separator: &Doc, docs: Vec<Doc>) -> Doc {
    let mut parts = Vec::with_capacity(docs.len() * 2);

    for (index, doc) in docs.into_iter().enumerate() {
        if index > 0 {
            parts.push(Rc::clone(separator));
        }
        parts.push(doc);
    }

    concat(parts)
}

/// Whether `doc` holds a line break that is always taken.
pub fn is_broken(doc: &Doc) -> bool {
    doc.broken
}

/// What is left to print: a node, its indent level and its mode.
#[derive(Clone, Copy)]
struct Command<'d> {
    indent: usize,
    mode: Mode,
    doc: &'d Node,
}

/// Prints `doc` as Prettier does with `printWidth` `width` and `tabWidth` `tab`, in spaces and LF.
/// Texts are ASCII, so a byte is a column.
pub fn print(doc: &Doc, width: usize, tab: usize) -> String {
    let mut out = String::new();
    let mut position: usize = 0;
    let mut broken_groups: FxHashSet<GroupId> = FxHashSet::default();
    let mut commands = vec![Command {
        indent: 0,
        mode: Mode::Broken,
        doc,
    }];

    while let Some(command) = commands.pop() {
        let Command { indent, mode, doc } = command;
        let with = |doc| Command { indent, mode, doc };

        match &doc.kind {
            Kind::Text(text) => {
                out.push_str(text);
                position += text.len();
            }
            Kind::Concat(parts) => {
                commands.extend(parts.iter().rev().map(|part| with(part)));
            }
            Kind::Indent(contents) => commands.push(Command {
                indent: indent + 1,
                mode,
                doc: contents,
            }),
            Kind::Line { space } if mode == Mode::Flat => {
                if *space {
                    out.push(' ');
                    position += 1;
                }
            }
            Kind::Line { .. } | Kind::HardLine => {
                position = indent * tab;
                out.push('\n');
                out.extend(std::iter::repeat_n(' ', position));
            }
            Kind::Group(contents, id) => {
                let flat = Command {
                    indent,
                    mode: Mode::Flat,
                    doc: contents,
                };
                let stays = !doc.broken
                    && (mode == Mode::Flat || fits(flat, &commands, width.checked_sub(position)));
                if stays {
                    commands.push(flat);
                } else {
                    broken_groups.extend(id);
                    commands.push(Command {
                        mode: Mode::Broken,
                        ..flat
                    });
                }
            }
            Kind::Choice(layouts) => {
                let fitting = layouts
                    .iter()
                    .take(layouts.len().saturating_sub(1))
                    .map(|layout| Command {
                        indent,
                        mode: Mode::Flat,
                        doc: layout,
                    })
                    // On one line already, the first layout is the one that was measured.
                    .find(|layout| {
                        mode == Mode::Flat || fits(*layout, &commands, width.checked_sub(position))
                    });
                commands.extend(fitting.or_else(|| {
                    layouts.last().map(|layout| Command {
                        indent,
                        mode: Mode::Broken,
                        doc: layout,
                    })
                }));
            }
            Kind::IfBroken(text) => {
                if mode == Mode::Broken {
                    out.push_str(text);
                    position += text.len();
                }
            }
            Kind::IndentIfBroken(contents, id) => commands.push(Command {
                indent: indent + usize::from(broken_groups.contains(id)),
                mode,
                doc: contents,
            }),
        }
    }

    out
}

/// Whether `next`, then what `rest` prints after it, reaches a line break within `remaining`
/// columns; `None` is a line that is already too long.
fn fits(next: Command<'_>, rest: &[Command<'_>], remaining: Option<usize>) -> bool {
    let Some(mut remaining) = remaining else {
        return false;
    };
    let mut rest = rest.iter().rev();
    let mut pending_space = false;
    let mut commands: Vec<(Mode, &Node)> = vec![(next.mode, next.doc)];

    loop {
        let Some((mode, doc)) = commands.pop() else {
            match rest.next() {
                Some(command) => commands.push((command.mode, command.doc)),
                None => return true,
            }
            continue;
        };

        let printed = match &doc.kind {
            Kind::Text(text) => text.as_str(),
            Kind::IfBroken(text) if mode == Mode::Broken => *text,
            _ => "",
        };
        if !printed.is_empty() {
            // A space counts once something follows it on its line.
            let used = printed.len() + usize::from(pending_space);
            pending_space = false;
            match remaining.checked_sub(used) {
                Some(left) => remaining = left,
                None => return false,
            }
        }

        match &doc.kind {
            Kind::Text(_) | Kind::IfBroken(_) => {}
            Kind::Concat(parts) => {
                commands.extend(parts.iter().rev().map(|part| (mode, &**part)));
            }
            Kind::Indent(contents) | Kind::IndentIfBroken(contents, _) => {
                commands.push((mode, contents));
            }
            Kind::Group(contents, _) => {
                let mode = if doc.broken { Mode::Broken } else { mode };
                commands.push((mode, contents));
            }
            Kind::Choice(layouts) => {
                let layout = match mode {
                    Mode::Flat => layouts.first(),
                    Mode::Broken => layouts.last(),
                };
                commands.extend(layout.map(|layout| (mode, &**layout)));
            }
            Kind::HardLine => return true,
            Kind::Line { space } => {
                if mode == Mode::Broken {
                    return true;
                }
                pending_space |= space;
            }
        }
    }
}
