//! `frontend/server-boundary`: in a `TanStack` Start app, server functions are defined in `api`
//! segments, server-only modules are imported by server code alone, and the import protection that
//! keeps them out of the browser build stays on.

use std::collections::BTreeSet;

use gate_sdk::{NoOptions, Rule, Run};
use gate_typescript::SourceFile;
use gate_typescript::binding::ImportBindings;
use gate_typescript::call::TypeScriptCall;
use gate_typescript::oxc_ast::AstKind;
use gate_typescript::oxc_ast::ast::{Expression, ObjectExpression};
use gate_typescript::value::string_like;

use crate::code::{Import, Project, imports};
use crate::config::{
    START_EXPORT, START_PACKAGE, Setting, boolean, call_options, plugin_call, property,
    property_object, setting, vite_config,
};
use crate::options::{PACK, Pack};
use crate::rules::{Found, report};
use crate::standard::{FileName, START_MIDDLEWARE, START_SERVER, name_of, within};

/// The rule.
#[derive(Debug, Default)]
pub struct ServerBoundary;

/// The import that marks a file as server-only for Start.
pub const START_SERVER_ONLY: &str = "@tanstack/react-start/server-only";

/// The package whose calls the rule places.
const START: &str = "@tanstack/react-start";

/// The entry of the package for server code: the request, the response and the cookies.
const START_SERVER_ENTRY: &str = "@tanstack/react-start/server";

/// The option of Start's plugin that configures its import protection.
const OPTION: &str = "importProtection";

/// The pattern of the files Start keeps out of the browser build by their name.
const SERVER_FILES: &str = "**/*.server.*";

impl Rule<TypeScriptCall> for ServerBoundary {
    type Options = NoOptions;

    const NAME: &'static str = "server-boundary";
    const TITLE: &'static str = "Server-only code stays out of the browser build";
    const ASPECTS: &'static [&'static str] = &["placement", "server-import", "protection"];
    const LANGUAGES: &'static [&'static str] = &["typescript"];
    const NEEDS: &'static [gate_sdk::Need] = &[PACK];

    fn check(&self, run: &mut Run<'_, NoOptions, TypeScriptCall>) -> gate_sdk::Result<()> {
        run.with_call(|run, shared| {
            let project = Project::new(run, shared)?;
            if project.pack == Pack::TanstackStart {
                let mut found = code(&project)?;
                found.extend(protection(&project)?);
                report(run, found);
            }
            Ok(())
        })
    }
}

/// The findings about the code: where Start's calls are written, and who imports a server module.
fn code(project: &Project<'_, '_>) -> gate_sdk::Result<Vec<Found>> {
    let servers = server_modules(project)?;
    let mut found = Vec::new();

    for path in project.code() {
        let Some(file) = project.parse(path)? else {
            continue;
        };
        let server = servers.contains(path);
        found.extend(placement(project, path, &file, server));
        if server {
            continue;
        }

        let allowed = server_importer(project, path);
        for import in imports(&file) {
            if import.type_only || import.type_names || (allowed && !import.reexport) {
                continue;
            }
            let specifier = import.specifier.as_str();
            let reaches = specifier == START_SERVER_ENTRY
                || project
                    .resolve(path, specifier)?
                    .is_some_and(|target| servers.contains(target.as_str()));
            if reaches {
                found.push(server_import(path, &file, &import));
            }
        }
    }

    Ok(found)
}

/// The modules Start keeps out of the browser build: a file with the dotted part `server`, one that
/// imports [`START_SERVER_ONLY`], and the server entry.
fn server_modules<'o>(project: &Project<'_, 'o>) -> gate_sdk::Result<BTreeSet<&'o str>> {
    let mut found = BTreeSet::new();
    for path in project.code() {
        let named = path == START_SERVER || FileName::new(name_of(path)).dotted.contains(&"server");
        let server = named
            || project.parse(path)?.is_some_and(|file| {
                imports(&file)
                    .iter()
                    .any(|import| import.specifier == START_SERVER_ONLY)
            });
        if server {
            found.insert(path);
        }
    }
    Ok(found)
}

/// Whether the file at `path`, which is no server module, may import one: a file of an `api`
/// segment, whose handlers run on the server, a route file for its server handlers, the entry of the
/// global middleware, or a test.
fn server_importer(project: &Project<'_, '_>, path: &str) -> bool {
    path == START_MIDDLEWARE
        || api_segment(project, path)
        || project
            .pack
            .route_folder()
            .is_some_and(|routes| within(path, routes))
        || FileName::new(name_of(path)).dotted.contains(&"test")
}

/// Whether `path` is in an `api` segment.
fn api_segment(project: &Project<'_, '_>, path: &str) -> bool {
    project
        .place(path)
        .is_some_and(|place| place.segment == Some("api"))
}

/// The finding about `import`, by which the file `file` at `path` reaches a server module.
fn server_import(path: &str, file: &SourceFile<'_>, import: &Import) -> Found {
    let specifier = &import.specifier;
    let (message, help) = if import.reexport {
        (
            format!("{path} re-exports the server-only module {specifier}"),
            "re-export it from index.server.ts, which server code imports; index.ts exports the server functions",
        )
    } else {
        (
            format!("{path} imports the server-only module {specifier} into browser code"),
            if isomorphic(file) {
                "move the createIsomorphicFn whose server half needs the module into an api segment, and import the function from there"
            } else {
                "call a server function of an api segment, which runs the server code on the server"
            },
        )
    };
    Found::at("server-import", path, message, help)
        .line(import.line)
        .named(specifier)
}

