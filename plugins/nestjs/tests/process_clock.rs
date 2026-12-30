//! `nestjs/process-clock` against synthetic clock owners, nested roots and reads of the process
//! clock.

mod support;

use support::{Row, check, check_unconfigured, error, row, rows, run_from};

const RULE: &str = "process-clock";
const OPTIONS_FILE: &str = "gate/options/nestjs/process-clock.json";

const OPTIONS: &str = r#"{
  "owner-classes": ["DATABASE_TIME", "SCHEDULER"],
  "owners": [
    { "root": "src/infrastructure/clock/", "classes": ["DATABASE_TIME"], "decision": "D-0001" },
    { "root": "src/infrastructure/clock/scheduler/", "classes": ["SCHEDULER"], "decision": "D-0002" }
  ]
}"#;

const CLOCK: (&str, &str) = (
    "src/infrastructure/clock/clock.ts",
    "export const now = () => new Date();\n\
     export const milliseconds = () => Date.now();\n",
);
const TICK: (&str, &str) = (
    "src/infrastructure/clock/scheduler/tick.ts",
    "export const tick = () => globalThis.Date.now();\n",
);
const SERVICE: (&str, &str) = (
    "src/modules/user/user.service.ts",
    "import { now } from \"../../infrastructure/clock/clock\";\n\
     export class UserService { stamp() { return now(); } }\n",
);

fn clean() -> Vec<(&'static str, &'static str)> {
    vec![CLOCK, TICK, SERVICE]
}

fn unowned(path: &str, line: u32, form: &str) -> Row {
    row(
        "unowned-read",
        path,
        Some(line),
        &format!(
            "{path} reads the process clock through {form}, but lies under no clock owner of the \
             nestjs/process-clock policy; take the time from its owner, or register its root \
             with a class and an accepted decision"
        ),
    )
}

fn unused(path: &str, line: Option<u32>, root: &str) -> Row {
    row(
        "unused-owner",
        path,
        line,
        &format!(
            "the clock owner {root} owns no tracked source file that reads the process clock; \
             remove it"
        ),
    )
}

#[test]
fn reads_below_their_owners_pass() {
    assert_eq!(check(RULE, OPTIONS, &clean()), []);
}

#[test]
fn every_read_below_no_owner_is_reported_at_the_read() {
    let audit = "src/modules/user/audit.ts";
    let mut files = clean();
    files.push((
        audit,
        "export const a = () => Date.now();\n\
         export const b = () => new Date();\n\
         export const c = () => Date();\n\
         export const d = (value: string) => Date(value);\n\
         export const e = Date.now;\n\
         export const f = () => globalThis[\"Date\"][\"now\"]();\n\
         export const g = () => new globalThis.Date;\n\
         export const h = () => (Date as DateConstructor).now();\n\
         export const i = () => Date.now?.();\n\
         export const j = () => [1].map(Date.now);\n",
    ));

    assert_eq!(
        check(RULE, OPTIONS, &files),
        [
            unowned(audit, 1, "Date.now"),
            unowned(audit, 2, "new Date()"),
            unowned(audit, 3, "Date()"),
            unowned(audit, 4, "Date()"),
            unowned(audit, 5, "Date.now"),
            unowned(audit, 6, "Date.now"),
            unowned(audit, 7, "new Date()"),
            unowned(audit, 8, "Date.now"),
            unowned(audit, 9, "Date.now"),
            unowned(audit, 10, "Date.now"),
        ]
    );

    // Each read has its own key, the form and its count in the file, so one exception or
    // baseline entry covers one read.
    let found = support::run(RULE, OPTIONS, "{}", &files).expect("the rule runs");
    let keys: Vec<Option<&str>> = found.iter().map(|finding| finding.key.as_deref()).collect();
    assert_eq!(
        keys,
        [
            Some("Date.now#1"),
            Some("new Date()#1"),
            Some("Date()#1"),
            Some("Date()#2"),
            Some("Date.now#2"),
            Some("Date.now#3"),
            Some("new Date()#2"),
            Some("Date.now#4"),
            Some("Date.now#5"),
            Some("Date.now#6"),
        ]
    );
}

