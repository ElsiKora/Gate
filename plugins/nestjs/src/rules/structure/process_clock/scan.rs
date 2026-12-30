//! The scan of the sources against the options: the reads of the process clock, the owners that
//! own none and the classes outside the closed set.

use std::collections::{BTreeMap, HashMap};

use gate_typescript::SourceFile;
use gate_typescript::owners::{Sources, unwrap};
use gate_typescript::oxc_ast::AstKind;
use gate_typescript::oxc_ast::ast::Expression;
use globset::GlobSet;

use super::Options;
use crate::shared::globals;
use crate::shared::report::{Findings, Place};
use crate::shared::roots;

/// The reads of every file that has any, by path, each with its line and its form, in source
/// order.
pub(super) type Reads = BTreeMap<String, Vec<(u32, String)>>;

pub(super) struct Scan<'s, 'a> {
    pub(super) sources: &'s Sources<'a>,
    pub(super) options: &'s Options,
    /// The files the rule does not scan.
    pub(super) exempt: &'s GlobSet,
}

impl Scan<'_, '_> {
    /// The reads of every file that has any and matches no glob of `exempt`, by path.
    pub(super) fn reads(&self) -> Reads {
        let paths: Vec<Vec<&str>> = self
            .options
            .reads
            .iter()
            .map(|read| read.split('.').collect())
            .collect();

        self.sources
            .iter()
            .filter(|source| !self.exempt.is_match(&source.path))
            .map(|source| (source.path.clone(), file_reads(&source.file, &paths)))
            .filter(|(_, reads)| !reads.is_empty())
            .collect()
    }

    /// Reports `unowned-read` at every read of a file below no owner root.
    pub(super) fn unowned_reads(&self, reads: &Reads, findings: &mut Findings) {
        for (path, found) in reads {
            if self.owner_of(path).is_some() {
                continue;
            }

            let mut seen: HashMap<&str, usize> = HashMap::new();

            for (line, form) in found {
                let count = seen.entry(form.as_str()).or_default();
                *count += 1;
                findings.push_keyed(
                    "unowned-read",
                    path.as_str(),
                    Some(*line),
                    format!("{form}#{count}"),
                    format!(
                        "{path} reads the process clock through {form}, but lies under no clock \
                         owner of the nestjs/process-clock policy; take the time from its owner, \
                         or register its root with a class and an accepted decision"
                    ),
                );
            }
        }
    }

    /// Reports `unused-owner` at the line of every owner that owns no file with a read.
    pub(super) fn unused_owners(
        &self,
        reads: &Reads,
        (place, owner_lines): (&Place, &[u32]),
        findings: &mut Findings,
    ) {
        for (index, owner) in self.options.owners.iter().enumerate() {
            if reads.keys().any(|file| self.owner_of(file) == Some(index)) {
                continue;
            }

            findings.push_keyed(
                "unused-owner",
                place,
                owner_lines.get(index).copied(),
                format!("{}#owner", owner.root),
                format!(
                    "the clock owner {} owns no tracked source file that reads the process \
                     clock; remove it",
                    owner.root
                ),
            );
        }
    }

    /// Reports `unknown-class` at the line of every owner for each of its classes outside
    /// `owner-classes`. The owner still owns its root.
    pub(super) fn unknown_classes(
        &self,
        (place, owner_lines): (&Place, &[u32]),
        findings: &mut Findings,
    ) {
        let known = &self.options.owner_classes;

        for (index, owner) in self.options.owners.iter().enumerate() {
            for class in owner.classes.iter().filter(|class| !known.contains(class)) {
                findings.push_keyed(
                    "unknown-class",
                    place,
                    owner_lines.get(index).copied(),
                    format!("{}#{class}", owner.root),
                    format!(
                        "the clock owner {} names the class {class}, which is not one of \
                         `owner-classes` ({})",
                        owner.root,
                        known.join(", ")
                    ),
                );
            }
        }
    }

    /// The owner with the deepest root containing `path`.
    fn owner_of(&self, path: &str) -> Option<usize> {
        roots::deepest(
            path,
            self.options.owners.iter().map(|owner| owner.root.as_str()),
        )
    }
}

