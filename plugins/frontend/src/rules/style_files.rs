//! `frontend/style-files`: the global stylesheet lives in the app layer's `styles` segment (a
//! library's `ui` segment) and is imported only from the app layer or Next.js's root `app/`, one of
//! them from the code; every other stylesheet is a CSS module beside the component of its name. The
//! option `theme-files` lets the stylesheets it names stand elsewhere, and does nothing else for them.

use std::collections::BTreeSet;

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Error, Location, Rule, Run};
use gate_typescript::call::TypeScriptCall;
use globset::{GlobBuilder, GlobMatcher};

use crate::code::{Project, imports, joined};
use crate::options::{PACK, Pack};
use crate::rules::{Found, report};
use crate::standard::{
    FileName, NEXT_APP, SOURCE_ROOT, STYLE_EXTENSIONS, Unit, folder_of, name_of, within,
};

/// The rule.
#[derive(Debug, Default)]
pub struct StyleFiles;

/// The options of `frontend/style-files`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    default,
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// Globs of the global stylesheets that may stand outside the folder of the global styles, each
    /// brand's theme beside the brand, relative to the project root; `*` does not cross `/`.
    pub theme_files: Vec<String>,
}

impl Rule<TypeScriptCall> for StyleFiles {
    type Options = Options;

    const NAME: &'static str = "style-files";
    const TITLE: &'static str =
        "Global styles live in one place; every other stylesheet is a module beside its component";
    const ASPECTS: &'static [&'static str] = &["global", "orphan", "import", "unused-theme"];
    const LANGUAGES: &'static [&'static str] = &["typescript"];
    const NEEDS: &'static [gate_sdk::Need] = &[PACK];

    fn check(&self, run: &mut Run<'_, Options, TypeScriptCall>) -> gate_sdk::Result<()> {
        run.with_call(|run, shared| {
            let themes = Themes::new(&run.options().theme_files)?;
            let project = Project::new(run, shared)?;
            let mut found = files(&project, &themes);
            found.extend(imported(&project, &themes)?);
            report(run, found);
            report_unused(run, &project, &themes);
            Ok(())
        })
    }
}

/// The globs of `theme-files`, in their order.
struct Themes(Vec<GlobMatcher>);

impl Themes {
    /// # Errors
    /// When a glob is empty, listed twice or not valid.
    fn new(patterns: &[String]) -> gate_sdk::Result<Self> {
        const FORM: &str =
            "write a glob relative to the project root, such as \"src/shared/themes/*/theme.css\"";
        let mut seen = BTreeSet::new();

        patterns
            .iter()
            .map(|pattern| {
                if pattern.trim().is_empty() {
                    return Err(Error::config(format!(
                        "theme-files holds an empty glob; {FORM}, or remove it"
                    )));
                }
                if !seen.insert(pattern) {
                    return Err(Error::config(format!(
                        "theme-files holds the glob {pattern:?} twice; list it once"
                    )));
                }
                GlobBuilder::new(pattern)
                    .literal_separator(true)
                    .build()
                    .map(|glob| glob.compile_matcher())
                    .map_err(|error| {
                        Error::config(format!(
                            "theme-files glob {pattern:?} is not valid: {error}; {FORM}"
                        ))
                    })
            })
            .collect::<gate_sdk::Result<Vec<_>>>()
            .map(Self)
    }

    /// Whether a glob matches `path`.
    fn matches(&self, path: &str) -> bool {
        self.0.iter().any(|glob| glob.is_match(path))
    }

    /// Whether `path` is a theme file: a glob names it, and it stands where only a theme may. A wide
    /// glob makes no theme of a stylesheet in the folder of the global styles.
    fn permit(&self, project: &Project<'_, '_>, path: &str) -> bool {
        misplaced(project, path) && self.matches(path)
    }
}

/// Whether `path` is a stylesheet; `Some(true)` for a CSS module.
fn stylesheet(path: &str) -> Option<bool> {
    let name = FileName::new(name_of(path));
    STYLE_EXTENSIONS
        .contains(&name.extension)
        .then(|| name.module())
}

/// Whether the rule judges `path` by its place: below the source root and Next.js's root `app/`.
fn judged(pack: Pack, path: &str) -> bool {
    within(path, SOURCE_ROOT) || (pack == Pack::Nextjs && within(path, NEXT_APP))
}

/// Whether `path` is a global stylesheet the rule judges, outside the folder of the global styles.
fn misplaced(project: &Project<'_, '_>, path: &str) -> bool {
    judged(project.pack, path)
        && stylesheet(path) == Some(false)
        && !within(path, project.pack.global_styles_folder())
}

