//! `typescript/barrel-imports` run natively through the SDK against synthetic trees: an import
//! through the barrel and past it, names the barrel exports and does not, owners, exempt test
//! roots, re-exports and their cycles, tsconfig aliases, `import x = require`, nested barrels, a
//! folder without a barrel, the late imports (`import()` and `import.meta.glob()`), and the option
//! errors.

use std::collections::BTreeMap;

use gate_sdk::{CheckRequest, Finding, GitHost, Host, Location, RuleRun, TreeHost};

/// A fixture tree: tracked paths and their text, no git.
struct Fixture {
    files: BTreeMap<String, Vec<u8>>,
}

impl TreeHost for Fixture {
    fn list(&self, prefix: &str) -> Vec<String> {
        self.files
            .keys()
            .filter(|path| path.starts_with(prefix))
            .cloned()
            .collect()
    }

    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.files.get(path).cloned()
    }

    fn changed(&self) -> Option<Vec<String>> {
        None
    }
}

impl Host for Fixture {
    fn git(&self) -> Option<&dyn GitHost> {
        None
    }

    fn log(&self, _message: &str) {}
}

fn check(files: &[(&str, &str)], options: &str) -> gate_sdk::Result<Vec<Finding>> {
    check_in(files, options, "{}")
}

/// A run with the `[languages]` settings `languages`, as JSON.
fn check_in(
    files: &[(&str, &str)],
    options: &str,
    languages: &str,
) -> gate_sdk::Result<Vec<Finding>> {
    let fixture = Fixture {
        files: files
            .iter()
            .map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()))
            .collect(),
    };
    let request = CheckRequest {
        project: String::new(),
        rules: vec![RuleRun {
            name: "barrel-imports".to_owned(),
            options: options.to_owned(),
            options_file: None,
            exceptions: Vec::new(),
        }],
        plugin_options: "{}".to_owned(),
        languages: languages.to_owned(),
        norms: Vec::new(),
        rule_decisions: Vec::new(),
        config_file: String::new(),
    };
    gate_sdk::check(&typescript::PLUGIN, &fixture, &request)
}

/// Each finding as `aspect path:line message`.
fn found(files: &[(&str, &str)], options: &str) -> Vec<String> {
    found_in(files, options, "{}")
}

fn found_in(files: &[(&str, &str)], options: &str, languages: &str) -> Vec<String> {
    check_in(files, options, languages)
        .expect("runs")
        .iter()
        .map(|finding| {
            let Some(Location::File(file)) = &finding.location else {
                panic!("a finding names its file: {finding:?}");
            };
            assert!(finding.help.is_some());
            let line = file.span.as_ref().map_or(0, |span| span.line);
            format!(
                "{} {}:{line} {}",
                finding.aspect, file.path, finding.message
            )
        })
        .collect()
}

/// A folder `src/accounts` with a barrel that exports `UserService` and the type `User`, and files the
/// barrel does not export.
const USERS: &[(&str, &str)] = &[
    (
        "src/accounts/index.ts",
        "export { UserService } from './user.service';\nexport type { User } from './user';\n",
    ),
    (
        "src/accounts/user.service.ts",
        "import { hash } from './hash';\nexport class UserService { id = hash(); }\n",
    ),
    (
        "src/accounts/user.ts",
        "export interface User { id: string }\n",
    ),
    ("src/accounts/hash.ts", "export const hash = () => 'h';\n"),
];

fn with(extra: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    USERS.iter().chain(extra).copied().collect()
}

#[test]
fn imports_through_the_barrel_of_names_it_exports_pass() {
    let files = with(&[(
        "src/app.ts",
        "import { UserService } from './accounts';\nimport type { User } from './accounts/index';\n\
         export const make = (user: User) => new UserService();\n",
    )]);
    assert_eq!(found(&files, "{}"), Vec::<String>::new());
}

#[test]
fn an_import_past_the_barrel_is_a_deep_path_also_when_type_only() {
    let files = with(&[(
        "src/app.ts",
        "import { UserService } from './accounts/user.service';\n\
         import type { User } from './accounts/user';\nimport './accounts/hash';\n",
    )]);
    assert_eq!(
        found(&files, "{}"),
        [
            "deep-path src/app.ts:1 src/app.ts imports ./accounts/user.service (src/accounts/user.service.ts) past the barrel src/accounts/index.ts of src/accounts",
            "deep-path src/app.ts:2 src/app.ts imports ./accounts/user (src/accounts/user.ts) past the barrel src/accounts/index.ts of src/accounts",
            "deep-path src/app.ts:3 src/app.ts imports ./accounts/hash (src/accounts/hash.ts) past the barrel src/accounts/index.ts of src/accounts",
        ]
    );
}