#[test]
fn a_shadowed_date_a_date_from_a_value_and_other_members_are_no_reads() {
    let mut files = clean();
    files.extend([
        (
            "src/modules/user/local.ts",
            "class Date { static now() { return 0; } }\n\
             export const a = () => Date.now() + new Date().valueOf() + Date();\n",
        ),
        (
            "src/modules/user/imported.ts",
            "import { Date } from \"./date\";\n\
             export const a = () => Date.now() + new Date().valueOf();\n",
        ),
        (
            "src/modules/user/parameter.ts",
            "export const a = (Date: DateConstructor) => Date.now() + new Date().valueOf();\n",
        ),
        (
            "src/modules/user/bindings.ts",
            "export const a = (values: DateConstructor[]) => { const [Date] = values; return Date.now(); };\n\
             export const b = () => { try { return 0; } catch (Date) { return Date.now(); } };\n",
        ),
        (
            "src/modules/user/global_this.ts",
            "const globalThis = { Date: { now: () => 0 } };\n\
             export const a = () => globalThis.Date.now();\n",
        ),
        (
            "src/modules/user/values.ts",
            "export const a = (value: string) => new Date(value);\n\
             export const b = new Date(0);\n\
             export const c = Date.parse(\"2026-01-01\");\n\
             export const d = Date.UTC(2026, 0, 1);\n\
             export let e: Date | undefined;\n\
             export type Now = typeof Date.now;\n\
             export const f = (clock: { now(): number }) => clock.now();\n\
             export class G { Date = { now: () => 0 }; h() { return this.Date.now(); } }\n\
             export const i = globalThis.Date.UTC(2026, 0, 1);\n",
        ),
    ]);

    assert_eq!(check(RULE, OPTIONS, &files), []);
}

#[test]
fn a_binding_in_one_scope_shadows_no_other() {
    let path = "src/modules/user/sibling.ts";
    let mut files = clean();
    files.push((
        path,
        "function f(Date: DateConstructor) { return Date.now(); }\n\
         export const g = () => Date.now() + f(Date);\n",
    ));

    assert_eq!(check(RULE, OPTIONS, &files), [unowned(path, 2, "Date.now")]);
}

#[test]
fn writes_deletes_and_typeof_of_date_now_count_as_reads() {
    let path = "src/modules/user/stub.ts";
    let mut files = clean();
    files.push((
        path,
        "Date.now = () => 0;\n\
         delete (Date as { now?: unknown }).now;\n\
         export const a = typeof Date.now === \"function\";\n",
    ));

    assert_eq!(
        check(RULE, OPTIONS, &files),
        [
            unowned(path, 1, "Date.now"),
            unowned(path, 2, "Date.now"),
            unowned(path, 3, "Date.now"),
        ]
    );
}

#[test]
fn test_files_are_exempt_by_default_and_exempt_takes_any_globs() {
    let text = "export const stamp = () => Date.now();\n";
    let spec = "src/modules/user/user.service.spec.ts";
    let unit = "src/modules/user/user.test.ts";
    let fixture = "src/modules/user/fixtures/clock.ts";
    let mut files = clean();
    files.extend([(spec, text), (unit, text)]);

    assert_eq!(check(RULE, OPTIONS, &files), []);

    let everything = OPTIONS.replacen('{', "{ \"exempt\": [],", 1);
    assert_eq!(
        check(RULE, &everything, &files),
        [unowned(spec, 1, "Date.now"), unowned(unit, 1, "Date.now")]
    );

    files.push((fixture, text));
    let custom = OPTIONS.replacen('{', "{ \"exempt\": [\"src/**/fixtures/*.ts\"],", 1);
    assert_eq!(
        check(RULE, &custom, &files),
        [unowned(spec, 1, "Date.now"), unowned(unit, 1, "Date.now")]
    );
}

