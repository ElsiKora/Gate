//! `nestjs/migrations` against synthetic migration trees.

mod host;

use std::fmt::Write as _;

use host::{Row, SKIP_GENERATED, error, paths_with, row};
use sha2::{Digest as _, Sha256};

const RULE: &str = "migrations";
const GENERATED: &str = "src/migration/typeorm/generated";
const BARREL: &str = "src/migration/typeorm/generated/index.ts";
const REGISTRY: &str = "src/migration/typeorm/migrations.ts";
const SHELVES: &str = "src/migration/typeorm/generated/1700000000001-CreateShelf.ts";
const BOOKS: &str = "src/migration/typeorm/generated/1700000000002-SeedBook.ts";

/// A hand-written migration of configuration values, a history beside the generated one.
const CONFIGURATION: &str = "src/migration/config/opening-hours.migration.ts";
/// The SHA-256 of `migration(SHELF)`, computed with `shasum -a 256`.
const SHELF_HASH: &str = "26ba170402501925cd99f36434d81610a7168af355b7227f79f5b4d722a58751";

/// The findings but `installed-list`, which every tree below with migrations, `single-baseline`
/// off and nothing listed has; its own test covers it.
fn check(rule: &str, options: &str, files: &[(&str, &str)]) -> Vec<Row> {
    host::check(rule, options, files)
        .into_iter()
        .filter(|row| row.0 != "installed-list")
        .collect()
}

const NOTHING_LISTED: &str = "No migration of src/migration/typeorm/generated is listed in `installed`, so an edit of one that production has run passes";

/// The SHA-256 of `text` in lower-case hex.
fn sha256(text: &str) -> String {
    let mut hex = String::new();
    for byte in &Sha256::digest(text.as_bytes()) {
        write!(hex, "{byte:02x}").expect("a string takes the text");
    }
    hex
}

