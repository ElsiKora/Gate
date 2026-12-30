//! What several trees of names have in common: the files of folders, the keys of JSON files, the
//! properties of stylesheets. Each thing that differs is one [`Difference`], whatever lies below it
//! and however many sides lack it.

use std::collections::{BTreeMap, BTreeSet};

/// A name and the names below it.
#[derive(Debug, Default)]
pub(crate) struct Node {
    /// It holds others, perhaps none: a folder, a JSON object.
    group: bool,
    below: BTreeMap<String, Node>,
}

impl Node {
    /// Adds `path`, whose parts `separator` joins; `group` when it holds others and has none.
    pub(crate) fn insert(&mut self, path: &str, separator: char, group: bool) {
        let mut node = self;
        for part in path.split(separator) {
            node.group = true;
            node = node.below.entry(part.to_owned()).or_default();
        }
        node.group |= group;
    }
}

/// How the sides differ.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    /// One side has it and the other lacks it; `group` when it holds others.
    Missing { group: bool },
    /// One side has a group there and the other a single thing.
    Form,
}

/// One thing that differs.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Difference {
    pub(crate) path: String,
    pub(crate) kind: Kind,
    /// The sides that have it, or that have the group; at least one, ascending.
    pub(crate) have: Vec<usize>,
    /// The sides that lack it, or that have the single thing; at least one, ascending.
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
        let mut groups = Vec::new();
        let mut singles = Vec::new();
        for (side, node) in sides {
            match node.below.get(part) {
                None => lack.push(*side),
                Some(node) if node.group => groups.push((*side, node)),
                Some(_) => singles.push(*side),
            }
        }
        let with_group: Vec<usize> = groups.iter().map(|(side, _)| *side).collect();
        if !lack.is_empty() {
            let mut have: Vec<usize> = with_group.iter().chain(&singles).copied().collect();
            have.sort_unstable();
            differences.push(Difference {
                path: path.clone(),
                kind: Kind::Missing {
                    group: singles.is_empty(),
                },
                have,
                lack,
            });
        }
        if !groups.is_empty() && !singles.is_empty() {
            differences.push(Difference {
                path: path.clone(),
                kind: Kind::Form,
                have: with_group,
                lack: singles,
            });
        }
        below(&groups, separator, Some(&path), differences);
    }
}

#[cfg(test)]
mod tests {
    use super::{Difference, Kind, Node, compare};

    /// What differs between the sides, each a list of paths; a path that ends in `/` is a group.
    fn differences(sides: &[&[&str]]) -> Vec<Difference> {
        let nodes: Vec<Node> = sides
            .iter()
            .map(|paths| {
                let mut node = Node::default();
                for path in *paths {
                    node.insert(path.trim_end_matches('/'), '/', path.ends_with('/'));
                }
                node
            })
            .collect();
        let sides: Vec<(usize, &Node)> = nodes.iter().enumerate().collect();
        compare(&sides, '/')
    }

    fn missing(path: &str, group: bool, have: &[usize], lack: &[usize]) -> Difference {
        Difference {
            path: path.to_owned(),
            kind: Kind::Missing { group },
            have: have.to_vec(),
            lack: lack.to_vec(),
        }
    }

    #[test]
    fn a_missing_group_is_one_difference_and_what_it_holds_is_compared_among_those_that_have_it() {
        assert_eq!(
            differences(&[&["a/x", "a/y", "b"], &["a/x", "b"], &["b"]]),
            [
                missing("a", true, &[0, 1], &[2]),
                missing("a/y", false, &[0], &[1]),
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
                Difference {
                    path: "a".to_owned(),
                    kind: Kind::Form,
                    have: vec![0, 2],
                    lack: vec![1],
                },
                missing("a/x", false, &[0], &[2]),
            ]
        );
    }
}