#[test]
fn listed_reads_count_only_when_listed() {
    let metrics = "src/modules/user/metrics.ts";
    let mut files = clean();
    files.push((
        metrics,
        "export const a = () => performance.now();\n\
         export const b = () => Temporal.Now.instant();\n\
         export const c = () => globalThis.performance[\"now\"]();\n\
         export const d = () => Temporal.Now;\n\
         export const e = (performance: { now(): number }) => performance.now();\n\
         export const f = () => performance.mark(\"x\");\n",
    ));
    let listed = OPTIONS.replacen(
        '{',
        "{ \"reads\": [\"performance.now\", \"Temporal.Now.*\"],",
        1,
    );

    assert_eq!(check(RULE, OPTIONS, &files), []);
    assert_eq!(
        check(RULE, &listed, &files),
        [
            unowned(metrics, 1, "performance.now"),
            unowned(metrics, 2, "Temporal.Now.instant"),
            unowned(metrics, 3, "performance.now"),
        ]
    );
}

#[test]
fn owners_that_own_no_read_are_reported_at_their_line() {
    // The scheduler's read belongs to the deeper root, so the outer owner owns none.
    let files = vec![TICK, SERVICE, (OPTIONS_FILE, OPTIONS)];
    let found =
        rows(&run_from(RULE, OPTIONS, Some(OPTIONS_FILE), "{}", &files).expect("the rule runs"));
    assert_eq!(
        found,
        [unused(OPTIONS_FILE, Some(4), "src/infrastructure/clock/")]
    );

    let files = vec![CLOCK, SERVICE, (OPTIONS_FILE, OPTIONS)];
    let found =
        rows(&run_from(RULE, OPTIONS, Some(OPTIONS_FILE), "{}", &files).expect("the rule runs"));
    assert_eq!(
        found,
        [unused(
            OPTIONS_FILE,
            Some(5),
            "src/infrastructure/clock/scheduler/"
        )]
    );

    assert_eq!(
        check(RULE, OPTIONS, &[SERVICE]),
        [
            unused("gate.toml", None, "src/infrastructure/clock/"),
            unused("gate.toml", None, "src/infrastructure/clock/scheduler/"),
        ]
    );

    assert_eq!(
        check_unconfigured(RULE, OPTIONS, &[SERVICE]),
        [
            unused("", None, "src/infrastructure/clock/"),
            unused("", None, "src/infrastructure/clock/scheduler/"),
        ]
    );
}

#[test]
fn a_class_outside_the_closed_set_is_reported_and_the_owner_still_owns() {
    let options = OPTIONS.replace("[\"SCHEDULER\"]", "[\"SCHEDULER\", \"BILLING\"]");
    let message = "the clock owner src/infrastructure/clock/scheduler/ names the class BILLING, \
                   which is not one of `owner-classes` (DATABASE_TIME, SCHEDULER)";

    assert_eq!(
        check(RULE, &options, &clean()),
        [row("unknown-class", "gate.toml", None, message)]
    );
    assert_eq!(
        check_unconfigured(RULE, &options, &clean()),
        [row("unknown-class", "", None, message)]
    );

    let mut files = clean();
    files.push((OPTIONS_FILE, options.as_str()));
    let found =
        rows(&run_from(RULE, &options, Some(OPTIONS_FILE), "{}", &files).expect("the rule runs"));
    assert_eq!(
        found,
        [row("unknown-class", OPTIONS_FILE, Some(5), message)]
    );
}

