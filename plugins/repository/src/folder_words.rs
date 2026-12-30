//! `repository/folder-words`: the name of a brand, a tenant or a customer stands in its own folder
//! and nowhere else. The names are those of the folders the options match, so a new folder is
//! covered without a change of the options; the text and the name of every other file under the roots
//! hold none of them. Without options the rule reads nothing and says nothing.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Error, Location, Result, Rule, Run, Scope, Tree};
use globset::escape;

use crate::paths::{Tracked, glob, held, last, steps};
use crate::words::{Words, is_binary, letters};

/// What stands for a folder's name in an entry of `places`.
const NAME: &str = "<name>";

/// A folder name with fewer letters and digits is not looked for.
const SHORTEST: usize = 3;

/// How many lines a finding lists.
const LISTED: usize = 5;

/// The rule.
#[derive(Debug, Default)]
pub struct FolderWords;

/// The options of `repository/folder-words`. Every glob is relative to the repository root; `*` does
/// not cross `/`, and a glob that matches a folder takes all it holds.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    default,
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// Globs of folders. The name of each is a word that may stand in that folder alone.
    pub folders: Vec<String>,
    /// Globs of folders that `folders` matches and that are not one of the kind.
    pub except: Vec<String>,
    /// Globs of more places of a name, with `<name>` in each: `src/app/themes/<name>.css`.
    pub places: Vec<String>,
    /// The words of a name, which replace the name itself: `{ one = ["one.example"] }`. A key that
    /// no folder has is a name of its own, whose place `places` gives.
    pub words: BTreeMap<String, Vec<String>>,
    /// Globs of what is read. Needed as soon as another option is set.
    pub roots: Vec<String>,
    /// The endings of the files whose text is read, without the dot; every text file when empty.
    pub extensions: Vec<String>,
    /// Globs of what is not read under the roots.
    pub exempt: Vec<String>,
}

impl Options {
    /// Whether the project configures the rule at all.
    fn is_empty(&self) -> bool {
        self.words.is_empty()
            && [
                &self.folders,
                &self.except,
                &self.places,
                &self.roots,
                &self.extensions,
                &self.exempt,
            ]
            .iter()
            .all(|list| list.is_empty())
    }

    /// Refuses options that say too little to work with.
    fn validate(&self) -> Result<()> {
        if self.folders.is_empty() && self.words.is_empty() {
            return Err(Error::config(
                "repository/folder-words has no word to look for; set folders to the folders whose names are the words, such as [\"src/shared/themes/*\"], or write words",
            ));
        }
        if self.roots.is_empty() {
            return Err(Error::config(
                "repository/folder-words has nothing to read; set roots to the folders to look in, such as [\"src\"]",
            ));
        }
        if let Some(place) = self.places.iter().find(|place| !place.contains(NAME)) {
            return Err(Error::config(format!(
                "places has {place:?} without {NAME}; write {NAME} where the name stands, or name the path in exempt when it may hold every name"
            )));
        }
        if let Some((name, _)) = self.words.iter().find(|(_, words)| words.is_empty()) {
            return Err(Error::config(format!(
                "words has no word for {name}; write one, or remove the entry to look for the name itself"
            )));
        }
        if let Some(extension) = self
            .extensions
            .iter()
            .find(|extension| extension.is_empty() || extension.starts_with('.'))
        {
            return Err(Error::config(format!(
                "extensions has {extension:?}; write the ending without its dot, such as \"ts\""
            )));
        }
        Ok(())
    }
}

impl Rule for FolderWords {
    type Options = Options;

    const NAME: &'static str = "folder-words";
    const TITLE: &'static str = "A word stands only in its own folder";
    const ASPECTS: &'static [&'static str] = &["text", "name", "short", "unmatched"];
    const SCOPE: Scope = Scope::Repository;

    fn check(&self, run: &mut Run<'_, Options>) -> Result<()> {
        if run.options().is_empty() {
            return Ok(());
        }
        let found = check(&run.tree(), run.options())?;
        for finding in found {
            run.report()
                .finding(finding.aspect, finding.location, finding.message)
                .target(finding.target)
                .help(finding.help)
                .key(finding.key);
        }
        Ok(())
    }
}

/// One finding before it is reported.
struct Found {
    aspect: &'static str,
    location: Option<Location>,
    message: String,
    target: String,
    help: String,
    key: String,
}

impl Found {
    /// The entry `entry` of `option` does nothing: `why`, after "which" or "and".
    fn unmatched(option: &str, entry: &str, why: &str) -> Self {
        let target = format!("{option}:{entry}");
        Self {
            aspect: "unmatched",
            location: None,
            message: format!("{option} names {entry}, {why}"),
            target: target.clone(),
            help: "fix the entry, or remove it".to_owned(),
            key: target,
        }
    }

