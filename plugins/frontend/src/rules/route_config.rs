//! `frontend/route-config`: in a Vite app, the Vite configuration runs `TanStack` Router's plugin
//! with the route folder and the generated route tree of the standard; in a `TanStack` Start app it
//! runs Start's plugin, which runs the router's, with the same two places and Start's own entries.

use gate_sdk::{NoOptions, Rule, Run};
use gate_typescript::call::TypeScriptCall;
use gate_typescript::oxc_ast::ast::ObjectExpression;

use crate::code::Project;
use crate::config::{
    START_EXPORT, START_PACKAGE, Setting, VITE_CONFIGS, call_options, call_setting, first_object,
    plugin_call, property_object, property_text, setting, vite_config,
};
use crate::options::{PACK, Pack};
use crate::rules::{Found, report};
use crate::standard::{SOURCE_ROOT, VITE_ROUTE_TREE};

/// The rule.
#[derive(Debug, Default)]
pub struct RouteConfig;

/// The package of `TanStack` Router's Vite plugin.
const PLUGIN_PACKAGE: &str = "@tanstack/router-plugin/vite";

/// The names the package exports the plugin by.
const PLUGIN_EXPORTS: [&str; 2] = ["tanstackRouter", "TanStackRouterVite"];

/// The route folder of a Vite app.
const ROUTES_DIRECTORY: &str = "src/app/routes";

/// The route folder and the route tree as Start's plugin takes them: from its source directory.
const START_ROUTES_DIRECTORY: &str = "app/routes";
const START_ROUTE_TREE: &str = "app/route-tree.gen.ts";

/// The entries of a `TanStack` Start app: the option of Start's plugin that moves one, and the file in
/// `src/` where Start looks for it.
const START_ENTRIES: [(&str, &str); 4] = [
    ("router", "router.tsx"),
    ("start", "start.ts"),
    ("client", "client.tsx"),
    ("server", "server.ts"),
];

impl Rule<TypeScriptCall> for RouteConfig {
    type Options = NoOptions;

    const NAME: &'static str = "route-config";
    const TITLE: &'static str =
        "A Vite app runs TanStack Router's plugin on src/app/routes and src/app/route-tree.gen.ts";
    const ASPECTS: &'static [&'static str] = &["plugin", "routes-directory", "route-tree", "entry"];
    const LANGUAGES: &'static [&'static str] = &["typescript"];
    const NEEDS: &'static [gate_sdk::Need] = &[PACK];

    fn check(&self, run: &mut Run<'_, NoOptions, TypeScriptCall>) -> gate_sdk::Result<()> {
        run.with_call(|run, shared| {
            let project = Project::new(run, shared)?;
            let found = match project.pack {
                Pack::ReactVite => router(&project)?,
                Pack::TanstackStart => start(&project)?,
                Pack::Nextjs | Pack::ReactLibrary => Vec::new(),
            };
            report(run, found);
            Ok(())
        })
    }
}

/// The finding about a project without a Vite configuration, which `help` tells to write.
fn no_config(help: String) -> Found {
    Found::at(
        "plugin",
        VITE_CONFIGS[2],
        format!(
            "the project has no Vite configuration ({})",
            VITE_CONFIGS.join(", ")
        ),
        help,
    )
    .named("plugin")
}

/// A Vite app: `TanStack` Router's plugin with the route folder and the route tree.
fn router(project: &Project<'_, '_>) -> gate_sdk::Result<Vec<Found>> {
    let help = format!(
        "add tanstackRouter({{ target: \"react\", routesDirectory: \"./{ROUTES_DIRECTORY}\", generatedRouteTree: \"./{VITE_ROUTE_TREE}\" }}) of {PLUGIN_PACKAGE} to the plugins"
    );
    let Some(path) = vite_config(project) else {
        return Ok(vec![no_config(help)]);
    };
    let Some(file) = project.parse(path)? else {
        return Ok(Vec::new());
    };
    let Some(call) = plugin_call(&file, PLUGIN_PACKAGE, &PLUGIN_EXPORTS) else {
        return Ok(vec![
            Found::at(
                "plugin",
                path,
                format!("{path} does not run TanStack Router's plugin of {PLUGIN_PACKAGE}"),
                help,
            )
            .named("plugin"),
        ]);
    };

    let options = first_object(call);
    let mut found = Vec::new();
    for (aspect, option, expected) in [
        ("routes-directory", "routesDirectory", ROUTES_DIRECTORY),
        ("route-tree", "generatedRouteTree", VITE_ROUTE_TREE),
    ] {
        let set = options.and_then(|object| property_text(object, option));
        if set.as_deref().map(|text| text.trim_start_matches("./")) == Some(expected) {
            continue;
        }
        let message = match &set {
            Some(text) => format!("{path} sets {option} to {text}, not ./{expected}"),
            None => {
                format!("{path} leaves {option} to the plugin's default, which is not ./{expected}")
            }
        };
        found.push(
            Found::at(
                aspect,
                path,
                message,
                format!("set {option}: \"./{expected}\" in the plugin's options"),
            )
            .named(option),
        );
    }

    Ok(found)
}

