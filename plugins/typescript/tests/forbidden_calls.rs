//! `typescript/forbidden-calls` run natively through the SDK against synthetic trees: every form of
//! a call and of a read without one, what is neither, receivers and their names, files inside and
//! outside the paths, overlapping entries, unused globs, and the option errors.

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

/// What a run gets beside its files and options.
#[derive(Default)]
struct Setup {
    changed: Option<Vec<String>>,
    languages: Option<&'static str>,
    config_file: Option<&'static str>,
    options_file: Option<&'static str>,
}

fn check_in(files: &[(&str, &str)], options: &str, setup: Setup) -> gate_sdk::Result<Vec<Finding>> {
    let fixture = Fixture {
        files: files
            .iter()
            .map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()))
            .collect(),
        changed: setup.changed,
    };
    let request = CheckRequest {
        project: String::new(),
        rules: vec![RuleRun {
            name: "forbidden-calls".to_owned(),
            options: options.to_owned(),
            options_file: setup.options_file.map(str::to_owned),
            exceptions: Vec::new(),
        }],
        plugin_options: "{}".to_owned(),
        languages: setup.languages.unwrap_or("{}").to_owned(),
        norms: Vec::new(),
        rule_decisions: Vec::new(),
        config_file: setup.config_file.unwrap_or("gate.toml").to_owned(),
    };
    gate_sdk::check(&typescript::PLUGIN, &fixture, &request)
}

fn check(files: &[(&str, &str)], options: &str) -> Vec<Finding> {
    check_in(files, options, Setup::default()).expect("runs")
}

/// `query` on any receiver below `src/reports`.
const ANY: &str =
    r#"{"calls":[{"paths":["src/reports/**"],"members":["query"],"help":"use the sql tag"}]}"#;

/// `query` on three receivers below `src/reports`.
const NAMED: &str = r#"{"calls":[{"paths":["src/reports/**"],"members":["query"],"receivers":["dataSource","manager","queryRunner"],"help":"use the sql tag"}]}"#;

const FILE: &str = "src/reports/store.ts";

/// Each finding of `source`, in a file the options cover, as `aspect line name`, where the name is
/// the target without its path.
fn found(source: &str, options: &str) -> Vec<String> {
    found_in(FILE, source, options)
}

/// [`found`] with the source at `path`.
fn found_in(path: &str, source: &str, options: &str) -> Vec<String> {
    check(&[(path, source)], options)
        .iter()
        .map(|finding| {
            let Some(Location::File(file)) = &finding.location else {
                panic!("a finding names its file: {finding:?}");
            };
            let target = finding.target.as_deref().expect("a target");
            format!(
                "{} {} {}",
                finding.aspect,
                file.span.as_ref().map_or(0, |span| span.line),
                target
                    .strip_prefix(path)
                    .and_then(|name| name.strip_prefix(':'))
                    .unwrap_or(target)
            )
        })
        .collect()
}

/// Asserts that `source`, at `path`, gives no finding of its own. A file that does not parse gives
/// none either, so `control`, a call of `name` that is reported, stands on a line below it.
fn assert_passes(path: &str, source: &str, options: &str, (control, name): (&str, &str)) {
    let line = source.lines().count() + 1;
    assert_eq!(
        found_in(path, &format!("{source}\n{control}\n"), options),
        [format!("call {line} {name}")],
        "{source}"
    );
}

