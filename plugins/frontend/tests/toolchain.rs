//! The rules that read the toolchain files, run natively through the SDK against synthetic trees:
//! import-alias, route-config, server-boundary and packages.

mod support;

use support::{check, check_with, helps, messages, row, run_raw, without};

const NEXT: &str = "nextjs";
const VITE: &str = "react-vite";
const START: &str = "tanstack-start";
const LIBRARY: &str = "react-library";

/// A tsconfig with comments and a trailing comma, as TypeScript reads it.
const TSCONFIG: (&str, &str) = (
    "tsconfig.json",
    "{\n  // the one alias\n  \"compilerOptions\": {\n    /* src */ \"paths\": { \"@/*\": [\"./src/*\"], },\n  },\n}\n",
);

/// A Vite configuration with the `@` alias and `TanStack` Router's plugin, as the standard wants.
const VITE_CONFIG: (&str, &str) = (
    "vite.config.ts",
    "import path from \"node:path\";\nimport { defineConfig } from \"vite\";\nimport { tanstackRouter } from \"@tanstack/router-plugin/vite\";\nexport default defineConfig({\n  plugins: [tanstackRouter({ target: \"react\", routesDirectory: \"./src/app/routes\", generatedRouteTree: \"./src/app/route-tree.gen.ts\" })],\n  resolve: { alias: { \"@\": path.resolve(__dirname, \"./src\") } },\n});\n",
);

