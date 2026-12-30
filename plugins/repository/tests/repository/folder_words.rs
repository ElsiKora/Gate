//! `repository/folder-words`: the names of the folders are the words, in text and in the names of
//! files and folders, everywhere but in their own places.

use gate_sdk::{Finding, Location};

use crate::{Fixture, rows};

const RULE: &str = "folder-words";
const THEMES: &str = r#"{"folders": ["src/shared/themes/*"], "roots": ["src"]}"#;

/// The findings of `options` on `files`.
fn check(files: &[(&str, &str)], options: &str) -> Vec<Finding> {
    tree(files).check(RULE, options).expect("runs")
}

fn tree(files: &[(&str, &str)]) -> Fixture {
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, text)| (*path, text.as_bytes()))
        .collect();
    Fixture::new(&files)
}

/// The message of the configuration error of `options`.
fn refused(options: &str) -> String {
    let error = tree(&[("src/shared/themes/acme/index.ts", "")])
        .check(RULE, options)
        .expect_err("a configuration error");
    assert!(error.is_config(), "{error}");
    error.message().to_owned()
}

#[test]
fn a_folders_name_is_found_in_text_addresses_json_and_names_outside_its_folder() {
    let findings = check(
        &[
            (
                "src/shared/themes/acme/index.ts",
                "export const name = \"Acme\";\n",
            ),
            (
                "src/shared/themes/acme/acme.json",
                "{ \"title\": \"Acme\" }\n",
            ),
            ("src/shared/ui/footer.tsx", "<p>\n  Acme\n</p>\n"),
            (
                "src/shared/api/client.ts",
                "\nfetch(\"https://www.acme.example/a\");\n",
            ),
            (
                "src/shared/words/en.json",
                "{\n  \"title\": \"Welcome to\\nacme\"\n}\n",
            ),
            ("src/shared/assets/acme-logo.svg", "<svg/>\n"),
            ("src/shared/lib/pacmen.ts", "export const pacmen = 1;\n"),
        ],
        THEMES,
    );
    assert_eq!(
        rows(&findings),
        [
            "name src/shared/assets/acme-logo.svg:0 acme",
            "text src/shared/api/client.ts:2 acme",
            "text src/shared/ui/footer.tsx:2 acme",
            "text src/shared/words/en.json:2 acme",
        ]
    );
}

#[test]
fn a_finding_names_the_word_its_lines_and_its_home() {
    let footer = "Acme\n\nAcme, acme\nacme\n";
    let findings = check(
        &[
            ("src/shared/themes/acme/index.ts", ""),
            ("src/shared/ui/one.ts", "\n\nacme"),
            ("src/shared/ui/three.ts", footer),
            ("src/shared/ui/seven.ts", &"acme\n".repeat(7)),
        ],
        THEMES,
    );
    let mut messages: Vec<&str> = findings
        .iter()
        .map(|finding| finding.message.as_str())
        .collect();
    messages.sort_unstable();
    assert_eq!(
        messages,
        [
            "src/shared/ui/one.ts has acme in line 3, a word of src/shared/themes/acme",
            "src/shared/ui/seven.ts has acme in lines 1, 2, 3, 4, 5 and 2 more, a word of src/shared/themes/acme",
            "src/shared/ui/three.ts has acme in lines 1, 3 and 4, a word of src/shared/themes/acme",
        ]
    );
    let finding = findings
        .iter()
        .find(|finding| finding.message.contains("one.ts"))
        .expect("the finding");
    assert_eq!(finding.target.as_deref(), Some("src/shared/ui/one.ts:acme"));
    assert_eq!(
        finding.location,
        Some(Location::line("src/shared/ui/one.ts", 3))
    );
    assert_eq!(
        finding.help.as_deref(),
        Some(
            "keep what belongs to acme in src/shared/themes/acme and let shared code ask for it; when acme means something else here, write the words that only acme uses in `words`"
        )
    );
}

