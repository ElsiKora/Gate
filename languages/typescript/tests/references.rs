//! Imports resolved through the `references` of the configured tsconfig: whose `paths` answer for
//! which file, and what a tree without the alias in a reference keeps.

use gate_typescript::{Allocator, MemorySource, Settings, TypeScript, UnreadableBase};

/// The root tsconfig of a stock Vite app.
const SOLUTION: (&str, &str) = (
    "tsconfig.json",
    r#"{ "files": [], "references": [{ "path": "./tsconfig.app.json" }, { "path": "./tsconfig.node.json" }] }"#,
);
/// The same, with the tsconfig that has no alias first.
const NODE_FIRST: (&str, &str) = (
    "tsconfig.json",
    r#"{ "files": [], "references": [{ "path": "tsconfig.node.json" }, { "path": "tsconfig.app.json" }] }"#,
);
const APP: (&str, &str) = (
    "tsconfig.app.json",
    r#"{ "compilerOptions": { "paths": { "@/*": ["./src/*"] } }, "include": ["src"], "exclude": ["src/**/*.test.ts"] }"#,
);
const NODE: (&str, &str) = (
    "tsconfig.node.json",
    r#"{ "compilerOptions": { "module": "ESNext" }, "include": ["vite.config.ts"] }"#,
);
const SOURCES: &[&str] = &[
    "src/a.ts",
    "src/app.ts",
    "src/app.test.ts",
    "src/ui/index.ts",
    "vite.config.ts",
];

/// The configuration files `configs` and an empty module at each of `paths`.
fn source(configs: &[(&str, &str)], paths: &[&str]) -> MemorySource {
    MemorySource::new(
        configs
            .iter()
            .copied()
            .chain(paths.iter().map(|path| (*path, "export {};\n"))),
    )
}

/// What each `(importer, specifier)` resolves to.
fn resolved(
    configs: &[(&str, &str)],
    paths: &[&str],
    imports: &[(&str, &str)],
) -> Vec<Option<String>> {
    let source = source(configs, paths);
    let allocator = Allocator::default();
    let typescript = TypeScript::new(&source, Settings::default(), &allocator);
    imports
        .iter()
        .map(|(importer, specifier)| typescript.resolve(importer, specifier).expect("resolves"))
        .collect()
}

#[test]
fn the_reference_that_names_the_file_answers_for_it_in_either_order() {
    let imports = [
        ("src/app.ts", "@/a"),
        ("src/app.ts", "@/a.js"),
        ("src/app.ts", "@/ui"),
        ("src/app.ts", "@/gone"),
        ("src/app.ts", "react"),
        ("src/app.ts", "./a"),
        ("src/app.ts", "./gone"),
        // `tsconfig.node.json` names this file and has no alias.
        ("vite.config.ts", "@/a"),
        ("vite.config.ts", "./src/a"),
    ];
    let expected = [
        Some("src/a.ts".to_owned()),
        Some("src/a.ts".to_owned()),
        Some("src/ui/index.ts".to_owned()),
        None,
        None,
        Some("src/a.ts".to_owned()),
        None,
        None,
        Some("src/a.ts".to_owned()),
    ];
    for root in [SOLUTION, NODE_FIRST] {
        assert_eq!(
            resolved(&[root, APP, NODE], SOURCES, &imports),
            expected,
            "{root:?}"
        );
        // A project below the repository's root, as in a monorepo.
        let source = source(&[root, APP, NODE], SOURCES);
        let allocator = Allocator::default();
        let typescript =
            TypeScript::new(&source, Settings::default(), &allocator).in_project("apps/web");
        assert_eq!(
            typescript.resolve("src/app.ts", "@/a").expect("resolves"),
            Some("src/a.ts".to_owned())
        );
    }
}