#[test]
fn malformed_options_and_unaccepted_decisions_stop_the_run() {
    let index = "| `D-0001` | accepted | Clock | `d1.md` |\n\
                 | `D-0002` | proposed | Scheduler | `d2.md` |\n";
    let with_index = OPTIONS.replacen('{', "{ \"decisions\": \"docs/decisions.md\",", 1);
    let mut files = clean();
    files.push(("docs/decisions.md", index));
    let failure = |options: &str, files: &[(&str, &str)], expected: &str| {
        let message = error(RULE, options, files);
        assert!(message.contains(expected), "{message}");
    };

    failure(&with_index, &files, "D-0002 is not an accepted decision");
    let accepted = index.replace("proposed", "accepted");
    let mut accepted_files = clean();
    accepted_files.push(("docs/decisions.md", accepted.as_str()));
    assert_eq!(check(RULE, &with_index, &accepted_files), []);
    failure(
        &with_index.replace("docs/decisions.md", "docs/missing.md"),
        &files,
        "the decision index docs/missing.md is not tracked",
    );
    failure(
        &OPTIONS.replace("src/infrastructure/clock/scheduler/", "lib/scheduler/"),
        &clean(),
        "the root \"lib/scheduler/\" is not a unique src/ directory ending with a slash",
    );
    failure(
        &OPTIONS.replace(
            "src/infrastructure/clock/scheduler/",
            "src/infrastructure/clock/",
        ),
        &clean(),
        "the root \"src/infrastructure/clock/\" is not a unique src/ directory",
    );
    failure(
        &OPTIONS.replace(
            "\"src/infrastructure/clock/scheduler/\"",
            "\"src/infrastructure/clock/scheduler\"",
        ),
        &clean(),
        "the root \"src/infrastructure/clock/scheduler\" is not a unique src/ directory ending with \
         a slash",
    );
    failure(
        &OPTIONS.replace("[\"SCHEDULER\"]", "[]"),
        &clean(),
        "names the classes []; give each class once, at least one",
    );
    failure(
        &OPTIONS.replace("[\"SCHEDULER\"]", "[\"SCHEDULER\", \"SCHEDULER\"]"),
        &clean(),
        "give each class once, at least one",
    );
    failure(
        &OPTIONS.replace("\"SCHEDULER\"]", "\"\"]"),
        &clean(),
        "`owner-classes` must list each class once, none empty",
    );
    for (read, problem) in [
        ("performance..now", "is no dotted path of a global"),
        ("*", "is no dotted path of a global"),
        ("Temporal.*.instant", "is no dotted path of a global"),
        ("performance.now()", "is no dotted path of a global"),
        ("Date.now", "names Date, whose reads are built in"),
        ("globalThis.performance.now", "starts with globalThis"),
    ] {
        failure(
            &OPTIONS.replacen('{', &format!("{{ \"reads\": [\"{read}\"],"), 1),
            &clean(),
            &format!("the read {read:?} {problem}"),
        );
    }
    failure(
        &OPTIONS.replacen(
            '{',
            "{ \"reads\": [\"performance.now\", \"performance.now\"],",
            1,
        ),
        &clean(),
        "the read \"performance.now\" is listed twice",
    );
    failure(
        r#"{ "owner-classes": ["A"] }"#,
        &[],
        "missing field `owners`",
    );
    failure(
        &OPTIONS.replacen('{', "{ \"clock-label\": \"x\",", 1),
        &clean(),
        "unknown field `clock-label`",
    );
}

#[test]
fn empty_repeated_and_invalid_exempt_globs_stop_the_run() {
    for (exempt, expected) in [
        (r#"[""]"#, "`exempt` must list each glob once, none empty"),
        (
            r#"["**/*.spec.ts", "**/*.spec.ts"]"#,
            "`exempt` must list each glob once, none empty",
        ),
        (r#"["src/[x"]"#, "the exempt glob \"src/[x\" is not valid"),
    ] {
        let options = OPTIONS.replacen('{', &format!("{{ \"exempt\": {exempt},"), 1);
        let message = error(RULE, &options, &clean());
        assert!(message.contains(expected), "{message}");
    }
}

#[test]
fn the_walk_skips_the_typescript_skip_folders() {
    let text = "export const stamp = () => Date.now();\n";
    let generated = "src/modules/generated/user/stamp.ts";
    let vendored = "src/node_modules/pkg/index.ts";
    let mut files = clean();
    files.extend([(generated, text), (vendored, text)]);
    let paths = |languages: &str| support::paths_with(RULE, OPTIONS, "{}", languages, &files);

    assert_eq!(paths("{}"), [generated]);
    assert_eq!(paths(support::SKIP_GENERATED), [vendored]);
}
