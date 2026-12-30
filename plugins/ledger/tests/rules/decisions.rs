//! `ledger/decisions`.

use crate::{Files, error, findings, input, keys, seen, targets};

const INDEX: &str = "docs/ledger/decision-index.md";
const COVERAGE: &str = "docs/adr/decision-coverage.md";
const ADR: &str = "docs/adr/0001-one.md";
const BODY: &str = "docs/ledger/decisions/one.md";
/// A decisions file that no row of the index names.
const OTHER: &str = "docs/ledger/decisions/area/other.md";

const ADR_TEXT: &str = "# 0001 One\n\
                        \n\
                        - Linked ledger IDs: `D-ONE-001`\n\
                        \n\
                        ## Context\n\
                        ## Decision\n\
                        ## Consequences\n\
                        ## Alternatives Considered\n\
                        ## Verification\n";

fn tree() -> Files {
    Files::new(&[
        (
            INDEX,
            "# Decisions\n\
             \n\
             | ID | Status | Title | File |\n\
             | --- | --- | --- | --- |\n\
             | `D-ONE-001` | `accepted` | One | `decisions/one.md` |\n",
        ),
        (
            COVERAGE,
            "# Coverage\n\
             \n\
             | `D-ONE-001` | `accepted` | `0001-one.md` | `decisions/one.md` |\n",
        ),
        (BODY, "- `D-ONE-001`: one\n  - Status: `accepted`.\n"),
        (ADR, ADR_TEXT),
        ("docs/adr/0000-template.md", "# Template\n"),
    ])
}

fn decisions(files: &Files) -> Vec<crate::Seen> {
    findings("decisions", "", "", files)
}

/// The tree of decisions `ids`, each with its status in the index and the coverage, all in the
/// canonical file `BODY` that holds `body`.
fn canonical(ids: &[(&str, &str)], body: &str) -> Files {
    let rows = |middle: &str| {
        let rows: Vec<String> = ids
            .iter()
            .map(|(id, status)| {
                format!("| `{id}` | `{status}` | {middle} | `decisions/one.md` |\n")
            })
            .collect();
        rows.concat()
    };
    let linked: Vec<String> = ids.iter().map(|(id, _)| format!("`{id}`")).collect();
    tree()
        .with(INDEX, &rows("One"))
        .with(COVERAGE, &rows("`0001-one.md`"))
        .edit(ADR, "`D-ONE-001`", &linked.join(", "))
        .with(BODY, body)
}

fn no_entry(id: &str) -> crate::Seen {
    seen(
        "decision-body-status",
        BODY,
        None,
        &format!(
            "{BODY} has no entry for {id}, although {INDEX} names it as the canonical file; start one with a \"- `{id}`: <title>\" item or a \"## `{id}`\" heading"
        ),
    )
}

fn no_status(id: &str, line: u32) -> crate::Seen {
    seen(
        "decision-body-status",
        BODY,
        Some(line),
        &format!(
            "{id} has no status in its entry; write \"- Status: `<status>`\" directly below the entry's first line or beside its other fields, with the status {INDEX} gives it (one of accepted, deferred, proposed, rejected, superseded)"
        ),
    )
}

fn unknown(id: &str, line: u32, written: &str) -> crate::Seen {
    seen(
        "decision-body-status",
        BODY,
        Some(line),
        &format!(
            "{id} has the status \"{written}\" in its entry, which is not one of accepted, deferred, proposed, rejected, superseded; write the status {INDEX} gives it"
        ),
    )
}

fn differs(id: &str, line: u32, written: &str, indexed: &str) -> crate::Seen {
    seen(
        "decision-body-status",
        BODY,
        Some(line),
        &format!(
            "{id} is {written} in its entry and {indexed} in {INDEX}; write the same status in both"
        ),
    )
}

fn unlisted(id: &str, path: &str, line: u32) -> crate::Seen {
    seen(
        "decision-unlisted",
        path,
        Some(line),
        &format!(
            "{id} has an entry here and no row in {INDEX}; add its row there and in {COVERAGE}, or remove the entry"
        ),
    )
}

