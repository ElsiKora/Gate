//! The tracked paths as the rules about folders read them: the folders above the files, and the
//! globs of the options, one grammar for all. `*` does not cross `/`, and a glob that matches a
//! folder takes all it holds.

use std::collections::{BTreeSet, HashSet};

use gate_sdk::{Error, Result};
use globset::{GlobBuilder, GlobMatcher};

/// The tracked files and the folders that hold them.
pub(crate) struct Tracked<'p> {
    files: &'p [String],
    folders: BTreeSet<&'p str>,
}

impl<'p> Tracked<'p> {
    pub(crate) fn new(files: &'p [String]) -> Self {
        let folders = files
            .iter()
            .filter_map(|path| path.rsplit_once('/'))
            .flat_map(|(folder, _)| steps(folder))
            .collect();
        Self { files, folders }
    }

    /// The folders `glob` matches, sorted.
    pub(crate) fn folders(&self, glob: &GlobMatcher) -> Vec<&'p str> {
        self.folders
            .iter()
            .copied()
            .filter(|folder| glob.is_match(folder))
            .collect()
    }

    /// The files and the folders `glob` matches.
    pub(crate) fn matching(&self, glob: &GlobMatcher) -> HashSet<&'p str> {
        self.files
            .iter()
            .map(String::as_str)
            .chain(self.folders.iter().copied())
            .filter(|path| glob.is_match(path))
            .collect()
    }
}

/// The glob `written` of the option `option`.
///
/// # Errors
/// When it does not parse.
pub(crate) fn glob(option: &str, written: &str) -> Result<GlobMatcher> {
    GlobBuilder::new(written)
        .literal_separator(true)
        .build()
        .map(|glob| glob.compile_matcher())
        .map_err(|error| {
            Error::config(format!(
                "{option} glob {written:?} is not valid: {error}; write a glob relative to the repository root, such as \"src/shared/themes/*\""
            ))
        })
}

/// `path` from the outermost folder to itself: `a`, `a/b` and `a/b/c` for `a/b/c`.
pub(crate) fn steps(path: &str) -> impl Iterator<Item = &str> {
    path.match_indices('/')
        .map(|(at, _)| &path[..at])
        .chain((!path.is_empty()).then_some(path))
}

/// Whether `path`, or a folder above it, is one of `places`.
pub(crate) fn held(path: &str, places: &HashSet<&str>) -> bool {
    steps(path).any(|step| places.contains(step))
}

/// The last segment of `path`.
pub(crate) fn last(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}
