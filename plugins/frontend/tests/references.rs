//! A stock Vite app, whose root tsconfig holds `references` alone and whose alias stands in
//! `tsconfig.app.json`: the rules that follow an import report what they report with the alias in
//! the root tsconfig.

mod support;

use support::{Row, check, row, run_raw};

const VITE: &str = "react-vite";
const START: &str = "tanstack-start";

/// The tsconfig with the alias of the standard, and one more.
const ALIAS: &str = r#"{ "compilerOptions": { "baseUrl": ".", "paths": { "@/*": ["./src/*"], "~/*": ["./src/*"] } }, "include": ["src"] }"#;

/// The alias in the root tsconfig.
const ROOT: &[(&str, &str)] = &[("tsconfig.json", ALIAS)];

/// The three files of a stock Vite app.
const STOCK: &[(&str, &str)] = &[
    (
        "tsconfig.json",
        r#"{ "files": [], "references": [{ "path": "./tsconfig.app.json" }, { "path": "./tsconfig.node.json" }] }"#,
    ),
    ("tsconfig.app.json", ALIAS),
    ("tsconfig.node.json", r#"{ "include": ["vite.config.ts"] }"#),
];

/// One fault for each way a rule asks where an import by the alias leads.
const SOURCES: &[(&str, &str)] = &[
    ("src/shared/api/index.ts", "export const client = 1;\n"),
    ("src/shared/lib/db.server.ts", "export const db = 1;\n"),
    (
        "src/shared/lib/low/low.ts",
        "import { state } from \"@/features/sign-in\";\nexport const low = state;\n",
    ),
    (
        "src/features/sign-in/index.ts",
        "export { state } from \"./model/state\";\n",
    ),
    (
        "src/features/sign-in/model/state.ts",
        "export const state = 1;\n",
    ),
    (
        "src/features/sign-out/index.ts",
        "export { all } from \"@/features/sign-out/model/all\";\n",
    ),
    (
        "src/features/sign-out/model/all.ts",
        "import { client } from \"@/shared/api\";\nimport { state } from \"@/features/sign-in\";\nexport const all = [client, state];\n",
    ),
    (
        "src/widgets/head/index.ts",
        "export { head } from \"./model/head\";\n",
    ),
    (
        "src/widgets/head/model/head.ts",
        "import { db } from \"@/shared/lib/db.server\";\nimport { state } from \"@/features/sign-in/model/state\";\nimport { client } from \"~/shared/api\";\nexport const head = [db, state, client];\n",
    ),
];

/// The findings of `rule` with the tsconfigs `configs`.
fn found(rule: &str, pack: &str, configs: &[(&str, &str)]) -> Vec<Row> {
    let files: Vec<(&str, &str)> = configs.iter().chain(SOURCES).copied().collect();
    check(rule, pack, &files)
}

#[test]
fn the_rules_follow_an_alias_that_stands_in_a_referenced_tsconfig() {
    let all = "src/features/sign-out/model/all.ts";
    let head = "src/widgets/head/model/head.ts";
    for (rule, pack, expected) in [
        (
            "import-direction",
            VITE,
            vec![
                row("cross-slice", all, Some(2)),
                row("layer", "src/shared/lib/low/low.ts", Some(1)),
            ],
        ),
        (
            "api-boundary",
            VITE,
            vec![
                row("client-import", all, Some(1)),
                row("client-import", head, Some(3)),
            ],
        ),
        (
            "import-paths",
            VITE,
            vec![
                row("absolute-inside", "src/features/sign-out/index.ts", Some(1)),
                row("alias", head, Some(3)),
                row("public-api", head, Some(2)),
            ],
        ),
        (
            "server-boundary",
            START,
            vec![row("server-import", head, Some(1))],
        ),
    ] {
        assert_eq!(found(rule, pack, ROOT), expected, "{rule}, the root");
        assert_eq!(found(rule, pack, STOCK), expected, "{rule}, a reference");
    }
}

#[test]
fn the_rules_about_the_kit_follow_every_alias_of_a_referenced_tsconfig() {
    let sources = [
        (
            "src/shared/ui/button/button.tsx",
            "import { words } from \"~/shared/i18n/words\";\nexport function Button() { return words; }\n",
        ),
        ("src/shared/i18n/words.ts", "export const words = null;\n"),
        (
            "src/widgets/head/ui/head.tsx",
            "import { Button } from \"~/shared/ui/button/button\";\nexport function Head() { return <Button className=\"bg-card\" />; }\n",
        ),
    ];
    for (rule, target) in [
        (
            "kit-imports",
            "src/shared/ui/button/button.tsx#~/shared/i18n/words",
        ),
        ("kit-look", "src/widgets/head/ui/head.tsx#Button:bg-card"),
    ] {
        for configs in [ROOT, STOCK] {
            let files: Vec<(&str, &str)> = configs.iter().chain(&sources).copied().collect();
            let targets: Vec<Option<String>> = run_raw(
                rule,
                "{}",
                r#"{ "pack": "react-vite", "kit": "src/shared/ui" }"#,
                &files,
            )
            .expect("the rule runs")
            .into_iter()
            .map(|finding| finding.target)
            .collect();
            assert_eq!(targets, [Some(target.to_owned())], "{rule}");
        }
    }
}
