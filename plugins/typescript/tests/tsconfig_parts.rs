//! `typescript/tsconfig-parts` run natively through the SDK against synthetic trees: a clean split,
//! each aspect, what keeps the lists from being compared, a run on a change, and the option errors.
//! The lists themselves are tested beside their code, against the table in `tsconfig_parts/`.

use std::collections::BTreeMap;

use gate_sdk::{CheckRequest, Finding, GitHost, Host, Location, RuleRun, TreeHost};

/// A fixture tree: tracked paths and their text, no git, and the paths a run says changed.
struct Fixture {
    files: BTreeMap<String, Vec<u8>>,
    changed: Option<Vec<String>>,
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
        self.changed.clone()
    }
}

impl Host for Fixture {
    fn git(&self) -> Option<&dyn GitHost> {
        None
    }

    fn log(&self, _message: &str) {}
}

const OPTIONS: &str =
    r#"{"project":"test/tsconfig.json","parts":"test/tsconfig","shared":["src"]}"#;

/// A test project split into two parts, each with the whole source.
const SPLIT: &[(&str, &str)] = &[
    ("src/app.ts", ""),
    ("src/deep/store.ts", ""),
    ("test/e2e/b.ts", ""),
    ("test/unit/a.ts", ""),
    ("test/tsconfig.json", r#"{"include":["../src","."]}"#),
    (
        "test/tsconfig/rest.json",
        r#"{"extends":"../tsconfig.json","exclude":["../unit"]}"#,
    ),
    (
        "test/tsconfig/unit.json",
        r#"{"extends":"../tsconfig.json","include":["../../src","../unit"]}"#,
    ),
];

/// The findings for [`SPLIT`] with `edits`, each a path and its new text, or `None` to remove it.
fn run(
    edits: &[(&str, Option<&str>)],
    options: &str,
    options_file: Option<&str>,
    changed: Option<Vec<String>>,
) -> gate_sdk::Result<Vec<Finding>> {
    let mut files: BTreeMap<String, Vec<u8>> = SPLIT
        .iter()
        .map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()))
        .collect();
    for (path, text) in edits {
        match text {
            Some(text) => files.insert((*path).to_owned(), text.as_bytes().to_vec()),
            None => files.remove(*path),
        };
    }
    let request = CheckRequest {
        project: String::new(),
        rules: vec![RuleRun {
            name: "tsconfig-parts".to_owned(),
            options: options.to_owned(),
            options_file: options_file.map(str::to_owned),
            exceptions: Vec::new(),
        }],
        plugin_options: "{}".to_owned(),
        languages: "{}".to_owned(),
        norms: Vec::new(),
        rule_decisions: Vec::new(),
        config_file: "gate.toml".to_owned(),
    };
    gate_sdk::check(&typescript::PLUGIN, &Fixture { files, changed }, &request)
}

/// Each finding as `aspect path target key: message`.
fn found(edits: &[(&str, Option<&str>)], options: &str) -> Vec<String> {
    run(edits, options, None, None)
        .expect("runs")
        .iter()
        .map(|finding| {
            assert!(finding.help.is_some(), "{finding:?}");
            format!(
                "{} {} {} {}: {}",
                finding.aspect,
                finding
                    .location
                    .as_ref()
                    .and_then(Location::path)
                    .unwrap_or("-"),
                finding.target.as_deref().expect("a target"),
                finding.key.as_deref().expect("a key"),
                finding.message
            )
        })
        .collect()
}