#[test]
fn a_file_no_reference_names_gets_the_answer_they_agree_on() {
    // `exclude` leaves the test out; the one reference with the alias answers.
    assert_eq!(
        resolved(
            &[SOLUTION, APP, NODE],
            SOURCES,
            &[("src/app.test.ts", "@/a")]
        ),
        [Some("src/a.ts".to_owned())]
    );

    let root = (
        "tsconfig.json",
        r#"{ "files": [], "references": [{ "path": "./tsconfig.web.json" }, { "path": "./tsconfig.admin.json" }] }"#,
    );
    let web = (
        "tsconfig.web.json",
        r#"{ "compilerOptions": { "paths": { "@/*": ["./web/*"], "~/*": ["./web/*"] } }, "include": ["web"] }"#,
    );
    let admin = (
        "tsconfig.admin.json",
        r#"{ "compilerOptions": { "paths": { "@/*": ["./admin/*"] } }, "include": ["admin"] }"#,
    );
    let paths = [
        "web/a.ts",
        "web/only.ts",
        "admin/a.ts",
        "admin/b.ts",
        "tools/run.ts",
    ];
    assert_eq!(
        resolved(
            &[root, web, admin],
            &paths,
            &[
                ("web/only.ts", "@/a"),
                ("admin/b.ts", "@/a"),
                // Named by neither: the two differ about `@/a`, and one alone has the others.
                ("tools/run.ts", "@/a"),
                ("tools/run.ts", "@/only"),
                ("tools/run.ts", "~/a"),
            ]
        ),
        [
            Some("web/a.ts".to_owned()),
            Some("admin/a.ts".to_owned()),
            None,
            Some("web/only.ts".to_owned()),
            Some("web/a.ts".to_owned()),
        ]
    );
}

#[test]
fn the_configured_tsconfig_answers_first() {
    // An older Vite template: the alias at the root, and a reference without one.
    let root = (
        "tsconfig.json",
        r#"{ "compilerOptions": { "paths": { "@/*": ["./src/*"] } }, "include": ["src"], "references": [{ "path": "./tsconfig.node.json" }] }"#,
    );
    assert_eq!(
        resolved(
            &[root, NODE],
            SOURCES,
            &[("src/app.ts", "@/a"), ("vite.config.ts", "@/a")]
        ),
        [Some("src/a.ts".to_owned()), Some("src/a.ts".to_owned())]
    );
    // A solution file with `paths` of its own keeps them, also where the reference has others.
    let both = (
        "tsconfig.json",
        r#"{ "files": [], "compilerOptions": { "paths": { "@/*": ["./old/*"] } }, "references": [{ "path": "./tsconfig.app.json" }] }"#,
    );
    let paths = ["old/a.ts", "src/a.ts", "src/b.ts", "src/app.ts"];
    assert_eq!(
        resolved(
            &[both, APP],
            &paths,
            &[("src/app.ts", "@/a"), ("src/app.ts", "@/b")]
        ),
        [Some("old/a.ts".to_owned()), Some("src/b.ts".to_owned())]
    );
}

#[test]
fn a_project_the_tsconfig_depends_on_answers_for_its_own_files_alone() {
    let root = (
        "tsconfig.json",
        r#"{ "include": ["src"], "references": [{ "path": "./lib" }, { "path": "./tsconfig.tools.json" }] }"#,
    );
    let lib = (
        "lib/tsconfig.json",
        r#"{ "compilerOptions": { "paths": { "@lib/*": ["./src/*"] } }, "references": [{ "path": "./deep/tsconfig.deep.json" }, { "path": ".." }] }"#,
    );
    let deep = (
        "lib/deep/tsconfig.deep.json",
        r#"{ "compilerOptions": { "paths": { "@deep/*": ["./*"] } } }"#,
    );
    let tools = (
        "tsconfig.tools.json",
        r#"{ "compilerOptions": { "paths": { "@tools/*": ["./tools/*"] } }, "include": ["tools"] }"#,
    );
    let paths = [
        "src/app.ts",
        "lib/src/a.ts",
        "lib/src/b.ts",
        "tools/a.ts",
        "tools/b.ts",
    ];
    assert_eq!(
        resolved(
            &[root, lib, deep, tools],
            &paths,
            &[
                // The configured tsconfig names this file, and it has no alias.
                ("src/app.ts", "@lib/a"),
                ("src/app.ts", "@tools/a"),
                ("lib/src/b.ts", "@lib/a"),
                ("tools/b.ts", "@tools/a"),
            ]
        ),
        [
            None,
            None,
            Some("lib/src/a.ts".to_owned()),
            Some("tools/a.ts".to_owned())
        ]
    );

    // A reference of a reference, below a solution file that names one alone.
    let solution = (
        "tsconfig.json",
        r#"{ "files": [], "references": [{ "path": "./tsconfig.all.json" }] }"#,
    );
    let all = (
        "tsconfig.all.json",
        r#"{ "files": [], "references": [{ "path": "./tsconfig.app.json" }, { "path": "./tsconfig.json" }] }"#,
    );
    assert_eq!(
        resolved(&[solution, all, APP], SOURCES, &[("src/app.ts", "@/a")]),
        [Some("src/a.ts".to_owned())]
    );
}

