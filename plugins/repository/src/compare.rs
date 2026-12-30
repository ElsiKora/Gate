//! What several trees of names have in common: the files of folders, the keys of JSON files, the
//! properties of stylesheets. Each thing that differs is one [`Difference`], whatever lies below it
//! and however many sides lack it.

use std::collections::{BTreeMap, BTreeSet};

/// Whether something is there, and whether it counts.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Presence {
    #[default]
    Absent,
    /// It is there and may differ: it makes no difference by itself, but nobody says it is missing.
    Silent,
    /// It is there and is compared.
    Counted,
}

/// What stands at a path.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Shape {
    /// A file, a value.
    Single,
    /// What holds others, perhaps none: a folder, a JSON object.
    Group,
}

/// What stands at one path of a side. A JSON file with the keys `nav` and `nav.home` has both a value
/// and a group at `nav`.
#[derive(Debug, Default)]
pub(crate) struct Node {
    single: Presence,
    group: Presence,
    below: BTreeMap<String, Node>,
}

impl Node {
    /// Adds what stands at `path`, whose parts `separator` joins; what is above it is a group.
    pub(crate) fn insert(&mut self, path: &str, separator: char, shape: Shape, presence: Presence) {
        let mut node = self;
        for part in path.split(separator) {
            node.group = node.group.max(presence);
            node = node.below.entry(part.to_owned()).or_default();
        }
        let fact = match shape {
            Shape::Single => &mut node.single,
            Shape::Group => &mut node.group,
        };
        *fact = (*fact).max(presence);
    }

    /// Whether anything is there, and whether any of it counts.
    fn presence(&self) -> Presence {
        self.single.max(self.group)
    }
}

/// How the sides differ at a path.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    /// Some have it and others have nothing there; `group` when all that have it have a group.
    Missing { group: bool },
    /// Some have a group there and the others a single thing.
    Form,
    /// All have something there, and some lack the single thing.
    Single,
    /// All have something there, and some lack the group.
    Group,
}

/// One thing that differs.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Difference {
    pub(crate) path: String,
    pub(crate) kind: Kind,
    /// The sides that have it, or for [`Kind::Form`] the group; at least one, ascending.
    pub(crate) have: Vec<usize>,
    /// The sides that lack it, or for [`Kind::Form`] have the single thing; at least one, ascending.
    pub(crate) lack: Vec<usize>,
}

/// What differs between `sides`, each with its index. A thing is compared among the sides that have
/// what holds it.
pub(crate) fn compare(sides: &[(usize, &Node)], separator: char) -> Vec<Difference> {
    let mut differences = Vec::new();
    below(sides, separator, None, &mut differences);
    differences
}

fn below(
    sides: &[(usize, &Node)],
    separator: char,
    parent: Option<&str>,
    differences: &mut Vec<Difference>,
) {
    if sides.len() < 2 {
        return;
    }
    let parts: BTreeSet<&str> = sides
        .iter()
        .flat_map(|(_, node)| node.below.keys())
        .map(String::as_str)
        .collect();
    for part in parts {
        let path = parent.map_or_else(
            || part.to_owned(),
            |parent| format!("{parent}{separator}{part}"),
        );
        let mut lack = Vec::new();
        let mut present: Vec<(usize, &Node)> = Vec::new();
        for (side, node) in sides {
            match node.below.get(part) {
                Some(node) => present.push((*side, node)),
                None => lack.push(*side),
            }
        }
        let have = those(&present, |node| node.presence() == Presence::Counted);
        if !have.is_empty() && !lack.is_empty() {
            let group = present.iter().all(|(_, node)| {
                node.presence() < Presence::Counted || node.single == Presence::Absent
            });
            differences.push(Difference {
                path: path.clone(),
                kind: Kind::Missing { group },
                have,
                lack,
            });
        }
        at(&present, &path, differences);
        present.retain(|(_, node)| node.group > Presence::Absent);
        below(&present, separator, Some(&path), differences);
    }
}

/// What differs between the sides that all have something at `path`.
fn at(present: &[(usize, &Node)], path: &str, differences: &mut Vec<Difference>) {
    let without_single = those(present, |node| node.single == Presence::Absent);
    let without_group = those(present, |node| node.group == Presence::Absent);
    let mut add = |kind, have: Vec<usize>, lack: Vec<usize>| {
        if !have.is_empty() && !lack.is_empty() {
            differences.push(Difference {
                path: path.to_owned(),
                kind,
                have,
                lack,
            });
        }
    };

    // Each side has one of the two and not both, so what one lacks the other has: one difference.
    if without_single.len() + without_group.len() == present.len() {
        if present
            .iter()
            .any(|(_, node)| node.presence() == Presence::Counted)
        {
            add(Kind::Form, without_single, without_group);
        }
        return;
    }
    let single = those(present, |node| node.single == Presence::Counted);
    let group = those(present, |node| node.group == Presence::Counted);
    add(Kind::Single, single, without_single);
    add(Kind::Group, group, without_group);
}

