//! `frontend/server-boundary`: in a `TanStack` Start app, the import protection that keeps
//! server-only modules out of the browser build stays on.

use gate_sdk::{NoOptions, Rule, Run};
use gate_typescript::call::TypeScriptCall;
use gate_typescript::oxc_ast::ast::{Expression, ObjectExpression};
use gate_typescript::value::string_like;

use crate::code::Project;
use crate::config::{
    START_EXPORT, START_PACKAGE, boolean, first_object, plugin_call, property, property_object,
    property_text, vite_config,
};
use crate::options::{PACK, Pack};
use crate::rules::{Found, report};

/// The rule.
#[derive(Debug, Default)]
pub struct ServerBoundary;

/// The option of Start's plugin that configures its import protection.
const OPTION: &str = "importProtection";

/// The pattern of the files Start keeps out of the browser build by their name.
const SERVER_FILES: &str = "**/*.server.*";

impl Rule<TypeScriptCall> for ServerBoundary {
    type Options = NoOptions;

    const NAME: &'static str = "server-boundary";
    const TITLE: &'static str = "Server-only code stays out of the browser build";
    const ASPECTS: &'static [&'static str] = &["protection"];
    const LANGUAGES: &'static [&'static str] = &["typescript"];
    const NEEDS: &'static [gate_sdk::Need] = &[PACK];

    fn check(&self, run: &mut Run<'_, NoOptions, TypeScriptCall>) -> gate_sdk::Result<()> {
        run.with_call(|run, shared| {
            let project = Project::new(run, shared)?;
            let found = if project.pack == Pack::TanstackStart {
                protection(&project)?
            } else {
                Vec::new()
            };
            report(run, found);
            Ok(())
        })
    }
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
        .and_then(first_object)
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

    let behavior = property_text(options, "behavior").or_else(|| {
        property_object(options, "behavior").and_then(|modes| property_text(modes, "build"))
    });
    if behavior.as_deref() == Some("mock") {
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