#[test]
fn every_form_of_a_call_is_a_call() {
    for source in [
        "x.query('SELECT 1');",
        "x['query']('SELECT 1');",
        "x[`query`]('SELECT 1');",
        "x[('query' as const)]('SELECT 1');",
        "x?.query('SELECT 1');",
        "x.query?.('SELECT 1');",
        "x?.['query']?.('SELECT 1');",
        "x.query!('SELECT 1');",
        "x?.query!('SELECT 1');",
        "(x.query)('SELECT 1');",
        "(x.query as Run)('SELECT 1');",
        "x.query<Row>('SELECT 1');",
        "(x.query<Row>)('SELECT 1');",
        "x.query.call(x, 'SELECT 1');",
        "x.query.apply(x, ['SELECT 1']);",
        "const run = x.query.bind(x);",
        "x.query['call'](x, 'SELECT 1');",
        "x?.query?.call(x, 'SELECT 1');",
        "x.query.call.call(x.other, x, 'SELECT 1');",
        "new x.query('SELECT 1');",
        "x.query`SELECT 1`;",
        "await x.query('SELECT 1');",
        "class A { @x.query run() {} }",
        "class A { @(x.query) run() {} }",
        "@x.query class A {}",
        "class A { @x.query('SELECT 1') run() {} }",
    ] {
        assert_eq!(found(source, ANY), ["call 1 x.query"], "{source}");
    }
}

#[test]
fn a_read_without_a_call_is_a_reference() {
    for source in [
        "const run = x.query;",
        "const run = x['query'];",
        "const run = x?.query;",
        "const run = x.query as Run;",
        "const run = x.query<Row>;",
        "execute(x.query);",
        "Reflect.apply(x.query, x, ['SELECT 1']);",
        "(0, x.query)('SELECT 1');",
        "const run = x.query.bind;",
        "const run = rows[x.query];",
        "const { query } = x;",
        "const { query: run } = x;",
        "const { 'query': run } = x;",
        "const { ['query']: run } = x;",
        "const { [('query' as const)]: run } = x;",
        "const { query = other } = x;",
        "const { query: run = other } = x;",
        "({ query } = x);",
        "({ query: run } = x);",
        "({ query = other } = x);",
        "({ query: run = other } = x);",
        "({ query: target.run } = x);",
        "({ [('query' as const)]: run } = x);",
        "import run = x.query;",
        "export import run = x.query;",
    ] {
        assert_eq!(found(source, ANY), ["reference 1 x.query"], "{source}");
    }
}

#[test]
fn a_jsx_tag_reads_the_member_once() {
    let path = "src/reports/view.tsx";
    for (source, name) in [
        ("const view = <x.query />;", "x"),
        ("const view = <x.query>text</x.query>;", "x"),
        ("const view = <source.x.query />;", "x"),
        ("class A { view() { return <this.query />; } }", "this"),
        ("const view = <Table run={x.query} />;", "x"),
    ] {
        assert_eq!(
            found_in(path, source, ANY),
            [format!("reference 1 {name}.query")],
            "{source}"
        );
    }
    for source in [
        "const view = <query />;",
        "const view = <x.query.Page />;",
        "const view = <Table query={rows} />;",
    ] {
        assert_passes(path, source, ANY, ("x.query();", "x.query"));
    }
}

#[test]
fn what_neither_calls_nor_reads_the_member_passes() {
    for source in [
        // Another member, a bare function, and a safe tag.
        "x.sql`SELECT ${value}`;",
        "x.queryAll('SELECT 1');",
        "query('SELECT 1');",
        // Writes and a delete.
        "x.query = stub;",
        "(x.query as Run) = stub;",
        "x['query'] = stub;",
        "x.query ||= stub;",
        "delete x.query;",
        "x.query++;",
        "[x.query] = stubs;",
        "[x.query = other] = stubs;",
        "[...x.query] = stubs;",
        "({ run: x.query } = stubs);",
        "for (x.query of stubs) {}",
        "for (x.query in stubs) {}",
        // Types.
        "type Run = typeof x.query;",
        "interface Run extends x.query {}",
        "type Run = x.query;",
        // An import of a member read further, and of a module with the name.
        "import page = x.query.page;",
        "import store = require('x.query');",
        // Data read further.
        "request.query.page;",
        "request.query['page'];",
        "request.query[key];",
        "request.query.page.trim();",
        "const { query: { page } } = request;",
        "const { query: [page] } = request;",
        "const { query: { page } = {} } = request;",
        "({ query: { page } } = request);",
        "({ query: { page } = {} } = request);",
        // Declarations of the name, comments and strings.
        "const options = { query: 'SELECT 1' };",
        "class Store { query() {} }",
        "// x.query('SELECT 1')\nconst text = \"x.query('SELECT 1')\";",
        // What a name match cannot see: a key that is not a literal, and a private member.
        "x[name]('SELECT 1');",
        "const { [name]: run } = x;",
        "class Store { #query() {} run() { this.#query(); } }",
    ] {
        assert_passes(FILE, source, ANY, ("x.query();", "x.query"));
    }
}