/// Reports each glob of `themes` that permits nothing, at the file the options are written in;
/// without a location when the host names none. The project's whole tree answers, whatever change
/// the run is on.
fn report_unused(
    run: &mut Run<'_, Options, TypeScriptCall>,
    project: &Project<'_, '_>,
    themes: &Themes,
) {
    let folder = project.pack.global_styles_folder();
    let location = run
        .options_file()
        .or_else(|| run.config_file())
        .map(Location::file);

    for glob in &themes.0 {
        if project
            .paths
            .iter()
            .any(|path| glob.is_match(path) && misplaced(project, path))
        {
            continue;
        }
        let pattern = glob.glob().glob();
        run.report()
            .finding(
                "unused-theme",
                location.clone(),
                format!(
                    "theme-files names {pattern}, which matches no global stylesheet outside {folder}/"
                ),
            )
            .target(pattern)
            .key(pattern)
            .help("correct the glob to where the theme files are, relative to the project root, or remove it");
    }
}

/// The stylesheets by where they sit.
fn files(project: &Project<'_, '_>, themes: &Themes) -> Vec<Found> {
    let global_folder = project.pack.global_styles_folder();
    let mut found = Vec::new();

    let paths = project.paths.iter().copied();
    for path in paths.filter(|path| judged(project.pack, path)) {
        match stylesheet(path) {
            Some(true) => {
                let stem = FileName::new(name_of(path)).stem;
                let component = format!("{}/{stem}.tsx", folder_of(path));
                if !project.contains(&component) {
                    found.push(Found::at(
                        "orphan",
                        path,
                        format!("{path} has no {stem}.tsx beside it"),
                        "keep a CSS module beside the component of its name; delete it when the component is gone",
                    ));
                }
            }
            Some(false) if misplaced(project, path) && !themes.matches(path) => {
                found.push(Found::at(
                    "global",
                    path,
                    format!("{path} is a global stylesheet outside {global_folder}/"),
                    format!("make it a CSS module beside its component (name.module.css), or move global styles to {global_folder}/"),
                ));
            }
            _ => {}
        }
    }

    found
}

/// The stylesheet `specifier` names. Vite answers `<path>?url` with the URL of the stylesheet, which the
/// page then links, so it is an import of `<path>`.
fn sheet_of(specifier: &str) -> &str {
    specifier.strip_suffix("?url").unwrap_or(specifier)
}

/// An import of a tracked global stylesheet from where one may be imported.
struct Sheet<'p> {
    importer: &'p str,
    specifier: String,
    line: u32,
    target: String,
}

/// The global stylesheets the code imports: only from the app layer, the source root or the root
/// `app/` of Next.js, and one. The one is the first that is no theme, and the first theme only when
/// the code imports nothing else.
fn imported(project: &Project<'_, '_>, themes: &Themes) -> gate_sdk::Result<Vec<Found>> {
    let mut found = Vec::new();
    let mut sheets = Vec::new();

    for path in project.all_code() {
        let Some(file) = project.parse(path)? else {
            continue;
        };
        let importer_allowed = project
            .place(path)
            .is_none_or(|place| matches!(place.unit, Unit::App | Unit::Root));

        for import in imports(&file) {
            let specifier = import.specifier.as_str();
            let sheet = sheet_of(specifier);
            if stylesheet(sheet) != Some(false) {
                continue;
            }
            if !importer_allowed {
                found.push(
                    Found::at(
                        "import",
                        path,
                        format!("{path} imports the global stylesheet {specifier} outside the app layer"),
                        "import global styles once, from the app layer; a component imports its CSS module",
                    )
                    .line(import.line)
                    .named(specifier),
                );
                continue;
            }
            let Some(target) = joined(path, sheet).filter(|target| project.contains(target)) else {
                continue;
            };
            sheets.push(Sheet {
                importer: path,
                line: import.line,
                target,
                specifier: import.specifier,
            });
        }
    }

    let one = sheets
        .iter()
        .find(|sheet| !themes.permit(project, &sheet.target))
        .or_else(|| sheets.first())
        .map(|sheet| sheet.target.as_str());
    let Some(global) = one else {
        return Ok(found);
    };
    for sheet in sheets.iter().filter(|sheet| sheet.target != global) {
        let (importer, specifier) = (sheet.importer, &sheet.specifier);
        let message =
            format!("{importer} imports {specifier}, a second global stylesheet beside {global}");
        let help = format!("keep one global stylesheet, {global}, and import the others from it");
        found.push(
            Found::at("global", importer, message, help)
                .line(sheet.line)
                .named(specifier),
        );
    }

    Ok(found)
}