#[test]
fn a_split_that_covers_each_file_once_passes() {
    let none: &[(&str, Option<&str>)] = &[];
    let edits: [&[(&str, Option<&str>)]; 4] = [
        none,
        // Only the folder's own files are parts.
        &[
            ("test/tsconfig/old/unit.json", Some("not JSON")),
            ("test/tsconfig/notes.md", Some("notes")),
        ],
        // The project named without its extension, and in a list.
        &[(
            "test/tsconfig/rest.json",
            Some(r#"{"extends":"../tsconfig","exclude":["../unit"]}"#),
        )],
        &[(
            "test/tsconfig/rest.json",
            Some(r#"{"extends":["./../tsconfig.json"],"exclude":["../unit"]}"#),
        )],
    ];
    for edits in edits {
        assert_eq!(found(edits, OPTIONS), Vec::<String>::new(), "{edits:?}");
    }
}

#[test]
fn a_part_holds_the_allowed_keys_and_extends_the_project() {
    let rest = "test/tsconfig/rest.json";
    let part = r#"{"extends":"../tsconfig.json","exclude":["../unit"],"compilerOptions":{},"references":[]}"#;
    assert_eq!(
        found(&[(rest, Some(part))], OPTIONS),
        [
            "part-keys test/tsconfig/rest.json test/tsconfig/rest.json:compilerOptions compilerOptions: test/tsconfig/rest.json holds the key compilerOptions; a part holds only extends, include, exclude",
            "part-keys test/tsconfig/rest.json test/tsconfig/rest.json:references references: test/tsconfig/rest.json holds the key references; a part holds only extends, include, exclude",
        ]
    );
    let allowing = r#"{"project":"test/tsconfig.json","parts":"test/tsconfig","shared":["src"],"allowed-keys":["exclude","include","compilerOptions","references"]}"#;
    assert_eq!(found(&[(rest, Some(part))], allowing), Vec::<String>::new());

    let base = ("test/base.json", Some(r#"{"extends":"./tsconfig.json"}"#));
    for (part, expected) in [
        (
            r#"{"include":["../../src","../e2e"]}"#,
            "test/tsconfig/rest.json extends nothing; a part extends the project test/tsconfig.json",
        ),
        (
            r#"{"extends":"../base.json","exclude":["../unit"]}"#,
            "test/tsconfig/rest.json extends \"../base.json\", not the project test/tsconfig.json alone",
        ),
        (
            r#"{"extends":["../base.json","../tsconfig.json"],"exclude":["../unit"]}"#,
            "test/tsconfig/rest.json extends \"../base.json\", \"../tsconfig.json\", not the project test/tsconfig.json alone",
        ),
    ] {
        assert_eq!(
            found(&[base, (rest, Some(part))], OPTIONS),
            [format!("part-extends {rest} {rest} extends: {expected}")]
        );
    }
}

#[test]
fn a_file_in_no_part_and_one_in_two_are_findings_of_the_file() {
    assert_eq!(
        found(
            &[
                ("test/new/c.ts", Some("")),
                ("test/new/d.ts", Some("")),
                (
                    "test/tsconfig/rest.json",
                    Some(r#"{"extends":"../tsconfig.json","exclude":["../unit","../new"]}"#),
                ),
            ],
            OPTIONS
        ),
        ["test/new/c.ts", "test/new/d.ts"].map(|file| format!(
            "uncovered {file} {file} {file}: {file} is in test/tsconfig.json and in no part of test/tsconfig, so no part checks it"
        ))
    );
    assert_eq!(
        found(
            &[(
                "test/tsconfig/rest.json",
                Some(r#"{"extends":"../tsconfig.json"}"#)
            )],
            OPTIONS
        ),
        [
            "covered-twice test/unit/a.ts test/unit/a.ts test/unit/a.ts: test/unit/a.ts is in 2 parts of test/tsconfig: rest.json, unit.json"
        ]
    );
    // Without `shared`, the source belongs in one part as every file does.
    let unshared = r#"{"project":"test/tsconfig.json","parts":"test/tsconfig"}"#;
    assert_eq!(
        found(&[], unshared),
        ["src/app.ts", "src/deep/store.ts"].map(|file| format!(
            "covered-twice {file} {file} {file}: {file} is in 2 parts of test/tsconfig: rest.json, unit.json"
        ))
    );
}

#[test]
fn a_part_with_files_outside_the_project_or_without_shared_ones_is_one_finding() {
    let unit = "test/tsconfig/unit.json";
    let wide =
        Some(r#"{"extends":"../tsconfig.json","include":["../../src","../unit","../../scripts"]}"#);
    let mut edits = vec![(unit, wide), ("scripts/a.ts", Some(""))];
    assert_eq!(
        found(&edits, OPTIONS),
        [format!(
            "outside-project {unit} {unit} outside-project: {unit} holds 1 file that test/tsconfig.json does not: scripts/a.ts"
        )]
    );
    // Five files are named, and the rest counted.
    edits.extend(
        [
            "scripts/b.ts",
            "scripts/c.ts",
            "scripts/d.ts",
            "scripts/e.ts",
        ]
        .map(|path| (path, Some(""))),
    );
    let named = "scripts/a.ts, scripts/b.ts, scripts/c.ts, scripts/d.ts, scripts/e.ts";
    assert_eq!(
        found(&edits, OPTIONS),
        [format!(
            "outside-project {unit} {unit} outside-project: {unit} holds 5 files that test/tsconfig.json does not: {named}"
        )]
    );
    edits.extend([("scripts/f.ts", Some("")), ("scripts/g.ts", Some(""))]);
    assert_eq!(
        found(&edits, OPTIONS),
        [format!(
            "outside-project {unit} {unit} outside-project: {unit} holds 7 files that test/tsconfig.json does not: {named} and 2 more"
        )]
    );

    let rest = "test/tsconfig/rest.json";
    // A shared file is missing in one part, and a shared file in no part is missing in each.
    let tests_only =
        Some(r#"{"extends":"../tsconfig.json","include":[".."],"exclude":["../unit"]}"#);
    assert_eq!(
        found(&[(rest, tests_only)], OPTIONS),
        [format!(
            "shared-missing {rest} {rest}:src src: {rest} lacks 2 files of test/tsconfig.json below src: src/app.ts, src/deep/store.ts"
        )]
    );
    assert_eq!(
        found(
            &[
                (rest, tests_only),
                (
                    unit,
                    Some(r#"{"extends":"../tsconfig.json","include":["../unit","../../src/*"]}"#)
                )
            ],
            OPTIONS
        ),
        [
            format!(
                "shared-missing {rest} {rest}:src src: {rest} lacks 2 files of test/tsconfig.json below src: src/app.ts, src/deep/store.ts"
            ),
            format!(
                "shared-missing {unit} {unit}:src src: {unit} lacks 1 file of test/tsconfig.json below src: src/deep/store.ts"
            )
        ]
    );
}

#[test]
fn a_list_that_is_not_known_is_reported_and_nothing_is_compared() {
    let project = "test/tsconfig.json";
    let rest = "test/tsconfig/rest.json";
    for (path, text, expected) in [
        (
            rest,
            r#"{"extends":"../tsconfig.json","include":["../e2e/**"]}"#,
            "include:../e2e/**: test/tsconfig/rest.json holds \"../e2e/**\" in include, which tsc refuses: a pattern cannot end in **",
        ),
        (
            rest,
            r#"{"extends":"../tsconfig.json","exclude":["../**/../unit"]}"#,
            "exclude:../**/../unit: test/tsconfig/rest.json holds \"../**/../unit\" in exclude, which tsc refuses: .. cannot follow **",
        ),
        (
            rest,
            r#"{"extends":"../tsconfig.json","include":["/srv/test"]}"#,
            "include:/srv/test: test/tsconfig/rest.json holds \"/srv/test\" in include, an absolute path, which the plugin never reads",
        ),
        (
            rest,
            r#"{"extends":"../tsconfig.json","include":["../gone"]}"#,
            "empty: test/tsconfig/rest.json names no tracked file",
        ),
        // The parts extend the project, whose fault is theirs too, and one finding.
        (
            project,
            r#"{"include":"../src"}"#,
            "include: test/tsconfig.json holds include, which is not a list of strings",
        ),
        (
            project,
            r#"{"include":["."],"files":["gone.ts"]}"#,
            "files:gone.ts: test/tsconfig.json holds \"gone.ts\" in files, which is not tracked",
        ),
        (
            project,
            r#"{"extends":"./tsconfig/rest.json"}"#,
            "extends:./tsconfig/rest.json: test/tsconfig.json extends \"./tsconfig/rest.json\", which leads back to a tsconfig that extends it",
        ),
        (
            project,
            r#"{"extends":"./gone"}"#,
            "extends:./gone: test/tsconfig.json extends \"./gone\", which is no file the plugin can read",
        ),
        (
            project,
            r##"{"extends":"#base"}"##,
            "extends:#base: test/tsconfig.json extends \"#base\", which the rule does not follow",
        ),
    ] {
        let found = found(&[(path, Some(text))], OPTIONS);
        assert!(
            found.contains(&format!("config {path} {path} {expected}")),
            "{text}: {found:?}"
        );
        assert!(
            found
                .iter()
                .all(|finding| finding.starts_with("config ") || finding.starts_with("part-")),
            "{text}: {found:?}"
        );
        if path == project && !text.contains("rest.json") {
            assert_eq!(found.len(), 1, "{text}: {found:?}");
        }
    }

    // What a part itself holds is still judged.
    let found = found(
        &[
            (project, Some("no JSON")),
            (rest, Some(r#"{"extends":"../tsconfig.json","files":[]}"#)),
        ],
        OPTIONS,
    );
    let [json, files] = found.as_slice() else {
        panic!("two findings: {found:?}");
    };
    assert!(
        json.starts_with("config test/tsconfig.json test/tsconfig.json json: test/tsconfig.json is no JSON object with comments: "),
        "{json}"
    );
    assert_eq!(
        files,
        "part-keys test/tsconfig/rest.json test/tsconfig/rest.json:files files: test/tsconfig/rest.json holds the key files; a part holds only extends, include, exclude"
    );
}

#[test]
fn a_project_or_a_folder_that_is_not_there_is_reported_where_the_options_are() {
    let options = r#"{"project":"tsconfig.gone.json","parts":"test/gone"}"#;
    for (file, location) in [
        (None, "gate.toml"),
        (Some("rules/parts.json"), "rules/parts.json"),
    ] {
        let findings = run(&[], options, file, None).expect("runs");
        assert_eq!(
            findings
                .iter()
                .map(|finding| (
                    finding.aspect.as_str(),
                    finding.location.as_ref().and_then(Location::path),
                    finding.target.as_deref(),
                    finding.message.as_str()
                ))
                .collect::<Vec<_>>(),
            [
                (
                    "config",
                    Some(location),
                    Some("tsconfig.gone.json"),
                    "project names tsconfig.gone.json, which is not tracked"
                ),
                (
                    "config",
                    Some(location),
                    Some("test/gone"),
                    "parts names test/gone, which holds no *.json file"
                ),
            ]
        );
    }
}

#[test]
fn a_project_that_is_not_there_is_one_finding_and_not_one_for_each_part() {
    assert_eq!(
        found(&[("test/tsconfig.json", None)], OPTIONS),
        [
            "config gate.toml test/tsconfig.json test/tsconfig.json: project names test/tsconfig.json, which is not tracked"
        ]
    );
}

#[test]
fn a_run_on_a_change_judges_the_whole_split() {
    let edits = [(
        "test/tsconfig/rest.json",
        Some(r#"{"extends":"../tsconfig.json"}"#),
    )];
    for changed in [
        None,
        Some(Vec::new()),
        Some(vec!["src/app.ts".to_owned()]),
        Some(vec!["test/unit/a.ts".to_owned()]),
    ] {
        let findings = run(&edits, OPTIONS, None, changed.clone()).expect("runs");
        assert_eq!(
            findings
                .iter()
                .map(|finding| finding.target.as_deref().expect("a target"))
                .collect::<Vec<_>>(),
            ["test/unit/a.ts"],
            "{changed:?}"
        );
    }
}

#[test]
fn a_mistake_in_the_options_stops_the_run() {
    for (options, expected) in [
        ("{}", "missing field `parts`"),
        (
            r#"{"parts":"test/tsconfig","part":"x"}"#,
            "unknown field `part`",
        ),
        (r#"{"parts":""}"#, "parts names \"\""),
        (r#"{"parts":"./parts"}"#, "parts names \"./parts\""),
        (r#"{"parts":"parts/"}"#, "parts names \"parts/\""),
        (r#"{"parts":"/parts"}"#, "parts names \"/parts\""),
        (r#"{"parts":"../parts"}"#, "parts names \"../parts\""),
        (
            r#"{"parts":"parts","project":"./tsconfig.json"}"#,
            "project names \"./tsconfig.json\"",
        ),
        (
            r#"{"parts":"parts","shared":["src/"]}"#,
            "shared names \"src/\"",
        ),
        (
            r#"{"parts":"parts","shared":["src","src"]}"#,
            "shared names \"src\" twice",
        ),
        (
            r#"{"parts":"parts","shared":["src/gen","src"]}"#,
            "shared names \"src/gen\", which lies below \"src\"",
        ),
        (
            r#"{"parts":"parts","project":"parts/all.json"}"#,
            "project names \"parts/all.json\", a file of the parts folder",
        ),
        (
            r#"{"parts":"parts","allowed-keys":["extends"]}"#,
            "allowed-keys names \"extends\"",
        ),
        (
            r#"{"parts":"parts","allowed-keys":[" "]}"#,
            "allowed-keys holds an empty name",
        ),
        (
            r#"{"parts":"parts","allowed-keys":["include","include"]}"#,
            "allowed-keys names \"include\" twice",
        ),
    ] {
        let error = run(&[], options, None, None)
            .expect_err(options)
            .to_string();
        assert!(error.contains(expected), "{options}: {error}");
    }
}