#[test]
fn a_detached_call_is_reported_where_the_member_is_read() {
    assert_eq!(
        found("const run = x.query;\nrun('SELECT 1');\n", ANY),
        ["reference 1 x.query"]
    );
}

#[test]
fn the_receiver_is_the_last_name_before_the_member() {
    for (source, name) in [
        ("dataSource.query();", "dataSource"),
        ("this.dataSource.query();", "dataSource"),
        (
            "class A { #dataSource; run() { this.#dataSource.query(); } }",
            "dataSource",
        ),
        ("this?.dataSource?.query();", "dataSource"),
        ("this.dataSource!.query();", "dataSource"),
        ("(dataSource as Source).query();", "dataSource"),
        ("(<Source>dataSource).query();", "dataSource"),
        ("(dataSource satisfies Source).query();", "dataSource"),
        ("(await dataSource).query();", "dataSource"),
        ("(this?.dataSource)!.query();", "dataSource"),
        ("source.manager.query();", "manager"),
        ("source['manager'].query();", "manager"),
        ("(source?.['manager']).query();", "manager"),
        ("source.createQueryRunner().query();", "createQueryRunner"),
        (
            "(await source?.createQueryRunner()).query();",
            "createQueryRunner",
        ),
        ("new orm.DataSource(options).query();", "DataSource"),
        ("class A { run() { this.query(); } }", "this"),
        ("class A extends B { run() { super.query(); } }", "super"),
    ] {
        assert_eq!(
            found(source, ANY),
            [format!("call 1 {name}.query")],
            "{source}"
        );
    }
    for (source, name) in [
        ("const { query } = this.dataSource;", "dataSource."),
        ("const { manager: { query } } = source;", "manager."),
        ("const { manager: { query } = {} } = source;", "manager."),
        (
            "const { [('manager' as const)]: { query } } = source;",
            "manager.",
        ),
        ("import run = source.manager.query;", "manager."),
        ("({ manager: { query } } = source);", "manager."),
        ("({ manager: { query } = {} } = source);", "manager."),
        ("function run({ query }) {}", ""),
        ("const run = ({ query } = dataSource) => 1;", ""),
        ("for (const { query } of sources) {}", ""),
    ] {
        assert_eq!(
            found(source, ANY),
            [format!("reference 1 {name}query")],
            "{source}"
        );
    }
}

#[test]
fn receivers_narrow_the_entry_and_an_unnamed_receiver_needs_none() {
    assert_eq!(
        found(
            "dataSource.query();\nthis.manager.query();\nrequest.query();\nconst { query } = queryRunner;\nconst filter = request.query;\n",
            NAMED
        ),
        [
            "call 1 dataSource.query",
            "call 2 manager.query",
            "reference 4 queryRunner.query"
        ]
    );
    // The name is compared exactly.
    let control = ("manager.query();", "manager.query");
    assert_passes(
        FILE,
        "datasource.query();\nreadDataSource.query();",
        NAMED,
        control,
    );
    for source in [
        "runners[index].query();",
        "(first ?? second).query();",
        "runners[0].query();",
    ] {
        assert_eq!(found(source, ANY), ["call 1 query"], "{source}");
        assert_passes(FILE, source, NAMED, control);
    }
}