#[test]
fn an_agreeing_index_coverage_and_adr_pass() {
    assert_eq!(decisions(&tree()), []);
}

#[test]
fn a_missing_coverage_or_index_is_an_input_finding() {
    let files = tree().without(COVERAGE).without(ADR);
    assert_eq!(
        decisions(&files),
        [input("decisions", COVERAGE, "its option coverage")]
    );
    assert_eq!(
        decisions(&files.without(INDEX)),
        [
            input("decisions", INDEX, "[plugins.ledger] options decisions"),
            input("decisions", COVERAGE, "its option coverage"),
        ]
    );
}

#[test]
fn adr_sections_and_linked_ids() {
    let files = tree()
        .edit(ADR, "## Verification\n", "")
        .edit(ADR, "## Context\n", "## Context\n## Context\n")
        .edit(ADR, "- Linked ledger IDs: `D-ONE-001`\n", "");
    assert_eq!(
        decisions(&files),
        [
            seen(
                "adr-sections",
                ADR,
                None,
                "docs/adr/0001-one.md must contain exactly one ## Context"
            ),
            seen(
                "adr-sections",
                ADR,
                None,
                "docs/adr/0001-one.md must contain exactly one ## Verification"
            ),
            seen(
                "adr-linked-ids",
                ADR,
                None,
                "docs/adr/0001-one.md must link ledger decision IDs"
            ),
            seen(
                "decision-coverage",
                ADR,
                None,
                "docs/adr/0001-one.md must link D-ONE-001"
            ),
        ]
    );
}

#[test]
fn a_status_inside_a_fence_of_the_entry_does_not_count() {
    let files = tree().with(
        BODY,
        "- `D-ONE-001`: one\n\n    ```text\n    - Status: `proposed`\n    ```\n\n    - Status: `accepted`.\n",
    );
    assert_eq!(decisions(&files), []);
}

#[test]
fn an_entry_below_an_inline_span_of_three_backticks_is_found() {
    let files = tree().with(
        BODY,
        "```D-<area>-<number>``` is the form of an identifier.\n\n- `D-ONE-001`: one\n  - Status: `accepted`.\n",
    );
    assert_eq!(decisions(&files), []);
}

#[test]
fn a_section_inside_a_fence_does_not_count() {
    let files = tree().edit(ADR, "## Verification\n", "```\n## Verification\n```\n");
    assert_eq!(decisions(&files).len(), 1);
}

#[test]
fn decision_coverage_a_row_missing_on_one_side_and_a_disagreement() {
    let files = tree().edit(
        INDEX,
        "| `D-ONE-001` | `accepted` | One | `decisions/one.md` |\n",
        "| `D-ONE-001` | `proposed` | One | `decisions/one.md` |\n| `D-TWO-001` | `accepted` | Two | `decisions/one.md` |\n",
    );
    assert_eq!(
        decisions(&files),
        [
            seen(
                "decision-coverage",
                COVERAGE,
                Some(3),
                "D-ONE-001 has inconsistent status or canonical file in decision index/ADR coverage"
            ),
            seen(
                "decision-coverage",
                COVERAGE,
                None,
                "docs/adr/decision-coverage.md is missing decision D-TWO-001"
            ),
            differs("D-ONE-001", 2, "accepted", "proposed"),
            no_entry("D-TWO-001"),
        ]
    );
}

#[test]
fn decision_coverage_a_missing_adr_and_canonical_file() {
    let files = tree().without("docs/ledger/decisions/one.md").edit(
        COVERAGE,
        "`0001-one.md`",
        "`0001-one.md`, `0002-two.md`",
    );
    assert_eq!(
        decisions(&files),
        [
            seen(
                "decision-canonical-file",
                COVERAGE,
                Some(3),
                "D-ONE-001 references missing canonical file decisions/one.md"
            ),
            seen(
                "decision-coverage",
                COVERAGE,
                Some(3),
                "D-ONE-001 references missing ADR docs/adr/0002-two.md"
            ),
        ]
    );
}

