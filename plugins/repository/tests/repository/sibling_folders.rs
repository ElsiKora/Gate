//! `repository/sibling-folders`: folders side by side hold the same files, properties and keys, one
//! finding for each thing that differs, and each holds what the list requires.

use gate_sdk::{Finding, Location};

use crate::{Fixture, rows};

const RULE: &str = "sibling-folders";

fn tree(files: &[(&str, &str)]) -> Fixture {
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, text)| (*path, text.as_bytes()))
        .collect();
    Fixture::new(&files)
}

/// The findings on `files` for one set over `themes/*` with the options `more`.
fn check(files: &[(&str, &str)], more: &str) -> Vec<Finding> {
    let options = format!(r#"{{"sets": [{{"folders": ["themes/*"], {more}}}]}}"#);
    tree(files).check(RULE, &options).expect("runs")
}

/// The messages of `findings`, sorted.
fn messages(findings: &[Finding]) -> Vec<&str> {
    let mut messages: Vec<&str> = findings
        .iter()
        .map(|finding| finding.message.as_str())
        .collect();
    messages.sort_unstable();
    messages
}

#[test]
fn a_file_one_of_two_folders_lacks_is_one_finding_at_that_folder() {
    let findings = check(
        &[
            ("themes/a/index.ts", ""),
            ("themes/a/logo.svg", ""),
            ("themes/b/index.ts", ""),
        ],
        r#""files": ["**"]"#,
    );
    assert_eq!(rows(&findings), ["file themes/b:0 logo.svg"]);
    assert_eq!(
        messages(&findings),
        ["themes/b lacks logo.svg, which themes/a has"]
    );
    assert_eq!(findings[0].target.as_deref(), Some("themes/b/logo.svg"));
}

#[test]
fn a_property_and_a_key_one_file_lacks_are_found_by_name() {
    let findings = check(
        &[
            ("themes/a/theme.css", ":root { --accent: red; --gap: 1px }"),
            (
                "themes/a/words.json",
                r#"{"home": {"title": "A", "text": "x"}}"#,
            ),
            (
                "themes/b/theme.css",
                ":root { --gap: 2px; color: var(--accent) }",
            ),
            ("themes/b/words.json", r#"{"home": {"text": ""}}"#),
        ],
        r#""css": ["theme.css"], "json": ["words.json"]"#,
    );
    assert_eq!(
        rows(&findings),
        [
            "css themes/b/theme.css:0 --accent",
            "json themes/b/words.json:0 home.title",
        ]
    );
    assert_eq!(
        messages(&findings),
        [
            "themes/b/theme.css lacks --accent, which themes/a/theme.css has",
            "themes/b/words.json lacks home.title, which themes/a/words.json has",
        ]
    );
    assert!(
        findings
            .iter()
            .any(|finding| finding.target.as_deref() == Some("themes/b/words.json#home.title"))
    );
}

#[test]
fn each_folder_holds_what_the_list_requires_also_when_it_is_the_only_one() {
    let findings = check(
        &[("themes/a/logo.svg", ""), ("themes/a/images/x.png", "")],
        r#""required": ["index.ts", "logo.*", "images"]"#,
    );
    assert_eq!(rows(&findings), ["required themes/a:0 index.ts"]);
    assert_eq!(
        messages(&findings),
        ["themes/a has no index.ts, which every folder of themes/* must have"]
    );

    let findings = check(
        &[
            ("themes/a/index.ts", ""),
            ("themes/b/x.ts", ""),
            ("themes/c/x.ts", ""),
        ],
        r#""required": ["index.ts"]"#,
    );
    assert_eq!(
        rows(&findings),
        [
            "required themes/b:0 index.ts",
            "required themes/c:0 index.ts"
        ]
    );
}

#[test]
fn a_finding_stands_on_the_smaller_side_and_names_the_others() {
    let findings = check(
        &[
            ("themes/a/all.ts", ""),
            ("themes/a/most.ts", ""),
            ("themes/a/stray.ts", ""),
            ("themes/b/all.ts", ""),
            ("themes/b/most.ts", ""),
            ("themes/c/all.ts", ""),
        ],
        r#""files": ["**"]"#,
    );
    assert_eq!(
        rows(&findings),
        [
            "file themes/a/stray.ts:0 stray.ts",
            "file themes/c:0 most.ts"
        ]
    );
    assert_eq!(
        messages(&findings),
        [
            "themes/a has stray.ts, which themes/b and themes/c lack",
            "themes/c lacks most.ts, which themes/a has",
        ]
    );

    let findings = check(
        &[
            ("themes/a/all.ts", ""),
            ("themes/a/stray.ts", ""),
            ("themes/b/all.ts", ""),
            ("themes/c/all.ts", ""),
            ("themes/d/all.ts", ""),
            ("themes/e/all.ts", ""),
            ("themes/f/all.ts", ""),
        ],
        r#""files": ["**"]"#,
    );
    assert_eq!(
        messages(&findings),
        ["themes/a has stray.ts, which themes/b, themes/c, themes/d and 2 more lack"]
    );
}

#[test]
fn a_missing_folder_or_object_is_one_finding() {
    let findings = check(
        &[
            ("themes/a/images/x.png", ""),
            ("themes/a/images/y.png", ""),
            (
                "themes/a/words.json",
                r#"{"home": {"title": "", "text": ""}, "end": []}"#,
            ),
            ("themes/b/words.json", r#"{"end": [1, 2]}"#),
        ],
        r#""files": ["**"], "json": ["words.json"]"#,
    );
    assert_eq!(
        messages(&findings),
        [
            "themes/b lacks images/, which themes/a has",
            "themes/b/words.json lacks home, which themes/a/words.json has",
        ]
    );
}

#[test]
fn a_value_against_keys_and_a_file_against_a_folder_are_findings_of_their_own() {
    let findings = check(
        &[
            ("themes/a/logo/x.svg", ""),
            ("themes/a/words.json", r#"{"home": {"title": ""}}"#),
            ("themes/b/logo", ""),
            ("themes/b/words.json", r#"{"home": "B"}"#),
        ],
        r#""files": ["**"], "json": ["words.json"]"#,
    );
    assert_eq!(
        messages(&findings),
        [
            "themes/b has a file at logo, where themes/a has a folder",
            "themes/b/words.json has a value at home, where themes/a/words.json has keys",
        ]
    );
    assert_eq!(
        rows(&findings),
        [
            "file themes/b/logo:0 logo:form",
            "json themes/b/words.json:0 home:form"
        ]
    );

    // Fewer have keys: the finding turns round.
    let findings = check(
        &[
            ("themes/a/words.json", r#"{"home": {"title": ""}}"#),
            ("themes/b/words.json", r#"{"home": "B"}"#),
            ("themes/c/words.json", r#"{"home": "C"}"#),
        ],
        r#""json": ["words.json"]"#,
    );
    assert_eq!(
        messages(&findings),
        ["themes/a/words.json has keys at home, where themes/b/words.json has a value"]
    );
    assert_eq!(
        findings[0].help.as_deref(),
        Some(
            "give it the same form in every folder, or name it in `optional` when the folders may differ in it"
        )
    );
}

#[test]
fn a_key_with_a_value_and_keys_below_it_is_compared_for_each() {
    let both = r#"{"nav": "N", "nav.home": "H"}"#;
    let keys = r#"{"nav.home": "H"}"#;
    let value = r#"{"nav": "N"}"#;
    let at = |first: &str, second: &str| {
        let findings = check(
            &[
                ("themes/a/words.json", first),
                ("themes/b/words.json", second),
            ],
            r#""json": ["words.json"]"#,
        );
        assert_eq!(findings.len(), 1, "{first} {second}");
        (findings[0].message.clone(), findings[0].key.clone())
    };
    let lacks_value = |one: &str, other: &str| {
        (
            format!(
                "themes/{one}/words.json lacks a value at nav, which themes/{other}/words.json has"
            ),
            Some("nav:value".to_owned()),
        )
    };
    let lacks_keys = |one: &str, other: &str| {
        (
            format!(
                "themes/{one}/words.json lacks keys at nav, which themes/{other}/words.json has"
            ),
            Some("nav:keys".to_owned()),
        )
    };
    assert_eq!(at(both, keys), lacks_value("b", "a"));
    assert_eq!(at(keys, both), lacks_value("a", "b"));
    assert_eq!(at(both, value), lacks_keys("b", "a"));
    assert_eq!(at(value, both), lacks_keys("a", "b"));
}

#[test]
fn what_required_or_optional_takes_out_still_shows_that_its_folder_is_there() {
    let findings = check(
        &[
            ("themes/a/images/logo.svg", ""),
            ("themes/a/images/x.png", ""),
            ("themes/a/images/y.png", ""),
            ("themes/b/images/logo.png", ""),
        ],
        r#""required": ["images/logo.*"], "files": ["**"]"#,
    );
    assert_eq!(
        messages(&findings),
        [
            "themes/b lacks images/x.png, which themes/a has",
            "themes/b lacks images/y.png, which themes/a has",
        ]
    );

    let findings = check(
        &[
            (
                "themes/a/words.json",
                r#"{"notice": {"text": "", "title": ""}}"#,
            ),
            ("themes/b/words.json", r#"{"notice": {"text": ""}}"#),
        ],
        r#""json": ["words.json"], "optional": ["words.json#notice.text"]"#,
    );
    assert_eq!(
        messages(&findings),
        ["themes/b/words.json lacks notice.title, which themes/a/words.json has"]
    );
}

#[test]
fn two_differences_at_one_path_have_identities_of_their_own() {
    let findings = check(
        &[
            ("themes/a/all.ts", ""),
            ("themes/a/logo", ""),
            ("themes/b/all.ts", ""),
            ("themes/b/logo/x.svg", ""),
            ("themes/c/all.ts", ""),
            ("themes/d/all.ts", ""),
            ("themes/e/all.ts", ""),
        ],
        r#""files": ["**"]"#,
    );
    assert_eq!(
        messages(&findings),
        [
            "themes/a and themes/b have logo, which themes/c, themes/d and themes/e lack",
            "themes/a has a file at logo, where themes/b has a folder",
        ]
    );
    let mut targets: Vec<&str> = findings
        .iter()
        .filter_map(|finding| finding.target.as_deref())
        .collect();
    targets.sort_unstable();
    assert_eq!(targets, ["themes/a/logo", "themes/a/logo:form"]);
}

#[test]
fn a_dot_in_a_key_counts_as_a_level() {
    let findings = check(
        &[
            (
                "themes/a/words.json",
                r#"{"home.title": "", "home": {"text": ""}}"#,
            ),
            (
                "themes/b/words.json",
                r#"{"home": {"title": "", "text": ""}}"#,
            ),
        ],
        r#""json": ["words.json"]"#,
    );
    assert_eq!(findings, Vec::<Finding>::new());
}

#[test]
fn a_required_file_is_not_compared_and_may_hold_the_folders_name() {
    let findings = check(
        &[
            ("themes/a/a-logo.svg", ""),
            ("themes/a/icon.png", ""),
            ("themes/b/b-logo.svg", ""),
            ("themes/b/icon.ico", ""),
        ],
        r#""files": ["**"], "required": ["<name>-logo.svg", "icon.*"]"#,
    );
    assert_eq!(findings, Vec::<Finding>::new());

    let findings = check(
        &[("themes/a/a-logo.svg", ""), ("themes/b/a-logo.svg", "")],
        r#""required": ["<name>-logo.svg"]"#,
    );
    assert_eq!(rows(&findings), ["required themes/b:0 b-logo.svg"]);
}

#[test]
fn the_name_of_a_folder_is_read_as_it_stands_in_every_option() {
    // `[slug]` is a set of characters to a glob, and here a name.
    let files = [
        ("themes/[slug]/[slug].svg", ""),
        ("themes/[slug]/[slug].json", r#"{"home": "", "more": ""}"#),
        ("themes/[slug]/note-[slug].md", ""),
        ("themes/b/b.svg", ""),
        ("themes/b/b.json", r#"{"home": ""}"#),
    ];
    let findings = check(
        &files,
        r#""required": ["<name>.svg"], "json": ["<name>.json"], "files": ["**"],
           "optional": ["note-<name>.md", "<name>.json#more"]"#,
    );
    assert_eq!(findings, Vec::<Finding>::new());
    let findings = check(&files, r#""files": ["note-<name>.md"]"#);
    assert_eq!(rows(&findings), ["file themes/b:0 note-[slug].md"]);
}

#[test]
fn line_endings_and_a_byte_order_mark_make_no_difference() {
    let findings = check(
        &[
            (
                "themes/a/theme.css",
                ":root {\n  --accent: 1;\n  --gap: 1;\n}\n",
            ),
            ("themes/a/words.json", "{\n  \"home\": \"\"\n}\n"),
            (
                "themes/b/theme.css",
                "\u{feff}:root {\r\n  --accent: 1;\r\n  --gap: 1;\r\n}\r\n",
            ),
            (
                "themes/b/words.json",
                "\u{feff}{\r\n  \"home\": \"\"\r\n}\r\n",
            ),
        ],
        r#""css": ["theme.css"], "json": ["words.json"]"#,
    );
    assert_eq!(findings, Vec::<Finding>::new());
}

#[test]
fn a_named_file_is_required_once_unless_it_is_optional() {
    let files = [
        ("themes/a/words.json", r#"{"home": ""}"#),
        ("themes/b/index.ts", ""),
        ("themes/c/words.json", r#"{"home": "", "more": ""}"#),
    ];
    for more in [
        r#""json": ["words.json"]"#,
        r#""json": ["words.json"], "required": ["words.json"]"#,
    ] {
        assert_eq!(
            rows(&check(&files, more)),
            [
                "json themes/a/words.json:0 more",
                "required themes/b:0 words.json",
            ],
            "{more}"
        );
    }
    let findings = check(
        &files,
        r#""json": ["words.json"], "optional": ["words.json"]"#,
    );
    assert_eq!(rows(&findings), ["json themes/a/words.json:0 more"]);

    // An entry of `required` that takes the file has reported it, and one that has another has not.
    let findings = check(&files, r#""json": ["words.json"], "required": ["words.*"]"#);
    assert_eq!(
        rows(&findings),
        [
            "json themes/a/words.json:0 more",
            "required themes/b:0 words.*",
        ]
    );
    let findings = check(
        &[("themes/a/words.yaml", "")],
        r#""json": ["words.json"], "required": ["words.*"]"#,
    );
    assert_eq!(rows(&findings), ["required themes/a:0 words.json"]);
}

#[test]
fn a_named_file_that_no_folder_has_is_a_dead_entry_also_when_it_is_optional() {
    let files = [("themes/a/words.json", "{}"), ("themes/b/words.json", "{}")];
    let findings = check(
        &files,
        r#""json": ["word.json"], "optional": ["word.json"]"#,
    );
    assert_eq!(
        messages(&findings),
        [
            "json names word.json, which no folder of the set has",
            "optional names word.json, which nothing in the folders matches",
        ]
    );
    let findings = check(&files, r#""json": ["word.json"], "optional": ["*.json"]"#);
    assert_eq!(rows(&findings), ["unmatched :0 json:word.json"]);
    // Without `optional` each folder is told that it lacks the file, which is enough.
    let findings = check(&files, r#""json": ["word.json"]"#);
    assert_eq!(
        rows(&findings),
        [
            "required themes/a:0 word.json",
            "required themes/b:0 word.json"
        ]
    );
}

#[test]
fn a_property_with_a_backslash_goes_into_optional_with_two() {
    let files = [
        ("themes/a/theme.css", r"a { --gap-1\.5: 1 }"),
        ("themes/b/theme.css", "a {}"),
    ];
    let findings = check(&files, r#""css": ["theme.css"]"#);
    assert_eq!(rows(&findings), [r"css themes/b/theme.css:0 --gap-1\.5"]);
    // JSON writes each of the two backslashes twice.
    let findings = check(
        &files,
        r#""css": ["theme.css"], "optional": ["theme.css#--gap-1\\\\.5"]"#,
    );
    assert_eq!(findings, Vec::<Finding>::new());
}

#[test]
fn optional_names_files_properties_and_keys_that_may_differ() {
    let findings = check(
        &[
            ("themes/a/images/winter.png", ""),
            ("themes/a/theme.css", "a { --banner-top: 1; --accent: 1 }"),
            (
                "themes/a/words.json",
                r#"{"notice": {"text": ""}, "terms": {"a": ""}}"#,
            ),
            ("themes/b/theme.css", "a { --accent: 1 }"),
            ("themes/b/words.json", "{}"),
        ],
        r#""files": ["**"], "css": ["theme.css"], "json": ["words.json"],
           "optional": ["images/*.png", "theme.css#--banner-*", "words.json#notice.*", "*.json#terms"]"#,
    );
    assert_eq!(findings, Vec::<Finding>::new());
}

#[test]
fn a_set_takes_several_globs_and_leaves_folders_out_and_sets_are_apart() {
    let fixture = tree(&[
        ("themes/a/index.ts", ""),
        ("themes/tools/size.ts", ""),
        ("test/themes/b/other.ts", ""),
        ("locales/de/de.json", r#"{"home": ""}"#),
        ("locales/en/en.json", r#"{"home": "", "end": ""}"#),
    ]);
    let findings = fixture
        .check(
            RULE,
            r#"{"sets": [
                {"folders": ["themes/*", "test/themes/*"], "except": ["themes/tools"], "files": ["index.ts"]},
                {"folders": ["locales/*"], "json": ["<name>.json"]}
            ]}"#,
        )
        .expect("runs");
    assert_eq!(
        messages(&findings),
        [
            "locales/de/de.json lacks end, which locales/en/en.json has",
            "test/themes/b lacks index.ts, which themes/a has",
        ]
    );
    assert_eq!(fixture.reads(), 2, "the two JSON files alone");
}

#[test]
fn an_entry_that_matches_nothing_is_a_finding() {
    let findings = tree(&[
        ("themes/a/index.ts", ""),
        ("themes/a/theme.css", "a { --accent: 1 }"),
    ])
    .check(
        RULE,
        r#"{"sets": [
            {
                "folders": ["themes/*", "theme/*"],
                "except": ["themes/tools"],
                "files": ["*.svg", "*.ts"],
                "css": ["theme.css"],
                "optional": ["theme.css#--old", "old.png", "index.ts"]
            },
            {"folders": ["brands/*"], "required": ["index.ts"], "optional": ["old.png"]}
        ]}"#,
    )
    .expect("runs");
    assert_eq!(
        messages(&findings),
        [
            "except names themes/tools, which matches no folder that folders matches",
            "files names *.svg, which matches no file of the folders",
            "folders names brands/*, which matches no folder",
            "folders names theme/*, which matches no folder",
            "optional names old.png, which nothing in the folders matches",
            "optional names theme.css#--old, which nothing in the folders matches",
        ]
    );
    for finding in &findings {
        assert_eq!(finding.aspect, "unmatched");
        assert_eq!(finding.location, None);
        assert_eq!(finding.key, finding.target);
    }

    let findings = check(
        &[("themes/a/index.ts", "")],
        r#""except": ["themes/*"], "files": ["**"]"#,
    );
    assert_eq!(
        messages(&findings),
        ["folders names themes/*, and except takes every folder it matches"]
    );
}

#[test]
fn a_missing_file_is_located_at_its_folder_and_a_stray_one_at_itself() {
    let findings = check(
        &[
            ("themes/a/x.ts", ""),
            ("themes/a/y.ts", ""),
            ("themes/b/x.ts", ""),
            ("themes/c/x.ts", ""),
        ],
        r#""files": ["**"]"#,
    );
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].location, Some(Location::file("themes/a/y.ts")));
    assert_eq!(findings[0].target.as_deref(), Some("themes/a/y.ts"));
}

#[test]
fn a_file_that_is_not_json_and_options_that_say_too_little_stop_the_run() {
    let files = [("themes/a/words.json", "{ home")];
    let error = tree(&files)
        .check(
            RULE,
            r#"{"sets": [{"folders": ["themes/*"], "json": ["words.json"]}]}"#,
        )
        .expect_err("not JSON");
    assert!(!error.is_config(), "{error}");
    // The SDK names the rule in front of what it says.
    assert!(
        error
            .message()
            .starts_with("rule sibling-folders failed: themes/a/words.json is not JSON ("),
        "{error}"
    );

    let cases = [
        (r#"{"files": ["**"]}"#, "has no folders"),
        (
            r#"{"folders": ["themes/*"]}"#,
            "the set of themes/* compares nothing",
        ),
        (
            r#"{"folders": ["themes/*"], "css": ["*.css"]}"#,
            "css has the glob \"*.css\"",
        ),
        // Refused whatever the tree holds: no folder matches here.
        (
            r#"{"folders": ["none/*"], "files": ["{a"]}"#,
            "files glob \"{a\" is not valid",
        ),
        (
            r#"{"folders": ["none/*"], "files": ["a"], "optional": ["a#{b"]}"#,
            "optional glob \"{b\" is not valid",
        ),
    ];
    for (set, message) in cases {
        let error = tree(&files)
            .check(RULE, &format!(r#"{{"sets": [{set}]}}"#))
            .expect_err("a configuration error");
        assert!(error.is_config(), "{set}: {error}");
        assert!(error.message().contains(message), "{set}: {error}");
    }
}

#[test]
fn without_sets_the_rule_reads_nothing_and_says_nothing() {
    let fixture = tree(&[("themes/a/x.ts", ""), ("themes/b/y.ts", "")]);
    for options in ["{}", r#"{"sets": []}"#] {
        assert_eq!(
            fixture.check(RULE, options).expect("runs"),
            Vec::<Finding>::new()
        );
    }
    assert_eq!(fixture.reads(), 0);
}
