//! The app's UI kit as its rules read it: the folder `[plugins.frontend] options kit` names, its
//! parts, the files inside and outside it, the packages an option lists, and the finding of a rule
//! whose options name something it cannot read.

use std::collections::BTreeSet;

use gate_sdk::Run;
use gate_typescript::call::TypeScriptCall;
use globset::{GlobBuilder, GlobMatcher};

use crate::code::Project;
use crate::options::{KIT, PluginOptions};
use crate::rules::Found;
use crate::standard::{FileName, SOURCE_ROOT, name_of, within};

/// The aspect of a rule that could not read what its options name.
pub const INPUT: &str = "input";

/// The kit of the project: a folder below the source root, and its parts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Kit {
    /// The kit's folder, relative to the project root.
    pub folder: String,
    /// The parts: the folders directly in the kit that hold, at any depth, a `.tsx` file that is
    /// neither a test nor a story.
    pub parts: BTreeSet<String>,
}

impl Kit {
    /// The kit of the run's `[plugins.frontend]` entry, or the finding that says it has none: the
    /// folder holds no file, or no part.
    ///
    /// # Errors
    /// When the table has no `kit`, or one that is not a folder below the source root; the error
    /// says what to write.
    pub fn read<O>(
        run: &Run<'_, O, TypeScriptCall>,
        project: &Project<'_, '_>,
    ) -> gate_sdk::Result<Result<Self, Box<Found>>> {
        let folder = folder(run)?;
        let mut files = project
            .paths
            .iter()
            .copied()
            .filter(|path| within(path, &folder))
            .peekable();
        let held = if files.peek().is_some() {
            "holds no part: a folder with a .tsx component"
        } else {
            "holds no file"
        };
        let parts: BTreeSet<String> = files
            .filter_map(|path| part_of(&folder, path))
            .map(str::to_owned)
            .collect();

        if parts.is_empty() {
            // The plugin's options stand in the configuration, never in a rule's options file.
            return Ok(Err(Box::new(unread(
                run.config_file(),
                &folder,
                format!("kit names {folder}, which {held}"),
                "write the folder of the app's UI kit in [plugins.frontend] options kit, or turn the rule off",
            ))));
        }
        Ok(Ok(Self { folder, parts }))
    }

    /// Whether `path` is in the kit.
    #[must_use]
    pub fn holds(&self, path: &str) -> bool {
        within(path, &self.folder)
    }

    /// The code outside the kit, tests and stories included. The generated API client is part of
    /// it only for a rule that reads imports.
    pub fn outside<'p, 'o: 'p>(
        &'p self,
        project: &'p Project<'_, 'o>,
        generated: bool,
    ) -> impl Iterator<Item = &'o str> + 'p {
        let client = project.pack.generated_folder();
        project
            .all_code()
            .filter(move |path| !self.holds(path) && (generated || !within(path, client)))
    }
}

/// The folder the options name.
fn folder<O>(run: &Run<'_, O, TypeScriptCall>) -> gate_sdk::Result<String> {
    let Some(folder) = run.plugin_options::<PluginOptions>()?.kit else {
        return Err(gate_sdk::Error::config(format!(
            "[plugins.frontend] options has no kit; {}",
            KIT.why
        )));
    };
    let below = folder
        .strip_prefix(SOURCE_ROOT)
        .and_then(|rest| rest.strip_prefix('/'))
        .is_some_and(|rest| {
            rest.split('/')
                .all(|name| !matches!(name, "" | "." | "..") && !name.contains(['*', '?', '\\']))
        });
    if !below {
        return Err(gate_sdk::Error::config(format!(
            "[plugins.frontend] options kit is {folder:?}; write one folder below {SOURCE_ROOT}/, relative to the project root and without a slash at the end, such as \"src/shared/ui\""
        )));
    }
    Ok(folder)
}

/// The part of the kit `folder` that `path` makes one: the folder directly in the kit it is in,
/// when it is a component's file.
fn part_of<'p>(folder: &str, path: &'p str) -> Option<&'p str> {
    let (part, _) = path
        .strip_prefix(folder)?
        .strip_prefix('/')?
        .split_once('/')?;
    let name = FileName::new(name_of(path));
    (name.extension == "tsx" && !name.test_or_story()).then_some(part)
}

/// The finding of a rule whose own options name `named`, which it cannot read, at the file those
/// options came from: the rule's options file, or the project's `gate.toml`.
#[must_use]
pub fn input<O>(
    run: &Run<'_, O, TypeScriptCall>,
    named: &str,
    message: impl Into<String>,
    help: impl Into<String>,
) -> Found {
    unread(
        run.options_file().or_else(|| run.config_file()),
        named,
        message,
        help,
    )
}

/// The finding at `file` that an option names `named`, which the rule cannot read. Without a file, as
/// in a project without a `gate.toml` of its own, it has no place.
fn unread(
    file: Option<&str>,
    named: &str,
    message: impl Into<String>,
    help: impl Into<String>,
) -> Found {
    let mut found = Found::at(INPUT, file.unwrap_or_default(), message, help);
    named.clone_into(&mut found.target);
    named.clone_into(&mut found.key);
    found
}