#[test]
fn record_shape_status_and_unique() {
    let files = tree().edit(
        INDEX,
        "| `D-ONE-001` | `accepted` | One | `decisions/one.md` |\n",
        "| `D-ONE-001` | `accepted` | One | `decisions/one.md` |\n| `D-ONE-001` | `maybe` | One | `decisions/one.md` |\n| `D-BAD` | `accepted` | `decisions/one.md` |\n",
    );
    assert_eq!(
        decisions(&files),
        [
            seen(
                "decision-status",
                INDEX,
                Some(6),
                "docs/ledger/decision-index.md contains invalid decision status maybe for D-ONE-001"
            ),
            seen(
                "record-unique",
                INDEX,
                Some(6),
                "docs/ledger/decision-index.md contains duplicate decision D-ONE-001"
            ),
            seen(
                "record-shape",
                INDEX,
                Some(7),
                "docs/ledger/decision-index.md contains malformed decision row: | `D-BAD` | `accepted` | `decisions/one.md` |"
            ),
            seen(
                "decision-coverage",
                COVERAGE,
                Some(3),
                "D-ONE-001 has inconsistent status or canonical file in decision index/ADR coverage"
            ),
        ]
    );
}

#[test]
fn the_paths_sections_and_statuses_are_options() {
    let files = Files::new(&[
        ("ledger/index.md", "| `D-A-001` | `open` | A | `a.md` |\n"),
        (
            "adr/coverage.md",
            "| `D-A-001` | `open` | `0001-a.md` | `a.md` |\n",
        ),
        ("records/a.md", "## D-A-001\n\nState: open\n"),
        ("adr/0001-a.md", "Links: `D-A-001`\n# Why\n"),
    ]);
    let options = r##"{"ledger-root":"records","adr-directory":"adr","coverage":"adr/coverage.md","adr-sections":["# Why"],"statuses":["open"],"linked-ids-prefix":"Links:","status-prefix":"State:"}"##;
    assert_eq!(
        findings(
            "decisions",
            options,
            r#"{"decisions":"ledger/index.md"}"#,
            &files
        ),
        []
    );
    assert_eq!(
        findings("decisions", options, "", &files),
        [input(
            "decisions",
            INDEX,
            "[plugins.ledger] options decisions"
        )]
    );
}

#[test]
fn a_canonical_file_of_items_and_headings_that_agree_passes() {
    let files = canonical(
        &[
            ("D-ONE-001", "accepted"),
            ("D-TWO-001", "superseded"),
            ("D-SIX-001", "proposed"),
            ("D-TEN-001", "deferred"),
        ],
        "# Decisions\n\
         \n\
         - `D-ONE-001`: One.\n\
         \x20 - Date: 2026-01-02\n\
         \x20   - Status: `rejected` at first\n\
         \x20 - Status: `accepted` for the first release\n\
         - `D-TWO-001`: Two.\n\
         \x20 - Status: `superseded by D-ONE-001`\n\
         \n\
         ## D-SIX-001\n\
         \n\
         - Date: 2026-01-02\n\
         - Status: proposed\n\
         \n\
         ### `D-TEN-001`: Ten\n\
         \n\
         - Status: `deferred`.\n",
    );
    assert_eq!(decisions(&files), []);
}

