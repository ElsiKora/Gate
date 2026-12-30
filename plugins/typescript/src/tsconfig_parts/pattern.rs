//! One pattern of a tsconfig's `include` or `exclude`, matched the way the TypeScript compiler
//! matches it: component by component, against a path of the repository.

/// The folders a wildcard of `include` never enters.
const PACKAGE_FOLDERS: [&str; 3] = ["node_modules", "bower_components", "jspm_packages"];

/// The end of a name that a wildcard of `include` does not match, each version in its own way.
const MINIFIED: &str = ".min.js";

/// A version of the compiler, where two read the wildcards of `include` differently.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Version {
    /// TypeScript 6: `*` does not match the first `.` of a file's last `.min.js`, and a wildcard at
    /// the start does not match a first `.`, which the next character of the pattern may.
    Six,
    /// TypeScript 7: a name that ends in `.min.js` needs `.min.` in the pattern, and one that starts
    /// with `.` no wildcard at the start.
    Seven,
}

/// One component of a pattern.
#[derive(Debug)]
enum Component {
    /// `**`: any number of folders.
    Folders,
    /// A name without a wildcard.
    Name(String),
    /// A name with `*` or `?`.
    Wildcard(Vec<char>),
}

/// A pattern split into its components.
#[derive(Debug)]
pub(super) struct Pattern {
    components: Vec<Component>,
}

impl Pattern {
    /// The pattern `path`, relative to the repository's root and normalized. A last component
    /// without `.`, `*` and `?` names a folder, and stands for every file below it.
    pub(super) fn new(path: &str) -> Self {
        let mut components: Vec<Component> = path
            .split('/')
            .filter(|component| !component.is_empty())
            .map(|component| {
                if component == "**" {
                    Component::Folders
                } else if component.contains(['*', '?']) {
                    Component::Wildcard(component.chars().collect())
                } else {
                    Component::Name(component.to_owned())
                }
            })
            .collect();
        let folder = match components.last() {
            Some(Component::Name(name)) => !name.contains('.'),
            Some(_) => false,
            // The repository's root itself, whose own name the plugin does not know.
            None => true,
        };
        if folder {
            components.push(Component::Folders);
            components.push(Component::Wildcard(vec!['*']));
        }
        Self { components }
    }

    /// Whether the pattern, as an `include`, names the file whose path has the components `file`, as
    /// `version` reads it.
    pub(super) fn includes(&self, file: &[&str], version: Version) -> bool {
        // The compiler gives a pattern that ends in `**` no meaning.
        !matches!(self.components.last(), Some(Component::Folders))
            && self.reach(file, Some(version)).last() == Some(&true)
    }

    /// Whether the pattern, as an `exclude`, names the file whose path has the components `file`,
    /// or a folder above it.
    pub(super) fn excludes(&self, file: &[&str]) -> bool {
        self.reach(file, None).contains(&true)
    }

    /// For each number of leading components of `file`, whether the whole pattern matches them: as an
    /// `include` of the version, or as an `exclude`, which every version reads alike.
    fn reach(&self, file: &[&str], include: Option<Version>) -> Vec<bool> {
        let mut reached = vec![false; file.len() + 1];
        reached[0] = true;
        for component in &self.components {
            if matches!(component, Component::Folders) {
                for (index, name) in file.iter().enumerate() {
                    let closed = include.is_some()
                        && (name.starts_with('.') || PACKAGE_FOLDERS.contains(name));
                    if reached[index] && !closed {
                        reached[index + 1] = true;
                    }
                }
                continue;
            }
            // From the end, so that the component takes one name and not a row of them.
            for (index, name) in file.iter().enumerate().rev() {
                let place = match (include, index + 1 == file.len()) {
                    (None, _) => Place::Excluded,
                    (Some(Version::Six), true) => Place::File,
                    (Some(Version::Six), false) => Place::Folder,
                    (Some(Version::Seven), _) => Place::Seven,
                };
                reached[index + 1] = reached[index] && component.matches(name, place);
            }
            reached[0] = false;
        }
        reached
    }
}

impl Component {
    /// Whether the component, which is not `**`, matches `name` at `place`.
    fn matches(&self, name: &str, place: Place) -> bool {
        match self {
            Self::Folders => false,
            Self::Name(expected) => expected == name,
            Self::Wildcard(pattern) => {
                (place == Place::Excluded || !PACKAGE_FOLDERS.contains(&name))
                    && wildcard(pattern, name, place)
            }
        }
    }
}

/// Where a name stands, which decides what a wildcard matches in it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Place {
    /// The last name of an included path, to TypeScript 6.
    File,
    /// A folder of an included path, to TypeScript 6.
    Folder,
    /// Any name of an included path, to TypeScript 7.
    Seven,
    /// Any name of an excluded path.
    Excluded,
}

/// Whether `pattern` matches the whole of `name`, with what [`Version`] says of an `include`.
fn wildcard(pattern: &[char], name: &str, place: Place) -> bool {
    if place == Place::Seven {
        let starts = matches!(pattern.first(), Some('*' | '?'));
        let written: Vec<char> = ".min.".chars().collect();
        if (starts && name.starts_with('.'))
            || (name.ends_with(MINIFIED)
                && !pattern.windows(written.len()).any(|part| part == written))
        {
            return false;
        }
    }
    let characters: Vec<char> = name.chars().collect();
    let minified = (place == Place::File && name.ends_with(MINIFIED))
        .then(|| characters.len() - MINIFIED.len());
    let hidden = |step: usize, index: usize, found: char| {
        place != Place::Excluded && step == 0 && index == 0 && found == '.'
    };
    // For each number of leading characters, whether the pattern so far matches them.
    let mut reached = vec![false; characters.len() + 1];
    reached[0] = true;
    for (step, expected) in pattern.iter().enumerate() {
        if *expected == '*' {
            for (index, found) in characters.iter().enumerate() {
                if reached[index] && minified != Some(index) && !hidden(step, index, *found) {
                    reached[index + 1] = true;
                }
            }
            continue;
        }
        for (index, found) in characters.iter().enumerate().rev() {
            reached[index + 1] = reached[index]
                && if *expected == '?' {
                    !hidden(step, index, *found)
                } else {
                    found == expected
                };
        }
        reached[0] = false;
    }
    reached.last() == Some(&true)
}