#[test]
fn a_reference_that_cannot_be_read_is_left_out() {
    let root = (
        "tsconfig.json",
        r#"{ "files": [], "references": [{ "path": "../shared" }, { "path": "./gone.json" }, { "path": "." }, { "path": "/etc/tsconfig.json" }, { "path": "./tsconfig.app.json" }] }"#,
    );
    let tree = source(&[root, APP], SOURCES);
    let allocator = Allocator::default();
    let typescript = TypeScript::new(&tree, Settings::default(), &allocator).in_project("apps/web");
    assert_eq!(
        typescript.resolve("src/app.ts", "@/a").expect("resolves"),
        Some("src/a.ts".to_owned())
    );
    assert_eq!(typescript.unreadable_bases(), []);

    // A grant that covers it changes nothing: neither its alias nor its base is read.
    let shared = (
        "../shared/tsconfig.json",
        r#"{ "extends": "../gone.json", "compilerOptions": { "paths": { "@/*": ["../web/old/*"], "@shared/*": ["../web/src/*"] } }, "include": ["../web/src"] }"#,
    );
    let granted = source(&[root, APP, shared], SOURCES);
    let typescript =
        TypeScript::new(&granted, Settings::default(), &allocator).in_project("apps/web");
    let resolve = |specifier: &str| {
        typescript
            .resolve("src/app.ts", specifier)
            .expect("resolves")
    };
    assert_eq!(resolve("@/a"), Some("src/a.ts".to_owned()));
    assert_eq!(resolve("@shared/a"), None);
    assert_eq!(typescript.unreadable_bases(), []);
}

#[test]
fn a_base_url_of_a_reference_names_only_files_that_are_there() {
    let app = (
        "tsconfig.app.json",
        r#"{ "compilerOptions": { "baseUrl": "./src" }, "include": ["src"] }"#,
    );
    let imports = [("src/app.ts", "react"), ("src/app.ts", "a")];
    assert_eq!(
        resolved(&[SOLUTION, app, NODE], SOURCES, &imports),
        [None, Some("src/a.ts".to_owned())]
    );
    // As in the compiler, a file of the package's name below the `baseUrl` is what the import names.
    let paths = ["src/a.ts", "src/app.ts", "src/react.ts"];
    assert_eq!(
        resolved(&[SOLUTION, app, NODE], &paths, &imports),
        [Some("src/react.ts".to_owned()), Some("src/a.ts".to_owned())]
    );
}

