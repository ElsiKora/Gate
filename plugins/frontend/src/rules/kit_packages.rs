//! `frontend/kit-packages`: the packages the UI kit is built on are imported by the kit alone, and by
//! the files the project names beside it.

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::serde_json::Value;
use gate_sdk::{Rule, Run};
use gate_typescript::call::TypeScriptCall;
use globset::GlobMatcher;

use crate::code::{Project, imports};
use crate::config::{PACKAGE_JSON, json};
use crate::kit::{INPUT, Kit, covers, globs, input, packages};
use crate::options::{KIT, PACK};
use crate::rules::{Found, report};

/// The rule.
#[derive(Debug, Default)]
pub struct KitPackages;

/// The options of `frontend/kit-packages`. `packages` is required.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// The packages the kit is built on; at least one. A name stands for its subpaths too, and
    /// `@scope/*` for every package of a scope.
    #[schemars(length(min = 1), extend("uniqueItems" = true))]
    pub packages: Vec<String>,
    /// Globs of the files outside the kit that may import them too, relative to the project root,
    /// whose `*` does not cross `/`.
    #[serde(default)]
    #[schemars(extend("uniqueItems" = true))]
    pub importers: Vec<String>,
}

/// The sections of `package.json` that name packages.
const SECTIONS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
];

impl Rule<TypeScriptCall> for KitPackages {
    type Options = Options;

    const NAME: &'static str = "kit-packages";
    const TITLE: &'static str = "Only the UI kit imports the packages it is built on";
    const ASPECTS: &'static [&'static str] = &["import", INPUT];
    const LANGUAGES: &'static [&'static str] = &["typescript"];
    const NEEDS: &'static [gate_sdk::Need] = &[PACK, KIT];

    fn check(&self, run: &mut Run<'_, Options, TypeScriptCall>) -> gate_sdk::Result<()> {
        if run.options().packages.is_empty() {
            return Err(gate_sdk::Error::config(
                "option packages lists nothing; name at least one package the kit is built on, or leave the rule off",
            ));
        }
        packages("packages", &run.options().packages)?;
        let importers = globs("importers", &run.options().importers)?;
        run.with_call(|run, shared| {
            let project = Project::new(run, shared)?;
            let found = match Kit::read(run, &project)? {
                Ok(kit) => {
                    let mut found = unread(run, &project, &kit, &importers)?;
                    found.extend(check(&project, &kit, &run.options().packages, &importers)?);
                    found
                }
                Err(input) => vec![*input],
            };
            report(run, found);
            Ok(())
        })
    }
}

/// The options that name nothing: a glob of `importers` without a file outside the kit, and
/// `packages` when `package.json` has none of them. A single package it does not have is no
/// finding: a project may close one to its screens before the kit takes it.
fn unread(
    run: &Run<'_, Options, TypeScriptCall>,
    project: &Project<'_, '_>,
    kit: &Kit,
    importers: &[GlobMatcher],
) -> gate_sdk::Result<Vec<Found>> {
    let mut found: Vec<Found> = importers
        .iter()
        .filter(|glob| !kit.outside(project, true).any(|path| glob.is_match(path)))
        .map(|glob| {
            let glob = glob.glob().glob();
            input(
                run,
                glob,
                format!("importers names {glob}, which matches no source file outside the kit"),
                "correct the glob to where the files are, relative to the project root, or remove it",
            )
        })
        .collect();

    let listed = &run.options().packages;
    if let Some(manifest) = json(project, PACKAGE_JSON)? {
        let known = SECTIONS
            .iter()
            .filter_map(|section| manifest.get(section).and_then(Value::as_object))
            .flat_map(|section| section.keys().map(String::as_str))
            .any(|name| {
                listed
                    .iter()
                    .any(|entry| covers(entry, name) || covers(name, entry))
            });
        if !known {
            found.push(input(
                run,
                "packages",
                format!(
                    "packages names {}, and {PACKAGE_JSON} has none of them",
                    listed.join(", ")
                ),
                "name the packages the kit is built on as package.json does",
            ));
        }
    }
    Ok(found)
}

fn check(
    project: &Project<'_, '_>,
    kit: &Kit,
    packages: &[String],
    importers: &[GlobMatcher],
) -> gate_sdk::Result<Vec<Found>> {
    let mut found = Vec::new();

    for path in kit.outside(project, true) {
        if importers.iter().any(|glob| glob.is_match(path)) {
            continue;
        }
        let Some(file) = project.parse(path)? else {
            continue;
        };
        for import in imports(&file) {
            let specifier = import.specifier.as_str();
            if !packages.iter().any(|entry| covers(entry, specifier)) {
                continue;
            }
            found.push(
                Found::at(
                    "import",
                    path,
                    format!(
                        "{path} imports {specifier}, a package of the kit {}/",
                        kit.folder
                    ),
                    format!(
                        "use the part of the kit that stands on it, or add one to {}/",
                        kit.folder
                    ),
                )
                .line(import.line)
                .named(specifier),
            );
        }
    }

    Ok(found)
}
