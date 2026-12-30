//! `frontend/kit-imports`: a part of the UI kit asks nobody. It imports no query library, no router
//! and no messages; words, data and links come in as properties. The API client is
//! `frontend/api-boundary`'s to report, and a higher layer `frontend/import-direction`'s.

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Rule, Run};
use gate_typescript::call::TypeScriptCall;

use crate::code::{Project, imports, joined};
use crate::kit::{INPUT, Kit, covers, packages};
use crate::options::{KIT, PACK, Pack};
use crate::rules::{Found, report};
use crate::standard::{folder_of, within};

/// The rule.
#[derive(Debug, Default)]
pub struct KitImports;

/// The options of `frontend/kit-imports`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    default,
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// Further packages no part of the kit may import, beside those of the pack. A name stands for
    /// its subpaths too, and `@scope/*` for every package of a scope.
    #[schemars(extend("uniqueItems" = true))]
    pub packages: Vec<String>,
}

/// The query library, the router and the translation library of `pack`.
fn asked(pack: Pack) -> &'static [&'static str] {
    match pack {
        Pack::ReactVite | Pack::TanstackStart => &[
            "@tanstack/react-query",
            "@tanstack/react-router",
            "@tanstack/react-start",
            "@tanstack/router-core",
            "i18next",
            "react-i18next",
        ],
        Pack::Nextjs => &[
            "@tanstack/react-query",
            "next-intl",
            "next/headers",
            "next/link",
            "next/navigation",
            "next/router",
        ],
        Pack::ReactLibrary => &[
            "@tanstack/react-query",
            "@tanstack/react-router",
            "@tanstack/router-core",
            "i18next",
            "react-i18next",
        ],
    }
}

impl Rule<TypeScriptCall> for KitImports {
    type Options = Options;

    const NAME: &'static str = "kit-imports";
    const TITLE: &'static str =
        "A part of the UI kit gets its words, data and links as properties and asks nobody";
    const ASPECTS: &'static [&'static str] = &["import", INPUT];
    const LANGUAGES: &'static [&'static str] = &["typescript"];
    const NEEDS: &'static [gate_sdk::Need] = &[PACK, KIT];

    fn check(&self, run: &mut Run<'_, Options, TypeScriptCall>) -> gate_sdk::Result<()> {
        packages("packages", &run.options().packages)?;
        run.with_call(|run, shared| {
            let project = Project::new(run, shared)?;
            let found = match Kit::read(run, &project)? {
                Ok(kit) => check(&project, &kit, &run.options().packages)?,
                Err(input) => vec![*input],
            };
            report(run, found);
            Ok(())
        })
    }
}

fn check(project: &Project<'_, '_>, kit: &Kit, further: &[String]) -> gate_sdk::Result<Vec<Found>> {
    let asked = asked(project.pack);
    let words = folder_of(project.pack.messages_folder());
    let mut found = Vec::new();

    for path in project.code().filter(|path| kit.holds(path)) {
        let Some(file) = project.parse(path)? else {
            continue;
        };
        for import in imports(&file) {
            let specifier = import.specifier.as_str();
            let package = asked
                .iter()
                .copied()
                .chain(further.iter().map(String::as_str))
                .any(|entry| covers(entry, specifier));
            // The resolver looks up code; a messages file is found by the path as written.
            let reported = package
                || project
                    .resolve(path, specifier)?
                    .or_else(|| joined(path, specifier))
                    .is_some_and(|target| within(&target, words));
            if !reported {
                continue;
            }
            found.push(
                Found::at(
                    "import",
                    path,
                    format!("{path} imports {specifier}, and a part of the kit asks nobody"),
                    "take the words, the data and the links as properties; the screen that uses the part gives them",
                )
                .line(import.line)
                .named(specifier),
            );
        }
    }

    Ok(found)
}