/// The globs of the option `option`, relative to the project root, whose `*` does not cross `/`.
///
/// # Errors
/// When one is empty, written twice or no glob.
pub fn globs(option: &str, patterns: &[String]) -> gate_sdk::Result<Vec<GlobMatcher>> {
    distinct(option, patterns)?;
    patterns
        .iter()
        .map(|pattern| {
            GlobBuilder::new(pattern)
                .literal_separator(true)
                .build()
                .map(|glob| glob.compile_matcher())
                .map_err(|error| {
                    gate_sdk::Error::config(format!(
                        "option {option} holds {pattern:?}, which is no glob ({error}); write one relative to the project root, such as \"src/shared/lib/**\""
                    ))
                })
        })
        .collect()
}

/// Checks that no entry of the option `option` is blank or written twice.
///
/// # Errors
/// When one is; the error names it.
pub fn distinct(option: &str, entries: &[String]) -> gate_sdk::Result<()> {
    let mut seen = BTreeSet::new();
    for entry in entries {
        if entry.trim().is_empty() {
            return Err(gate_sdk::Error::config(format!(
                "option {option} holds an empty entry; remove it"
            )));
        }
        if !seen.insert(entry) {
            return Err(gate_sdk::Error::config(format!(
                "option {option} holds {entry:?} twice; write it once"
            )));
        }
    }
    Ok(())
}

/// Checks that each entry of the option `option` names a package: a name, which stands for its
/// subpaths too, or `@scope/*` for every package of a scope.
///
/// # Errors
/// When one is blank, written twice, a path, or has another `*`.
pub fn packages(option: &str, entries: &[String]) -> gate_sdk::Result<()> {
    distinct(option, entries)?;
    for entry in entries {
        let name = match scope_of(entry) {
            Some(scope) if scope.starts_with('@') && !scope.contains('/') => scope,
            _ => entry.as_str(),
        };
        let path = ["./", "../", "/", "@/", "#"]
            .iter()
            .any(|start| entry.starts_with(*start));
        if path || name.contains(|character: char| character == '*' || character.is_whitespace()) {
            return Err(gate_sdk::Error::config(format!(
                "option {option} holds {entry:?}, which names no package; write a package, such as \"some-icons\", or \"@scope/*\" for every package of a scope"
            )));
        }
    }
    Ok(())
}

/// The scope of an entry `@scope/*`.
fn scope_of(entry: &str) -> Option<&str> {
    entry.strip_suffix("/*")
}

/// Whether the entry `entry` of a list of packages covers `specifier`: the package, a subpath of
/// it, or a package of the scope.
#[must_use]
pub fn covers(entry: &str, specifier: &str) -> bool {
    let subpath = |name: &str| {
        specifier
            .strip_prefix(name)
            .and_then(|rest| rest.strip_prefix('/'))
            .is_some_and(|rest| !rest.is_empty())
    };
    match scope_of(entry) {
        Some(scope) => subpath(scope),
        None => specifier == entry || subpath(entry),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_covers_its_package_and_subpaths_and_a_scope_its_packages() {
        assert!(covers("some-icons", "some-icons"));
        assert!(covers("some-icons", "some-icons/star"));
        assert!(!covers("some-icons", "some-icons-extra"));
        assert!(covers("@sample/*", "@sample/parts"));
        assert!(covers("@sample/*", "@sample/parts/dialog"));
        assert!(!covers("@sample/*", "@samples/parts"));
        assert!(!covers("@sample/*", "@sample/"));
        assert!(covers("@sample/parts", "@sample/parts/dialog"));
        assert!(!covers("@sample/parts", "@sample/other"));
    }

    #[test]
    fn an_entry_that_names_no_package_is_refused() {
        let check = |entry: &str| packages("packages", &[entry.to_owned()]);
        for right in ["some-icons", "@sample/parts", "@sample/*", "@sample/a/b"] {
            assert!(check(right).is_ok(), "{right}");
        }
        for wrong in [
            "",
            " ",
            "some-*",
            "*",
            "some-icons/*",
            "@sample/parts/*",
            "./icons",
            "@/shared/ui",
            "two names",
        ] {
            assert!(check(wrong).is_err(), "{wrong}");
        }
        assert!(packages("packages", &["a".to_owned(), "a".to_owned()]).is_err());
    }

    #[test]
    fn a_part_is_a_folder_of_the_kit_with_a_component() {
        let part = |path| part_of("src/shared/ui", path);
        assert_eq!(part("src/shared/ui/button/button.tsx"), Some("button"));
        assert_eq!(part("src/shared/ui/Timer/ui/Timer.tsx"), Some("Timer"));
        assert_eq!(part("src/shared/ui/button/button.stories.tsx"), None);
        assert_eq!(part("src/shared/ui/button/button.test.tsx"), None);
        assert_eq!(part("src/shared/ui/fonts/text.woff2"), None);
        assert_eq!(part("src/shared/ui/helpers/join.ts"), None);
        assert_eq!(part("src/shared/ui/portal.tsx"), None);
    }
}
