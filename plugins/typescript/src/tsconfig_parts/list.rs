//! The files a tsconfig names, as the TypeScript compiler lists them before it follows an import.

use std::collections::{BTreeMap, BTreeSet};

use super::config::{Config, Entry, Fault, Reader, Settled, folder_of};
use super::pattern::Pattern;

/// The extensions of TypeScript files, by the groups in which one name shadows another, each group
/// from its first choice to its last.
const TYPESCRIPT: [&[&str]; 3] = [
    &[".ts", ".tsx", ".d.ts"],
    &[".cts", ".d.cts"],
    &[".mts", ".d.mts"],
];

/// [`TYPESCRIPT`] with the JavaScript extensions of each group.
const WITH_JAVASCRIPT: [&[&str]; 3] = [
    &[".ts", ".tsx", ".d.ts", ".js", ".jsx"],
    &[".cts", ".d.cts", ".cjs"],
    &[".mts", ".d.mts", ".mjs"],
];

/// The endings of a declaration file, which are taken off a name whole.
const DECLARATIONS: [&str; 3] = [".d.ts", ".d.cts", ".d.mts"];

/// The files of a tsconfig, as paths of the project.
pub(super) type Files = BTreeSet<String>;

/// The files `config` names among `tracked`, the repository paths of the project's files. An
/// option the chain does not settle is a fault when the list depends on it, and `owner`, the
/// tsconfig that has to set it, is where it is reported.
pub(super) fn files(
    reader: &Reader<'_>,
    config: &Config,
    owner: &str,
    tracked: &BTreeSet<String>,
) -> Result<Files, Fault> {
    let settled = reader.settle(config)?;
    let list = List::new(reader, &settled, &config.path, tracked)?;
    let unsettled = |option: &str, why: &str| Fault {
        site: Some(owner.to_owned()),
        target: owner.to_owned(),
        key: option.to_owned(),
        message: format!("{owner} does not settle {option}, on which its files depend: {why}"),
        help: format!("set {option} in the compilerOptions of {owner}"),
    };

    let javascript = settled.javascript();
    let json = settled.json();
    let files = list.files(javascript.unwrap_or(false), json.unwrap_or(false));
    if javascript.is_none() && list.files(true, json.unwrap_or(false)) != files {
        return Err(unsettled(
            "allowJs",
            "it extends a package, which is not in the tree and may set it",
        ));
    }
    if json.is_none() && list.files(javascript.unwrap_or(false), true) != files {
        return Err(unsettled(
            "resolveJsonModule",
            "its default depends on the version of TypeScript",
        ));
    }
    Ok(files
        .iter()
        .map(|path| reader.paths.in_project(path))
        .collect())
}

/// The patterns of one tsconfig over the tracked files.
struct List<'l> {
    /// The entries of `files`.
    literal: BTreeSet<String>,
    include: Vec<Pattern>,
    /// The patterns of `include` that end in `.json`; only they find a JSON file.
    json: Vec<Pattern>,
    exclude: Vec<Pattern>,
    tracked: &'l BTreeSet<String>,
}

impl<'l> List<'l> {
    /// The list of `settled` for the tsconfig at the repository path `run`; a fault for a pattern
    /// the compiler refuses, or an entry of `files` that is not tracked.
    fn new(
        reader: &Reader<'_>,
        settled: &Settled,
        run: &str,
        tracked: &'l BTreeSet<String>,
    ) -> Result<Self, Fault> {
        for entry in settled.include.iter().flatten() {
            if ends_in_folders(&entry.text) {
                return Err(reader.refused(
                    "include",
                    entry,
                    "which tsc refuses: a pattern cannot end in **",
                    "write **/* for every file below the folder",
                ));
            }
        }
        for (name, entries) in [
            ("files", &settled.files),
            ("include", &settled.include),
            ("exclude", &settled.exclude),
        ] {
            for entry in entries.iter().flatten() {
                if entry.is_absolute() {
                    return Err(reader.refused(
                        name,
                        entry,
                        "an absolute path, which the plugin never reads",
                        "write the path relative to the tsconfig",
                    ));
                }
                if name != "files" && leaves_folders(&entry.text) {
                    return Err(reader.refused(
                        name,
                        entry,
                        "which tsc refuses: .. cannot follow **",
                        "write the path without .. after **",
                    ));
                }
            }
        }

        let mut literal = BTreeSet::new();
        for entry in settled.files.iter().flatten() {
            // A file outside the project is in no list, tracked or not.
            let Some(path) = entry.path(run).filter(|path| reader.paths.holds(path)) else {
                continue;
            };
            if !tracked.contains(&path) {
                return Err(reader.refused(
                    "files",
                    entry,
                    "which is not tracked",
                    "track the file, or remove the entry",
                ));
            }
            literal.insert(path);
        }

        let include = match &settled.include {
            Some(include) => patterns(include.iter(), run),
            None if settled.files.is_some() => Vec::new(),
            None => vec![Pattern::new(&format!("{}/**/*", folder_of(run)))],
        };
        let json = patterns(
            settled
                .include
                .iter()
                .flatten()
                .filter(|entry| is(&entry.text, ".json")),
            run,
        );
        let exclude = match &settled.exclude {
            Some(exclude) => patterns(exclude.iter(), run),
            None => patterns(settled.outputs(), run),
        };
        Ok(Self {
            literal,
            include,
            json,
            exclude,
            tracked,
        })
    }