#[test]
fn a_name_the_barrel_does_not_export_is_reported() {
    let files = with(&[(
        "src/app.ts",
        "import { UserService, hash } from './accounts';\nimport type { Hidden } from './accounts';\n\
         export { hash as again } from './accounts';\n",
    )]);
    assert_eq!(
        found(&files, "{}"),
        [
            "not-exported src/app.ts:1 src/app.ts imports hash from the barrel src/accounts/index.ts, which does not export it",
            "not-exported src/app.ts:2 src/app.ts imports Hidden from the barrel src/accounts/index.ts, which does not export it",
            "not-exported src/app.ts:3 src/app.ts imports hash from the barrel src/accounts/index.ts, which does not export it",
        ]
    );
}

#[test]
fn files_inside_the_folder_import_it_directly() {
    let files = with(&[(
        "src/accounts/deep/audit.ts",
        "import { hash } from '../hash';\nimport { UserService } from '../user.service';\n",
    )]);
    assert_eq!(found(&files, "{}"), Vec::<String>::new());
}

/// An owner `src/modules/accounts` with kind children, each with its own barrel.
const OWNER: &[(&str, &str)] = &[
    (
        "src/modules/accounts/index.ts",
        "export * from './services';\n",
    ),
    (
        "src/modules/accounts/services/index.ts",
        "export { UserService } from './user.service';\n",
    ),
    (
        "src/modules/accounts/services/user.service.ts",
        "import { userTable } from '../accounts.constants';\nexport class UserService { table = userTable; }\n",
    ),
    (
        "src/modules/accounts/controllers/index.ts",
        "export { UserController } from './user.controller';\n",
    ),
    (
        "src/modules/accounts/controllers/user.controller.ts",
        "import { UserService } from '../services/user.service';\nexport class UserController { service?: UserService; }\n",
    ),
    (
        "src/modules/accounts/accounts.constants.ts",
        "export const userTable = 'users';\n",
    ),
];

