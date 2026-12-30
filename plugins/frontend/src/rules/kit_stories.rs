//! `frontend/kit-stories`: every part of the UI kit keeps its stories in one file of its name, and the
//! file holds at least one. A component outside a part's folder would escape that, so it is reported
//! too.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use gate_sdk::{NoOptions, Rule, Run};
use gate_typescript::call::TypeScriptCall;

use crate::code::Project;
use crate::kit::{INPUT, Kit};
use crate::options::{KIT, PACK};
use crate::rules::{Found, report};
use crate::standard::{FileName, folder_of, name_of, within};
use crate::stories::{Part, Stories, parts, stories_file};

/// The rule.
#[derive(Debug, Default)]
pub struct KitStories;

impl Rule<TypeScriptCall> for KitStories {
    type Options = NoOptions;

    const NAME: &'static str = "kit-stories";
    const TITLE: &'static str = "Every part of the UI kit has its stories in one file";
    const ASPECTS: &'static [&'static str] = &["missing", "empty", "place", "loose", INPUT];
    const LANGUAGES: &'static [&'static str] = &["typescript"];
    const NEEDS: &'static [gate_sdk::Need] = &[PACK, KIT];

    fn check(&self, run: &mut Run<'_, NoOptions, TypeScriptCall>) -> gate_sdk::Result<()> {
        run.with_call(|run, shared| {
            let project = Project::new(run, shared)?;
            let found = match Kit::read(run, &project)? {
                Ok(kit) => check(&project, &kit)?,
                Err(input) => vec![*input],
            };
            report(run, found);
            Ok(())
        })
    }
}

fn check(project: &Project<'_, '_>, kit: &Kit) -> gate_sdk::Result<Vec<Found>> {
    let parts = parts(project, kit)?;
    let files: Vec<&str> = project
        .code()
        .filter(|path| kit.holds(path) && stories_file(path))
        .collect();
    let mut found = Vec::new();

    for part in &parts {
        match &part.stories {
            Stories::Missing => found.push(missing(project, part, &files)),
            Stories::Read(stories) if stories.is_empty() => found.push(Found::at(
                "empty",
                &part.file,
                format!("{} exports no story", part.file),
                format!(
                    "export one story for each state of {}, such as export const Rest",
                    part.name
                ),
            )),
            Stories::Read(_) | Stories::Unread => {}
        }
    }

    let mut loose = BTreeSet::new();
    for path in project.code().filter(|path| folder_of(path) == kit.folder) {
        let name = FileName::new(name_of(path));
        if name.extension == "tsx" && !name.test_or_story() {
            loose.insert(name.stem);
            found.push(Found::at(
                "loose",
                path,
                format!(
                    "{path} is a component directly in the kit, so no rule asks for its stories"
                ),
                format!(
                    "give it a folder of its own: {}/{}/{}",
                    kit.folder,
                    name.stem,
                    name_of(path)
                ),
            ));
        }
    }

    found.extend(
        files
            .iter()
            .filter_map(|path| place(kit, &parts, &loose, path)),
    );
    Ok(found)
}

/// The finding about a part without its stories file. One that has its stories in another file is
/// told to move them, and one without a file of its own name to add that too, which
/// `frontend/colocated-files` wants beside the stories.
fn missing(project: &Project<'_, '_>, part: &Part, files: &[&str]) -> Found {
    let own = name_of(&part.file);
    let mut help = files
        .iter()
        .find(|path| within(path, &part.folder))
        .map_or_else(
            || {
                format!(
                    "add {} with one exported story for each state of the part",
                    part.file
                )
            },
            |other| format!("move the stories of {other} to {}", part.file),
        );
    if !has_subject(project, part) {
        let _ = write!(
            help,
            ", beside a {}/{}.tsx, the component it is about",
            part.folder, part.name
        );
    }
    Found::at(
        "missing",
        &part.folder,
        format!("{} has no {own}", part.folder),
        help,
    )
}

/// Whether the folder of `part` holds a file of the part's name that is neither a test nor a story.
fn has_subject(project: &Project<'_, '_>, part: &Part) -> bool {
    project.sources().any(|path| {
        let name = FileName::new(name_of(path));
        folder_of(path) == part.folder && name.stem == part.name && !name.test_or_story()
    })
}

/// The finding about a stories file that is not the one of its part; `None` for that one, for a part
/// without it, which is reported as such, and beside a loose component, which has the finding.
fn place(kit: &Kit, parts: &[Part], loose: &BTreeSet<&str>, path: &str) -> Option<Found> {
    if let Some(part) = parts.iter().find(|part| within(path, &part.folder)) {
        return (path != part.file && part.stories != Stories::Missing).then(|| {
            Found::at(
                "place",
                path,
                format!("{path} is a second stories file of the part {}", part.name),
                format!(
                    "keep the stories of a part in {}, or make what the file shows a part of its own",
                    part.file
                ),
            )
        });
    }
    let beside = folder_of(path) == kit.folder && loose.contains(FileName::new(name_of(path)).stem);
    (!beside).then(|| {
        Found::at(
            "place",
            path,
            format!("{path} is a stories file outside a part of the kit"),
            format!(
                "keep it in the folder of its part, {}/<part>/<part>.stories.tsx",
                kit.folder
            ),
        )
    })
}