#[test]
fn a_folder_named_for_the_word_is_one_finding_and_the_root_itself_is_not_judged() {
    let files = [
        ("apps/acme-site/src/themes/acme/index.ts", ""),
        ("apps/acme-site/src/ui/acme-button/index.ts", ""),
        ("apps/acme-site/src/ui/acme-button/size.ts", ""),
        ("apps/acme-site/src/ui/acme-button/parts/icon.ts", ""),
    ];
    let folders = r#""folders": ["apps/*/src/themes/*"]"#;
    let findings = check(
        &files,
        &format!(r#"{{{folders}, "roots": ["apps/acme-site/src"]}}"#),
    );
    assert_eq!(
        rows(&findings),
        ["name apps/acme-site/src/ui/acme-button:0 acme"]
    );
    assert_eq!(
        findings[0].message,
        "apps/acme-site/src/ui/acme-button has acme in its name, a word of apps/acme-site/src/themes/acme"
    );

    // A root with a glob writes out only what stands before it.
    let findings = check(&files, &format!(r#"{{{folders}, "roots": ["apps/*"]}}"#));
    assert_eq!(
        rows(&findings),
        [
            "name apps/acme-site/src/ui/acme-button:0 acme",
            "name apps/acme-site:0 acme",
        ]
    );
}

#[test]
fn the_name_of_a_folder_above_is_judged_by_itself_whatever_else_it_holds() {
    let options = r#"{"folders": ["apps/*/themes/*"], "roots": ["apps"]}"#;
    let mut files = vec![("apps/acme-web/themes/acme/index.ts", "")];
    let above = ["name apps/acme-web:0 acme"];
    assert_eq!(rows(&check(&files, options)), above);
    files.push(("apps/acme-web/package.json", "{}"));
    assert_eq!(rows(&check(&files, options)), above);

    // The folder that `places` writes with the name may hold it; the text beside the place may not.
    let findings = check(
        &[
            ("src/shared/themes/acme/index.ts", ""),
            ("src/app/acme/theme.css", "acme"),
            ("src/app/acme/other.css", "acme"),
        ],
        r#"{
            "folders": ["src/shared/themes/*"],
            "places": ["src/app/<name>/theme.css"],
            "roots": ["src"]
        }"#,
    );
    assert_eq!(rows(&findings), ["text src/app/acme/other.css:1 acme"]);

    // A folder that only looks like the front of a place is none.
    let findings = check(
        &[
            ("src/shared/themes/acme/index.ts", ""),
            ("src/app/acme/theme.css", ""),
            ("src/shared/ui/acme/button.ts", ""),
        ],
        r#"{
            "folders": ["src/shared/themes/*"],
            "places": ["**/<name>/theme.css"],
            "roots": ["src"]
        }"#,
    );
    assert_eq!(rows(&findings), ["name src/shared/ui/acme:0 acme"]);
}

#[test]
fn each_name_stands_in_its_own_folder_alone_and_a_new_folder_needs_no_option() {
    let mut files = vec![
        ("src/shared/themes/acme/index.ts", "acme, not sample"),
        ("src/shared/themes/sample/index.ts", "sample"),
        ("test/themes/acme/index.ts", "acme"),
        ("src/shared/ui/footer.ts", "kite"),
    ];
    let options =
        r#"{"folders": ["src/shared/themes/*", "test/themes/*"], "roots": ["src", "test"]}"#;
    assert_eq!(
        rows(&check(&files, options)),
        ["text src/shared/themes/acme/index.ts:1 sample"]
    );
    files.push(("src/shared/themes/kite/index.ts", ""));
    assert_eq!(
        rows(&check(&files, options)),
        [
            "text src/shared/themes/acme/index.ts:1 sample",
            "text src/shared/ui/footer.ts:1 kite",
        ]
    );
}

#[test]
fn of_two_names_the_longer_one_counts() {
    let findings = check(
        &[
            ("src/shared/themes/acme/index.ts", "acme"),
            (
                "src/shared/themes/acme-shop/index.ts",
                "acme-shop, AcmeShop",
            ),
            ("src/shared/ui/footer.ts", "AcmeShop"),
        ],
        THEMES,
    );
    assert_eq!(
        rows(&findings),
        ["text src/shared/ui/footer.ts:1 acme-shop"]
    );
}

#[test]
fn except_takes_a_folder_out_and_places_give_a_name_more_room() {
    let findings = check(
        &[
            ("src/shared/themes/acme/index.ts", ""),
            ("src/shared/themes/sample/index.ts", ""),
            ("src/shared/themes/tools/index.ts", ""),
            ("src/app/themes/acme.css", "/* acme, not sample */"),
            ("src/app/tools.ts", "tools"),
        ],
        r#"{
            "folders": ["src/shared/themes/*"],
            "except": ["src/shared/themes/tools"],
            "places": ["src/app/themes/<name>.css"],
            "roots": ["src"]
        }"#,
    );
    // `sample` has no such file yet, which is no finding of this rule.
    assert_eq!(rows(&findings), ["text src/app/themes/acme.css:1 sample"]);
}

