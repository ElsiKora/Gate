//! `ledger/closed-blocks`: a fence or a comment that nothing closes is one finding per file, in every
//! file the shared options and the rule's own name.

use crate::{
    BLOCKERS, FOLLOW_UPS, Files, IMPLEMENTATION, PARITY, PLAN, Seen, VERIFICATION, error, findings,
    keys, ledger, seen, targets,
};

const RULE: &str = "closed-blocks";
const INDEX: &str = "docs/ledger/decision-index.md";
const FENCE: &str = "the code fence that opens here is never closed, so the rest of the file is code and no ledger rule reads it; close it with its marker on a line of its own, or, if this line was to close a fence, see why the one above did not open";
const NESTED: &str = "the code fence that opens here is not closed before its list item, block quote or footnote ends, so the rest of that block is code and no ledger rule reads it; indent the closing marker like the opening one, because further out it opens a fence of its own";
const COMMENT: &str = "the comment that opens here is never closed, so the rest of the file is a comment: Markdown does not show it, and the rules that ignore comments do not read it; close it with -->";
const MARK: &str = "the <!-- on this line is never closed, so the rules that ignore comments do not read the rest of the file, although Markdown shows it; close it with -->, or take it out";

fn check(options: &str, files: &Files) -> Vec<Seen> {
    findings(RULE, options, PARITY, files)
}

/// The paths with a finding.
fn paths(options: &str, files: &Files) -> Vec<String> {
    check(options, files)
        .into_iter()
        .map(|(_, path, _, _)| path)
        .collect()
}

#[test]
fn closed_fences_and_comments_pass() {
    let files = ledger()
        .with(
            "docs/ledger/notes.md",
            "# Notes\n\n```text\n- `F-TWO`: an example\n```\n\n<!-- a\nb -->\n\n- c\n  ~~~\n  d\n  ~~~\n",
        )
        .with("docs/ledger/last.md", "a\n\n```\nthe last line closes it\n```");
    assert_eq!(check("", &files), []);
}

#[test]
fn what_nothing_closes_is_reported_once_per_file_at_the_first_one() {
    for (text, aspect, line, message) in [
        ("# A\n\n```\nx\n\n- b\n", "fence", 3, FENCE),
        ("- a\n  ```\n  x\n- b\n", "fence", 2, NESTED),
        // The marker that was to close the first opens the second.
        ("- a\n\n  ```\n  x\n```\n\n- b\n", "fence", 3, NESTED),
        ("a\n\n<!-- b\n\n- c\n", "comment", 3, COMMENT),
        ("- a\n  ```\n  x\n- b\n\n<!-- c\n\nd\n", "fence", 2, NESTED),
    ] {
        let files = ledger().with("docs/ledger/notes.md", text);
        assert_eq!(
            check("", &files),
            [seen(aspect, "docs/ledger/notes.md", Some(line), message)],
            "{text}"
        );
    }
}

#[test]
fn a_comment_mark_in_a_line_is_reported_only_where_comments_are_ignored() {
    let text = "a <!-- b\n\nc\n";
    let files = ledger()
        .with("docs/adr/0001-one.md", text)
        .with("docs/ledger/decisions/one.md", text)
        .with(INDEX, text)
        .with("docs/ledger/notes.md", text)
        .with(FOLLOW_UPS, text)
        // ledger/decisions reads neither of them.
        .with("docs/adr/README.md", text)
        .with("docs/adr/0000-template.md", text)
        .with("docs/adr/decision-coverage.md", text);
    assert_eq!(
        check("", &files),
        [
            seen("comment", "docs/adr/0001-one.md", Some(1), MARK),
            seen("comment", "docs/adr/decision-coverage.md", Some(1), MARK),
            seen("comment", INDEX, Some(1), MARK),
            seen("comment", "docs/ledger/decisions/one.md", Some(1), MARK),
        ]
    );
}

#[test]
fn a_file_below_the_adr_directory_that_is_no_adr_is_read_with_its_comments() {
    let files = ledger()
        .with("docs/adr/README.md", "a\n\n```\nx\n")
        .with("docs/adr/0000-template.md", "<!-- a\n\nb\n");
    assert_eq!(
        check("", &files),
        [
            seen("comment", "docs/adr/0000-template.md", Some(1), COMMENT),
            seen("fence", "docs/adr/README.md", Some(3), FENCE),
        ]
    );
}