#[test]
fn a_reference_takes_its_paths_and_its_include_from_its_base() {
    let base = (
        "config/base.json",
        r#"{ "compilerOptions": { "paths": { "@/*": ["../src/*"] } }, "include": ["../src"] }"#,
    );
    let app = ("tsconfig.app.json", r#"{ "extends": "./config/base" }"#);
    assert_eq!(
        resolved(
            &[SOLUTION, app, base, NODE],
            SOURCES,
            &[("src/app.ts", "@/a"), ("vite.config.ts", "@/a")]
        ),
        [Some("src/a.ts".to_owned()), None]
    );

    // A base outside the project that the source does not give is listed with the reference.
    let app = (
        "tsconfig.app.json",
        r#"{ "extends": "../../tsconfig.base.json", "include": ["src"] }"#,
    );
    let source = source(&[SOLUTION, app, NODE], SOURCES);
    let allocator = Allocator::default();
    let typescript =
        TypeScript::new(&source, Settings::default(), &allocator).in_project("apps/web");
    assert_eq!(
        typescript.resolve("src/app.ts", "@/a").expect("resolves"),
        None
    );
    assert_eq!(
        typescript.unreadable_bases(),
        [UnreadableBase {
            tsconfig: "tsconfig.app.json".to_owned(),
            extends: "../../tsconfig.base.json".to_owned(),
            path: Some("../../tsconfig.base.json".to_owned()),
            repository: Some("tsconfig.base.json".to_owned()),
        }]
    );
}

#[test]
fn a_reference_that_is_not_json_is_an_error_once_an_import_asks_it() {
    let app = ("tsconfig.app.json", "{ \"compilerOptions\": \n");
    let source = source(&[SOLUTION, app, NODE], SOURCES);
    let allocator = Allocator::default();
    let typescript = TypeScript::new(&source, Settings::default(), &allocator);
    assert_eq!(
        typescript.resolve("src/app.ts", "./a").expect("resolves"),
        Some("src/a.ts".to_owned())
    );
    let error = typescript
        .resolve("src/app.ts", "@/a")
        .expect_err("the reference cannot be read");
    assert!(error.message().contains("tsconfig.app.json"), "{error}");
    assert!(!error.message().contains("/gate/"), "{error}");
}

/// What an alias stands for: the paths, and whether an entry of `paths` names it.
type Target = (Vec<String>, bool);

/// The targets of each `(importer, specifier)`.
fn targets(configs: &[(&str, &str)], imports: &[(&str, &str)]) -> Vec<Vec<Target>> {
    let source = source(configs, SOURCES);
    let allocator = Allocator::default();
    let typescript = TypeScript::new(&source, Settings::default(), &allocator);
    imports
        .iter()
        .map(|(importer, specifier)| {
            typescript
                .alias_targets(importer, specifier)
                .expect("maps")
                .into_iter()
                .map(|targets| (targets.paths, targets.named))
                .collect()
        })
        .collect()
}

#[test]
fn the_targets_of_an_alias_come_in_the_order_an_import_asks() {
    let one = |path: &str, named: bool| (vec![path.to_owned()], named);
    assert_eq!(
        targets(
            &[SOLUTION, APP, NODE],
            &[
                ("src/app.ts", "@/*/index.ts"),
                ("vite.config.ts", "@/*.ts"),
                ("src/app.ts", "~/*.ts"),
            ]
        ),
        [vec![one("src/*/index.ts", true)], vec![], vec![]]
    );

    // The configured tsconfig first, by its `paths` and by its `baseUrl`.
    for (options, first) in [
        (r#""paths": { "@/*": ["./old/*"] }"#, one("old/*.ts", true)),
        (r#""baseUrl": "./old""#, one("old/@/*.ts", false)),
    ] {
        let root = format!(
            r#"{{ "files": [], "compilerOptions": {{ {options} }}, "references": [{{ "path": "./tsconfig.app.json" }}] }}"#
        );
        assert_eq!(
            targets(
                &[("tsconfig.json", root.as_str()), APP],
                &[("src/app.ts", "@/*.ts")]
            ),
            [vec![first, one("src/*.ts", true)]]
        );
    }

    // Of two that answer for a file neither names, the one whose `paths` name the alias; a `baseUrl`
    // maps any specifier and is no other opinion.
    let node = (
        "tsconfig.node.json",
        r#"{ "compilerOptions": { "baseUrl": "." }, "include": ["vite.config.ts"] }"#,
    );
    assert_eq!(
        targets(
            &[SOLUTION, APP, node],
            &[
                ("src/app.test.ts", "@/*.ts"),
                ("src/app.test.ts", "src/*.ts")
            ]
        ),
        [vec![one("src/*.ts", true)], vec![one("src/*.ts", false)]]
    );

    // The configured tsconfig is asked first, and its `baseUrl` does not speak against the
    // reference's for a file that neither names.
    let root = (
        "tsconfig.json",
        r#"{ "files": [], "compilerOptions": { "baseUrl": "." }, "references": [{ "path": "./tsconfig.app.json" }] }"#,
    );
    let app = (
        "tsconfig.app.json",
        r#"{ "compilerOptions": { "baseUrl": "./src" }, "include": ["src"] }"#,
    );
    assert_eq!(
        targets(&[root, app], &[("tools/run.ts", "themes/*/theme.ts")]),
        [vec![
            one("themes/*/theme.ts", false),
            one("src/themes/*/theme.ts", false),
        ]]
    );
}

#[test]
fn an_inherited_list_of_files_is_read_from_the_folder_of_the_file_that_writes_it() {
    let root = (
        "tsconfig.json",
        r#"{ "files": [], "references": [{ "path": "./tsconfig.web.json" }, { "path": "./tsconfig.admin.json" }] }"#,
    );
    let web = ("tsconfig.web.json", r#"{ "extends": "./config/web" }"#);
    let admin = ("tsconfig.admin.json", r#"{ "extends": "./config/admin" }"#);
    let paths = [
        "web/a.ts",
        "web/b.ts",
        "web/old/c.ts",
        "admin/a.ts",
        "admin/b.ts",
    ];
    let imports = [
        ("web/b.ts", "@/a"),
        ("admin/b.ts", "@/a"),
        // Left out of both, and the two differ.
        ("web/old/c.ts", "@/a"),
    ];
    let expected = [
        Some("web/a.ts".to_owned()),
        Some("admin/a.ts".to_owned()),
        None,
    ];
    for (include, files, exclude) in [
        ("../web", "../admin/b.ts", "../web/old"),
        (
            "${configDir}/web",
            "${configDir}/admin/b.ts",
            "${configDir}/web/old/",
        ),
    ] {
        let config_web = format!(
            r#"{{ "compilerOptions": {{ "paths": {{ "@/*": ["../web/*"] }} }}, "include": ["{include}"], "exclude": ["{exclude}"] }}"#
        );
        // `files` holds against `exclude`.
        let config_admin = format!(
            r#"{{ "compilerOptions": {{ "paths": {{ "@/*": ["../admin/*"] }} }}, "files": ["{files}"], "exclude": ["../admin"] }}"#
        );
        assert_eq!(
            resolved(
                &[
                    root,
                    web,
                    admin,
                    ("config/web.json", config_web.as_str()),
                    ("config/admin.json", config_admin.as_str()),
                ],
                &paths,
                &imports
            ),
            expected,
            "{include}"
        );
    }
}

#[test]
fn an_exclude_leaves_out_all_that_lies_below_what_it_matches() {
    let root = (
        "tsconfig.json",
        r#"{ "files": [], "references": [{ "path": "./tsconfig.app.json" }, { "path": "./tsconfig.old.json" }] }"#,
    );
    // Comments and a trailing comma, as the compiler allows them.
    let app = (
        "tsconfig.app.json",
        r#"{
  // the app
  "compilerOptions": { "paths": { "@/*": ["./src/new/*"], }, },
  "include": ["src"], /* and what is left out */
  "exclude": ["src/legacy-*", "src/v1.0"],
}"#,
    );
    let old = (
        "tsconfig.old.json",
        r#"{ "compilerOptions": { "paths": { "@/*": ["./src/old/*"] } }, "include": ["src/legacy-*/**/*", "src/v1.0/**/*"] }"#,
    );
    let paths = [
        "src/new/a.ts",
        "src/old/a.ts",
        "src/legacy-one/deep/b.ts",
        "src/v1.0/b.ts",
    ];
    assert_eq!(
        resolved(
            &[root, app, old],
            &paths,
            &[
                ("src/new/b.ts", "@/a"),
                ("src/legacy-one/deep/b.ts", "@/a"),
                ("src/v1.0/b.ts", "@/a"),
            ]
        ),
        [
            Some("src/new/a.ts".to_owned()),
            Some("src/old/a.ts".to_owned()),
            Some("src/old/a.ts".to_owned()),
        ]
    );
}