    /// The folder `folder`, whose name is too short to look for.
    fn short(folder: &str) -> Self {
        let name = last(folder);
        Self {
            aspect: "short",
            location: Some(Location::file(folder)),
            message: format!("{folder} has a name too short to look for"),
            target: folder.to_owned(),
            help: format!(
                "write the words that only this folder uses: words = {{ {name} = [\"{name}.example\"] }}"
            ),
            key: name.to_owned(),
        }
    }
}

/// One name and where it may stand.
struct Owner<'p> {
    name: String,
    /// Where it belongs, for a reader: its first folder, or the first of its places.
    home: &'p str,
    /// Its folders and its places.
    places: HashSet<&'p str>,
}

/// Who owns a word, and the words to look for.
struct Search<'p> {
    owners: Vec<Owner<'p>>,
    words: Words,
}

/// One entry of `roots`.
struct Root<'p> {
    paths: HashSet<&'p str>,
    /// How many segments the entry writes out before its first glob character: they are the
    /// project's own words for the place, and are not judged.
    given: usize,
}

fn check(tree: &Tree<'_>, options: &Options) -> Result<Vec<Found>> {
    options.validate()?;
    let paths = tree.paths();
    let tracked = Tracked::new(&paths);
    let mut found = Vec::new();

    let search = search(options, &tracked, &mut found)?;
    let roots = roots(options, &tracked, &mut found)?;
    let exempt = exempt(options, &tracked, &mut found)?;

    let mut seen = BTreeSet::new();
    let (mut under_roots, mut with_extension) = (false, false);
    for path in &paths {
        let given = roots
            .iter()
            .filter(|root| held(path, &root.paths))
            .map(|root| root.given)
            .max();
        let Some(given) = given else {
            continue;
        };
        if held(path, &exempt) {
            continue;
        }
        under_roots = true;
        let allowed: Vec<bool> = search
            .owners
            .iter()
            .map(|owner| held(path, &owner.places))
            .collect();
        for step in steps(path).skip(given) {
            for (_, word) in search.foreign(last(step), &allowed) {
                if seen.insert((step, word)) {
                    found.push(search.in_name(step, word));
                }
            }
        }
        if !has_extension(path, &options.extensions) {
            continue;
        }
        with_extension = true;
        if let Some(bytes) = tree.bytes(path).filter(|bytes| !is_binary(bytes)) {
            search.in_text(path, &String::from_utf8_lossy(&bytes), &allowed, &mut found);
        }
    }

    if under_roots && !with_extension {
        found.push(Found::unmatched(
            "extensions",
            &options.extensions.join(", "),
            "and no file under the roots has one of them",
        ));
    }
    Ok(found)
}

/// Whether the text of `path` is read: it ends in one of `extensions`, or there are none.
fn has_extension(path: &str, extensions: &[String]) -> bool {
    let name = last(path).to_lowercase();
    extensions.is_empty()
        || extensions.iter().any(|extension| {
            name.strip_suffix(&extension.to_lowercase())
                .is_some_and(|rest| rest.ends_with('.'))
        })
}

/// The names of the options, with a finding for each entry that gives none.
fn search<'p>(
    options: &Options,
    tracked: &Tracked<'p>,
    found: &mut Vec<Found>,
) -> Result<Search<'p>> {
    let mut folders: BTreeMap<String, BTreeSet<&'p str>> = BTreeMap::new();
    for folder in kept_folders(options, tracked, found)? {
        folders
            .entry(last(folder).to_owned())
            .or_default()
            .insert(folder);
    }
    for name in options.words.keys() {
        folders.entry(name.clone()).or_default();
    }

    let any_name = !folders.is_empty();
    let mut place_used = vec![false; options.places.len()];
    let mut owners = Vec::new();
    let mut words = Vec::new();
    for (name, own) in folders {
        let written = options.words.get(&name);
        let mut places: HashSet<&'p str> = own.iter().copied().collect();
        for (place, used) in options.places.iter().zip(&mut place_used) {
            let matched = tracked.matching(&glob("places", &place.replace(NAME, &escape(&name)))?);
            *used |= !matched.is_empty();
            places.extend(matched);
        }
        let Some(home) = own.first().or_else(|| places.iter().min()).copied() else {
            found.push(Found::unmatched(
                "words",
                &name,
                "which has no folder and no place",
            ));
            continue;
        };
        match written {
            Some(written) => {
                words.extend(written.iter().map(|word| (word.clone(), owners.len())));
            }
            None if letters(&name) < SHORTEST => {
                found.extend(own.iter().map(|folder| Found::short(folder)));
                continue;
            }
            None => words.push((name.clone(), owners.len())),
        }
        owners.push(Owner { name, home, places });
    }
    for (place, used) in options.places.iter().zip(place_used) {
        if any_name && !used {
            found.push(Found::unmatched(
                "places",
                place,
                "which matches no tracked file for any name",
            ));
        }
    }

    Ok(Search {
        owners,
        words: Words::new(words)?,
    })
}