#[test]
fn words_replace_a_name_and_a_name_without_a_folder_has_its_places() {
    let files = [
        ("src/shared/themes/one/index.ts", "one.example"),
        ("src/shared/ui/list.ts", "one of the items"),
        ("src/shared/ui/footer.ts", "help@one.example, One Shop"),
        ("docs/customers/acme.md", "Acme"),
        ("src/shared/ui/header.ts", "Acme"),
    ];
    let findings = check(
        &files,
        r#"{
            "folders": ["src/shared/themes/*"],
            "places": ["docs/customers/<name>.md"],
            "words": {"one": ["one.example", "one shop"], "acme": ["acme"]},
            "roots": ["src", "docs"]
        }"#,
    );
    assert_eq!(
        rows(&findings),
        [
            "text src/shared/ui/footer.ts:1 one shop",
            "text src/shared/ui/footer.ts:1 one.example",
            "text src/shared/ui/header.ts:1 acme",
        ]
    );
    let header = findings
        .iter()
        .find(|finding| finding.message.contains("header.ts"))
        .expect("the finding");
    assert!(
        header.message.ends_with("a word of docs/customers/acme.md"),
        "{}",
        header.message
    );
}

#[test]
fn a_name_of_two_letters_is_one_finding_until_words_answer_it() {
    let files = [
        ("src/shared/themes/go/index.ts", "go"),
        ("src/shared/ui/footer.ts", "go to go.example"),
    ];
    let findings = check(&files, THEMES);
    assert_eq!(rows(&findings), ["short src/shared/themes/go:0 go"]);
    assert_eq!(
        findings[0].help.as_deref(),
        Some("write the words that only this folder uses: words = { go = [\"go.example\"] }")
    );
    let findings = check(
        &files,
        r#"{"folders": ["src/shared/themes/*"], "roots": ["src"], "words": {"go": ["go.example"]}}"#,
    );
    assert_eq!(
        rows(&findings),
        ["text src/shared/ui/footer.ts:1 go.example"]
    );

    let findings = check(&[("src/shared/themes/v.2/index.ts", "")], THEMES);
    assert_eq!(
        findings[0].help.as_deref(),
        Some("write the words that only this folder uses: words = { \"v.2\" = [\"v.2.example\"] }")
    );
}

#[test]
fn a_folders_name_is_read_as_it_stands_and_names_that_differ_in_case_are_one_word() {
    // `[slug]` is a set of characters to a glob, and here a name.
    let findings = check(
        &[
            ("src/shared/themes/[slug]/index.ts", "slug"),
            ("src/app/[slug].css", "slug"),
            ("src/app/s.css", "slug"),
        ],
        r#"{
            "folders": ["src/shared/themes/*"],
            "places": ["src/app/<name>.css"],
            "roots": ["src"]
        }"#,
    );
    assert_eq!(rows(&findings), ["text src/app/s.css:1 [slug]"]);

    let findings = check(
        &[
            ("src/shared/themes/Acme/index.ts", "acme"),
            ("src/shared/themes/acme/index.ts", "Acme"),
            ("src/shared/ui/footer.ts", "ACME"),
        ],
        THEMES,
    );
    assert_eq!(rows(&findings), ["text src/shared/ui/footer.ts:1 Acme"]);
}

#[test]
fn windows_line_endings_count_as_one_line() {
    let findings = check(
        &[
            ("src/shared/themes/acme/index.ts", ""),
            ("src/shared/ui/footer.ts", "one\r\ntwo\r\nacme\r\n"),
        ],
        THEMES,
    );
    assert_eq!(rows(&findings), ["text src/shared/ui/footer.ts:3 acme"]);
}

#[test]
fn a_finding_keeps_its_key_and_target_when_lines_move() {
    let at = |text: &str| {
        let findings = check(
            &[
                ("src/shared/themes/acme/index.ts", ""),
                ("src/shared/ui/footer.ts", text),
            ],
            THEMES,
        );
        assert_eq!(findings.len(), 1, "{text:?}");
        (findings[0].key.clone(), findings[0].target.clone())
    };
    assert_eq!(at("acme"), at("\n\nacme\nACME_ID\n"));
}

#[test]
fn extensions_limit_the_text_and_not_the_names_and_only_the_roots_are_read() {
    let fixture = tree(&[
        ("src/shared/themes/acme/index.ts", ""),
        ("src/ui/a.ts", "acme"),
        ("src/ui/b.TS", "acme"),
        ("src/ui/c.md", "acme"),
        ("src/ui/acme.md", ""),
        ("src/ui/binary.ts", "\0acme"),
        ("src/generated/acme.ts", "acme"),
        ("docs/acme.ts", "acme"),
    ]);
    let findings = fixture
        .check(
            RULE,
            r#"{
                "folders": ["src/shared/themes/*"],
                "roots": ["src"],
                "extensions": ["ts"],
                "exempt": ["src/generated"]
            }"#,
        )
        .expect("runs");
    assert_eq!(
        rows(&findings),
        [
            "name src/ui/acme.md:0 acme",
            "text src/ui/a.ts:1 acme",
            "text src/ui/b.TS:1 acme",
        ]
    );
    assert_eq!(fixture.reads(), 4, "index.ts, a.ts, b.TS and binary.ts");
}

