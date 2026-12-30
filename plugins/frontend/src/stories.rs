//! The stories of the kit's parts: the file each part keeps them in, the names it exports, and the
//! name Storybook writes into a story's address.

use crate::code::{Project, exports};
use crate::kit::Kit;
use crate::standard::{FileName, name_of};

/// One part of the kit with its stories.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Part {
    /// Its name, which is that of its folder.
    pub name: String,
    /// Its folder.
    pub folder: String,
    /// The file its stories stand in: `<Part>/<Part>.stories.tsx`.
    pub file: String,
    /// What the file holds.
    pub stories: Stories,
}

/// What the stories file of a part holds.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Stories {
    /// The file is not tracked.
    Missing,
    /// The file has no syntax tree, which `typescript/parse` reports.
    Unread,
    /// The stories, in the order of the file.
    Read(Vec<Story>),
}

/// One story: an exported value.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Story {
    /// The exported name.
    pub name: String,
    /// The one-based line of the export.
    pub line: u32,
}

impl Part {
    /// The stories the rules know of: none for a file that is missing or not read.
    #[must_use]
    pub fn known(&self) -> &[Story] {
        match &self.stories {
            Stories::Read(stories) => stories,
            Stories::Missing | Stories::Unread => &[],
        }
    }
}

/// The exports of a stories file that Storybook takes for no story.
const NO_STORIES: [&str; 3] = ["default", "__esModule", "__namedExportsOrder"];

/// The parts of `kit` in the order of their names.
///
/// # Errors
/// When a stories file cannot be read.
pub fn parts(project: &Project<'_, '_>, kit: &Kit) -> gate_sdk::Result<Vec<Part>> {
    kit.parts
        .iter()
        .map(|name| {
            let folder = format!("{}/{name}", kit.folder);
            let file = format!("{folder}/{name}.stories.tsx");
            let stories = if project.contains(&file) {
                project.parse(&file)?.map_or(Stories::Unread, |source| {
                    Stories::Read(
                        exports(&source)
                            .names
                            .into_iter()
                            .filter(|export| {
                                !export.type_only && !NO_STORIES.contains(&export.name.as_str())
                            })
                            .map(|export| Story {
                                name: export.name,
                                line: export.line,
                            })
                            .collect(),
                    )
                })
            } else {
                Stories::Missing
            };
            Ok(Part {
                name: name.clone(),
                folder,
                file,
                stories,
            })
        })
        .collect()
}

/// Whether `path` is a stories file: `<name>.stories.tsx`, or `.ts`.
#[must_use]
pub fn stories_file(path: &str) -> bool {
    let name = FileName::new(name_of(path));
    matches!(name.extension, "ts" | "tsx") && name.dotted.contains(&"stories")
}

/// The name of the story `name` as Storybook writes it into the story's address: lowercase words
/// joined by hyphens, a number being a word of its own. `FoundByName` is `found-by-name`, `OpenURL`
/// `open-url` and `Size2` `size-2`.
#[must_use]
pub fn address(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    let mut previous: Option<char> = None;
    let mut rest = name.chars().peekable();

    while let Some(character) = rest.next() {
        let starts = previous.is_some_and(|before| {
            let upper = character.is_ascii_uppercase()
                && (before.is_ascii_lowercase()
                    || rest.peek().is_some_and(char::is_ascii_lowercase));
            upper
                || (before.is_ascii_alphabetic() && character.is_ascii_digit())
                || (before.is_ascii_digit() && character.is_ascii_alphabetic())
        });
        let word = character.is_alphanumeric();
        if (starts || !word) && !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
        if word {
            out.extend(character.to_lowercase());
        }
        previous = Some(character);
    }

    out.truncate(out.trim_end_matches('-').len());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_story_has_the_name_of_its_address() {
        for (story, expected) in [
            ("Rest", "rest"),
            ("FoundByName", "found-by-name"),
            ("OpenURL", "open-url"),
            ("URLField", "url-field"),
            ("Size2", "size-2"),
            ("H1Title", "h-1-title"),
            ("With_Footer", "with-footer"),
            ("rest", "rest"),
            ("_Rest_", "rest"),
            ("A", "a"),
        ] {
            assert_eq!(address(story), expected, "{story}");
        }
    }

    #[test]
    fn a_stories_file_is_known_by_its_name() {
        assert!(stories_file("src/shared/ui/button/button.stories.tsx"));
        assert!(stories_file("src/shared/ui/button/button.stories.ts"));
        assert!(!stories_file("src/shared/ui/button/button.tsx"));
        assert!(!stories_file("src/shared/ui/button/stories.tsx"));
        assert!(!stories_file("src/shared/ui/button/button.stories.md"));
    }
}