/// The folders `folders` matches, without those of `except`.
fn kept_folders<'p>(
    options: &Options,
    tracked: &Tracked<'p>,
    found: &mut Vec<Found>,
) -> Result<BTreeSet<&'p str>> {
    let mut kept = BTreeSet::new();
    for entry in &options.folders {
        let matched = tracked.folders(&glob("folders", entry)?);
        if matched.is_empty() {
            found.push(Found::unmatched(
                "folders",
                entry,
                "which matches no folder",
            ));
        }
        kept.extend(matched);
    }
    let mut left_out = BTreeSet::new();
    for entry in &options.except {
        let glob = glob("except", entry)?;
        let matched: Vec<&str> = kept
            .iter()
            .copied()
            .filter(|folder| glob.is_match(folder))
            .collect();
        if matched.is_empty() {
            found.push(Found::unmatched(
                "except",
                entry,
                "which matches no folder that folders matches",
            ));
        }
        left_out.extend(matched);
    }
    kept.retain(|folder| !left_out.contains(folder));
    Ok(kept)
}

/// The entries of `roots`.
fn roots<'p>(
    options: &Options,
    tracked: &Tracked<'p>,
    found: &mut Vec<Found>,
) -> Result<Vec<Root<'p>>> {
    let mut roots = Vec::new();
    for entry in &options.roots {
        let paths = tracked.matching(&glob("roots", entry)?);
        if paths.is_empty() {
            found.push(no_file("roots", entry));
        }
        let given = entry
            .split('/')
            .take_while(|segment| !segment.contains(['*', '?', '[', '{', '\\']))
            .count();
        roots.push(Root { paths, given });
    }
    Ok(roots)
}

/// What `exempt` matches.
fn exempt<'p>(
    options: &Options,
    tracked: &Tracked<'p>,
    found: &mut Vec<Found>,
) -> Result<HashSet<&'p str>> {
    let mut exempt = HashSet::new();
    for entry in &options.exempt {
        let matched = tracked.matching(&glob("exempt", entry)?);
        if matched.is_empty() {
            found.push(no_file("exempt", entry));
        }
        exempt.extend(matched);
    }
    Ok(exempt)
}

fn no_file(option: &str, entry: &str) -> Found {
    Found::unmatched(option, entry, "which matches no tracked file")
}

impl Search<'_> {
    /// The words of `text` whose names are not `allowed` there: where each starts, and its index.
    fn foreign(&self, text: &str, allowed: &[bool]) -> Vec<(usize, usize)> {
        self.words
            .hits(text)
            .into_iter()
            .filter(|hit| {
                !hit.words
                    .iter()
                    .any(|word| allowed[self.words.get(*word).owner])
            })
            .filter_map(|hit| Some((hit.start, *hit.words.first()?)))
            .collect()
    }

    /// The finding about the name of the file or folder `path`.
    fn in_name(&self, path: &str, word: usize) -> Found {
        self.finding("name", path, word, Location::file(path), "in its name")
    }

    /// A finding for each word of `text`, the contents of `path`, at the first line that holds it.
    fn in_text(&self, path: &str, text: &str, allowed: &[bool], found: &mut Vec<Found>) {
        let mut lines: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        let (mut line, mut counted) = (1, 0);
        for (start, word) in self.foreign(text, allowed) {
            line += text[counted..start].matches('\n').count();
            counted = start;
            let lines = lines.entry(word).or_default();
            if lines.last() != Some(&line) {
                lines.push(line);
            }
        }
        for (word, lines) in lines {
            let first = lines.first().copied().unwrap_or(1);
            let location = Location::line(path, first);
            found.push(self.finding("text", path, word, location, &listed(&lines)));
        }
    }

    /// The finding that `path` holds the word `word` at `place` ("in line 3").
    fn finding(
        &self,
        aspect: &'static str,
        path: &str,
        word: usize,
        location: Location,
        place: &str,
    ) -> Found {
        let word = self.words.get(word);
        let Owner { name, home, .. } = &self.owners[word.owner];
        let written = &word.written;
        Found {
            aspect,
            location: Some(location),
            message: format!("{path} has {written} {place}, a word of {home}"),
            target: format!("{path}:{written}"),
            help: format!(
                "keep what belongs to {name} in {home} and let shared code ask for it; when {written} means something else here, write the words that only {name} uses in `words`"
            ),
            key: written.clone(),
        }
    }
}

/// `in line 3`, `in lines 3, 9 and 14`, `in lines 1, 2, 3, 4, 5 and 4 more`.
fn listed(lines: &[usize]) -> String {
    let written: Vec<String> = lines.iter().take(LISTED).map(usize::to_string).collect();
    let more = lines.len() - written.len();
    match written.split_last() {
        Some((last, rest)) if more == 0 && !rest.is_empty() => {
            format!("in lines {} and {last}", rest.join(", "))
        }
        _ if more == 0 => format!("in line {}", written.join("")),
        _ => format!("in lines {} and {more} more", written.join(", ")),
    }
}