#[test]
fn a_finding_carries_its_message_key_target_and_the_entry_s_help() {
    let findings = check(
        &[(
            FILE,
            "dataSource.query('a');\ndataSource\n  .query('b');\nexecute(dataSource.query);\nrunners[0].query('c');\n",
        )],
        ANY,
    );
    let seen: Vec<_> = findings
        .iter()
        .map(|finding| {
            let Some(Location::File(file)) = &finding.location else {
                panic!("a finding names its file: {finding:?}");
            };
            (
                file.path.as_str(),
                file.span.as_ref().map_or(0, |span| span.line),
                finding.aspect.as_str(),
                finding.target.as_deref().expect("a target"),
                finding.key.as_deref().expect("a key"),
                finding.message.as_str(),
                finding.help.as_deref().expect("a help"),
            )
        })
        .collect();
    let target = "src/reports/store.ts:dataSource.query";
    let call = "src/reports/store.ts calls dataSource.query, which is forbidden in src/reports/**";
    let help = "use the sql tag";
    assert_eq!(
        seen,
        [
            (FILE, 1, "call", target, "dataSource.query#1", call, help),
            (FILE, 3, "call", target, "dataSource.query#2", call, help),
            (
                FILE,
                4,
                "reference",
                target,
                "dataSource.query#1",
                "src/reports/store.ts reads dataSource.query without calling it, and its call is forbidden in src/reports/**",
                help
            ),
            (
                FILE,
                5,
                "call",
                "src/reports/store.ts:query",
                "query#1",
                "src/reports/store.ts calls query, which is forbidden in src/reports/**",
                help
            ),
        ]
    );
}

/// The path of each finding.
fn paths(findings: &[Finding]) -> Vec<&str> {
    findings
        .iter()
        .map(|finding| {
            let Some(Location::File(file)) = &finding.location else {
                panic!("a finding names its file: {finding:?}");
            };
            file.path.as_str()
        })
        .collect()
}

#[test]
fn every_source_file_below_the_paths_is_read_and_no_other() {
    let call = "x.query('SELECT 1');\n";
    let files = [
        ("src/other/a.ts", call),
        ("src/reports.ts", call),
        ("src/reports/a.ts", call),
        ("src/reports/b.tsx", call),
        ("src/reports/c.mts", call),
        ("src/reports/d.cts", call),
        ("src/reports/deep/e.js", call),
        ("src/reports/f.jsx", call),
        ("src/reports/g.mjs", call),
        ("src/reports/h.cjs", call),
        ("src/reports/notes.md", call),
        // A file that does not parse is `typescript/parse`'s.
        ("src/reports/broken.ts", "x.query('SELECT 1'); const = ;"),
        ("src/reports/node_modules/i.ts", call),
    ];
    assert_eq!(
        paths(&check(&files, ANY)),
        [
            "src/reports/a.ts",
            "src/reports/b.tsx",
            "src/reports/c.mts",
            "src/reports/d.cts",
            "src/reports/deep/e.js",
            "src/reports/f.jsx",
            "src/reports/g.mjs",
            "src/reports/h.cjs",
        ]
    );
    // `*` does not cross a slash.
    let shallow = r#"{"calls":[{"paths":["src/reports/*.js", "src/*/e.js", "src/*/deep/*.js"],"members":["query"],"help":"h"}]}"#;
    let findings = check(&files, shallow);
    assert_eq!(
        findings
            .iter()
            .map(|finding| (
                finding.aspect.as_str(),
                finding.target.as_deref().expect("a target")
            ))
            .collect::<Vec<_>>(),
        [
            ("unused-path", "src/reports/*.js"),
            ("unused-path", "src/*/e.js"),
            ("call", "src/reports/deep/e.js:x.query"),
        ]
    );
}