#[test]
fn decision_body_status_no_entry_no_status_and_another_status() {
    let files = canonical(
        &[
            ("D-ONE-001", "accepted"),
            ("D-SIX-001", "accepted"),
            ("D-TEN-001", "accepted"),
            ("D-TWO-001", "accepted"),
        ],
        "| `D-ONE-001` | `accepted` |\n\
         - `D-SIX-001`: Six.\n\
         \x20 - Date: 2026-01-02\n\
         - `D-TEN-001`: Ten.\n\
         \x20 - Status: `settled`\n\
         - `D-TWO-001`: Two.\n\
         \x20 - Date: 2026-01-02\n\
         \x20 - Status: `proposed`.\n",
    );
    assert_eq!(
        decisions(&files),
        [
            no_entry("D-ONE-001"),
            no_status("D-SIX-001", 2),
            unknown("D-TEN-001", 5, "settled"),
            differs("D-TWO-001", 8, "proposed", "accepted"),
        ]
    );
    let keyed = |line: Option<u32>, key: &str| {
        (
            "decision-body-status".to_owned(),
            BODY.to_owned(),
            line,
            Some(key.to_owned()),
        )
    };
    assert_eq!(
        keys("decisions", "", "", &files),
        [
            keyed(None, "D-ONE-001#entry"),
            keyed(Some(2), "D-SIX-001#status"),
            keyed(Some(5), "D-TEN-001#status"),
            keyed(Some(8), "D-TWO-001#differs"),
        ]
    );
    assert_eq!(
        targets("decisions", "", "", &files),
        ["D-ONE-001", "D-SIX-001", "D-TEN-001", "D-TWO-001"].map(|id| Some(format!("{BODY}:{id}")))
    );
}

#[test]
fn a_status_that_is_none_of_the_statuses_is_named() {
    for (line, expected) in [
        ("- Status: Accepted", unknown("D-ONE-001", 2, "Accepted")),
        (
            "- Status: **accepted**",
            unknown("D-ONE-001", 2, "**accepted**"),
        ),
        ("- Status:", no_status("D-ONE-001", 2)),
    ] {
        let files = canonical(
            &[("D-ONE-001", "accepted")],
            &format!("- `D-ONE-001`: One.\n  {line}\n"),
        );
        assert_eq!(decisions(&files), [expected], "{line}");
    }
}

#[test]
fn a_list_of_the_decisions_above_their_entries_only_mentions_them() {
    let ids = [("D-ONE-001", "accepted"), ("D-TWO-001", "proposed")];
    let list = "# Decisions\n\n- `D-ONE-001`: One\n- `D-TWO-001`: Two\n";
    let entries = "\n## D-ONE-001\n\n- Status: accepted\n\n## D-TWO-001\n\n- Status: proposed\n";
    assert_eq!(decisions(&canonical(&ids, &format!("{list}{entries}"))), []);
    assert_eq!(
        decisions(&canonical(&ids, list)),
        [no_status("D-ONE-001", 3), no_status("D-TWO-001", 4)]
    );
}

#[test]
fn entries_of_one_decision_that_contradict_each_other_are_reported() {
    let ids = [("D-ONE-001", "accepted")];
    let body = |first: &str, second: &str| {
        format!("- `D-ONE-001`: One.\n  - Status: {first}\n\n## D-ONE-001\n\n- Status: {second}\n")
    };
    for (first, second, expected) in [
        ("accepted", "accepted", None),
        (
            "accepted",
            "proposed",
            Some(differs("D-ONE-001", 6, "proposed", "accepted")),
        ),
        (
            "rejected",
            "proposed",
            Some(differs("D-ONE-001", 2, "rejected", "accepted")),
        ),
        (
            "accepted",
            "settled",
            Some(unknown("D-ONE-001", 6, "settled")),
        ),
    ] {
        assert_eq!(
            decisions(&canonical(&ids, &body(first, second))),
            expected.into_iter().collect::<Vec<_>>(),
            "{first}, then {second}"
        );
    }
}

#[test]
fn a_status_under_a_subheading_is_not_the_status_of_the_entry() {
    let files = canonical(
        &[("D-ONE-001", "accepted")],
        "## D-ONE-001\n\nText.\n\n### State\n\n- Status: accepted\n",
    );
    assert_eq!(decisions(&files), [no_status("D-ONE-001", 1)]);
}

#[test]
fn an_identifier_that_starts_another_one_is_a_decision_of_its_own() {
    let ids = [("D-AREA-001", "accepted"), ("D-AREA-0010", "proposed")];
    for (longer, shorter) in [
        ("- `D-AREA-0010`: Ten.\n  -", "- `D-AREA-001`: One.\n  -"),
        ("## D-AREA-0010\n-", "## D-AREA-001\n-"),
    ] {
        let both = format!("{longer} Status: proposed\n{shorter} Status: accepted\n");
        assert_eq!(decisions(&canonical(&ids, &both)), [], "{both}");
        let one = format!("{longer} Status: proposed\n");
        assert_eq!(
            decisions(&canonical(&ids, &one)),
            [no_entry("D-AREA-001")],
            "{one}"
        );
    }
}

