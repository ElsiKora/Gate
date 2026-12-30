//! `repository/sibling-folders`: folders side by side that stand for the same kind of thing (brands,
//! locales, regions) hold the same set: files, the custom properties of a stylesheet, the keys of a
//! JSON file. What is right is the union of all of them, and each thing that differs is one finding,
//! on the smaller side. A list of required files holds for each folder alone. Without options the rule
//! reads nothing and says nothing.

use std::cell::Cell;

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::serde_json::{self, Value};
use gate_sdk::{Error, Location, Result, Rule, Run, Scope, Tree};
use globset::{GlobMatcher, escape};

use crate::compare::{Difference, Kind, Node, Presence, Shape, compare};
use crate::css::properties;
use crate::found::{Found, kept_folders, report};
use crate::paths::{NAME, Tracked, glob, name_glob, steps, steps_by};

/// How many folders of a side a finding names.
const LISTED: usize = 3;

/// The rule.
#[derive(Debug, Default)]
pub struct SiblingFolders;

/// The options of `repository/sibling-folders`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    default,
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// The sets of folders, each compared for itself.
    pub sets: Vec<Set>,
}

/// Folders that stand for the same kind of thing, and what each of them holds. `folders` and `except`
/// are relative to the repository root, the others to one folder, whose name `<name>` stands for.
/// `*` does not cross `/`, and a glob that matches a folder takes all it holds.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    default,
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Set {
    /// Globs of the folders.
    pub folders: Vec<String>,
    /// Globs of folders that `folders` matches and that are not one of the kind.
    pub except: Vec<String>,
    /// Globs of files: each folder holds at least one file for each.
    pub required: Vec<String>,
    /// Globs of the files whose paths are compared; `**` for all.
    pub files: Vec<String>,
    /// CSS files whose custom properties are compared, by name.
    pub css: Vec<String>,
    /// JSON files whose keys are compared, as dotted paths.
    pub json: Vec<String>,
    /// What may differ: a glob of files, or `<file>#<name>` for a property or a key.
    pub optional: Vec<String>,
}

impl Set {
    /// Refuses a set that says too little to work with, whatever the tree holds.
    fn validate(&self) -> Result<()> {
        if self.folders.is_empty() {
            return Err(Error::config(
                "a set of repository/sibling-folders has no folders; set folders to the folders to compare, such as [\"src/shared/themes/*\"]",
            ));
        }
        let compared = [&self.required, &self.files, &self.css, &self.json];
        if compared.iter().all(|list| list.is_empty()) {
            return Err(Error::config(format!(
                "the set of {} compares nothing; set required, files, css or json",
                self.folders.join(", ")
            )));
        }
        for (option, entries) in [("css", &self.css), ("json", &self.json)] {
            if let Some(entry) = entries
                .iter()
                .find(|entry| entry.contains(['*', '?', '[', '{']))
            {
                return Err(Error::config(format!(
                    "{option} has the glob {entry:?}; name one file of the folder, such as \"theme.{option}\""
                )));
            }
        }
        for entry in &self.required {
            glob("required", entry)?;
        }
        for entry in &self.files {
            glob("files", entry)?;
        }
        for entry in &self.optional {
            Optional::new(entry, NAME)?;
        }
        Ok(())
    }
}

impl Rule for SiblingFolders {
    type Options = Options;

    const NAME: &'static str = "sibling-folders";
    const TITLE: &'static str = "Sibling folders hold the same set";
    const ASPECTS: &'static [&'static str] = &["required", "file", "css", "json", "unmatched"];
    const SCOPE: Scope = Scope::Repository;

    fn check(&self, run: &mut Run<'_, Options>) -> Result<()> {
        if run.options().sets.is_empty() {
            return Ok(());
        }
        let found = check(&run.tree(), &run.options().sets)?;
        report(run.report(), found);
        Ok(())
    }
}

/// One entry of `optional` for one folder.
struct Optional {
    file: GlobMatcher,
    /// The property or key, when the entry names one.
    name: Option<GlobMatcher>,
}

impl Optional {
    /// The entry `written` for the folder named `folder`.
    fn new(written: &str, folder: &str) -> Result<Self> {
        let (file, name) = match written.split_once('#') {
            Some((file, name)) => (file, Some(name_glob("optional", name)?)),
            None => (written, None),
        };
        Ok(Self {
            file: named("optional", file, folder)?,
            name,
        })
    }
}

/// The glob `written`, with the folder's name in place of [`NAME`].
fn named(option: &str, written: &str, folder: &str) -> Result<GlobMatcher> {
    glob(option, &written.replace(NAME, &escape(folder)))
}

/// Whether `glob` matches the file `path` or a folder above it.
fn takes(glob: &GlobMatcher, path: &str) -> bool {
    steps(path).any(|step| glob.is_match(step))
}