/// The sides of `present` that `holds`.
fn those(present: &[(usize, &Node)], holds: impl Fn(&Node) -> bool) -> Vec<usize> {
    present
        .iter()
        .filter(|(_, node)| holds(node))
        .map(|(side, _)| *side)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Difference, Kind, Node, Presence, Shape, compare};

    /// What differs between the sides, each a list of paths; a path that ends in `/` is a group, and
    /// one that starts with `?` is silent.
    fn differences(sides: &[&[&str]]) -> Vec<Difference> {
        let nodes: Vec<Node> = sides
            .iter()
            .map(|paths| {
                let mut node = Node::default();
                for path in *paths {
                    let (path, presence) = path
                        .strip_prefix('?')
                        .map_or((*path, Presence::Counted), |path| (path, Presence::Silent));
                    let (path, shape) = path
                        .strip_suffix('/')
                        .map_or((path, Shape::Single), |path| (path, Shape::Group));
                    node.insert(path, '/', shape, presence);
                }
                node
            })
            .collect();
        let sides: Vec<(usize, &Node)> = nodes.iter().enumerate().collect();
        compare(&sides, '/')
    }

    fn difference(path: &str, kind: Kind, have: &[usize], lack: &[usize]) -> Difference {
        Difference {
            path: path.to_owned(),
            kind,
            have: have.to_vec(),
            lack: lack.to_vec(),
        }
    }

    const FILE: Kind = Kind::Missing { group: false };
    const FOLDER: Kind = Kind::Missing { group: true };

    #[test]
    fn a_missing_group_is_one_difference_and_what_it_holds_is_compared_among_those_that_have_it() {
        assert_eq!(
            differences(&[&["a/x", "a/y", "b"], &["a/x", "b"], &["b"]]),
            [
                difference("a", FOLDER, &[0, 1], &[2]),
                difference("a/y", FILE, &[0], &[1]),
            ]
        );
        assert_eq!(differences(&[&["a/x"], &["a/x"]]).len(), 0);
        assert_eq!(differences(&[&["a/x"]]).len(), 0);
    }

    #[test]
    fn a_group_against_a_single_thing_is_a_difference_of_form() {
        assert_eq!(
            differences(&[&["a/x"], &["a"], &["a/"]]),
            [
                difference("a", Kind::Form, &[0, 2], &[1]),
                difference("a/x", FILE, &[0], &[2]),
            ]
        );
    }

    #[test]
    fn a_path_with_a_single_thing_and_a_group_is_compared_for_each() {
        assert_eq!(
            differences(&[&["a", "a/x"], &["a/x"]]),
            [difference("a", Kind::Single, &[0], &[1])]
        );
        assert_eq!(
            differences(&[&["a"], &["a", "a/x"]]),
            [difference("a", Kind::Group, &[1], &[0])]
        );
        assert_eq!(
            differences(&[&["a", "a/x"], &["a"], &["a/x"], &["b"]]),
            [
                difference("a", FILE, &[0, 1, 2], &[3]),
                difference("a", Kind::Single, &[0, 1], &[2]),
                difference("a", Kind::Group, &[0, 2], &[1]),
                difference("b", FILE, &[3], &[0, 1, 2]),
            ]
        );
        assert_eq!(differences(&[&["a", "a/x"], &["a", "a/x"]]).len(), 0);
    }

    #[test]
    fn what_is_silent_is_there_and_makes_no_difference_by_itself() {
        // Both have the folder, though one has only a silent file in it.
        assert_eq!(
            differences(&[&["?a/s", "a/x"], &["?a/t"]]),
            [difference("a/x", FILE, &[0], &[1])]
        );
        // Nothing that counts is missing.
        assert_eq!(differences(&[&["?a/s", "b"], &["b"]]).len(), 0);
        assert_eq!(differences(&[&["?a"], &["a"]]).len(), 0);
        assert_eq!(differences(&[&["?a"], &["?a/x"]]).len(), 0);
        // A value that counts, where the other has only silent keys.
        assert_eq!(
            differences(&[&["?a/x"], &["a"]]),
            [difference("a", Kind::Form, &[0], &[1])]
        );
    }
}