#[test]
fn decision_body_status_reads_the_index_and_leaves_what_other_aspects_report() {
    let aspects = |files: &Files| -> Vec<String> {
        decisions(files)
            .into_iter()
            .map(|(aspect, ..)| aspect)
            .collect()
    };
    let proposed = tree().edit(BODY, "`accepted`", "`proposed`");
    assert_eq!(
        aspects(&proposed.clone().with(COVERAGE, "# Coverage\n")),
        ["decision-coverage", "decision-body-status"],
        "a decision the coverage does not list is compared"
    );
    assert_eq!(
        aspects(&proposed.clone().without(BODY)),
        ["decision-canonical-file"],
        "an untracked canonical file"
    );
    let invalid =
        proposed
            .edit(INDEX, "`accepted`", "`maybe`")
            .edit(COVERAGE, "`accepted`", "`maybe`");
    assert_eq!(
        aspects(&invalid),
        ["decision-status", "decision-status"],
        "an index status that is none of the statuses"
    );
}

#[test]
fn decision_unlisted_an_entry_without_a_row_in_any_decision_file() {
    let files = tree()
        .with(
            BODY,
            "- `D-ONE-001`: one\n  - Status: `accepted`.\n- `D-TWO-001`: two\n  - Status: `proposed`.\n\n## D-TEN-001B\n\n- Status:\n",
        )
        .with(
            "docs/ledger/decisions/notes.txt",
            "- `D-TXT-001`: no Markdown\n  - Status: `accepted`.\n",
        )
        .with(
            OTHER,
            "# Others\n\n- `D-SIX-001`: six\n\n## D-TWO-001\n\n- Status: rejected\n\n## D-SIX-001\n\n- Status: settled\n\n## `D-SIX-001`\n\n- Status: accepted\n",
        );
    assert_eq!(
        decisions(&files),
        [
            unlisted("D-TWO-001", OTHER, 5),
            unlisted("D-SIX-001", OTHER, 9),
            unlisted("D-TWO-001", BODY, 3),
            unlisted("D-TEN-001B", BODY, 6),
        ],
        "one finding for each identifier and file, at its first entry with a status line"
    );
    let keyed = |path: &str, line: u32, key: &str| {
        (
            "decision-unlisted".to_owned(),
            path.to_owned(),
            Some(line),
            Some(key.to_owned()),
        )
    };
    assert_eq!(
        keys("decisions", "", "", &files),
        [
            keyed(OTHER, 5, "D-TWO-001#unlisted"),
            keyed(OTHER, 9, "D-SIX-001#unlisted"),
            keyed(BODY, 3, "D-TWO-001#unlisted"),
            keyed(BODY, 6, "D-TEN-001B#unlisted"),
        ]
    );
    assert_eq!(
        targets("decisions", "", "", &files),
        [
            Some(format!("{OTHER}:D-TWO-001")),
            Some(format!("{OTHER}:D-SIX-001")),
            Some(format!("{BODY}:D-TWO-001")),
            Some(format!("{BODY}:D-TEN-001B")),
        ]
    );
}

#[test]
fn a_mention_an_example_and_a_listed_decision_are_not_unlisted() {
    for text in [
        "- `D-TWO-001`: a related decision\n",
        "## D-TWO-001\n\nText.\n\n### State\n\n- Status: accepted\n",
        "```markdown\n- `D-TWO-001`: two\n  - Status: `accepted`.\n```\n",
        "<!--\n- `D-TWO-001`: two\n  - Status: `accepted`.\n-->\n",
        "- `D-ONE-001`: one\n  - Status: `proposed`.\n",
        "# D-API decisions\n\n- Status: living document\n",
    ] {
        assert_eq!(decisions(&tree().with(OTHER, text)), [], "{text}");
    }
    assert_eq!(
        decisions(&tree().with(OTHER, "## `D-API`\n\n- Status: accepted\n")),
        [unlisted("D-API", OTHER, 1)],
        "backticks say that it is an identifier"
    );
}