/// Why `read` is no dotted path of a global, if it is none: an empty segment, a segment other
/// than an identifier or a last `*`, a first segment `*`, `Date` or `globalThis`.
pub(super) fn check_read(read: &str) -> Result<(), &'static str> {
    let segments: Vec<&str> = read.split('.').collect();
    let last = segments.len() - 1;

    for (index, segment) in segments.iter().enumerate() {
        let identifier = !segment.is_empty()
            && !segment.starts_with(|first: char| first.is_ascii_digit())
            && segment
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || "_$".contains(character));

        if !(identifier || (*segment == "*" && index == last && index > 0)) {
            return Err(
                "is no dotted path of a global: give identifiers separated by `.`, with `*` only \
                 as the last of two or more",
            );
        }
    }

    match segments[0] {
        "Date" => Err("names Date, whose reads are built in"),
        "globalThis" => {
            Err("starts with globalThis; name the global, whose globalThis form counts too")
        }
        _ => Ok(()),
    }
}

/// Every read of a file with its line and its form, in source order: the built-in reads of the
/// global `Date` and the reads of `paths`, at most one per node.
fn file_reads(file: &SourceFile<'_>, paths: &[Vec<&str>]) -> Vec<(u32, String)> {
    let mut reads = Vec::new();

    for node in file.semantic().nodes().iter() {
        let kind = node.kind();
        let found =
            builtin(file, kind).or_else(|| paths.iter().find_map(|path| listed(file, kind, path)));

        if let Some((start, form)) = found {
            reads.push((file.line(start), form));
        }
    }

    reads.sort_by_key(|(line, _)| *line);
    reads
}

/// The start and form of a built-in read at `kind`: the member `now` of the global `Date`, called
/// or not; `new Date` with no argument; a call of the global `Date`, with any arguments.
fn builtin(file: &SourceFile<'_>, kind: AstKind<'_>) -> Option<(u32, String)> {
    let date = |expression: &Expression<'_>| globals::is_global_value(file, expression, "Date");

    match kind {
        AstKind::StaticMemberExpression(member)
            if member.property.name == "now" && date(&member.object) =>
        {
            Some((member.span.start, "Date.now".to_owned()))
        }
        AstKind::ComputedMemberExpression(member)
            if matches!(unwrap(&member.expression), Expression::StringLiteral(key) if key.value == "now")
                && date(&member.object) =>
        {
            Some((member.span.start, "Date.now".to_owned()))
        }
        AstKind::NewExpression(new) if new.arguments.is_empty() && date(&new.callee) => {
            Some((new.span.start, "new Date()".to_owned()))
        }
        AstKind::CallExpression(call) if date(&call.callee) => {
            Some((call.span.start, "Date()".to_owned()))
        }
        _ => None,
    }
}

/// The start and form of a read of the global path `path` at `kind`: the global itself for a path
/// of one segment, else a member, static or by a string key, whose name is the last segment (any
/// name for `*`) of an object that is the path's other segments.
fn listed(file: &SourceFile<'_>, kind: AstKind<'_>, path: &[&str]) -> Option<(u32, String)> {
    let (last, parents) = path.split_last()?;

    if parents.is_empty() {
        return globals::reference_start(file, kind, last).map(|start| (start, (*last).to_owned()));
    }

    let (start, object, name) = match kind {
        AstKind::StaticMemberExpression(member) => (
            member.span.start,
            &member.object,
            member.property.name.to_string(),
        ),
        AstKind::ComputedMemberExpression(member) => match unwrap(&member.expression) {
            Expression::StringLiteral(key) => {
                (member.span.start, &member.object, key.value.to_string())
            }
            _ if *last == "*" => (member.span.start, &member.object, "*".to_owned()),
            _ => return None,
        },
        _ => return None,
    };

    ((*last == "*" || name == *last) && is_path(file, object, parents))
        .then(|| (start, format!("{}.{name}", parents.join("."))))
}

/// Whether `expression` is the global path `path`: the global for one segment, else a member,
/// static or by a string key, of the last segment's name on the path of the others.
fn is_path(file: &SourceFile<'_>, expression: &Expression<'_>, path: &[&str]) -> bool {
    let Some((last, parents)) = path.split_last() else {
        return false;
    };

    if parents.is_empty() {
        return globals::is_global_value(file, expression, last);
    }

    match unwrap(expression) {
        Expression::StaticMemberExpression(member) => {
            member.property.name == *last && is_path(file, &member.object, parents)
        }
        Expression::ComputedMemberExpression(member) => {
            matches!(unwrap(&member.expression), Expression::StringLiteral(key) if key.value == *last)
                && is_path(file, &member.object, parents)
        }
        _ => false,
    }
}