/// One folder of a set.
struct Folder<'p> {
    path: &'p str,
    name: &'p str,
    /// Its files, relative to it.
    files: Vec<&'p str>,
    /// The entries of `required`, as this folder reads them.
    required: Vec<(String, GlobMatcher)>,
    optional: Vec<Optional>,
}

impl<'p> Folder<'p> {
    fn new(path: &'p str, set: &Set, paths: &'p [String]) -> Result<Self> {
        let name = path.rsplit_once('/').map_or(path, |(_, name)| name);
        let files = paths
            .iter()
            .filter_map(|file| file.strip_prefix(path)?.strip_prefix('/'))
            .collect();
        let required = set
            .required
            .iter()
            .map(|entry| Ok((entry.replace(NAME, name), named("required", entry, name)?)))
            .collect::<Result<_>>()?;
        let optional = set
            .optional
            .iter()
            .map(|entry| Optional::new(entry, name))
            .collect::<Result<_>>()?;
        Ok(Self {
            path,
            name,
            files,
            required,
            optional,
        })
    }

    fn holds(&self, file: &str) -> bool {
        self.files.binary_search(&file).is_ok()
    }

    /// Whether one of its files is one `glob` takes.
    fn meets(&self, glob: &GlobMatcher) -> bool {
        self.files.iter().any(|file| takes(glob, file))
    }

    /// Whether an entry of `optional` without a name takes `file`.
    fn may_lack(&self, file: &str) -> bool {
        self.optional
            .iter()
            .any(|entry| entry.name.is_none() && takes(&entry.file, file))
    }

    /// Whether an entry of `optional` takes the property or key `name` of `file`, or a key that holds
    /// it; marks each that does in `used`.
    fn may_differ(&self, file: &str, name: &str, form: Form, used: &[Cell<bool>]) -> bool {
        let mut optional = false;
        for (entry, used) in self.optional.iter().zip(used) {
            let Some(glob) = &entry.name else {
                continue;
            };
            let matches = match form {
                Form::Css => glob.is_match(name),
                Form::Json => steps_by(name, form.separator()).any(|step| glob.is_match(step)),
            };
            if matches && takes(&entry.file, file) {
                used.set(true);
                optional = true;
            }
        }
        optional
    }

    /// The finding that the folder has no file for `entry`.
    fn lacks(&self, entry: &str, set: &Set) -> Found {
        let path = self.path;
        Found {
            aspect: "required",
            location: Some(Location::file(path)),
            message: format!(
                "{path} has no {entry}, which every folder of {} must have",
                set.folders.join(", ")
            ),
            target: format!("{path}/{entry}"),
            help: "add the file".to_owned(),
            key: entry.to_owned(),
        }
    }
}

/// A kind of file whose names are compared.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Form {
    Css,
    Json,
}

impl Form {
    fn aspect(self) -> &'static str {
        match self {
            Self::Css => "css",
            Self::Json => "json",
        }
    }

    /// What joins the parts of a name; a property has one part, and no name holds a line break.
    fn separator(self) -> char {
        match self {
            Self::Css => '\n',
            Self::Json => '.',
        }
    }

    /// The names `text`, the contents of `path`, holds: a group is an object without keys.
    fn names(self, path: &str, text: &str) -> Result<Vec<(String, Shape)>> {
        match self {
            Self::Css => Ok(properties(text)
                .into_iter()
                .map(|name| (name.to_owned(), Shape::Single))
                .collect()),
            Self::Json => {
                let value: Value = serde_json::from_str(text).map_err(|error| {
                    Error::new(format!(
                        "{path} is not JSON ({error}); fix the file, whose keys repository/sibling-folders compares"
                    ))
                })?;
                let mut keys = Vec::new();
                leaves(&value, None, &mut keys);
                Ok(keys)
            }
        }
    }
}

/// The dotted paths of what `value` holds, down to what is no object; an object without keys is one
/// itself, a group.
fn leaves(value: &Value, path: Option<&str>, keys: &mut Vec<(String, Shape)>) {
    match (value, path) {
        (Value::Object(object), _) if path.is_none() || !object.is_empty() => {
            for (key, value) in object {
                let key = path.map_or_else(|| key.clone(), |path| format!("{path}.{key}"));
                leaves(value, Some(&key), keys);
            }
        }
        (Value::Object(_), Some(path)) => keys.push((path.to_owned(), Shape::Group)),
        (_, Some(path)) => keys.push((path.to_owned(), Shape::Single)),
        (_, None) => {}
    }
}