#[test]
fn decision_unlisted_leaves_what_other_aspects_report() {
    let entry = "- `D-TWO-001`: two\n  - Status: `accepted`.\n";
    let aspects = |files: &Files| -> Vec<String> {
        decisions(files)
            .into_iter()
            .map(|(aspect, ..)| aspect)
            .collect()
    };
    for malformed in [
        "| `D-TWO-001` | `accepted` | `decisions/area/other.md` |",
        "| `D-TWO-001 | `accepted` | Two | `decisions/area/other.md` |",
        "| `D-TWO-001 | accepted | Two | decisions/area/other.md |",
    ] {
        let index =
            format!("| `D-ONE-001` | `accepted` | One | `decisions/one.md` |\n{malformed}\n");
        assert_eq!(
            aspects(&tree().with(OTHER, entry).with(INDEX, &index)),
            ["record-shape"],
            "{malformed}"
        );
    }
    let covered = "| `D-ONE-001` | `accepted` | `0001-one.md` | `decisions/one.md` |\n| `D-TWO-001` | `accepted` | `0001-one.md` | `decisions/area/other.md` |\n";
    assert_eq!(
        aspects(&tree().with(OTHER, entry).with(COVERAGE, covered)),
        ["decision-coverage"],
        "a decision that only the coverage lists"
    );
}

#[test]
fn the_decision_directory_is_an_option_and_canonical_files_are_read_outside_it() {
    let entry = "- `D-TWO-001`: two\n  - Status: `accepted`.\n";
    let elsewhere = "docs/choices/two.md";
    let files = tree().with(elsewhere, entry);
    assert_eq!(decisions(&files), [], "outside the default directory");
    let options = r#"{"decision-directory":"docs/choices"}"#;
    assert_eq!(
        findings("decisions", options, "", &files),
        [unlisted("D-TWO-001", elsewhere, 1)]
    );

    let canonical = tree().with(
        BODY,
        &format!("- `D-ONE-001`: one\n  - Status: `accepted`.\n{entry}"),
    );
    assert_eq!(
        findings("decisions", options, "", &canonical),
        [unlisted("D-TWO-001", BODY, 3)],
        "a canonical file, and a directory without files"
    );
    let moved = tree()
        .with(
            "ledger/decisions/one.md",
            "- `D-ONE-001`: one\n  - Status: `accepted`.\n",
        )
        .with("ledger/decisions/two.md", entry);
    assert_eq!(
        findings("decisions", r#"{"ledger-root":"ledger"}"#, "", &moved),
        [unlisted("D-TWO-001", "ledger/decisions/two.md", 1)],
        "the default follows ledger-root"
    );
    assert_eq!(
        error("decisions", r#"{"decision-directory":""}"#, "", &files),
        r#"rule decisions: ledger/decisions option decision-directory is empty; name the directory that holds the decisions, or remove the option to read "decisions" in ledger-root"#
    );
    assert_eq!(
        error(
            "decisions",
            r#"{"decision-directory":"docs/choices/"}"#,
            "",
            &files
        ),
        r#"rule decisions: ledger/decisions option decision-directory "docs/choices/" is not in normal form; write "docs/choices""#
    );
}

#[test]
fn a_status_prefix_that_can_start_no_line_is_an_error() {
    for (prefix, shown) in [
        ("", r#""""#),
        ("  - Status:", r#""  - Status:""#),
        ("## Status", r###""## Status""###),
    ] {
        assert_eq!(
            error(
                "decisions",
                &format!(r#"{{"status-prefix":"{prefix}"}}"#),
                "",
                &tree()
            ),
            format!(
                "rule decisions: ledger/decisions option status-prefix {shown} is empty, starts with white space or is a heading; write the start of the status line without its indentation, such as \"- Status:\""
            )
        );
    }
}
