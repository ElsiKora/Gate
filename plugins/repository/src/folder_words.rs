//! `repository/folder-words`: the name of a brand, a tenant or a customer stands in its own folder
//! and nowhere else. The names are those of the folders the options match, so a new folder is
//! covered without a change of the options; the text and the name of every other file under the roots
//! hold none of them. Without options the rule reads nothing and says nothing.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Error, Location, Result, Rule, Run, Scope, Tree};
use globset::{GlobMatcher, escape};

use crate::found::{Found, kept_folders, report};
use crate::paths::{NAME, Tracked, glob, held, last, steps};
use crate::words::{Words, is_binary, letters};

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
        report(run.report(), found);
        Ok(())
    }
}

/// The folder `folder`, whose name is too short to look for.
fn short(folder: &str) -> Found {
    let name = last(folder);
    Found {
        aspect: "short",
        location: Some(Location::file(folder)),
        message: format!("{folder} has a name too short to look for"),
        target: folder.to_owned(),
        help: format!(
            "write the words that only this folder uses: words = {{ {} = [\"{name}.example\"] }}",
            toml_key(name)
        ),
        key: name.to_owned(),
    }
}

/// `name` as a key of a TOML table: in quotes unless it needs none.
fn toml_key(name: &str) -> String {
    let bare = |character: char| character.is_ascii_alphanumeric() || "-_".contains(character);
    if name.chars().all(bare) {
        name.to_owned()
    } else {
        format!("{name:?}")
    }
}

/// One name and where it may stand.
struct Owner<'p> {
    name: String,
    /// Where it belongs, for a reader: its first folder, or the first of its places.
    home: &'p str,
    /// Its folders and its places.
    places: HashSet<&'p str>,
    /// The folders above a place whose names `places` writes with the name: `src/app/acme` of
    /// `src/app/<name>/theme.css`. Only their names may hold it.
    above: HashSet<&'p str>,
}

impl Owner<'_> {
    /// Whether the name of the file or folder `path` may hold its words, whatever stands beside it.
    fn may_name(&self, path: &str) -> bool {
        self.above.contains(path) || held(path, &self.places)
    }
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
    entry: &'p str,
    /// Whether a file under it is read.
    read: bool,
}

fn check(tree: &Tree<'_>, options: &Options) -> Result<Vec<Found>> {
    options.validate()?;
    let paths = tree.paths();
    let tracked = Tracked::new(&paths);
    let mut found = Vec::new();

    let search = search(options, &tracked, &mut found)?;
    let mut roots = roots(options, &tracked, &mut found)?;
    let exempt = exempt(options, &tracked, &mut found)?;

    let mut seen = BTreeSet::new();
    let mut with_extension = false;
    for path in &paths {
        if held(path, &exempt) {
            continue;
        }
        let mut given: Option<usize> = None;
        for root in roots.iter_mut().filter(|root| held(path, &root.paths)) {
            root.read = true;
            given = given.max(Some(root.given));
        }
        let Some(given) = given else {
            continue;
        };
        let allowed: Vec<bool> = search
            .owners
            .iter()
            .map(|owner| held(path, &owner.places))
            .collect();
        for step in steps(path).skip(given) {
            if seen.insert(step) {
                search.in_name(step, &mut found);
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

    for root in &roots {
        if !root.read && !root.paths.is_empty() {
            found.push(Found::unmatched(
                "roots",
                root.entry,
                "and exempt takes every file under it",
            ));
        }
    }
    if !with_extension && roots.iter().any(|root| root.read) {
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
    for folder in kept_folders(&options.folders, &options.except, tracked, found)? {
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
        let mut above = HashSet::new();
        for (place, used) in options.places.iter().zip(&mut place_used) {
            let matched = tracked.matching(&glob("places", &place.replace(NAME, &escape(&name)))?);
            *used |= !matched.is_empty();
            above.extend(named_above(place, &name, &matched));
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
                found.extend(own.iter().map(|folder| short(folder)));
                continue;
            }
            None => words.push((name.clone(), owners.len())),
        }
        owners.push(Owner {
            name,
            home,
            places,
            above,
        });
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

/// The folders above `matched`, what `place` matches, whose names it writes with `name`.
fn named_above<'p>(place: &str, name: &str, matched: &HashSet<&'p str>) -> HashSet<&'p str> {
    let globs: Vec<GlobMatcher> = place
        .match_indices('/')
        .map(|(at, _)| &place[..at])
        .filter(|folder| last(folder).contains(NAME))
        // A `/` between braces cuts the glob in two, which then names no folder.
        .filter_map(|folder| glob("places", &folder.replace(NAME, &escape(name))).ok())
        .collect();
    matched
        .iter()
        .copied()
        .flat_map(steps)
        .filter(|step| globs.iter().any(|glob| glob.is_match(step)))
        .collect()
}

/// The entries of `roots`.
fn roots<'p>(
    options: &'p Options,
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
        roots.push(Root {
            paths,
            given,
            entry,
            read: false,
        });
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

    /// A finding for each word in the name of the file or folder `path`.
    fn in_name(&self, path: &str, found: &mut Vec<Found>) {
        let allowed: Vec<bool> = self
            .owners
            .iter()
            .map(|owner| owner.may_name(path))
            .collect();
        let words: BTreeSet<usize> = self
            .foreign(last(path), &allowed)
            .into_iter()
            .map(|(_, word)| word)
            .collect();
        for word in words {
            found.push(self.finding("name", path, word, Location::file(path), "in its name"));
        }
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