    /// The files, with those in JavaScript and in JSON when the options let them in.
    fn files(&self, javascript: bool, json: bool) -> BTreeSet<String> {
        let groups = if javascript {
            WITH_JAVASCRIPT
        } else {
            TYPESCRIPT
        };
        // The files each pattern finds that no earlier one does, in the order of the patterns: the
        // order decides which of two files with one name stays.
        let mut found: BTreeMap<usize, Vec<&str>> = BTreeMap::new();
        let mut files = self.literal.clone();
        for path in self.tracked {
            let group = group(path, &groups);
            let data = json && is(path, ".json");
            if group.is_none() && !data {
                continue;
            }
            let names: Vec<&str> = path.split('/').collect();
            if self.exclude.iter().any(|pattern| pattern.excludes(&names)) {
                continue;
            }
            if data {
                if self.json.iter().any(|pattern| pattern.includes(&names)) {
                    files.insert(path.clone());
                }
            } else if let Some(index) = self
                .include
                .iter()
                .position(|pattern| pattern.includes(&names))
            {
                found.entry(index).or_default().push(path);
            }
        }

        let mut kept: BTreeSet<String> = BTreeSet::new();
        for path in found.into_values().flatten() {
            let Some(group) = group(path, &groups) else {
                continue;
            };
            let name = stem(path);
            if shadowed(path, name, group, |other| {
                self.literal.contains(other) || kept.contains(other)
            }) {
                continue;
            }
            // The file takes the place of those that come after it in the group.
            for extension in group.iter().rev() {
                if is(path, extension) {
                    break;
                }
                kept.remove(&format!("{name}{extension}"));
            }
            kept.insert(path.to_owned());
        }
        files.append(&mut kept);
        files
    }
}

/// The patterns `entries` give for the tsconfig at the repository path `run`.
fn patterns<'e>(entries: impl Iterator<Item = &'e Entry>, run: &str) -> Vec<Pattern> {
    entries
        .filter(|entry| !entry.text.is_empty())
        // A pattern that leaves the repository finds nothing in it.
        .filter_map(|entry| entry.path(run))
        .map(|path| Pattern::new(&path))
        .collect()
}

/// Whether a file of the list, as `listed` knows it, comes before `path` in its `group`. A
/// declaration file does not shadow the JavaScript it declares.
fn shadowed(path: &str, name: &str, group: &[&str], listed: impl Fn(&str) -> bool) -> bool {
    for extension in group {
        if is(path, extension) && (*extension != ".ts" || !is(path, ".d.ts")) {
            return false;
        }
        if listed(&format!("{name}{extension}")) {
            if *extension == ".d.ts" && (is(path, ".js") || is(path, ".jsx")) {
                continue;
            }
            return true;
        }
    }
    false
}

/// The group of `groups` that holds the extension of `path`.
fn group<'g>(path: &str, groups: &[&'g [&'g str]; 3]) -> Option<&'g [&'g str]> {
    groups
        .iter()
        .find(|group| group.iter().any(|extension| is(path, extension)))
        .copied()
}

/// Whether `path` ends in `extension`, which starts with its dot.
fn is(path: &str, extension: &str) -> bool {
    path.len() > extension.len() && path.ends_with(extension)
}

/// `path` without its extension.
fn stem(path: &str) -> &str {
    DECLARATIONS
        .iter()
        .find_map(|extension| path.strip_suffix(extension))
        .or_else(|| path.rsplit_once('.').map(|(name, _)| name))
        .unwrap_or(path)
}

/// Whether the pattern ends in `**`, as the compiler tests it.
fn ends_in_folders(pattern: &str) -> bool {
    let pattern = pattern.strip_suffix('/').unwrap_or(pattern);
    pattern == "**" || pattern.ends_with("/**")
}

/// Whether the pattern has a `..` after a `**`, as the compiler tests it.
fn leaves_folders(pattern: &str) -> bool {
    let folders = if pattern.starts_with("**/") {
        Some(0)
    } else {
        pattern.find("/**/")
    };
    let parent = if pattern.ends_with("/..") {
        Some(pattern.len())
    } else {
        pattern.rfind("/../")
    };
    matches!((folders, parent), (Some(folders), Some(parent)) if parent > folders)
}