/// Whether `file` defines a function with a server and a browser half: Start removes the server half,
/// and what only it imports, from the browser build.
fn isomorphic(file: &SourceFile<'_>) -> bool {
    ImportBindings::new(file, START, false).is_some_and(|bindings| {
        file.semantic().nodes().iter().any(|node| {
            matches!(
                node.kind(),
                AstKind::CallExpression(call)
                    if bindings
                        .resolve(&call.callee)
                        .is_some_and(|export| export == ["createIsomorphicFn"])
            )
        })
    })
}

/// The calls of Start in `file` that are written where the standard does not put them; `server` says
/// whether the file is a server module.
fn placement(
    project: &Project<'_, '_>,
    path: &str,
    file: &SourceFile<'_>,
    server: bool,
) -> Vec<Found> {
    let mut found = Vec::new();
    let Some(bindings) = ImportBindings::new(file, START, false) else {
        return found;
    };
    let api = api_segment(project, path);
    let middleware = path == START_MIDDLEWARE;

    for node in file.semantic().nodes().iter() {
        let AstKind::CallExpression(call) = node.kind() else {
            continue;
        };
        let Some(export) = bindings.resolve(&call.callee) else {
            continue;
        };
        let [name] = export.as_slice() else {
            continue;
        };
        let (allowed, place) = match name.as_str() {
            "createServerFn" => (api && !server, "an api segment"),
            "createMiddleware" => (api || middleware, "an api segment or src/start.ts"),
            "createServerOnlyFn" => (
                api || server || middleware,
                "an api segment, a server-only module or src/start.ts",
            ),
            "createStart" => (middleware, "src/start.ts"),
            _ => continue,
        };
        if allowed {
            continue;
        }
        let (message, help) = if name == "createServerFn" && server {
            (
                format!("{path} calls {name} in a server-only module, which the browser cannot import"),
                "define the server function in a file of the api segment without .server in its name and without the server-only import, and import the server code into it".to_owned(),
            )
        } else {
            (
                format!("{path} calls {name} outside {place}"),
                format!("move the call into {place}"),
            )
        };
        found.push(
            Found::at("placement", path, message, help)
                .line(file.line(call.span.start))
                .named(name),
        );
    }

    found
}

/// The settings of Start's plugin that turn its import protection off in a build. A value that is
/// not written out (a variable, a spread) gives no finding.
fn protection(project: &Project<'_, '_>) -> gate_sdk::Result<Vec<Found>> {
    let mut found = Vec::new();
    let Some(path) = vite_config(project) else {
        return Ok(found);
    };
    let Some(file) = project.parse(path)? else {
        return Ok(found);
    };
    let Some(options) = plugin_call(&file, START_PACKAGE, &[START_EXPORT])
        .and_then(call_options)
        .and_then(|options| property_object(options, OPTION))
    else {
        return Ok(found);
    };

    if property(options, "enabled").and_then(|enabled| boolean(&enabled.value)) == Some(false) {
        found.push(
            Found::at(
                "protection",
                path,
                format!(
                    "{path} turns {OPTION} of {START_EXPORT} off, so server-only code can reach the browser"
                ),
                format!("remove enabled: false from {OPTION}"),
            )
            .named("importProtection.enabled"),
        );
    }

    let behavior = match property_object(options, "behavior") {
        Some(modes) => setting(modes, "build"),
        None => setting(options, "behavior"),
    };
    if behavior == Setting::Text("mock".to_owned()) {
        found.push(
            Found::at(
                "protection",
                path,
                format!(
                    "{path} sets the behavior of {OPTION} to mock in a build, so a build that leaks server-only code passes"
                ),
                "remove the build behavior, whose default is error; mock belongs to dev only",
            )
            .named("importProtection.behavior"),
        );
    }

    if property_object(options, "client").is_some_and(drops_server_files) {
        found.push(
            Found::at(
                "protection",
                path,
                format!(
                    "{path} sets client.files of {OPTION} without {SERVER_FILES}; the list replaces the default, so .server files can reach the browser"
                ),
                format!("add \"{SERVER_FILES}\" to client.files"),
            )
            .named("importProtection.client.files"),
        );
    }

    Ok(found)
}

/// Whether the `client` rules name `files` as a list of literal patterns without [`SERVER_FILES`]. A
/// list with an element of another kind (a regular expression, a variable, a spread) may hold it.
fn drops_server_files(client: &ObjectExpression<'_>) -> bool {
    let Some(Expression::ArrayExpression(files)) =
        property(client, "files").map(|files| &files.value)
    else {
        return false;
    };
    files
        .elements
        .iter()
        .map(|element| element.as_expression().and_then(string_like))
        .collect::<Option<Vec<String>>>()
        .is_some_and(|patterns| !patterns.iter().any(|pattern| pattern == SERVER_FILES))
}