/// A `TanStack` Start app: Start's plugin alone, with the route folder and the route tree under
/// `router`, and Start's entries where it looks for them.
fn start(project: &Project<'_, '_>) -> gate_sdk::Result<Vec<Found>> {
    let help = format!(
        "add {START_EXPORT}({{ router: {{ routesDirectory: \"{START_ROUTES_DIRECTORY}\", generatedRouteTree: \"{START_ROUTE_TREE}\" }} }}) of {START_PACKAGE} to the plugins"
    );
    let Some(path) = vite_config(project) else {
        return Ok(vec![no_config(help)]);
    };
    let Some(file) = project.parse(path)? else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();

    if plugin_call(&file, PLUGIN_PACKAGE, &PLUGIN_EXPORTS).is_some() {
        found.push(
            Found::at(
                "plugin",
                path,
                format!(
                    "{path} runs TanStack Router's plugin of {PLUGIN_PACKAGE}, which {START_EXPORT} runs itself"
                ),
                format!("remove it; the route options belong under router in {START_EXPORT}"),
            )
            .named(PLUGIN_EXPORTS[0]),
        );
    }
    let Some(call) = plugin_call(&file, START_PACKAGE, &[START_EXPORT]) else {
        found.push(
            Found::at(
                "plugin",
                path,
                format!("{path} does not run TanStack Start's plugin of {START_PACKAGE}"),
                help,
            )
            .named("plugin"),
        );
        return Ok(found);
    };

    for (aspect, option, expected) in [
        (
            "routes-directory",
            "routesDirectory",
            START_ROUTES_DIRECTORY,
        ),
        ("route-tree", "generatedRouteTree", START_ROUTE_TREE),
    ] {
        let help =
            format!("set {option}: \"{expected}\" under router in the options of {START_EXPORT}");
        let (message, help) = match call_setting(call, "router", option) {
            Setting::Text(text) if text.trim_start_matches("./") == expected => continue,
            Setting::Text(text) => (
                format!(
                    "{path} sets router.{option} to {text}, not {expected}; Start resolves it from {SOURCE_ROOT}/"
                ),
                help,
            ),
            Setting::Default => (
                format!(
                    "{path} leaves router.{option} to Start's default, which is not {expected}"
                ),
                help,
            ),
            Setting::Unread => (
                format!(
                    "{path} does not write router.{option} out as a literal, so the rule cannot read it"
                ),
                format!(
                    "write router: {{ {option}: \"{expected}\" }} in the call of {START_EXPORT}, not through a variable or a spread"
                ),
            ),
        };
        found.push(Found::at(aspect, path, message, help).named(option));
    }
    if let Some(options) = call_options(call) {
        found.extend(entries(path, options));
    }

    Ok(found)
}

/// The options of Start's plugin that move its source directory or an entry away from where the
/// other rules find it. An option that repeats the default passes.
fn entries(path: &str, options: &ObjectExpression<'_>) -> Vec<Found> {
    let mut found = Vec::new();

    if let Setting::Text(folder) = setting(options, "srcDirectory")
        && folder.trim_start_matches("./").trim_end_matches('/') != SOURCE_ROOT
    {
        found.push(
            Found::at(
                "entry",
                path,
                format!("{path} sets srcDirectory to {folder}, not {SOURCE_ROOT}"),
                format!("remove srcDirectory; the code is in {SOURCE_ROOT}/, Start's default"),
            )
            .named("srcDirectory"),
        );
    }

    for (entry, file) in START_ENTRIES {
        let Some(Setting::Text(set)) =
            property_object(options, entry).map(|object| setting(object, "entry"))
        else {
            continue;
        };
        let named = set.trim_start_matches("./");
        if named == file || named == entry {
            continue;
        }
        found.push(
            Found::at(
                "entry",
                path,
                format!("{path} sets {entry}.entry to {set}, not ./{file}"),
                format!(
                    "remove {entry}.entry and keep the entry in {SOURCE_ROOT}/{file}, where Start looks for it"
                ),
            )
            .named(&format!("{entry}.entry")),
        );
    }

    found
}