#[test]
fn the_adr_template_has_the_name_the_option_gives_it() {
    let text = "a <!-- b\n\nc\n";
    let files = ledger()
        .with("docs/adr/0000-form.md", text)
        .with("docs/adr/0000-template.md", text);
    assert_eq!(paths("", &files), ["docs/adr/0000-form.md"]);
    assert_eq!(
        paths(r#"{"adr-template":"0000-form.md"}"#, &files),
        ["docs/adr/0000-template.md"]
    );
}

#[test]
fn a_canonical_file_is_read_wherever_the_index_names_it() {
    let text = "a <!-- b\n\nc\n";
    let files = ledger()
        .with(
            INDEX,
            "| `D-ONE-001` | `accepted` | One | `../choices/one.md` |\n| `D-TWO-001` | `accepted` | Two | `gone.md` |\n",
        )
        .with("docs/choices/one.md", text)
        .with("docs/choices/two.md", text);
    assert_eq!(
        check("", &files),
        [seen("comment", "docs/choices/one.md", Some(1), MARK)]
    );
}

#[test]
fn a_fence_in_a_comment_hides_nothing_outside_of_it() {
    let files = ledger().with(
        FOLLOW_UPS,
        "<!--\n```\nx\n-->\n\n- `F-ONE`: Status `done`\n",
    );
    assert_eq!(check("", &files), []);
}

#[test]
fn every_file_of_the_shared_options_is_read_and_so_is_its_directory() {
    let open = "```\nx\n";
    let shared = |path: &str| path.replacen("docs/ledger/", "records/", 1);
    let options = PARITY.replacen(
        '{',
        r#"{"decisions":"records/decision-index.md","implementation":"records/implementation-slices.md","verification":"records/verification.md","follow-ups":"records/follow-ups.md","blockers":"records/production-blockers.md","#,
        1,
    );
    let options = options.replace("docs/ledger/plans/alpha.md", "records/plans/alpha.md");
    let expected: Vec<String> = [
        INDEX,
        FOLLOW_UPS,
        IMPLEMENTATION,
        "docs/ledger/implementation-slices/a/b.md",
        PLAN,
        BLOCKERS,
        VERIFICATION,
    ]
    .map(shared)
    .to_vec();
    let mut files = Files::default().with("records/other.md", open);
    for path in &expected {
        files = files.with(path, open);
    }
    let found: Vec<String> = findings(RULE, "", &options, &files)
        .into_iter()
        .map(|(_, path, _, _)| path)
        .collect();
    let mut sorted = expected;
    sorted.sort();
    assert_eq!(found, sorted, "and not records/other.md");
}

#[test]
fn the_own_options_name_files_and_directories() {
    let open = "```\nx\n";
    let files = ledger()
        .with("docs/ledger/notes.md", open)
        .with("docs/reference/mechanisms.md", open)
        .with("plans/a/site.md", open)
        .with("plans/a/site.txt", open)
        .with("decisions/one.md", "a <!-- b\n")
        .with("records/adr/0001-one.md", "a <!-- b\n")
        .with("records/adr/README.md", "a <!-- b\n");
    assert_eq!(paths("", &files), ["docs/ledger/notes.md"]);
    assert_eq!(
        paths(
            r#"{"paths":["docs/reference/mechanisms.md","plans"],"decision-paths":["decisions"],"adr-directory":"records/adr"}"#,
            &files
        ),
        [
            "decisions/one.md",
            "docs/reference/mechanisms.md",
            "plans/a/site.md",
            "records/adr/0001-one.md"
        ]
    );
}

#[test]
fn a_written_path_without_a_file_is_reported_and_a_default_one_is_not() {
    let missing = |path: &str, option: &str| {
        seen(
            "input",
            path,
            None,
            &format!(
                "{path} holds no tracked Markdown file, and ledger/closed-blocks reads it (its option {option}); correct the path, or turn the input off with a decision: \"ledger/closed-blocks\" = {{ levels = {{ input = \"off\" }}, decision = \"<record>\" }}"
            ),
        )
    };
    // No ADR and no decision file: the defaults that are not there are left alone.
    assert_eq!(check("", &ledger()), []);
    assert_eq!(
        check(
            r#"{"paths":["docs/ledgr"],"adr-directory":"adr","decision-paths":["choices"]}"#,
            &ledger()
        ),
        [
            missing("docs/ledgr", "paths"),
            missing("adr", "adr-directory"),
            missing("choices", "decision-paths")
        ]
    );
    // With no other file to read, only the written path is reported.
    assert_eq!(
        check(r#"{"paths":["docs/ledgr"]}"#, &Files::default()),
        [missing("docs/ledgr", "paths")]
    );
}

#[test]
fn a_finding_is_known_by_its_file() {
    let files = ledger().with("docs/ledger/notes.md", "```\nx\n");
    assert_eq!(
        keys(RULE, "", PARITY, &files),
        [(
            "fence".to_owned(),
            "docs/ledger/notes.md".to_owned(),
            Some(1),
            Some("unclosed".to_owned())
        )]
    );
    assert_eq!(
        targets(RULE, "", PARITY, &files),
        [Some("docs/ledger/notes.md".to_owned())]
    );
}

#[test]
fn a_path_must_be_in_normal_form() {
    for (option, value) in [
        ("paths", r#"["docs/ledger/"]"#),
        ("adr-directory", r#""docs/ledger/""#),
        ("decision-paths", r#"["docs/ledger/"]"#),
    ] {
        assert_eq!(
            error(
                RULE,
                &format!(r#"{{"{option}":{value}}}"#),
                PARITY,
                &ledger()
            ),
            format!(
                "rule closed-blocks: ledger/closed-blocks option {option} \"docs/ledger/\" is not in normal form; write \"docs/ledger\""
            )
        );
    }
}
