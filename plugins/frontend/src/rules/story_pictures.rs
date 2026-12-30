//! `frontend/story-pictures`: every story of the UI kit has a picture in each theme, at
//! `<folder>/<theme>/<part>/<story>.png`, and every picture there is one of a story. Whether a picture
//! still shows what the page draws is for the project's own tests.

use std::collections::BTreeSet;

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Rule, Run};
use gate_typescript::call::TypeScriptCall;

use crate::code::Project;
use crate::kit::{INPUT, Kit, distinct, input};
use crate::options::{KIT, PACK};
use crate::rules::{Found, report};
use crate::stories::{Part, Stories, address, parts};

/// The rule.
#[derive(Debug, Default)]
pub struct StoryPictures;

/// The options of `frontend/story-pictures`. Both are required.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// The folder of the pictures, relative to the project root.
    pub folder: String,
    /// The themes, each a folder of it.
    #[schemars(length(min = 1), extend("uniqueItems" = true))]
    pub themes: Vec<String>,
}

/// The extension of a picture.
const PICTURE: &str = ".png";

impl Rule<TypeScriptCall> for StoryPictures {
    type Options = Options;

    const NAME: &'static str = "story-pictures";
    const TITLE: &'static str = "Every story of the UI kit has its picture in each theme";
    const ASPECTS: &'static [&'static str] = &["missing", "unknown", INPUT];
    const LANGUAGES: &'static [&'static str] = &["typescript"];
    const NEEDS: &'static [gate_sdk::Need] = &[PACK, KIT];

    fn check(&self, run: &mut Run<'_, Options, TypeScriptCall>) -> gate_sdk::Result<()> {
        validate(run.options())?;
        run.with_call(|run, shared| {
            let project = Project::new(run, shared)?;
            let options = run.options();
            // The pictures often lie beside the tests, in a folder the source walks skip.
            let pictures: BTreeSet<&str> = shared
                .source()
                .paths_with_prefix(&format!("{}/", options.folder))
                .filter(|path| path.ends_with(PICTURE))
                .collect();
            let found = match Kit::read(run, &project)? {
                Ok(_) if pictures.is_empty() => vec![input(
                    run,
                    &options.folder,
                    format!("folder names {}, which holds no {PICTURE} file", options.folder),
                    "write the folder of the stories' pictures, relative to the project root, or turn the rule off",
                )],
                Ok(kit) => check(options, &kit, &parts(&project, &kit)?, &pictures),
                Err(input) => vec![*input],
            };
            report(run, found);
            Ok(())
        })
    }
}

/// Checks that `folder` is one folder of the project and `themes` are names of folders.
fn validate(options: &Options) -> gate_sdk::Result<()> {
    let name = |part: &str| {
        !matches!(part, "" | "." | "..") && !part.contains(['*', '?', '\\']) && part.trim() == part
    };
    if !options.folder.split('/').all(name) {
        return Err(gate_sdk::Error::config(format!(
            "option folder is {:?}; write one folder relative to the project root and without a slash at the end, such as \"test/screens\"",
            options.folder
        )));
    }
    if options.themes.is_empty() {
        return Err(gate_sdk::Error::config(
            "option themes lists nothing; name each theme the stories have pictures in, such as \"light\"",
        ));
    }
    distinct("themes", &options.themes)?;
    match options
        .themes
        .iter()
        .find(|theme| theme.contains('/') || !name(theme))
    {
        Some(theme) => Err(gate_sdk::Error::config(format!(
            "option themes holds {theme:?}; write the name of one folder, such as \"light\""
        ))),
        None => Ok(()),
    }
}

fn check(options: &Options, kit: &Kit, parts: &[Part], pictures: &BTreeSet<&str>) -> Vec<Found> {
    let folder = &options.folder;
    let mut found = Vec::new();
    let mut wanted = BTreeSet::new();

    for part in parts {
        for story in part.known() {
            for theme in &options.themes {
                let picture = format!(
                    "{folder}/{theme}/{}/{}{PICTURE}",
                    part.name,
                    address(&story.name)
                );
                if !pictures.contains(picture.as_str()) {
                    found.push(about(
                        &picture,
                        Found::at(
                            "missing",
                            &part.file,
                            format!(
                                "the story {} of {} has no picture {picture}",
                                story.name, part.name
                            ),
                            format!("take the picture and commit it as {picture}"),
                        )
                        .line(story.line),
                    ));
                }
                wanted.insert(picture);
            }
        }
    }

    for picture in pictures
        .iter()
        .filter(|picture| !wanted.contains(**picture))
    {
        let Some((place, reason)) = unknown(options, kit, parts, picture) else {
            continue;
        };
        found.push(about(
            picture,
            Found::at(
                "unknown",
                place,
                format!("{picture} shows no story: {reason}"),
                "delete the picture, or give it the theme, the part and the name of its story",
            ),
        ));
    }

    found
}

/// The finding with the picture `picture` as what it is about. It stands in the kit, not at the
/// picture: the folder of the pictures may be another project's, and a finding there is dropped.
fn about(picture: &str, mut found: Found) -> Found {
    picture.clone_into(&mut found.target);
    picture.clone_into(&mut found.key);
    found
}

/// Where the finding about `picture`, which no story has, stands, and why no story has it; `None` when
/// the stories of its part are not known.
fn unknown<'p>(
    options: &Options,
    kit: &'p Kit,
    parts: &'p [Part],
    picture: &str,
) -> Option<(&'p str, String)> {
    let place = kit.folder.as_str();
    let segments: Vec<&str> = picture
        .strip_prefix(options.folder.as_str())?
        .trim_start_matches('/')
        .split('/')
        .collect();
    let [theme, name, file] = segments.as_slice() else {
        return Some((
            place,
            format!(
                "a picture is {}/<theme>/<part>/<story>{PICTURE}",
                options.folder
            ),
        ));
    };
    if !options.themes.iter().any(|known| known == theme) {
        return Some((place, format!("{theme} is no theme of the option themes")));
    }
    let Some(part) = parts.iter().find(|part| part.name == *name) else {
        return Some((place, format!("{place}/ has no part {name}")));
    };
    let story = file.strip_suffix(PICTURE).unwrap_or(file);
    match part.stories {
        Stories::Unread => None,
        Stories::Missing => Some((place, format!("{name} has no stories"))),
        Stories::Read(_) => Some((part.file.as_str(), format!("{name} has no story {story}"))),
    }
}