fn check(tree: &Tree<'_>, sets: &[Set]) -> Result<Vec<Found>> {
    for set in sets {
        set.validate()?;
    }
    let paths = tree.paths();
    let tracked = Tracked::new(&paths);
    let mut found = Vec::new();
    for set in sets {
        let folders = kept_folders(&set.folders, &set.except, &tracked, &mut found)?
            .into_iter()
            .map(|path| Folder::new(path, set, &paths))
            .collect::<Result<Vec<_>>>()?;
        if !folders.is_empty() {
            check_set(tree, set, &folders, &mut found)?;
        }
    }
    Ok(found)
}

/// The findings of one set, whose `folders` are at least one.
fn check_set(
    tree: &Tree<'_>,
    set: &Set,
    folders: &[Folder<'_>],
    found: &mut Vec<Found>,
) -> Result<()> {
    let used: Vec<Cell<bool>> = set.optional.iter().map(|_| Cell::new(false)).collect();

    for folder in folders {
        for (entry, glob) in &folder.required {
            if !folder.meets(glob) {
                found.push(folder.lacks(entry, set));
            }
        }
        for (entry, used) in folder.optional.iter().zip(&used) {
            if entry.name.is_none() && folder.meets(&entry.file) {
                used.set(true);
            }
        }
    }
    compare_files(set, folders, found)?;
    for (form, entries) in [(Form::Css, &set.css), (Form::Json, &set.json)] {
        for entry in entries {
            compare_names(tree, set, folders, (form, entry.as_str()), &used, found)?;
        }
    }

    for (entry, used) in set.optional.iter().zip(&used) {
        if !used.get() {
            found.push(Found::unmatched(
                "optional",
                entry,
                "which nothing in the folders matches",
            ));
        }
    }
    Ok(())
}

/// Compares the paths of the files that `files` takes. The others, and those another option speaks for,
/// are silent: their folders are there, and they make no difference by themselves.
fn compare_files(set: &Set, folders: &[Folder<'_>], found: &mut Vec<Found>) -> Result<()> {
    let mut entry_used = vec![false; set.files.len()];
    let mut nodes = Vec::new();
    for folder in folders {
        let globs = set
            .files
            .iter()
            .map(|entry| named("files", entry, folder.name))
            .collect::<Result<Vec<_>>>()?;
        let read: Vec<String> = set
            .css
            .iter()
            .chain(&set.json)
            .map(|entry| entry.replace(NAME, folder.name))
            .collect();
        let mut node = Node::default();
        for file in &folder.files {
            let mut compared = false;
            for (glob, used) in globs.iter().zip(&mut entry_used) {
                if takes(glob, file) {
                    *used = true;
                    compared = true;
                }
            }
            let taken_out = folder.may_lack(file)
                || read.iter().any(|path| path == file)
                || folder.required.iter().any(|(_, glob)| takes(glob, file));
            let presence = counted(compared && !taken_out);
            node.insert(file, '/', Shape::Single, presence);
        }
        nodes.push(node);
    }
    for (entry, used) in set.files.iter().zip(entry_used) {
        if !used {
            found.push(Found::unmatched(
                "files",
                entry,
                "which matches no file of the folders",
            ));
        }
    }

    let sides: Vec<(usize, &Node)> = nodes.iter().enumerate().collect();
    let subjects: Vec<String> = folders
        .iter()
        .map(|folder| folder.path.to_owned())
        .collect();
    let wording = Wording {
        aspect: "file",
        single: "a file",
        group: "a folder",
        subjects: &subjects,
    };
    found.extend(
        compare(&sides, '/')
            .iter()
            .map(|difference| wording.finding(difference)),
    );
    Ok(())
}

/// Compares the names in the file `entry` of each folder, with a finding for each folder that must
/// have the file and has not.
fn compare_names(
    tree: &Tree<'_>,
    set: &Set,
    folders: &[Folder<'_>],
    (form, entry): (Form, &str),
    used: &[Cell<bool>],
    found: &mut Vec<Found>,
) -> Result<()> {
    let mut nodes = Vec::new();
    let mut subjects = Vec::new();
    // Whether a folder has the file, or a finding says that one must have it.
    let mut spoken_for = false;
    for folder in folders {
        let file = entry.replace(NAME, folder.name);
        if !folder.holds(&file) {
            // An entry of `required` that takes the file and has none has reported it.
            let reported = folder
                .required
                .iter()
                .any(|(_, glob)| takes(glob, &file) && !folder.meets(glob));
            let must_have = !reported && !folder.may_lack(&file);
            if must_have {
                found.push(folder.lacks(&file, set));
            }
            spoken_for |= reported || must_have;
            continue;
        }
        spoken_for = true;
        let path = format!("{}/{file}", folder.path);
        let Some(text) = tree.text(&path) else {
            continue;
        };
        let mut node = Node::default();
        for (name, shape) in form.names(&path, text.trim_start_matches('\u{feff}'))? {
            let presence = counted(!folder.may_differ(&file, &name, form, used));
            node.insert(&name, form.separator(), shape, presence);
        }
        nodes.push(node);
        subjects.push(path);
    }
    if !spoken_for {
        found.push(Found::unmatched(
            form.aspect(),
            entry,
            "which no folder of the set has",
        ));
    }

    let sides: Vec<(usize, &Node)> = nodes.iter().enumerate().collect();
    let wording = Wording {
        aspect: form.aspect(),
        single: "a value",
        group: "keys",
        subjects: &subjects,
    };
    found.extend(
        compare(&sides, form.separator())
            .iter()
            .map(|difference| wording.finding(difference)),
    );
    Ok(())
}

/// The presence of what is there and `is_compared`, or may differ.
fn counted(is_compared: bool) -> Presence {
    if is_compared {
        Presence::Counted
    } else {
        Presence::Silent
    }
}

/// How a comparison speaks of its sides.
struct Wording<'s> {
    aspect: &'static str,
    /// What stands at a path that holds nothing.
    single: &'static str,
    /// What stands at a path that holds others.
    group: &'static str,
    /// The folder or file of each side.
    subjects: &'s [String],
}

impl Wording<'_> {
    /// The finding about `difference`, at the first folder or file of the smaller side; of two sides
    /// of one size, the one that lacks the thing.
    fn finding(&self, difference: &Difference) -> Found {
        let Difference {
            path,
            kind,
            have,
            lack,
        } = difference;
        let stray = have.len() < lack.len();
        let first = self.subject(if stray { have } else { lack });
        let files = self.aspect == "file";

        // `mark` keeps the identities of two differences at one path apart.
        let (thing, mark) = match kind {
            // A folder shows its slash; an object is a key like any other.
            Kind::Missing { group: true } if files => (format!("{path}/"), ""),
            Kind::Missing { .. } => (path.clone(), ""),
            Kind::Single => (format!("{} at {path}", self.single), ":value"),
            Kind::Group => (format!("{} at {path}", self.group), ":keys"),
            Kind::Form => (String::new(), ":form"),
        };
        let (message, help) = if *kind == Kind::Form {
            let (small, large, mine, theirs) = if stray {
                (have, lack, self.group, self.single)
            } else {
                (lack, have, self.single, self.group)
            };
            (
                format!(
                    "{} {} {mine} at {path}, where {} has {theirs}",
                    self.listed(small),
                    verb(small, "has", "have"),
                    self.subject(large)
                ),
                "give it the same form in every folder, or name it in `optional` when the folders may differ in it",
            )
        } else {
            let message = if stray {
                format!(
                    "{} {} {thing}, which {} {}",
                    self.listed(have),
                    verb(have, "has", "have"),
                    self.listed(lack),
                    verb(lack, "lacks", "lack")
                )
            } else {
                format!(
                    "{} {} {thing}, which {} has",
                    self.listed(lack),
                    verb(lack, "lacks", "lack"),
                    self.subject(have)
                )
            };
            (
                message,
                "add it where it is missing, remove it where nothing needs it, or name it in `optional` when the folders may differ in it",
            )
        };

        // What is there is shown itself; what is missing, at the folder that lacks it.
        let place = if files && (stray || *kind == Kind::Form) {
            format!("{first}/{path}")
        } else {
            first.to_owned()
        };
        let joint = if files { '/' } else { '#' };
        Found {
            aspect: self.aspect,
            location: Some(Location::file(place)),
            message,
            target: format!("{first}{joint}{path}{mark}"),
            help: help.to_owned(),
            key: format!("{path}{mark}"),
        }
    }

    /// The first of `sides`.
    fn subject(&self, sides: &[usize]) -> &str {
        sides
            .first()
            .and_then(|side| self.subjects.get(*side))
            .map_or("", String::as_str)
    }

    /// `a`, `a and b`, `a, b and c`, `a, b, c and 2 more`.
    fn listed(&self, sides: &[usize]) -> String {
        let shown: Vec<&str> = sides
            .iter()
            .take(LISTED)
            .filter_map(|side| self.subjects.get(*side))
            .map(String::as_str)
            .collect();
        let more = sides.len() - shown.len();
        match shown.split_last() {
            Some((last, rest)) if more == 0 && !rest.is_empty() => {
                format!("{} and {last}", rest.join(", "))
            }
            _ if more == 0 => shown.join(", "),
            _ => format!("{} and {more} more", shown.join(", ")),
        }
    }
}

/// `one` for a single side, `several` for more.
fn verb(sides: &[usize], one: &'static str, several: &'static str) -> &'static str {
    if sides.len() == 1 { one } else { several }
}