#[test]
fn a_file_granted_from_outside_the_project_is_not_judged() {
    let call = "x.query('SELECT 1');\n";
    let files = [("../shared/a.ts", call), ("src/a.ts", call)];
    let options =
        r#"{"calls":[{"paths":["**/*.ts","../shared/**"],"members":["query"],"help":"h"}]}"#;
    assert_eq!(
        check(&files, options)
            .iter()
            .map(|finding| finding.target.as_deref().expect("a target"))
            .collect::<Vec<_>>(),
        ["../shared/**", "src/a.ts:x.query"]
    );
}

#[test]
fn a_glob_whose_only_file_does_not_parse_is_used() {
    let broken = "x.query('SELECT 1'); const = ;";
    assert_eq!(check(&[(FILE, broken)], ANY), []);
}

#[test]
fn the_first_entry_that_matches_a_call_reports_it() {
    let narrow = r#"{"paths":["src/reports/store.ts"],"members":["query"],"receivers":["dataSource"],"help":"narrow"}"#;
    let wide = r#"{"paths":["src/**"],"members":["query","execute"],"help":"wide"}"#;
    let source = [(
        FILE,
        "dataSource.query('a');\nother.query('b');\ndataSource.execute('c');\n",
    )];
    let helps = |options: String| -> Vec<String> {
        check(&source, &options)
            .iter()
            .map(|finding| {
                format!(
                    "{} {}",
                    finding.key.as_deref().expect("a key"),
                    finding.help.as_deref().expect("a help")
                )
            })
            .collect()
    };
    assert_eq!(
        helps(format!(r#"{{"calls":[{narrow},{wide}]}}"#)),
        [
            "dataSource.query#1 narrow",
            "other.query#1 wide",
            "dataSource.execute#1 wide"
        ]
    );
    assert_eq!(
        helps(format!(r#"{{"calls":[{wide},{narrow}]}}"#)),
        [
            "dataSource.query#1 wide",
            "other.query#1 wide",
            "dataSource.execute#1 wide"
        ]
    );
}

#[test]
fn a_glob_that_matches_no_source_file_is_unused() {
    let options = r#"{"calls":[
        {"paths":["src/reports/**","src/gone/**"],"members":["query"],"help":"h"},
        {"paths":["src/gone/**"],"members":["execute"],"help":"h"},
        {"paths":["docs/**"],"members":["query"],"help":"h"},
        {"paths":["src/reports/node_modules/**"],"members":["query"],"help":"h"}
    ]}"#;
    let files = [
        (FILE, "export {};\n"),
        ("docs/notes.md", "notes\n"),
        ("src/reports/node_modules/a.ts", "export {};\n"),
    ];
    for (options_file, location) in [
        (None, "gate.toml"),
        (Some("rules/calls.json"), "rules/calls.json"),
    ] {
        let findings = check_in(
            &files,
            options,
            Setup {
                options_file,
                ..Setup::default()
            },
        )
        .expect("runs");
        assert_eq!(paths(&findings), [location; 3]);
        assert_eq!(
            findings
                .iter()
                .map(|finding| {
                    assert_eq!(finding.aspect, "unused-path");
                    assert_eq!(finding.key, finding.target);
                    assert!(finding.help.is_some());
                    finding.message.as_str()
                })
                .collect::<Vec<_>>(),
            [
                "paths names src/gone/**, which matches no source file",
                "paths names docs/**, which matches no source file",
                "paths names src/reports/node_modules/**, which matches no source file",
            ]
        );
    }
}

#[test]
fn an_unused_glob_of_a_project_without_a_gate_toml_has_no_location() {
    let findings = check_in(
        &[],
        ANY,
        Setup {
            config_file: Some(""),
            ..Setup::default()
        },
    )
    .expect("runs");
    assert_eq!(
        findings
            .iter()
            .map(|finding| (finding.aspect.as_str(), finding.location.is_none()))
            .collect::<Vec<_>>(),
        [("unused-path", true)]
    );
}

#[test]
fn a_run_on_a_change_judges_a_glob_against_the_whole_tree() {
    let options =
        r#"{"calls":[{"paths":["src/reports/**","src/gone/**"],"members":["query"],"help":"h"}]}"#;
    let files = [
        (FILE, "x.query('SELECT 1');\n"),
        ("src/app.ts", "export {};\n"),
    ];
    for changed in [
        None,
        Some(Vec::new()),
        Some(vec!["src/app.ts".to_owned()]),
        Some(vec![FILE.to_owned()]),
    ] {
        let findings = check_in(
            &files,
            options,
            Setup {
                changed: changed.clone(),
                ..Setup::default()
            },
        )
        .expect("runs");
        assert_eq!(
            findings
                .iter()
                .filter(|finding| finding.aspect == "unused-path")
                .map(|finding| finding.target.as_deref().expect("a target"))
                .collect::<Vec<_>>(),
            ["src/gone/**"],
            "{changed:?}"
        );
    }
}

#[test]
fn skip_folders_leave_files_out_and_their_glob_unused() {
    let files = [(FILE, "x.query('SELECT 1');\n")];
    let findings = check_in(
        &files,
        ANY,
        Setup {
            languages: Some(r#"{"typescript":{"skip-folders":["src/reports"]}}"#),
            ..Setup::default()
        },
    )
    .expect("runs");
    assert_eq!(
        findings
            .iter()
            .map(|finding| finding.aspect.as_str())
            .collect::<Vec<_>>(),
        ["unused-path"]
    );
}

#[test]
fn a_mistake_in_the_options_stops_the_run() {
    let entry = |paths: &str, members: &str, receivers: &str, help: &str| {
        format!(
            r#"{{"calls":[{{"paths":{paths},"members":{members},"receivers":{receivers},"help":{help}}}]}}"#
        )
    };
    let (paths, members, help) = (r#"["src/**"]"#, r#"["query"]"#, r#""h""#);
    for (options, expected) in [
        ("{}".to_owned(), "calls"),
        (r#"{"calls":[]}"#.to_owned(), "calls lists nothing"),
        (
            r#"{"calls":[{"members":["query"],"help":"h"}]}"#.to_owned(),
            "paths",
        ),
        (
            r#"{"calls":[{"paths":["src/**"],"help":"h"}]}"#.to_owned(),
            "members",
        ),
        (
            r#"{"calls":[{"paths":["src/**"],"members":["query"]}]}"#.to_owned(),
            "help",
        ),
        (
            r#"{"calls":[{"paths":["src/**"],"members":["query"],"message":"m"}]}"#.to_owned(),
            "message",
        ),
        (
            entry("[]", members, "[]", help),
            "calls[0].paths lists nothing",
        ),
        (
            entry(paths, "[]", "[]", help),
            "calls[0].members lists nothing",
        ),
        (
            entry(paths, members, "[]", r#"" ""#),
            "calls[0].help is empty",
        ),
        (
            entry(r#"["src/["]"#, members, "[]", help),
            "calls[0].paths glob \"src/[\" is not valid",
        ),
        (
            entry(r#"[""]"#, members, "[]", help),
            "calls[0].paths holds an empty glob",
        ),
        (
            entry(r#"["src/**","src/**"]"#, members, "[]", help),
            "calls[0].paths holds the glob \"src/**\" twice",
        ),
        (
            entry(paths, r#"["db.query"]"#, "[]", help),
            "calls[0].members names \"db.query\", which is not an identifier",
        ),
        (
            entry(paths, r#"["query","query"]"#, "[]", help),
            "calls[0].members names \"query\" twice",
        ),
        (
            entry(paths, members, r#"["this.dataSource"]"#, help),
            "calls[0].receivers names \"this.dataSource\", which is not an identifier",
        ),
        (
            entry(paths, members, r#"[""]"#, help),
            "calls[0].receivers names \"\", which is not an identifier",
        ),
    ] {
        let error = check_in(&[(FILE, "")], &options, Setup::default())
            .expect_err(&options)
            .to_string();
        assert!(error.contains(expected), "{options}: {error}");
    }
}