#[test]
fn kind_children_import_each_other_within_their_owner() {
    assert_eq!(
        found(OWNER, r#"{"owners": ["src/modules/*"]}"#),
        Vec::<String>::new()
    );
    // Without the owner the controller is outside the services folder.
    assert_eq!(
        found(OWNER, "{}"),
        [
            "deep-path src/modules/accounts/controllers/user.controller.ts:1 src/modules/accounts/controllers/user.controller.ts imports ../services/user.service (src/modules/accounts/services/user.service.ts) past the barrel src/modules/accounts/services/index.ts of src/modules/accounts/services"
        ]
    );
    // Another owner is outside: it goes through the outermost barrel it is not in.
    let mut files = OWNER.to_vec();
    files.push((
        "src/modules/orders/order.service.ts",
        "import { UserService } from '../accounts/services';\n",
    ));
    assert_eq!(
        found(&files, r#"{"owners": ["src/modules/*"]}"#),
        [
            "deep-path src/modules/orders/order.service.ts:1 src/modules/orders/order.service.ts imports ../accounts/services (src/modules/accounts/services/index.ts) past the barrel src/modules/accounts/index.ts of src/modules/accounts"
        ]
    );
}

#[test]
fn a_test_root_is_outside_unless_exempt() {
    let files = with(&[(
        "test/accounts.spec.ts",
        "import { hash } from '../src/accounts/hash';\n",
    )]);
    let deep = "deep-path test/accounts.spec.ts:1 test/accounts.spec.ts imports ../src/accounts/hash (src/accounts/hash.ts) past the barrel src/accounts/index.ts of src/accounts";
    assert_eq!(found(&files, "{}"), [deep]);
    assert_eq!(
        found(&files, r#"{"exempt": ["test/**"]}"#),
        Vec::<String>::new()
    );
    assert_eq!(found(&files, r#"{"exempt": ["src/**"]}"#), [deep]);
}

#[test]
fn re_exports_through_export_star_and_renames_count_as_exported() {
    let files = [
        (
            "src/shapes/index.ts",
            "export * from './circle';\nexport { inner as Square } from './square';\n\
             export * as geometry from './geometry';\nexport { default } from './default';\n",
        ),
        (
            "src/shapes/circle.ts",
            "export * from './radius';\nexport class Circle {}\nexport default 1;\n",
        ),
        ("src/shapes/radius.ts", "export const radius = 1;\n"),
        ("src/shapes/square.ts", "export class inner {}\n"),
        ("src/shapes/geometry.ts", "export const pi = 3;\n"),
        ("src/shapes/default.ts", "export default class Shape {}\n"),
        (
            "src/app.ts",
            "import Shape, { Circle, radius, Square, geometry } from './shapes';\n\
             import { inner } from './shapes';\nimport * as all from './shapes';\n",
        ),
    ];
    assert_eq!(
        found(&files, "{}"),
        [
            "not-exported src/app.ts:2 src/app.ts imports inner from the barrel src/shapes/index.ts, which does not export it"
        ]
    );
}

#[test]
fn a_cycle_of_export_star_passes_every_name_in_either_order() {
    // Two barrels re-export each other. The answer is the same whichever barrel is read first:
    // `src/c.ts` reads `src/a` first in one tree, `src/b` first in the other.
    let barrels = [
        (
            "src/a/index.ts",
            "export * from '../b';\nexport const x = 1;\n",
        ),
        (
            "src/b/index.ts",
            "export * from '../a';\nexport const y = 1;\n",
        ),
    ];
    for (c, d) in [
        ("import { y } from './a';\n", "import { x } from './b';\n"),
        ("import { x } from './b';\n", "import { y } from './a';\n"),
    ] {
        let files: Vec<_> = barrels
            .iter()
            .copied()
            .chain([("src/c.ts", c), ("src/d.ts", d)])
            .collect();
        assert_eq!(found(&files, "{}"), Vec::<String>::new(), "{c}{d}");
    }
    // A name neither barrel declares is still missing.
    let files: Vec<_> = barrels
        .iter()
        .copied()
        .chain([("src/e.ts", "import { x, z } from './b';\n")])
        .collect();
    assert_eq!(
        found(&files, "{}"),
        [
            "not-exported src/e.ts:1 src/e.ts imports z from the barrel src/b/index.ts, which does not export it"
        ]
    );
}

#[test]
fn an_alias_of_the_tsconfig_paths_resolves_like_a_relative_path() {
    let files = with(&[
        (
            "tsconfig.app.json",
            "{ \"compilerOptions\": { \"paths\": { \"@accounts\": [\"./src/accounts\"], \
             \"@accounts/*\": [\"./src/accounts/*\"] } } }\n",
        ),
        (
            "src/app.ts",
            "import { UserService } from '@accounts';\nimport { hash } from '@accounts/hash';\n",
        ),
    ]);
    assert_eq!(
        found_in(
            &files,
            "{}",
            r#"{"typescript": {"tsconfig": "tsconfig.app.json"}}"#
        ),
        [
            "deep-path src/app.ts:2 src/app.ts imports @accounts/hash (src/accounts/hash.ts) past the barrel src/accounts/index.ts of src/accounts"
        ]
    );
    // Without that tsconfig the aliases resolve to no tracked file, like a package.
    assert_eq!(found(&files, "{}"), Vec::<String>::new());
}

#[test]
fn an_import_equals_require_is_an_import_of_the_whole_module() {
    let files = with(&[(
        "src/app.ts",
        "import accounts = require('./accounts');\nimport hash = require('./accounts/hash');\n\
         import Alias = accounts.UserService;\nexport = accounts;\n",
    )]);
    assert_eq!(
        found(&files, "{}"),
        [
            "deep-path src/app.ts:2 src/app.ts imports ./accounts/hash (src/accounts/hash.ts) past the barrel src/accounts/index.ts of src/accounts"
        ]
    );
}

#[test]
fn a_folder_without_a_barrel_and_a_barrel_whose_exports_are_open_report_no_name() {
    let files = [
        ("src/plain/a.ts", "export const a = 1;\n"),
        (
            "src/open/index.ts",
            "export * from 'some-package';\nexport const b = 1;\n",
        ),
        ("src/open/c.ts", "export const c = 1;\n"),
        (
            "src/app.ts",
            "import { a } from './plain/a';\nimport { anything } from './open';\n",
        ),
    ];
    assert_eq!(found(&files, "{}"), Vec::<String>::new());
}

#[test]
fn nested_barrels_take_the_outermost_one_the_importer_is_outside() {
    let files = [
        ("src/a/index.ts", "export * from './b';\n"),
        ("src/a/b/index.ts", "export const deep = 1;\n"),
        (
            "src/x.ts",
            "import { deep } from './a/b';\nimport { deep as same } from './a';\n",
        ),
        ("src/a/y.ts", "import { deep } from './b';\n"),
    ];
    assert_eq!(
        found(&files, "{}"),
        [
            "deep-path src/x.ts:1 src/x.ts imports ./a/b (src/a/b/index.ts) past the barrel src/a/index.ts of src/a"
        ]
    );
}

#[test]
fn the_barrel_name_is_an_option() {
    let files = [
        ("src/accounts/mod.ts", "export const a = 1;\n"),
        ("src/accounts/b.ts", "export const b = 1;\n"),
        (
            "src/app.ts",
            "import { b } from './accounts/b';\nimport { a } from './accounts/mod';\n",
        ),
    ];
    assert_eq!(found(&files, "{}"), Vec::<String>::new());
    assert_eq!(
        found(&files, r#"{"barrel-name": "mod.ts"}"#),
        [
            "deep-path src/app.ts:1 src/app.ts imports ./accounts/b (src/accounts/b.ts) past the barrel src/accounts/mod.ts of src/accounts"
        ]
    );
}

#[test]
fn the_options_are_checked() {
    for (options, expected) in [
        (
            r#"{"barrel-name": "src/index.ts"}"#,
            "barrel-name \"src/index.ts\" is not a file name",
        ),
        (
            r#"{"barrel-name": ""}"#,
            "barrel-name \"\" is not a file name",
        ),
        (
            r#"{"owners": ["src/[modules"]}"#,
            "owners glob \"src/[modules\" is not valid",
        ),
        (
            r#"{"exempt": ["test/{a"]}"#,
            "exempt glob \"test/{a\" is not valid",
        ),
        (r#"{"barrel": "index.ts"}"#, "unknown field `barrel`"),
    ] {
        let error = check(USERS, options).expect_err(options);
        assert!(error.message().contains(expected), "{options}: {error}");
        assert!(error.is_config(), "{options}: {error}");
    }
    let info = gate_sdk::describe(&typescript::PLUGIN);
    let rule = info
        .rules
        .iter()
        .find(|rule| rule.name == "barrel-imports")
        .expect("the rule");
    assert_eq!(rule.aspects, ["deep-path", "not-exported"]);
    for key in ["barrel-name", "owners", "exempt", "late-imports"] {
        assert!(rule.options_schema.contains(key), "{}", rule.options_schema);
    }
}

/// The option that reads late imports.
const LATE: &str = r#"{"late-imports": true}"#;

/// Two folders with a barrel each, of which only the first exports `mark`, and a folder without one.
const THEMES: &[(&str, &str)] = &[
    (
        "tsconfig.json",
        "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"] } } }\n",
    ),
    (
        "src/themes/acme/index.ts",
        "export { theme } from './theme';\nexport const mark = 1;\n",
    ),
    ("src/themes/acme/theme.ts", "export const theme = 1;\n"),
    ("src/themes/acme/.draft.ts", "export const draft = 1;\n"),
    (
        "src/themes/sample/index.ts",
        "export { theme } from './theme';\n",
    ),
    ("src/themes/sample/logo.ts", "export default 1;\n"),
    ("src/themes/sample/theme.ts", "export const theme = 2;\n"),
    ("src/themes/sample/words.json", "{}\n"),
    ("src/themes/sample/theme.css", ""),
    ("src/plain/theme.ts", "export const theme = 3;\n"),
];

/// The findings about `src/app/load.ts` with the text `code`, beside [`THEMES`].
fn late(options: &str, code: &str) -> Vec<Finding> {
    let files: Vec<(&str, &str)> = THEMES
        .iter()
        .copied()
        .chain([("src/app/load.ts", code)])
        .collect();
    check(&files, options).expect("runs")
}

/// Each finding of [`late`] as `aspect:line key`.
fn keys(options: &str, code: &str) -> Vec<String> {
    late(options, code)
        .into_iter()
        .map(|finding| {
            let Some(Location::File(file)) = &finding.location else {
                panic!("a finding names its file: {finding:?}");
            };
            let line = file.span.as_ref().map_or(0, |span| span.line);
            format!(
                "{}:{line} {}",
                finding.aspect,
                finding.key.unwrap_or_default()
            )
        })
        .collect()
}

#[test]
fn late_imports_are_read_only_with_the_option() {
    let code = "export const a = () => import('../themes/acme/theme');\n\
                export const b = import.meta.glob('../themes/*/theme.ts');\n";
    assert_eq!(keys("{}", code), Vec::<String>::new());
    assert_eq!(
        keys(r#"{"late-imports": false}"#, code),
        Vec::<String>::new()
    );
    assert_eq!(
        keys(LATE, code),
        [
            "deep-path:1 import(../themes/acme/theme)",
            "deep-path:2 glob(../themes/*/theme.ts)",
        ]
    );
}

#[test]
fn a_late_import_of_a_fixed_path_is_judged_as_a_static_one() {
    let code = "import '../themes/acme/theme';\n\
                export const a = async () => { await import('../themes/acme/theme'); };\n\
                export const b = () => import('@/themes/sample/logo');\n\
                export const c = () => import(`../themes/sample/logo`);\n\
                export const d = import('../themes/sample/words.json', { with: { type: 'json' } });\n\
                export const e = import.defer('../themes/sample/theme');\n\
                export const through = [import('../themes/acme'), import('@/themes/acme/index')];\n\
                export const plain = import('../plain/theme');\n\
                export const computed = (name: string) => [import(name), import(`../themes/${name}/theme`)];\n\
                export type T = typeof import('../themes/acme/theme');\n";
    assert_eq!(
        keys(LATE, code),
        [
            "deep-path:1 ../themes/acme/theme",
            "deep-path:2 import(../themes/acme/theme)",
            "deep-path:3 import(@/themes/sample/logo)",
            "deep-path:4 import(../themes/sample/logo)",
            "deep-path:5 import(../themes/sample/words.json)",
            "deep-path:6 import(../themes/sample/theme)",
        ]
    );
    let findings = late(LATE, code);
    assert_eq!(
        findings[1].message,
        "src/app/load.ts imports ../themes/acme/theme (src/themes/acme/theme.ts) past the barrel src/themes/acme/index.ts of src/themes/acme"
    );
    assert_eq!(findings[1].help, findings[0].help);
    assert_eq!(findings[1].target.as_deref(), Some("src/app/load.ts"));

    // The importers the options leave out, and the files inside the folder, stay free.
    let exempt = r#"{"late-imports": true, "exempt": ["src/app/**"]}"#;
    assert_eq!(keys(exempt, code), Vec::<String>::new());
    let owner = r#"{"late-imports": true, "owners": ["src"]}"#;
    assert_eq!(keys(owner, code), Vec::<String>::new());
    let inside = with(&[(
        "src/accounts/late.ts",
        "export const hash = () => import('./hash');\n\
         export const all = import.meta.glob('./*.ts');\n",
    )]);
    assert_eq!(found(&inside, LATE), Vec::<String>::new());
}

#[test]
fn a_late_import_names_what_it_destructures() {
    let code = "export const { theme, gone, default: main } = await import('../themes/acme');\n\
                const { gone: hidden, ...rest } = await import('../themes/acme');\n\
                export const c = import('../themes/acme').then(({ gone }) => gone);\n\
                export const d = (await import('../themes/acme')).gone;\n";
    assert_eq!(
        keys(LATE, code),
        [
            "not-exported:1 gone from import(../themes/acme)",
            "not-exported:1 default from import(../themes/acme)",
        ]
    );
    assert_eq!(
        late(LATE, code)[0].message,
        "src/app/load.ts imports gone from the barrel src/themes/acme/index.ts, which does not export it"
    );
}

#[test]
fn a_glob_past_the_barrels_is_one_finding_for_each_pattern() {
    let one = late(LATE, "import.meta.glob('../themes/*/logo.ts');\n");
    assert_eq!(one.len(), 1, "{one:?}");
    assert_eq!(one[0].aspect, "deep-path");
    assert_eq!(
        one[0].message,
        "src/app/load.ts imports ../themes/*/logo.ts (src/themes/sample/logo.ts) past the barrel src/themes/sample/index.ts of src/themes/sample"
    );
    assert_eq!(
        one[0].help.as_deref(),
        Some(
            "let the pattern match the folder's barrel src/themes/sample/index.ts instead, and export from it what the import needs; or keep the import inside src/themes/sample"
        )
    );
    assert_eq!(one[0].target.as_deref(), Some("src/app/load.ts"));

    // `theme.ts` of both folders and `logo.ts`; neither the barrels nor the file with a dot.
    let more = late(LATE, "import.meta.glob('../themes/**/*.ts');\n");
    assert_eq!(more.len(), 1, "{more:?}");
    assert_eq!(
        more[0].message,
        "src/app/load.ts imports ../themes/**/*.ts (src/themes/acme/theme.ts and 2 more) past the barrel src/themes/acme/index.ts of src/themes/acme"
    );

    let list = "import.meta.glob([\n  '../themes/*/theme.ts',\n  '../themes/*/logo.ts',\n  '../plain/*.ts',\n]);\n";
    assert_eq!(
        keys(LATE, list),
        [
            "deep-path:1 glob(../themes/*/theme.ts)",
            "deep-path:1 glob(../themes/*/logo.ts)",
        ]
    );
}

#[test]
fn a_glob_of_the_barrels_passes_and_may_ask_them_for_a_name() {
    for code in [
        "import.meta.glob('../themes/*/index.ts');\n",
        "import.meta.glob('../themes/*/index.ts', { eager: true, import: 'theme' });\n",
        "import.meta.glob('../themes/*/index.ts', { import: '*' });\n",
        "import.meta.glob('../themes/acme/index.ts', { import: 'mark' });\n",
    ] {
        assert_eq!(keys(LATE, code), Vec::<String>::new(), "{code}");
    }
    let mark = late(
        LATE,
        "import.meta.glob<number>('../themes/*/index.ts', { import: 'mark' });\n",
    );
    assert_eq!(mark.len(), 1, "{mark:?}");
    assert_eq!(mark[0].aspect, "not-exported");
    assert_eq!(
        mark[0].message,
        "src/app/load.ts imports mark from the barrel src/themes/sample/index.ts, which does not export it"
    );
    assert_eq!(
        mark[0].key.as_deref(),
        Some("mark from glob(../themes/*/index.ts)")
    );
}

#[test]
fn a_glob_starts_and_matches_as_in_vite() {
    // Each call and the file its one finding names, `None` for no finding.
    let acme = Some("(src/themes/acme/theme.ts)");
    let draft = Some("(src/themes/acme/.draft.ts)");
    for (call, named) in [
        ("'/src/themes/acme/t*.ts'", acme),
        ("'**/acme/t*.ts'", acme),
        ("'@/themes/acme/t*.ts'", acme),
        ("'../themes/{acme,other}/theme.ts'", acme),
        ("'../themes/[a-b]cme/them?.ts'", acme),
        ("`../themes/acme/theme.ts`", acme),
        ("'./acme/theme.ts', { base: '../themes' }", acme),
        ("'./acme/theme.ts', { base: 'src/themes' }", None),
        ("'./acme/theme.ts', { base: '/src/themes' }", acme),
        ("'./acme/theme.ts', { base: './../themes' }", acme),
        ("'../themes/acme/THEME.ts'", None),
        ("'../themes/acme/THEME.ts', { caseSensitive: false }", acme),
        ("'../themes/acme/*raft.ts'", None),
        ("'../themes/acme/*raft.ts', { exhaustive: true }", draft),
        ("'../themes/acme/.d*.ts'", draft),
        // A `*` stays in its folder.
        ("'../*/theme.ts'", None),
        // An option that says nothing about the files or the names changes nothing.
        ("'../themes/acme/theme.ts', { eager: true }", acme),
        (
            "'../themes/acme/theme.ts', { with: { type: 'json' } }",
            acme,
        ),
        // Taken away, wherever the pattern with `!` stands.
        ("['!../themes/sample/**', '../themes/*/theme.ts']", acme),
        ("['../themes/*/theme.ts', '!**/theme.ts']", None),
        ("['../themes/acme/.d*.ts', '!../themes/*/{*,.*}.ts']", None),
        ("['../themes/acme/.d*.ts', '!../themes/*/*.ts']", draft),
        // What the rule does not read as picomatch does: a group, with an extended glob too, and a
        // range of numbers.
        ("'../themes/(acme|sample)/theme.ts'", None),
        ("'../themes/@(acme|sample)/theme.ts'", None),
        ("['../themes/*/theme.ts', '!../themes/(sample)/**']", None),
        ("['../themes/*/theme.ts', '!../themes/v{1..3}/**']", None),
        // What cannot be read, loads no module, or matches nothing.
        ("['../themes/*/theme.ts', '!#unknown/theme.ts']", None),
        ("'#unknown/theme.ts'", None),
        ("'../../../themes/acme/theme.ts'", None),
        ("name", None),
        ("['../themes/acme/theme.ts', name]", None),
        ("'../themes/acme/theme.ts', options", None),
        ("'../themes/acme/theme.ts', { ...options }", None),
        ("'../themes/acme/theme.ts', { query: '?raw' }", None),
        ("'../themes/acme/theme.ts', { as: 'raw' }", None),
        ("'../themes/*/*.css'", None),
        ("'../themes/*/none.ts'", None),
    ] {
        let messages: Vec<String> = late(LATE, &format!("import.meta.glob({call});\n"))
            .into_iter()
            .map(|finding| finding.message)
            .collect();
        assert_eq!(
            messages.len(),
            usize::from(named.is_some()),
            "{call}: {messages:?}"
        );
        if let Some(named) = named {
            assert!(messages[0].contains(named), "{call}: {messages:?}");
        }
    }
}

#[test]
fn a_glob_reads_a_bracket_in_a_folder_name_as_it_is_written() {
    let part = "export {};\n";
    let mut files = vec![
        ("src/[id]/parts/index.ts", part),
        ("src/[id]/parts/a.ts", part),
        ("src/i/parts/index.ts", part),
        ("src/i/parts/a.ts", part),
        ("src/x/parts/index.ts", part),
        ("src/x/parts/a.ts", part),
        // The importer's own folder holds characters a glob reads.
        (
            "src/[id]/load.ts",
            "import.meta.glob('./*.ts');\nimport.meta.glob('./parts/*.ts');\n",
        ),
    ];
    assert_eq!(
        found(&files, LATE),
        [
            "deep-path src/[id]/load.ts:2 src/[id]/load.ts imports ./parts/*.ts (src/[id]/parts/a.ts) past the barrel src/[id]/parts/index.ts of src/[id]/parts"
        ]
    );
    // A bracket of plain text is both the folder of that name and one of its letters; one with a
    // range is only the letters.
    files.pop();
    files.push((
        "src/app/load.ts",
        "import.meta.glob('../[id]/parts/a.ts');\nimport.meta.glob('../[h-j]/parts/a.ts');\n",
    ));
    assert_eq!(
        found(&files, LATE),
        [
            "deep-path src/app/load.ts:1 src/app/load.ts imports ../[id]/parts/a.ts (src/[id]/parts/a.ts and 1 more) past the barrel src/[id]/parts/index.ts of src/[id]/parts",
            "deep-path src/app/load.ts:2 src/app/load.ts imports ../[h-j]/parts/a.ts (src/i/parts/a.ts) past the barrel src/i/parts/index.ts of src/i/parts",
        ]
    );
}

#[test]
fn a_glob_whose_keys_alone_are_read_loads_nothing() {
    for (code, count) in [
        (
            "Object.keys(import.meta.glob('../themes/*/theme.ts'));\n",
            0,
        ),
        (
            "Object.keys(import.meta.glob('../themes/*/theme.ts') as object);\n",
            0,
        ),
        (
            "Object.values(import.meta.glob('../themes/*/theme.ts'));\n",
            1,
        ),
        (
            "Object.keys(pick(import.meta.glob('../themes/*/theme.ts')));\n",
            1,
        ),
    ] {
        assert_eq!(keys(LATE, code).len(), count, "{code}");
    }
}

#[test]
fn a_base_url_maps_a_pattern_only_to_a_folder_that_is_there() {
    let based_at = |tsconfig: &'static str, code: &'static str| -> Vec<String> {
        let files: Vec<(&str, &str)> = THEMES[1..]
            .iter()
            .copied()
            .chain([("tsconfig.json", tsconfig), ("src/app/load.ts", code)])
            .collect();
        check(&files, LATE)
            .expect("runs")
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    };
    let based = |code: &'static str| {
        based_at(
            "{ \"compilerOptions\": { \"baseUrl\": \".\", \"paths\": { \"@/*\": [\"./src/*\"] } } }\n",
            code,
        )
    };
    let acme = "(src/themes/acme/theme.ts)";
    let named = based("import.meta.glob('src/themes/acme/t*.ts');\n");
    assert_eq!(named.len(), 1, "{named:?}");
    assert!(named[0].contains(acme), "{named:?}");
    let without = based("import.meta.glob(['../themes/*/theme.ts', '!src/themes/sample/**']);\n");
    assert_eq!(without.len(), 1, "{without:?}");
    assert!(without[0].contains(acme), "{without:?}");
    // An alias of the project's own `paths` is known, also when nothing is there.
    let gone = based("import.meta.glob(['../themes/*/logo.ts', '!@/gone/**']);\n");
    assert_eq!(gone.len(), 1, "{gone:?}");
    // An alias only Vite knows: what it takes away is unknown, so the call is not judged.
    for code in [
        "import.meta.glob(['../themes/*/theme.ts', '!~themes/*/theme.ts']);\n",
        "import.meta.glob('~themes/*/theme.ts');\n",
    ] {
        assert_eq!(based(code), Vec::<String>::new(), "{code}");
    }
    // The `baseUrl` itself being there says nothing about an alias without a folder of its own.
    let below = "{ \"compilerOptions\": { \"baseUrl\": \"./src\" } }\n";
    let alias = "import.meta.glob(['../themes/*/theme.ts', '!~{acme,sample}/theme.ts']);\n";
    assert_eq!(based_at(below, alias), Vec::<String>::new());
    let folder = "import.meta.glob(['../themes/*/theme.ts', '!themes/sample/**']);\n";
    let taken = based_at(below, folder);
    assert_eq!(taken.len(), 1, "{taken:?}");
    assert!(taken[0].contains(acme), "{taken:?}");
}

#[test]
fn a_dot_that_one_folder_writes_out_opens_no_other() {
    let part = "export {};\n";
    let files = |code: &'static str| {
        vec![
            (".tools/app/load.ts", code),
            (".tools/themes/acme/index.ts", part),
            (".tools/themes/acme/.draft.ts", part),
            (".tools/themes/sample/index.ts", part),
        ]
    };
    for code in [
        "import.meta.glob('../themes/*/*.ts');\n",
        "import.meta.glob('/.tools/**/*.ts');\n",
        "import.meta.glob('**/.draft.ts');\n",
    ] {
        assert_eq!(found(&files(code), LATE), Vec::<String>::new(), "{code}");
    }
    for code in [
        "import.meta.glob('../themes/*/.*.ts');\n",
        "import.meta.glob('../themes/*/*.ts', { exhaustive: true });\n",
        "import.meta.glob('/.tools/**/.draft.ts');\n",
    ] {
        let reported = found(&files(code), LATE);
        assert_eq!(reported.len(), 1, "{code}: {reported:?}");
        assert!(
            reported[0].contains("(.tools/themes/acme/.draft.ts)"),
            "{reported:?}"
        );
    }
}

#[test]
fn a_glob_leaves_out_packages_and_heeds_the_owners() {
    let vendored = with(&[
        ("src/accounts/node_modules/vendored/deep.ts", "export {};\n"),
        (
            "src/app.ts",
            "import.meta.glob('./accounts/**/deep.ts', { exhaustive: true });\n",
        ),
    ]);
    assert_eq!(found(&vendored, LATE), Vec::<String>::new());

    let code = "import.meta.glob('../themes/*/theme.ts');\n";
    let owner = r#"{"late-imports": true, "owners": ["src"]}"#;
    assert_eq!(keys(owner, code), Vec::<String>::new());
    let exempt = r#"{"late-imports": true, "exempt": ["src/app/*"]}"#;
    assert_eq!(keys(exempt, code), Vec::<String>::new());
}

#[test]
fn a_pattern_past_one_barrel_may_ask_another_for_a_name() {
    let findings = late(
        LATE,
        "import.meta.glob('../themes/*/{index,theme}.ts', { import: 'mark' });\n",
    );
    assert_eq!(
        findings
            .iter()
            .map(|finding| finding.message.as_str())
            .collect::<Vec<_>>(),
        [
            "src/app/load.ts imports ../themes/*/{index,theme}.ts (src/themes/acme/theme.ts and 1 more) past the barrel src/themes/acme/index.ts of src/themes/acme",
            "src/app/load.ts imports mark from the barrel src/themes/sample/index.ts, which does not export it",
        ]
    );
    assert_eq!(
        findings[1].help.as_deref(),
        Some(
            "export the name from the barrel src/themes/sample/index.ts, or keep the import inside src/themes/sample"
        )
    );
}

#[test]
fn the_source_of_a_module_is_judged_by_its_path_alone() {
    let code = "export const a = import.source('../themes/acme/theme');\n\
                const { gone } = await import.source('../themes/acme');\n";
    assert_eq!(
        keys(LATE, code),
        ["deep-path:1 import(../themes/acme/theme)"]
    );
}

#[test]
fn an_alias_in_a_referenced_tsconfig_is_followed_like_one_at_the_root() {
    let alias = "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"] } }, \"include\": [\"src\"] }\n";
    let sources = [
        (
            "src/accounts/index.ts",
            "export * from '@/accounts/user';\n",
        ),
        ("src/accounts/user.ts", "export const user = 1;\n"),
        (
            "src/app/load.ts",
            "import { user } from '@/accounts/user';\n\
             import { gone } from '../accounts';\n\
             export const late = () => import('@/accounts/user');\n\
             export const many = import.meta.glob('@/*/user.ts');\n\
             export const none = import.meta.glob(['../*/user.ts', '!@/accounts/**']);\n\
             export const read = import.meta.glob(['../*/user.ts', '!@/plain/**']);\n",
        ),
    ];
    let with = |configs: &[(&'static str, &'static str)]| {
        let files: Vec<(&str, &str)> = configs.iter().chain(&sources).copied().collect();
        found(&files, LATE)
    };
    let root = with(&[("tsconfig.json", alias)]);
    // Each line but the fifth: its `!` takes the file away, and that of the sixth is read too.
    assert_eq!(root.len(), 5, "{root:?}");
    assert!(root[1].starts_with("not-exported "), "{root:?}");
    assert!(root[4].contains("src/app/load.ts:6 "), "{root:?}");
    let stock = with(&[
        (
            "tsconfig.json",
            "{ \"files\": [], \"references\": [{ \"path\": \"./tsconfig.app.json\" }, { \"path\": \"./tsconfig.node.json\" }] }\n",
        ),
        ("tsconfig.app.json", alias),
        (
            "tsconfig.node.json",
            "{ \"include\": [\"vite.config.ts\"] }\n",
        ),
    ]);
    assert_eq!(stock, root);
}