#[test]
fn import_alias_passes_the_one_alias_in_each_form() {
    let vite = [TSCONFIG, VITE_CONFIG];
    assert_eq!(check("import-alias", VITE, &vite), vec![]);

    let array = [
        TSCONFIG,
        (
            "vite.config.mts",
            "import { fileURLToPath, URL } from \"node:url\";\nexport default { resolve: { alias: [{ find: \"@\", replacement: fileURLToPath(new URL(\"./src\", import.meta.url)) }] } };\n",
        ),
    ];
    assert_eq!(check("import-alias", VITE, &array), vec![]);

    let plugin = [
        TSCONFIG,
        (
            "vite.config.ts",
            "import tsconfigPaths from \"vite-tsconfig-paths\";\nexport default { plugins: [tsconfigPaths()] };\n",
        ),
    ];
    assert_eq!(check("import-alias", VITE, &plugin), vec![]);

    let extended = [
        (
            "tsconfig.json",
            "{ \"extends\": \"./tsconfig.base.json\", \"include\": [\"src\"] }",
        ),
        (
            "tsconfig.base.json",
            "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"src/*\"] } } }",
        ),
    ];
    assert_eq!(check("import-alias", VITE, &extended), vec![]);
    assert_eq!(check("import-alias", NEXT, &[TSCONFIG]), vec![]);

    // A library imports by relative paths: its tsconfig is not read.
    let no_paths = [("tsconfig.json", "{ \"compilerOptions\": {} }")];
    assert_eq!(check("import-alias", LIBRARY, &no_paths), vec![]);
}

#[test]
fn import_alias_follows_references_and_extends() {
    // create-vite: the root tsconfig only names the app's and the tools' projects.
    let root = (
        "tsconfig.json",
        "{ \"files\": [], \"references\": [{ \"path\": \"./tsconfig.app.json\" }, { \"path\": \"./tsconfig.node.json\" }] }",
    );
    let node = (
        "tsconfig.node.json",
        "{ \"include\": [\"vite.config.ts\"] }",
    );
    let referenced = [
        root,
        (
            "tsconfig.app.json",
            "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"] } }, \"include\": [\"src\"] }",
        ),
        node,
    ];
    assert_eq!(check("import-alias", VITE, &referenced), vec![]);
    let wrong = [
        root,
        (
            "tsconfig.app.json",
            "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./app/*\"] } } }",
        ),
        node,
    ];
    assert_eq!(
        check("import-alias", VITE, &wrong),
        vec![row("tsconfig", "tsconfig.app.json", None)]
    );

    // extends as an array, the last entry that gives paths winning, a path without .json.
    let array = [
        (
            "tsconfig.json",
            "{ \"extends\": [\"./tsconfig.paths\", \"./tsconfig.strict.json\"] }",
        ),
        (
            "tsconfig.strict.json",
            "{ \"compilerOptions\": { \"strict\": true } }",
        ),
        (
            "tsconfig.paths.json",
            "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"] } } }",
        ),
    ];
    assert_eq!(check("import-alias", VITE, &array), vec![]);
    let string = [
        ("tsconfig.json", "{ \"extends\": \"./tsconfig.base\" }"),
        (
            "tsconfig.base.json",
            "{ \"compilerOptions\": { \"paths\": { \"~/*\": [\"./src/*\"] } } }",
        ),
    ];
    assert_eq!(
        check("import-alias", VITE, &string),
        vec![
            row("tsconfig", "tsconfig.base.json", None),
            row("tsconfig", "tsconfig.base.json", None),
        ]
    );
}

#[test]
fn import_alias_reads_each_vite_config_name_and_alias_form() {
    // Vite looks up .cjs and .cts too: a configuration there without the alias is reported.
    for name in ["vite.config.cjs", "vite.config.cts"] {
        let files = [
            TSCONFIG,
            (name, "module.exports = { resolve: { alias: {} } };\n"),
        ];
        assert_eq!(
            check("import-alias", VITE, &files),
            vec![row("vite", name, None)],
            "{name}"
        );
    }

    let config = |alias: &str| {
        format!(
            "import path from \"node:path\";\nconst srcPath = path.resolve(__dirname, \"./src\");\nconst aliases = {{ \"@\": srcPath }};\nexport default {{ resolve: {{ alias: {alias} }} }};\n"
        )
    };
    // A regular expression for @/, and values the rule cannot read without running the file.
    for alias in [
        "[{ find: /^@\\//, replacement: path.resolve(__dirname, \"./src\") }]",
        "{ \"@\": srcPath }",
        "aliases",
    ] {
        let text = config(alias);
        assert_eq!(
            check(
                "import-alias",
                VITE,
                &[TSCONFIG, ("vite.config.ts", text.as_str())]
            ),
            vec![],
            "{alias}"
        );
    }
    let elsewhere = config("[{ find: /^@\\//, replacement: \"/lib\" }]");
    assert_eq!(
        check(
            "import-alias",
            VITE,
            &[TSCONFIG, ("vite.config.ts", elsewhere.as_str())]
        ),
        vec![row("vite", "vite.config.ts", None)]
    );
}

#[test]
fn import_alias_reports_a_missing_wrong_or_second_alias() {
    let no_paths = [("tsconfig.json", "{ \"compilerOptions\": {} }")];
    assert_eq!(
        check("import-alias", NEXT, &no_paths),
        vec![row("tsconfig", "tsconfig.json", None)]
    );

    let wrong = [(
        "tsconfig.json",
        "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./app/*\"], \"~/*\": [\"./src/*\"] } } }",
    )];
    let said: Vec<String> = run_raw("import-alias", "{}", r#"{ "pack": "nextjs" }"#, &wrong)
        .expect("the rule runs")
        .into_iter()
        .map(|finding| finding.message)
        .collect();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said.iter().any(|message| message.contains("./app/*")));
    assert!(said.iter().any(|message| message.contains("~/*")));

    // The Vite configuration without its alias, and with an alias to another folder.
    let no_alias = [
        TSCONFIG,
        (
            "vite.config.ts",
            "export default { resolve: { alias: { \"@\": \"/lib\" } } };\n",
        ),
    ];
    assert_eq!(
        check("import-alias", VITE, &no_alias),
        vec![row("vite", "vite.config.ts", None)]
    );
}

#[test]
fn route_config_holds_a_vite_app_to_the_route_folders() {
    let files = [TSCONFIG, VITE_CONFIG];
    assert_eq!(check("route-config", VITE, &files), vec![]);
    let legacy_name = [
        TSCONFIG,
        (
            "vite.config.ts",
            "import { TanStackRouterVite } from \"@tanstack/router-plugin/vite\";\nexport default { plugins: [TanStackRouterVite({ routesDirectory: \"src/app/routes\", generatedRouteTree: \"src/app/route-tree.gen.ts\" })] };\n",
        ),
    ];
    assert_eq!(check("route-config", VITE, &legacy_name), vec![]);

    let config = |options: &str| {
        format!(
            "import {{ tanstackRouter }} from \"@tanstack/router-plugin/vite\";\nexport default {{ plugins: [tanstackRouter({options})] }};\n"
        )
    };
    let elsewhere = config(
        r#"{ routesDirectory: "./src/routes", generatedRouteTree: "./src/app/route-tree.gen.ts" }"#,
    );
    assert_eq!(
        check(
            "route-config",
            VITE,
            &[TSCONFIG, ("vite.config.ts", elsewhere.as_str())]
        ),
        vec![row("routes-directory", "vite.config.ts", None)]
    );
    let defaults = config(r#"{ routesDirectory: "./src/app/routes" }"#);
    assert_eq!(
        check(
            "route-config",
            VITE,
            &[TSCONFIG, ("vite.config.ts", defaults.as_str())]
        ),
        vec![row("route-tree", "vite.config.ts", None)]
    );
    assert_eq!(
        check(
            "route-config",
            VITE,
            &[
                TSCONFIG,
                ("vite.config.ts", "export default { plugins: [] };\n")
            ]
        ),
        vec![row("plugin", "vite.config.ts", None)]
    );
    assert_eq!(
        check("route-config", VITE, &without(&files, "vite.config.ts")),
        vec![row("plugin", "vite.config.ts", None)]
    );

    let no_plugin = [TSCONFIG];
    assert_eq!(check("route-config", NEXT, &no_plugin), vec![]);
    assert_eq!(check("route-config", LIBRARY, &no_plugin), vec![]);
}

/// A Vite configuration of a `TanStack` Start app that passes `options` to Start's plugin.
fn start_config(options: &str) -> String {
    format!(
        "import {{ tanstackStart }} from \"@tanstack/react-start/plugin/vite\";\nexport default {{ resolve: {{ tsconfigPaths: true }}, plugins: [tanstackStart({options})] }};\n"
    )
}

/// The findings of `rule` in the pack `tanstack-start` on the Vite configuration `config`.
fn start_check(rule: &str, config: &str) -> Vec<support::Row> {
    check(rule, START, &[TSCONFIG, ("vite.config.ts", config)])
}

/// The router options of a `TanStack` Start app, as the standard wants them.
const START_ROUTER: &str =
    r#"router: { routesDirectory: "app/routes", generatedRouteTree: "app/route-tree.gen.ts" }"#;

#[test]
fn import_alias_passes_vite_s_own_tsconfig_paths() {
    let start = start_config("");
    for pack in [START, VITE, NEXT] {
        for passing in [
            start.as_str(),
            "export default { resolve: { tsconfigPaths: true } };\n",
            "export default { resolve: { tsconfigPaths: true } satisfies UserConfig[\"resolve\"] };\n",
        ] {
            let files = [TSCONFIG, ("vite.config.ts", passing)];
            assert_eq!(check("import-alias", pack, &files), vec![], "{pack}");
        }
        // Off, or not Vite's option of that name.
        for wrong in [
            "export default { resolve: { tsconfigPaths: false } };\n",
            "export default { tsconfigPaths: true };\n",
        ] {
            let files = [TSCONFIG, ("vite.config.ts", wrong)];
            assert_eq!(
                check("import-alias", pack, &files),
                vec![row("vite", "vite.config.ts", None)],
                "{pack} {wrong}"
            );
            assert_eq!(
                helps("import-alias", pack, &files),
                [
                    "set resolve.tsconfigPaths to true (Vite 8 or later), or add resolve.alias { \"@\": <the path of src> }"
                ],
                "{pack}"
            );
        }
    }
}

#[test]
fn route_config_holds_a_start_app_to_its_plugin_and_the_route_folders() {
    let passing = [
        format!("{{ {START_ROUTER} }}"),
        r#"{ router: { routesDirectory: "./app/routes", generatedRouteTree: "./app/route-tree.gen.ts" } }"#
            .to_owned(),
    ];
    for options in &passing {
        assert_eq!(
            start_check("route-config", &start_config(options)),
            vec![],
            "{options}"
        );
    }

    let both = [
        row("route-tree", "vite.config.ts", None),
        row("routes-directory", "vite.config.ts", None),
    ];
    for options in [
        // Start's defaults are other folders.
        "",
        // Right for tanstackRouter: Start would read src/src/app/routes.
        r#"{ router: { routesDirectory: "./src/app/routes", generatedRouteTree: "./src/app/route-tree.gen.ts" } }"#,
        // Outside router, where Start does not read them.
        r#"{ routesDirectory: "app/routes", generatedRouteTree: "app/route-tree.gen.ts" }"#,
    ] {
        assert_eq!(
            start_check("route-config", &start_config(options)),
            both,
            "{options}"
        );
    }

    // The router's plugin is no replacement for Start's, and does not run beside it.
    let mut said = messages("route-config", START, &[TSCONFIG, VITE_CONFIG]);
    said.sort();
    assert_eq!(
        said,
        [
            "vite.config.ts does not run TanStack Start's plugin of @tanstack/react-start/plugin/vite",
            "vite.config.ts runs TanStack Router's plugin of @tanstack/router-plugin/vite, which tanstackStart runs itself",
        ]
    );
    let beside = start_config(&format!("{{ {START_ROUTER} }}), tanstackRouter({{}}")).replacen(
        "import",
        "import { tanstackRouter } from \"@tanstack/router-plugin/vite\";\nimport",
        1,
    );
    assert_eq!(
        start_check("route-config", &beside),
        vec![row("plugin", "vite.config.ts", None)]
    );
    assert_eq!(
        check("route-config", START, &[TSCONFIG]),
        vec![row("plugin", "vite.config.ts", None)]
    );
}

#[test]
fn route_config_says_when_it_cannot_read_a_start_app_s_options() {
    // Written out, with TypeScript's words around the literals.
    for options in [
        format!("{{ {START_ROUTER} }} satisfies Options"),
        format!("({{ {START_ROUTER} }} as const)"),
        r#"{ router: { routesDirectory: "app/routes" as const, generatedRouteTree: ("app/route-tree.gen.ts") } satisfies Router }"#
            .to_owned(),
        // A spread beside the written options does not hide them.
        format!("{{ ...shared, {START_ROUTER} }}"),
    ] {
        assert_eq!(
            start_check("route-config", &start_config(&options)),
            vec![],
            "{options}"
        );
    }

    let said = |options: &str| {
        let config = start_config(options);
        let mut said = messages(
            "route-config",
            START,
            &[TSCONFIG, ("vite.config.ts", config.as_str())],
        );
        said.sort();
        said
    };
    let unread = [
        "vite.config.ts does not write router.generatedRouteTree out as a literal, so the rule cannot read it",
        "vite.config.ts does not write router.routesDirectory out as a literal, so the rule cannot read it",
    ];
    for options in [
        "options",
        "{ ...shared }",
        "{ router }",
        "{ router: { ...shared } }",
        "{ router: { routesDirectory: routes, generatedRouteTree: tree } }",
    ] {
        assert_eq!(said(options), unread, "{options}");
    }
    let config = start_config("{ router }");
    let mut help = helps(
        "route-config",
        START,
        &[TSCONFIG, ("vite.config.ts", config.as_str())],
    );
    help.sort();
    assert_eq!(
        help,
        [
            "write router: { generatedRouteTree: \"app/route-tree.gen.ts\" } in the call of tanstackStart, not through a variable or a spread",
            "write router: { routesDirectory: \"app/routes\" } in the call of tanstackStart, not through a variable or a spread",
        ]
    );
    // An option that is not there is Start's default.
    let default = [
        "vite.config.ts leaves router.generatedRouteTree to Start's default, which is not app/route-tree.gen.ts",
        "vite.config.ts leaves router.routesDirectory to Start's default, which is not app/routes",
    ];
    for options in ["", "{}", "{ router: {} }"] {
        assert_eq!(said(options), default, "{options}");
    }

    // A plain Vite app keeps its text.
    let config = "import { tanstackRouter } from \"@tanstack/router-plugin/vite\";\nexport default { plugins: [tanstackRouter(options)] };\n";
    let mut router = messages(
        "route-config",
        VITE,
        &[TSCONFIG, ("vite.config.ts", config)],
    );
    router.sort();
    assert_eq!(
        router,
        [
            "vite.config.ts leaves generatedRouteTree to the plugin's default, which is not ./src/app/route-tree.gen.ts",
            "vite.config.ts leaves routesDirectory to the plugin's default, which is not ./src/app/routes",
        ]
    );
}

#[test]
fn route_config_keeps_a_start_app_s_entries_where_start_looks_for_them() {
    for option in [
        r#"srcDirectory: "./src/""#,
        r#"server: { entry: "./server.ts" }"#,
        r#"start: { entry: "start" }"#,
        r#"client: { base: "/assets" }"#,
        // Held in a variable, which the rule does not read.
        "server: { entry: serverEntry }",
    ] {
        let config = start_config(&format!("{{ {START_ROUTER}, {option} }}"));
        assert_eq!(start_check("route-config", &config), vec![], "{option}");
    }
    let router = START_ROUTER.replace("router: {", "router: { entry: \"./app/router.tsx\",");
    for options in [
        format!(r#"{{ {START_ROUTER}, srcDirectory: "app" }}"#),
        format!(r#"{{ {START_ROUTER}, start: {{ entry: "./app/start.ts" }} }}"#),
        format!(r#"{{ {START_ROUTER}, client: {{ entry: "./main.tsx" }} }}"#),
        format!(r#"{{ {START_ROUTER}, server: {{ entry: "./server-entry.ts" }} }}"#),
        format!("{{ {router} }}"),
    ] {
        assert_eq!(
            start_check("route-config", &start_config(&options)),
            vec![row("entry", "vite.config.ts", None)],
            "{options}"
        );
    }
}

#[test]
fn server_boundary_keeps_start_s_import_protection_on() {
    for protection in [
        "{ enabled: true }",
        r#"{ behavior: "error" }"#,
        r#"{ behavior: { dev: "mock", build: "error" } }"#,
        r#"{ client: { specifiers: ["pg"] } }"#,
        r#"{ client: { files: ["**/*.server.*", "**/db/**"] } }"#,
        // Not written out, so the rule cannot tell.
        "{ enabled: strict }",
        "{ client: { files: [...serverFiles] } }",
        "{ client: { files: [/\\.server\\./] } }",
        "protection",
    ] {
        let config = start_config(&format!("{{ importProtection: {protection} }}"));
        assert_eq!(
            start_check("server-boundary", &config),
            vec![],
            "{protection}"
        );
    }
    for protection in [
        "{ enabled: false }",
        r#"{ behavior: "mock" }"#,
        r#"{ behavior: { build: "mock" } }"#,
        r#"{ client: { files: ["**/db/**"] } }"#,
        "{ client: { files: [] } }",
        r#"{ behavior: "mock" as const } satisfies Protection"#,
    ] {
        let config = start_config(&format!("{{ importProtection: {protection} }}"));
        assert_eq!(
            start_check("server-boundary", &config),
            vec![row("protection", "vite.config.ts", None)],
            "{protection}"
        );
    }
}

#[test]
fn server_boundary_reports_nothing_for_the_other_packs() {
    let off = start_config("{ importProtection: { enabled: false } }");
    let files = [TSCONFIG, ("vite.config.ts", off.as_str())];
    assert_eq!(check("server-boundary", START, &files).len(), 1);
    for pack in [VITE, NEXT, LIBRARY] {
        assert_eq!(check("server-boundary", pack, &files), vec![], "{pack}");
    }
}

/// A `TanStack` Start app in SPA mode that publishes only its client build: Start's `spa` option, the
/// source directory written out, no server entry, no server function and no environment module. Its
/// screen is built from a kit of one part.
const START_SPA_APP: &[(&str, &str)] = &[
    TSCONFIG,
    (
        "package.json",
        r#"{ "dependencies": { "@tanstack/react-router": "1.172.1", "@tanstack/react-start": "1.170.3", "i18next": "26.0.0", "react": "19.0.0", "react-i18next": "17.0.0", "some-icons": "1.0.0" } }"#,
    ),
    (
        "vite.config.ts",
        "import { tanstackStart } from \"@tanstack/react-start/plugin/vite\";\nimport react from \"@vitejs/plugin-react\";\nimport { defineConfig } from \"vite\";\nexport default defineConfig({\n  resolve: { tsconfigPaths: true },\n  plugins: [\n    tanstackStart({\n      srcDirectory: \"src\",\n      router: { routesDirectory: \"./app/routes\", generatedRouteTree: \"./app/route-tree.gen.ts\" },\n      spa: { enabled: true, maskPath: \"/\", prerender: { outputPath: \"/index\", crawlLinks: false } },\n    }),\n    react(),\n  ],\n});\n",
    ),
    (
        "src/router.tsx",
        "import { createRouter } from \"@tanstack/react-router\";\nimport { routeTree } from \"@/app/route-tree.gen\";\nexport function getRouter() {\n  return createRouter({ routeTree });\n}\n",
    ),
    (
        "src/app/route-tree.gen.ts",
        "import { Route as rootRouteImport } from './routes/__root'\nimport { Route as IndexRouteImport } from './routes/index'\nexport const routeTree = rootRouteImport._addFileChildren({ IndexRoute: IndexRouteImport })\nimport type { getRouter } from '../router.tsx'\n",
    ),
    (
        "src/app/styles/globals.css",
        "@import \"./palette.css\";\nbody { color: var(--main); }\n",
    ),
    ("src/app/styles/palette.css", ":root { --main: #111; }\n"),
    (
        "src/app/routes/__root.tsx",
        "import { HeadContent, Outlet, Scripts, createRootRoute } from \"@tanstack/react-router\";\nimport globals from \"@/app/styles/globals.css?url\";\nexport const Route = createRootRoute({\n  head: () => ({ links: [{ rel: \"stylesheet\", href: globals }] }),\n  component: () => <html lang=\"en\"><head><HeadContent /></head><body><Outlet /><Scripts /></body></html>,\n});\n",
    ),
    (
        "src/app/routes/index.tsx",
        "import { createFileRoute } from \"@tanstack/react-router\";\nimport { HomePage } from \"@/pages/home\";\nexport const Route = createFileRoute(\"/\")({ component: HomePage });\n",
    ),
    (
        "src/pages/home/index.ts",
        "export { HomePage } from \"./ui/home-page\";\n",
    ),
    (
        "src/pages/home/ui/home-page.tsx",
        "import { Button } from \"@/shared/ui/button\";\nexport function HomePage() {\n  return (\n    <main>\n      <Button className=\"mt-2 w-full\" />\n    </main>\n  );\n}\n",
    ),
    (
        "src/shared/ui/button/index.ts",
        "export { Button } from \"./button\";\n",
    ),
    (
        "src/shared/ui/button/button.tsx",
        "import { Star } from \"some-icons\";\nexport function Button({ className }: { className?: string }) {\n  return (\n    <button className={className}>\n      <Star />\n    </button>\n  );\n}\n",
    ),
    (
        "src/shared/ui/button/button.stories.tsx",
        "import { Button } from \"./button\";\nexport default { component: Button };\nexport const Rest = {};\n",
    ),
    (
        "src/shared/ui/catalog.md",
        "| Part | For | Stories |\n| --- | --- | --- |\n| `button` | An act. | `Rest` |\n",
    ),
    ("test/screens/light/button/rest.png", ""),
];

#[test]
fn a_start_app_in_spa_mode_passes_every_rule() {
    let info = gate_sdk::describe(&frontend::PLUGIN);
    assert!(!info.rules.is_empty(), "the plugin has rules");
    for rule in &info.rules {
        let options = match rule.name.as_str() {
            "kit-packages" => r#"{ "packages": ["some-icons"] }"#,
            "kit-catalog" => r#"{ "catalog": "src/shared/ui/catalog.md" }"#,
            "colors" => r#"{ "values": ["src/app/styles/palette.css"] }"#,
            "story-pictures" => r#"{ "folder": "test/screens", "themes": ["light"] }"#,
            _ => "{}",
        };
        let found = run_raw(
            &rule.name,
            options,
            r#"{ "pack": "tanstack-start", "kit": "src/shared/ui" }"#,
            START_SPA_APP,
        )
        .expect("the rule runs");
        assert_eq!(found, vec![], "{}", rule.name);
    }
    // The rules read this configuration: with another source directory the same app fails.
    let moved: Vec<(&str, String)> = START_SPA_APP
        .iter()
        .map(|(path, text)| {
            (
                *path,
                text.replace("srcDirectory: \"src\"", "srcDirectory: \"web\""),
            )
        })
        .collect();
    let moved: Vec<(&str, &str)> = moved
        .iter()
        .map(|(path, text)| (*path, text.as_str()))
        .collect();
    assert_eq!(
        check("route-config", START, &moved),
        vec![row("entry", "vite.config.ts", None)]
    );
}

/// A `package.json` with `dependencies` and `devDependencies`.
fn manifest(dependencies: &[&str], development: &[&str]) -> String {
    let list = |names: &[&str]| {
        names
            .iter()
            .map(|name| format!("\"{name}\": \"1.0.0\""))
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!(
        "{{ \"name\": \"app\", \"dependencies\": {{ {} }}, \"devDependencies\": {{ {} }} }}",
        list(dependencies),
        list(development)
    )
}

#[test]
fn packages_allows_one_tool_per_job_and_the_pack_s_choices() {
    let vite = manifest(
        &[
            "react",
            "axios",
            "zustand",
            "@tanstack/react-router",
            "react-i18next",
            "i18next",
            "@emotion/react",
            "@emotion/styled",
        ],
        &["vite", "typescript"],
    );
    assert_eq!(
        check("packages", VITE, &[("package.json", vite.as_str())]),
        vec![]
    );
    let next = manifest(
        &["next", "next-intl", "ky"],
        &["tailwindcss", "@tailwindcss/postcss"],
    );
    assert_eq!(
        check("packages", NEXT, &[("package.json", next.as_str())]),
        vec![]
    );
    let library = manifest(&["react-i18next"], &["sass"]);
    assert_eq!(
        check("packages", LIBRARY, &[("package.json", library.as_str())]),
        vec![]
    );
}

#[test]
fn packages_reports_two_tools_of_a_job_and_a_tool_the_pack_does_not_use() {
    let two = manifest(
        &[
            "axios",
            "zustand",
            "@tanstack/react-router",
            "ky",
            "@reduxjs/toolkit",
        ],
        &[],
    );
    let said = messages("packages", VITE, &[("package.json", two.as_str())]);
    assert_eq!(
        check("packages", VITE, &[("package.json", two.as_str())]),
        vec![
            row("job", "package.json", None),
            row("job", "package.json", None),
        ]
    );
    assert!(
        said.iter().any(|message| message.contains("axios, ky"))
            && said
                .iter()
                .any(|message| message.contains("redux, zustand")),
        "{said:?}"
    );

    let vite = manifest(&["react-router-dom"], &[]);
    assert_eq!(
        check("packages", VITE, &[("package.json", vite.as_str())]),
        vec![row("pack", "package.json", None)]
    );
    let next = manifest(&["next", "react-i18next"], &[]);
    assert_eq!(
        check("packages", NEXT, &[("package.json", next.as_str())]),
        vec![row("pack", "package.json", None)]
    );
    let library = manifest(&["wouter"], &[]);
    assert_eq!(
        check("packages", LIBRARY, &[("package.json", library.as_str())]),
        vec![row("pack", "package.json", None)]
    );

    let custom = r#"{ "jobs": { "charts": { "recharts": ["recharts"], "chartjs": ["chart.js", "react-chartjs-2"] } } }"#;
    let charts = manifest(&["recharts", "react-chartjs-2", "axios", "ky"], &[]);
    assert_eq!(
        check_with(
            "packages",
            VITE,
            custom,
            &[("package.json", charts.as_str())]
        ),
        vec![row("job", "package.json", None)]
    );
}

#[test]
fn packages_counts_what_the_build_ships() {
    // devDependencies are tools of the build, not of the app.
    let development = manifest(
        &["axios", "@tanstack/react-router"],
        &["ky", "react-router-dom"],
    );
    assert_eq!(
        check("packages", VITE, &[("package.json", development.as_str())]),
        vec![]
    );
    // peerDependencies count in a library, which asks the app for them, and not in an app.
    let peer = r#"{ "name": "lib", "peerDependencies": { "react-router-dom": "1.0.0" } }"#;
    assert_eq!(
        check("packages", LIBRARY, &[("package.json", peer)]),
        vec![row("pack", "package.json", None)]
    );
    assert_eq!(check("packages", VITE, &[("package.json", peer)]), vec![]);
}

#[test]
fn packages_counts_a_required_companion_as_part_of_its_package() {
    // MUI requires Emotion beside it; Tailwind is then the one styling tool chosen.
    let material = manifest(
        &[
            "@mui/material",
            "@emotion/react",
            "@emotion/styled",
            "tailwindcss",
        ],
        &[],
    );
    assert_eq!(
        check("packages", VITE, &[("package.json", material.as_str())]),
        vec![]
    );
    let emotion = manifest(&["@emotion/react", "@emotion/styled", "tailwindcss"], &[]);
    assert_eq!(
        check("packages", VITE, &[("package.json", emotion.as_str())]),
        vec![row("job", "package.json", None)]
    );
}
