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

fn some(path: &str) -> Option<String> {
    Some(path.to_owned())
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
        some("src/a.ts"),
        some("src/a.ts"),
        some("src/ui/index.ts"),
        None,
        None,
        some("src/a.ts"),
        None,
        None,
        some("src/a.ts"),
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
            some("src/a.ts")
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
        [some("src/a.ts")]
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
            some("web/a.ts"),
            some("admin/a.ts"),
            None,
            some("web/only.ts"),
            some("web/a.ts"),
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
        [some("src/a.ts"), some("src/a.ts")]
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
        [some("old/a.ts"), some("src/b.ts")]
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
        [None, None, some("lib/src/a.ts"), some("tools/a.ts")]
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
        [some("src/a.ts")]
    );
}

#[test]
fn a_reference_that_cannot_be_read_is_left_out() {
    let root = (
        "tsconfig.json",
        r#"{ "files": [], "references": [{ "path": "../shared" }, { "path": "./gone.json" }, { "path": "." }, { "path": "/etc/tsconfig.json" }, { "path": "./tsconfig.app.json" }] }"#,
    );
    let source = source(&[root, APP], SOURCES);
    let allocator = Allocator::default();
    let typescript =
        TypeScript::new(&source, Settings::default(), &allocator).in_project("apps/web");
    assert_eq!(
        typescript.resolve("src/app.ts", "@/a").expect("resolves"),
        some("src/a.ts")
    );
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
        [None, some("src/a.ts")]
    );
    // As in the compiler, a file of the package's name below the `baseUrl` is what the import names.
    let paths = ["src/a.ts", "src/app.ts", "src/react.ts"];
    assert_eq!(
        resolved(&[SOLUTION, app, NODE], &paths, &imports),
        [some("src/react.ts"), some("src/a.ts")]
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
        [some("src/a.ts"), None]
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
        some("src/a.ts")
    );
    let error = typescript
        .resolve("src/app.ts", "@/a")
        .expect_err("the reference cannot be read");
    assert!(error.message().contains("tsconfig.app.json"), "{error}");
    assert!(!error.message().contains("/gate/"), "{error}");
}

#[test]
fn the_targets_of_an_alias_follow_the_same_order() {
    let source = source(&[SOLUTION, APP, NODE], SOURCES);
    let allocator = Allocator::default();
    let typescript = TypeScript::new(&source, Settings::default(), &allocator);
    let targets = |importer: &str, specifier: &str| {
        let targets = typescript.alias_targets(importer, specifier).expect("maps");
        (targets.paths, targets.named)
    };
    assert_eq!(
        targets("src/app.ts", "@/*/index.ts"),
        (vec!["src/*/index.ts".to_owned()], true)
    );
    assert_eq!(targets("vite.config.ts", "@/*.ts"), (Vec::new(), false));
    assert_eq!(targets("src/app.ts", "~/*.ts"), (Vec::new(), false));
}
