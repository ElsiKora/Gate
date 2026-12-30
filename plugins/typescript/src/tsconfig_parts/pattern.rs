//! One pattern of a tsconfig's `include` or `exclude`, matched the way the TypeScript compiler
//! matches it: component by component, against a path of the repository.

/// The folders a wildcard of `include` never enters.
const PACKAGE_FOLDERS: [&str; 3] = ["node_modules", "bower_components", "jspm_packages"];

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

    /// Whether the pattern, as an `include`, names the file whose path has the components `file`.
    pub(super) fn includes(&self, file: &[&str]) -> bool {
        // The compiler gives a pattern that ends in `**` no meaning.
        !matches!(self.components.last(), Some(Component::Folders))
            && includes(&self.components, file)
    }

    /// Whether the pattern, as an `exclude`, names the file whose path has the components `file`,
    /// or a folder above it.
    pub(super) fn excludes(&self, file: &[&str]) -> bool {
        excludes(&self.components, file)
    }
}

fn includes(components: &[Component], names: &[&str]) -> bool {
    let Some((component, rest)) = components.split_first() else {
        return names.is_empty();
    };
    if matches!(component, Component::Folders) {
        return includes(rest, names)
            || names.split_first().is_some_and(|(name, below)| {
                !name.starts_with('.')
                    && !PACKAGE_FOLDERS.contains(name)
                    && includes(components, below)
            });
    }
    let Some((name, below)) = names.split_first() else {
        return false;
    };
    let named = match component {
        Component::Folders => false,
        Component::Name(expected) => expected == name,
        Component::Wildcard(pattern) => {
            let characters: Vec<char> = name.chars().collect();
            let place = if below.is_empty() {
                Place::File
            } else {
                Place::Folder
            };
            !PACKAGE_FOLDERS.contains(name) && wildcard(pattern, &characters, place, true)
        }
    };
    named && includes(rest, below)
}

fn excludes(components: &[Component], names: &[&str]) -> bool {
    let Some((component, rest)) = components.split_first() else {
        return true;
    };
    if matches!(component, Component::Folders) {
        return excludes(rest, names)
            || names
                .split_first()
                .is_some_and(|(_, below)| excludes(components, below));
    }
    let Some((name, below)) = names.split_first() else {
        return false;
    };
    let named = match component {
        Component::Folders => false,
        Component::Name(expected) => expected == name,
        Component::Wildcard(pattern) => {
            let characters: Vec<char> = name.chars().collect();
            wildcard(pattern, &characters, Place::Excluded, true)
        }
    };
    named && excludes(rest, below)
}

/// Where a name with wildcards stands, which decides what they match.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Place {
    /// The last name of an included path.
    File,
    /// A folder of an included path.
    Folder,
    /// Any name of an excluded path.
    Excluded,
}

/// Whether `pattern` matches the whole of `name`. In an `include`, a wildcard that is `leading`
/// does not match a first `.`, and `*` does not match the `.` of a file's last `.min.js`.
fn wildcard(pattern: &[char], name: &[char], place: Place, leading: bool) -> bool {
    let Some((first, rest)) = pattern.split_first() else {
        return name.is_empty();
    };
    let hidden = |name: &[char]| {
        leading && place != Place::Excluded && name.first().is_some_and(|first| *first == '.')
    };
    match first {
        '*' => {
            let mut left = name;
            loop {
                if wildcard(rest, left, place, false) {
                    return true;
                }
                let minified = place == Place::File && left.iter().copied().eq(".min.js".chars());
                if minified || (left.len() == name.len() && hidden(left)) {
                    return false;
                }
                let Some((_, below)) = left.split_first() else {
                    return false;
                };
                left = below;
            }
        }
        '?' => {
            !hidden(name)
                && name
                    .split_first()
                    .is_some_and(|(_, below)| wildcard(rest, below, place, false))
        }
        expected => name
            .split_first()
            .is_some_and(|(found, below)| found == expected && wildcard(rest, below, place, false)),
    }
}