/// The options that list `entries`: each a file and its hash, installed by `v1.0.0`.
fn installed(entries: &[(&str, &str)]) -> String {
    let entries: Vec<String> = entries
        .iter()
        .map(|(file, hash)| {
            format!(r#"{{ "file": "{file}", "sha256": "{hash}", "release": "v1.0.0" }}"#)
        })
        .collect();
    format!(r#"{{ "installed": [{}] }}"#, entries.join(", "))
}

/// A fresh-only migration class.
fn migration(class: &str) -> String {
    format!(
        "import type {{ QueryRunner }} from \"typeorm\";\n\nexport class {class} {{\n name: string = \"{class}\";\n\n public async up(queryRunner: QueryRunner): Promise<void> {{\n  await queryRunner.query(\"SELECT 1 -- slow down\");\n }}\n}}\n"
    )
}

/// A barrel line.
fn export(class: &str, stem: &str) -> String {
    format!("export {{ {class} }} from \"./{stem}\";\n")
}

/// A registry that imports `imported` and lists `listed`.
fn registry(imported: &[&str], listed: &[&str]) -> String {
    format!(
        "import type {{ DataSourceOptions }} from \"typeorm\";\n\nimport {{\n {}\n}} from \"./generated\";\n\nexport const TYPEORM_MIGRATIONS_CONSTANT: Extract<\n NonNullable<DataSourceOptions[\"migrations\"]>,\n Array<unknown>\n> = [\n {}\n];\n",
        imported.join(",\n "),
        listed.join(",\n ")
    )
}

const SHELF: &str = "CreateShelf1700000000001";
const BOOK: &str = "SeedBook1700000000002";

/// Two valid migrations, their barrel and their registry.
fn valid() -> Vec<(String, String)> {
    vec![
        (SHELVES.to_owned(), migration(SHELF)),
        (BOOKS.to_owned(), migration(BOOK)),
        (
            BARREL.to_owned(),
            export(SHELF, "1700000000001-CreateShelf") + &export(BOOK, "1700000000002-SeedBook"),
        ),
        (
            REGISTRY.to_owned(),
            registry(&[SHELF, BOOK], &[SHELF, BOOK]),
        ),
    ]
}

fn borrowed(files: &[(String, String)]) -> Vec<(&str, &str)> {
    files
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect()
}

fn replace(files: &mut [(String, String)], path: &str, text: String) {
    for file in files.iter_mut() {
        if file.0 == path {
            file.1 = text;
            return;
        }
    }
    panic!("{path} is in the fixture");
}

#[test]
fn registered_fresh_only_migrations_pass_and_a_tree_without_migrations_is_silent() {
    assert_eq!(check(RULE, "{}", &borrowed(&valid())), []);
    assert_eq!(
        check(
            RULE,
            r#"{ "single-baseline": true }"#,
            &[("src/main.ts", "")]
        ),
        []
    );
}

#[test]
fn class_contract_breaches_are_reported_at_the_class() {
    let mut files = valid();
    replace(
        &mut files,
        SHELVES,
        format!(
            "export class {SHELF} implements Contract {{\n name: string = \"CreateShelf\";\n down(): void {{}}\n}}\n"
        ),
    );
    replace(
        &mut files,
        BOOKS,
        "export class OtherName1700000000002 {}\n".to_owned(),
    );
    let shelves = "1700000000001-CreateShelf.ts";

    assert_eq!(
        check(RULE, "{}", &borrowed(&files)),
        [
            row(
                "class",
                SHELVES,
                Some(1),
                &format!(
                    "{shelves} must declare {SHELF} as a plain class without extends, implements, abstract or declare"
                )
            ),
            row(
                "class",
                SHELVES,
                Some(1),
                &format!("{shelves} must not expose an executable downgrade contract")
            ),
            row(
                "class",
                SHELVES,
                Some(1),
                &format!("{shelves} must set name: string = \"{SHELF}\"")
            ),
            row(
                "class",
                BOOKS,
                None,
                &format!("1700000000002-SeedBook.ts must export the fresh-only class {BOOK}")
            ),
        ]
    );
}

#[test]
fn abstract_declared_and_extending_classes_are_not_plain() {
    for text in [
        format!("export abstract class {SHELF} {{\n name: string = \"{SHELF}\";\n}}\n"),
        format!("export declare class {SHELF} {{\n name: string;\n}}\n"),
        format!("export class {SHELF} extends Base {{\n name: string = \"{SHELF}\";\n}}\n"),
    ] {
        let mut files = valid();
        replace(&mut files, SHELVES, text);
        let rows = check(RULE, "{}", &borrowed(&files));

        assert!(
            rows.iter().any(|row| row.3.contains("as a plain class")),
            "{rows:?}"
        );
    }
}

#[test]
fn bad_names_and_duplicate_timestamps_are_reported() {
    let again = "src/migration/typeorm/generated/1700000000001-CreateShelfAgain.ts";
    let short = "src/migration/typeorm/generated/170000000003-AddAuthor.ts";
    let mut files = valid();
    files.push((again.to_owned(), migration("CreateShelfAgain1700000000001")));
    files.push((short.to_owned(), migration("AddAuthor170000000003")));
    replace(
        &mut files,
        BARREL,
        export(SHELF, "1700000000001-CreateShelf")
            + &export(
                "CreateShelfAgain1700000000001",
                "1700000000001-CreateShelfAgain",
            )
            + &export(BOOK, "1700000000002-SeedBook"),
    );
    replace(
        &mut files,
        REGISTRY,
        registry(
            &[SHELF, "CreateShelfAgain1700000000001", BOOK],
            &[SHELF, "CreateShelfAgain1700000000001", BOOK],
        ),
    );

    assert_eq!(
        check(RULE, "{}", &borrowed(&files)),
        [
            row(
                "timestamp",
                again,
                None,
                "Duplicate migration timestamp \"1700000000001\""
            ),
            row(
                "filename",
                short,
                None,
                "Invalid migration filename \"170000000003-AddAuthor.ts\"; use \"<timestamp>-<SemanticName>.ts\""
            ),
        ]
    );
}

#[test]
fn a_stale_barrel_and_registry_order_are_reported() {
    let mut files = valid();
    replace(
        &mut files,
        BARREL,
        export(BOOK, "1700000000002-SeedBook") + &export(SHELF, "1700000000001-CreateShelf"),
    );
    replace(&mut files, REGISTRY, registry(&[SHELF], &[BOOK, SHELF]));

    assert_eq!(
        check(RULE, "{}", &borrowed(&files)),
        [
            row(
                "barrel",
                BARREL,
                None,
                "The generated migration barrel is not timestamp ordered or does not match the generated migration files"
            ),
            row(
                "registry",
                REGISTRY,
                None,
                "The migration registry imports do not match the generated migrations"
            ),
            row(
                "registry",
                REGISTRY,
                Some(10),
                "TYPEORM_MIGRATIONS_CONSTANT does not match the timestamp-ordered generated migrations"
            ),
        ]
    );
}

#[test]
fn type_imports_missing_constants_and_missing_files_are_reported() {
    let mut files = valid();
    replace(
        &mut files,
        REGISTRY,
        format!(
            "import {{ type {SHELF} }} from \"./generated\";\nimport type {{ {BOOK} }} from \"./generated\";\n"
        ),
    );

    assert_eq!(
        check(RULE, "{}", &borrowed(&files)),
        [row(
            "registry",
            REGISTRY,
            None,
            "The migration registry must import the migrations explicitly from ./generated"
        )]
    );

    replace(
        &mut files,
        REGISTRY,
        format!(
            "import {{ {SHELF}, {BOOK} }} from \"./generated\";\nexport const MIGRATIONS = [{SHELF}, {BOOK}];\n"
        ),
    );

    assert_eq!(
        check(RULE, "{}", &borrowed(&files)),
        [row(
            "registry",
            REGISTRY,
            None,
            "The migration registry must declare TYPEORM_MIGRATIONS_CONSTANT as an explicit array"
        )]
    );

    let barrel = export(SHELF, "1700000000001-CreateShelf");

    assert_eq!(
        check(RULE, "{}", &[(BARREL, barrel.as_str())]),
        [
            row(
                "barrel",
                BARREL,
                None,
                "The generated migration barrel is not timestamp ordered or does not match the generated migration files"
            ),
            row(
                "registry",
                REGISTRY,
                None,
                "The TypeORM migration registry is missing"
            ),
        ]
    );

    let shelf = migration(SHELF);

    assert_eq!(
        check(
            RULE,
            "{}",
            &[(SHELVES, shelf.as_str()), (REGISTRY, "class {")]
        ),
        [row(
            "barrel",
            BARREL,
            None,
            "The generated migration barrel is missing"
        )]
    );
}

#[test]
fn a_single_baseline_keeps_one_migration() {
    let options = r#"{ "single-baseline": true }"#;

    assert_eq!(
        check(RULE, options, &borrowed(&valid())),
        [row(
            "baseline",
            BOOKS,
            None,
            &format!(
                "A pre-launch product keeps exactly one generated migration; fold {BOOK} into the baseline {SHELF} instead of adding a migration"
            )
        )]
    );

    let empty = registry(&[], &[]).replace("import {\n \n} from \"./generated\";\n\n", "");

    assert_eq!(
        check(RULE, options, &[(BARREL, ""), (REGISTRY, empty.as_str())]),
        [
            row(
                "baseline",
                GENERATED,
                None,
                "A pre-launch product keeps exactly one generated migration, its baseline, and has none"
            ),
            row(
                "registry",
                REGISTRY,
                None,
                "The migration registry must import the migrations explicitly from ./generated"
            ),
        ]
    );
}

#[test]
fn options_move_the_files_and_rename_the_constant() {
    let options = r#"{
        "generated-folder": "db/generated",
        "barrel": "db/generated/all.ts",
        "registry": "db/list.ts",
        "registry-constant": "MIGRATIONS",
        "registry-import": "./generated/all",
        "timestamp-digits": 4
    }"#;
    let class = "AddShelf1234";
    let text = migration(class);
    let barrel = export(class, "1234-AddShelf");
    let list = format!(
        "import {{ {class} }} from \"./generated/all\";\nexport const MIGRATIONS = [{class}];\n"
    );
    let files = [
        ("db/generated/1234-AddShelf.ts", text.as_str()),
        ("db/generated/all.ts", barrel.as_str()),
        ("db/list.ts", list.as_str()),
    ];

    assert_eq!(check(RULE, options, &files), []);
    assert_eq!(
        check(RULE, "{}", &files),
        [] as [Row; 0],
        "the default paths see no migration"
    );

    let wrong = list.replace("[AddShelf1234]", "[]");

    assert_eq!(
        check(
            RULE,
            options,
            &[
                ("db/generated/1234-AddShelf.ts", text.as_str()),
                ("db/generated/all.ts", barrel.as_str()),
                ("db/list.ts", wrong.as_str()),
            ]
        ),
        [row(
            "registry",
            "db/list.ts",
            Some(2),
            "MIGRATIONS does not match the timestamp-ordered generated migrations"
        )]
    );
}

#[test]
fn an_unknown_option_is_an_error() {
    assert!(error(RULE, r#"{ "preLaunch": true }"#, &[]).contains("preLaunch"));
}

#[test]
fn a_barrel_that_is_not_utf8_is_a_barrel_finding() {
    let files = valid();
    let fixture = host::Fixture::new(&borrowed(&files)).with(BARREL, &[0xff, 0xfe, b'\n']);
    let found = host::run_on(RULE, &host::Request::default(), &fixture).expect("the rule runs");

    assert_eq!(
        host::rows(&found),
        [
            row("installed-list", GENERATED, None, NOTHING_LISTED),
            row(
                "barrel",
                BARREL,
                None,
                "The generated migration barrel is not timestamp ordered or does not match the generated migration files"
            ),
        ]
    );
}

#[test]
fn a_path_option_out_of_normal_form_is_an_error_showing_the_normal_form() {
    let message = error(
        RULE,
        r#"{ "generated-folder": "./src/migration//generated/" }"#,
        &[],
    );

    assert!(message.contains("\"src/migration/generated\""), "{message}");
    assert!(error(RULE, r#"{ "barrel": "../index.ts" }"#, &[]).contains("leaves the project"));
}

#[test]
fn migrations_in_a_folder_the_language_list_skips_are_still_read() {
    let mut files = valid();
    replace(
        &mut files,
        BOOKS,
        "export class OtherName1700000000002 {}\n".to_owned(),
    );

    // `generated-folder` is named `generated`, which this language list skips.
    assert_eq!(
        paths_with(RULE, "{}", SKIP_GENERATED, &borrowed(&files)),
        [GENERATED, BOOKS]
    );
}

#[test]
fn an_unchanged_installed_migration_passes_beside_a_new_one() {
    let options = installed(&[(SHELVES, SHELF_HASH)]);
    let mut files = valid();

    assert_eq!(host::check(RULE, &options, &borrowed(&files)), []);

    // The new migration is not listed, so it may still change.
    replace(
        &mut files,
        BOOKS,
        migration(BOOK).replace("SELECT 1", "SELECT 2"),
    );

    assert_eq!(host::check(RULE, &options, &borrowed(&files)), []);
}

#[test]
fn a_changed_installed_migration_is_reported_without_its_new_hash() {
    let changed = migration(SHELF).replace("SELECT 1", "SELECT 2");
    let mut files = valid();
    replace(&mut files, SHELVES, changed.clone());
    let found = host::run(
        RULE,
        &installed(&[(SHELVES, SHELF_HASH)]),
        "{}",
        &borrowed(&files),
    )
    .expect("the rule runs");

    assert_eq!(
        host::rows(&found),
        [row(
            "installed",
            SHELVES,
            None,
            &format!("Installed migration {SHELVES} differs from what v1.0.0 installed")
        )]
    );
    assert_eq!(found[0].key.as_deref(), Some("changed"));
    assert_eq!(
        found[0].help.as_deref(),
        Some("restore the file as v1.0.0 installed it, and make the change in a new migration")
    );
    assert!(!format!("{found:?}").contains(&sha256(&changed)));
}

#[test]
fn a_missing_installed_migration_is_reported_even_when_nothing_else_is_left() {
    let missing = row(
        "installed",
        SHELVES,
        None,
        &format!("Installed migration {SHELVES} is missing; v1.0.0 installed it"),
    );
    let options = installed(&[(SHELVES, SHELF_HASH)]);

    assert_eq!(
        host::check(RULE, &options, &[("src/main.ts", "")]),
        [missing.clone()]
    );

    // The barrel and the registry follow the deletion; the list still names the file.
    let book = migration(BOOK);
    let barrel = export(BOOK, "1700000000002-SeedBook");
    let list = registry(&[BOOK], &[BOOK]);

    assert_eq!(
        host::check(
            RULE,
            &options,
            &[
                (BOOKS, book.as_str()),
                (BARREL, barrel.as_str()),
                (REGISTRY, list.as_str()),
            ]
        ),
        [missing]
    );
}

#[test]
fn a_generated_history_of_which_nothing_is_listed_is_reported_once() {
    let reminder = row("installed-list", GENERATED, None, NOTHING_LISTED);
    let mut files = valid();

    assert_eq!(
        host::check(RULE, "{}", &borrowed(&files)),
        [reminder.clone()]
    );
    assert_eq!(
        host::check(RULE, r#"{ "installed": [] }"#, &borrowed(&files)),
        [reminder.clone()]
    );

    // An entry of the hand-written history does not stand for the generated one.
    let hours = "export const OPENING_HOURS = { name: \"001\" };\n";
    files.push((CONFIGURATION.to_owned(), hours.to_owned()));

    assert_eq!(
        host::check(
            RULE,
            &installed(&[(CONFIGURATION, sha256(hours).as_str())]),
            &borrowed(&files)
        ),
        [reminder]
    );

    // With `single-baseline` the baseline still changes in place; without a migration there is
    // nothing to list.
    let shelf = migration(SHELF);
    let barrel = export(SHELF, "1700000000001-CreateShelf");
    let list = registry(&[SHELF], &[SHELF]);

    assert_eq!(
        host::check(
            RULE,
            r#"{ "single-baseline": true }"#,
            &[
                (SHELVES, shelf.as_str()),
                (BARREL, barrel.as_str()),
                (REGISTRY, list.as_str()),
            ]
        ),
        []
    );
    assert_eq!(host::check(RULE, "{}", &[("src/main.ts", "")]), []);
}

#[test]
fn a_list_that_cannot_be_used_is_an_error() {
    let entry = |file: &str, hash: &str, release: &str| {
        format!(r#"{{ "file": "{file}", "sha256": "{hash}", "release": "{release}" }}"#)
    };
    let list = |entries: &[String]| format!(r#"{{ "installed": [{}] }}"#, entries.join(", "));
    let good = entry(SHELVES, SHELF_HASH, "v1.0.0");

    for hash in [
        "",
        &SHELF_HASH[1..],
        &SHELF_HASH.to_ascii_uppercase(),
        &format!("g{}", &SHELF_HASH[1..]),
    ] {
        assert_eq!(
            error(RULE, &list(&[entry(SHELVES, hash, "v1.0.0")]), &[]),
            format!(
                "option `installed[0].sha256` is {hash:?}, which is not a SHA-256; write its 64 lower-case hex digits"
            )
        );
    }

    assert_eq!(
        error(
            RULE,
            &list(&[good.clone(), entry(BOOKS, SHELF_HASH, " ")]),
            &[]
        ),
        "option `installed[1].release` is empty; name the release that installed the file"
    );
    assert_eq!(
        error(
            RULE,
            &list(&[good.clone(), entry(SHELVES, SHELF_HASH, "v1.1.0")]),
            &[]
        ),
        format!(
            "option `installed` lists {SHELVES} twice; keep the entry of the release that installed it first"
        )
    );
    assert!(
        error(
            RULE,
            &list(&[entry("./src/a.ts", SHELF_HASH, "v1.0.0")]),
            &[]
        )
        .contains("option `installed[0].file` is \"./src/a.ts\"")
    );
    assert!(
        error(
            RULE,
            &list(&[entry("src/a.sql", SHELF_HASH, "v1.0.0")]),
            &[]
        )
        .contains("which is not a JavaScript or TypeScript file")
    );
    assert_eq!(
        error(
            RULE,
            &format!(r#"{{ "single-baseline": true, "installed": [{good}] }}"#),
            &borrowed(&valid())
        ),
        "option `installed` lists migrations while `single-baseline` is on, but an installed migration cannot change in place; turn `single-baseline` off, or empty `installed` until the first release"
    );
}

#[test]
fn an_installed_migration_loads_no_value_from_another_module() {
    let text = format!(
        r#"import {{ Table }} from "typeorm";
import {{ TableIndex, type QueryRunner }} from "typeorm";
import "./side-effect";
import registered = require("./equals");
export {{ SHELVES }} from "./export-from";
export * from "./export-all";

export class {SHELF} {{
 name: string = "{SHELF}";

 public async up(queryRunner: QueryRunner): Promise<void> {{
  const late = await import("./late");
  const common = require("./common");
  await queryRunner.query("SELECT 1");
 }}
}}
"#
    );
    let mut files = valid();
    replace(&mut files, SHELVES, text.clone());
    let loads = [
        ("typeorm", 1),
        ("./side-effect", 3),
        ("./equals", 4),
        ("./export-from", 5),
        ("./export-all", 6),
        ("./late", 12),
        ("./common", 13),
    ];
    let found = host::run(
        RULE,
        &installed(&[(SHELVES, sha256(&text).as_str())]),
        "{}",
        &borrowed(&files),
    )
    .expect("the rule runs");

    assert_eq!(
        host::rows(&found),
        loads.map(|(specifier, line)| row(
            "installed-import",
            SHELVES,
            Some(line),
            &format!(
                "Installed migration {SHELVES} imports a value from \"{specifier}\", so a change outside the file can change it"
            )
        ))
    );
    assert_eq!(
        host::targets(&found),
        loads.map(|(specifier, _)| Some(format!("{SHELVES}:{specifier}")))
    );

    // A migration that is not listed may still import values.
    assert_eq!(check(RULE, "{}", &borrowed(&files)), []);
}

#[test]
fn an_installed_migration_may_import_types() {
    let text = format!(
        r#"import type {{ QueryRunner }} from "typeorm";
import {{ type Table }} from "typeorm";

export class {SHELF} {{
 name: string = "{SHELF}";

 public async up(queryRunner: QueryRunner, table?: Table, shelf?: import("./shelf").Shelf): Promise<void> {{
  await queryRunner.query("SELECT 1");
 }}
}}
"#
    );
    let mut files = valid();
    replace(&mut files, SHELVES, text.clone());

    assert_eq!(
        host::check(
            RULE,
            &installed(&[(SHELVES, sha256(&text).as_str())]),
            &borrowed(&files)
        ),
        []
    );
}

#[test]
fn a_migration_that_is_not_listed_does_not_sort_before_an_installed_one() {
    let files = valid();
    let options = installed(&[(BOOKS, sha256(&migration(BOOK)).as_str())]);
    let found = host::run(RULE, &options, "{}", &borrowed(&files)).expect("the rule runs");

    assert_eq!(
        host::rows(&found),
        [row(
            "installed-order",
            SHELVES,
            None,
            &format!(
                "Migration {SHELVES} is not listed in `installed` and sorts before the installed {BOOKS}"
            )
        )]
    );
    assert_eq!(found[0].key.as_deref(), Some(SHELF));
}

#[test]
fn a_hand_written_history_is_checked_by_path_alone() {
    let hours = "import { HOURS } from \"../../hours\";\n\nexport const OPENING_HOURS = { name: \"001\", value: HOURS };\n";
    let mut files = valid();
    let options = installed(&[
        (SHELVES, SHELF_HASH),
        (CONFIGURATION, sha256(hours).as_str()),
    ]);

    assert_eq!(
        host::check(RULE, &options, &borrowed(&files)),
        [row(
            "installed",
            CONFIGURATION,
            None,
            &format!("Installed migration {CONFIGURATION} is missing; v1.0.0 installed it")
        )]
    );

    // No name, class, barrel, registry or order finding: only the import.
    let import = row(
        "installed-import",
        CONFIGURATION,
        Some(1),
        &format!(
            "Installed migration {CONFIGURATION} imports a value from \"../../hours\", so a change outside the file can change it"
        ),
    );
    files.push((CONFIGURATION.to_owned(), hours.to_owned()));

    assert_eq!(
        host::check(RULE, &options, &borrowed(&files)),
        [import.clone()]
    );

    replace(&mut files, CONFIGURATION, hours.replace("001", "002"));

    assert_eq!(
        host::check(RULE, &options, &borrowed(&files)),
        [
            row(
                "installed",
                CONFIGURATION,
                None,
                &format!("Installed migration {CONFIGURATION} differs from what v1.0.0 installed")
            ),
            import,
        ]
    );
}

#[test]
fn an_installed_migration_without_a_syntax_tree_keeps_its_hash() {
    let broken = "export class {";
    let mut files = valid();
    replace(&mut files, SHELVES, broken.to_owned());

    assert_eq!(
        host::check(
            RULE,
            &installed(&[(SHELVES, sha256(broken).as_str())]),
            &borrowed(&files)
        ),
        []
    );
    assert_eq!(
        host::check(
            RULE,
            &installed(&[(SHELVES, SHELF_HASH)]),
            &borrowed(&files)
        ),
        [row(
            "installed",
            SHELVES,
            None,
            &format!("Installed migration {SHELVES} differs from what v1.0.0 installed")
        )]
    );
}

#[test]
fn an_installed_baseline_of_two_megabytes_is_checked_whole() {
    let mut text = format!(
        "import type {{ QueryRunner }} from \"typeorm\";\n\nexport class {SHELF} {{\n name: string = \"{SHELF}\";\n\n public async up(queryRunner: QueryRunner): Promise<void> {{\n"
    );
    for index in 0..32_000 {
        writeln!(
            text,
            "  await queryRunner.query('CREATE TABLE \"shelf_{index:05}\" (\"id\" uuid)');"
        )
        .expect("a string takes the text");
    }
    text.push_str(" }\n}\n");
    assert!(text.len() > 2_000_000, "{} bytes", text.len());

    let mut files = valid();
    let options = installed(&[(SHELVES, sha256(&text).as_str())]);
    replace(&mut files, SHELVES, text.clone());

    assert_eq!(host::check(RULE, &options, &borrowed(&files)), []);

    // One digit of the last statement.
    replace(
        &mut files,
        SHELVES,
        text.replace("shelf_31999", "shelf_32999"),
    );

    assert_eq!(
        host::check(RULE, &options, &borrowed(&files)),
        [row(
            "installed",
            SHELVES,
            None,
            &format!("Installed migration {SHELVES} differs from what v1.0.0 installed")
        )]
    );
}