#[test]
fn an_entry_that_matches_nothing_is_a_finding() {
    let findings = check(
        &[("src/shared/themes/acme/index.ts", "")],
        r#"{
            "folders": ["src/shared/themes/*", "src/shared/theme/*"],
            "except": ["src/shared/themes/tools"],
            "places": ["src/app/<name>.css"],
            "words": {"kite": ["kite"]},
            "roots": ["src", "test"],
            "extensions": ["tsx", "md"],
            "exempt": ["src/generated"]
        }"#,
    );
    let mut messages: Vec<&str> = findings
        .iter()
        .map(|finding| finding.message.as_str())
        .collect();
    messages.sort_unstable();
    assert_eq!(
        messages,
        [
            "except names src/shared/themes/tools, which matches no folder that folders matches",
            "exempt names src/generated, which matches no tracked file",
            "extensions names tsx, md, and no file under the roots has one of them",
            "folders names src/shared/theme/*, which matches no folder",
            "places names src/app/<name>.css, which matches no tracked file for any name",
            "roots names test, which matches no tracked file",
            "words names kite, which has no folder and no place",
        ]
    );
    for finding in &findings {
        assert_eq!(finding.aspect, "unmatched");
        assert_eq!(finding.location, None);
        assert_eq!(finding.key, finding.target);
    }
    assert!(
        findings
            .iter()
            .any(|finding| finding.target.as_deref() == Some("folders:src/shared/theme/*"))
    );
}

#[test]
fn options_that_take_out_all_the_others_name_are_findings() {
    let files = [
        ("src/shared/themes/acme/index.ts", ""),
        ("src/shared/ui/footer.ts", "acme"),
        ("test/acme.ts", ""),
    ];
    let findings = check(
        &files,
        r#"{"folders": ["src/shared/themes/*"], "roots": ["src", "test"], "exempt": ["src"]}"#,
    );
    assert_eq!(
        rows(&findings),
        ["name test/acme.ts:0 acme", "unmatched :0 roots:src"]
    );
    assert!(
        findings
            .iter()
            .any(|finding| finding.message
                == "roots names src, and exempt takes every file under it")
    );
    let findings = check(
        &files,
        r#"{"folders": ["src/shared/themes/*"], "except": ["src/shared/themes/acme"], "roots": ["src"]}"#,
    );
    assert_eq!(
        rows(&findings),
        ["unmatched :0 folders:src/shared/themes/*"]
    );
}

#[test]
fn a_run_over_a_few_changed_files_judges_the_whole_tree() {
    let files = [
        ("src/shared/themes/acme/index.ts", ""),
        ("src/shared/ui/footer.ts", "acme"),
        ("src/shared/ui/list.ts", ""),
    ];
    let whole = check(&files, THEMES);
    let changed = tree(&files)
        .with_changed(&["src/shared/ui/list.ts"])
        .check(RULE, THEMES)
        .expect("runs");
    assert_eq!(rows(&whole), ["text src/shared/ui/footer.ts:1 acme"]);
    assert_eq!(whole, changed);
}

#[test]
fn options_that_say_too_little_are_refused() {
    let cases = [
        (r#"{"roots": ["src"]}"#, "has no word to look for"),
        (
            r#"{"folders": ["src/shared/themes/*"]}"#,
            "has nothing to read",
        ),
        (
            r#"{"folders": ["src/*"], "roots": ["src"], "places": ["docs"]}"#,
            "places has \"docs\" without <name>",
        ),
        (
            r#"{"folders": ["src/*"], "roots": ["src"], "words": {"acme": []}}"#,
            "words has no word for acme",
        ),
        (
            r#"{"folders": ["src/shared/themes/*"], "roots": ["src"], "words": {"acme": ["--"]}}"#,
            "the word \"--\" has no letter and no digit",
        ),
        (
            r#"{"folders": ["src/*"], "roots": ["src"], "extensions": [".ts"]}"#,
            "extensions has \".ts\"",
        ),
        (
            r#"{"folders": ["src/{a"], "roots": ["src"]}"#,
            "folders glob \"src/{a\" is not valid",
        ),
    ];
    for (options, message) in cases {
        let error = refused(options);
        assert!(error.contains(message), "{options}: {error}");
    }
}

#[test]
fn without_options_the_rule_reads_nothing_and_says_nothing() {
    let fixture = tree(&[("src/shared/themes/acme/index.ts", "acme")]);
    assert_eq!(
        fixture.check(RULE, "{}").expect("runs"),
        Vec::<Finding>::new()
    );
    assert_eq!(fixture.reads(), 0);
}
