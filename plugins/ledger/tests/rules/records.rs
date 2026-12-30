//! `ledger/records`.

use crate::{
    BLOCKERS, Files, IMPLEMENTATION, OID_A, OID_B, PARITY, PLAN, VERIFICATION, error, findings,
    input, keys, ledger, seen, targets,
};

fn records(files: &Files) -> Vec<crate::Seen> {
    findings("records", "", PARITY, files)
}

#[test]
fn a_consistent_ledger_passes() {
    assert_eq!(records(&ledger()), []);
}

#[test]
fn an_untracked_implementation_file_or_parity_plan_is_an_input_finding() {
    let files = ledger().without(IMPLEMENTATION).without(BLOCKERS);
    assert_eq!(
        records(&files),
        [input(
            "records",
            IMPLEMENTATION,
            "[plugins.ledger] options implementation"
        )]
    );
    assert_eq!(
        records(&ledger().without(PLAN)),
        [input(
            "records",
            PLAN,
            "[plugins.ledger] options parity.plan"
        )]
    );
}

#[test]
fn fenced_code_in_a_record_is_not_a_field_and_an_inline_span_opens_no_fence() {
    let files = ledger()
        .edit(
            IMPLEMENTATION,
            "- `I-BASE-002`: Base work\n",
            "- `I-BASE-002`: Base work\n\n    ```text\n  - Status: `completed`\n    ```\n\n",
        )
        .edit(
            IMPLEMENTATION,
            "# Implementation\n",
            "# Implementation\n\n```I-<area>-<number>``` is the form of an identifier.\n",
        );
    assert_eq!(records(&files), []);
}

#[test]
fn record_shape_a_missing_blocker_file() {
    assert_eq!(
        records(&ledger().without(BLOCKERS)),
        [seen(
            "record-shape",
            BLOCKERS,
            None,
            "docs/ledger/production-blockers.md must contain at least one production blocker record"
        )]
    );
}

#[test]
fn record_shape_an_untitled_and_a_malformed_record() {
    let files = ledger().edit(
        IMPLEMENTATION,
        "- `I-BASE-002`: Base work",
        "- `I-BASE-002`: ",
    );
    assert_eq!(
        records(&files),
        [seen(
            "record-shape",
            IMPLEMENTATION,
            Some(9),
            "docs/ledger/implementation-slices.md I-BASE-002 must have a non-empty title"
        )]
    );

    let files = ledger().edit(
        IMPLEMENTATION,
        "- `I-BASE-002`: Base work",
        "- I-BASE-002 Base work",
    );
    let found = records(&files);
    assert!(
        found.contains(&seen(
            "record-shape",
            IMPLEMENTATION,
            Some(9),
            "docs/ledger/implementation-slices.md contains malformed implementation record definitions"
        )),
        "{found:#?}"
    );
}

#[test]
fn record_unique_a_repeated_identifier() {
    let files = ledger().edit(
        IMPLEMENTATION,
        "- `I-BASE-002`: Base work",
        "- `I-BASE-002`: Base work\n- `I-BASE-002`: Again",
    );
    let found = records(&files);
    assert!(
        found.contains(&seen(
            "record-unique",
            IMPLEMENTATION,
            Some(10),
            "docs/ledger/implementation-slices.md contains duplicate implementation record IDs"
        )),
        "{found:#?}"
    );
}

#[test]
fn record_field_a_status_that_is_not_backticked() {
    let files = ledger().edit(PLAN, "- **Status:** `completed`", "- **Status:** completed");
    let found = records(&files);
    assert!(
        found.contains(&seen(
            "record-field",
            PLAN,
            Some(3),
            "docs/ledger/plans/alpha.md I-ALPHA-ONE-001 Status must be one non-empty backticked value"
        )),
        "{found:#?}"
    );
}

#[test]
fn record_field_a_missing_owner_and_a_repeated_optional_field() {
    let files = ledger().edit(PLAN, "- **Owning repository:** app\n", "");
    assert_eq!(
        records(&files),
        [seen(
            "record-field",
            PLAN,
            Some(3),
            "docs/ledger/plans/alpha.md I-ALPHA-ONE-001 must contain exactly one non-empty owning repository field"
        )]
    );

    let files = ledger().edit(
        IMPLEMENTATION,
        "  - Blocked by: none\n  - Reuses",
        "  - Blocked by: none\n  - Blocked by: none\n  - Reuses",
    );
    assert_eq!(
        records(&files),
        [seen(
            "record-field",
            IMPLEMENTATION,
            Some(9),
            "docs/ledger/implementation-slices.md I-BASE-002 must not contain duplicate or empty Blocked by fields"
        )]
    );
}

/// Three fields of every record, and `Commit` of a completed one.
const REQUIRED: &str = r#"{"required-fields":[{"fields":["Status","Blocked by","Owning repository"]},{"status-prefixes":["completed","done"],"fields":["Commit"]}]}"#;

/// The synthetic ledger with a record that is not paired and has `fields` below its line 9.
fn unpaired(fields: &str) -> Files {
    ledger().edit(
        IMPLEMENTATION,
        "  - Status: `planned`\n  - Blocked by: none\n  - Reuses: none; this work builds the first parser itself.\n",
        fields,
    )
}

fn required(files: &Files) -> Vec<crate::Seen> {
    findings("records", REQUIRED, PARITY, files)
}

fn missing(path: &str, line: u32, id: &str, name: &str) -> crate::Seen {
    seen(
        "required-field",
        path,
        Some(line),
        &format!(
            "{path} {id} has no {name} field; write \"  - {name}: <value>\" below the record's line"
        ),
    )
}

#[test]
fn required_field_a_record_that_lost_its_last_two_lines() {
    let kept = "  - Status: `completed`\n  - Blocked by: none\n";
    let whole = unpaired(&format!(
        "{kept}  - Owning repository: app\n  - Commit: pending\n"
    ));
    assert_eq!(required(&whole), [], "a pending commit is a value");

    let lost = unpaired(kept);
    assert_eq!(records(&lost), [], "without the option");
    assert_eq!(
        required(&lost),
        [
            missing(IMPLEMENTATION, 9, "I-BASE-002", "Owning repository"),
            missing(IMPLEMENTATION, 9, "I-BASE-002", "Commit"),
        ]
    );
    let keyed = |key: &str| {
        (
            "required-field".to_owned(),
            IMPLEMENTATION.to_owned(),
            Some(9),
            Some(key.to_owned()),
        )
    };
    assert_eq!(
        keys("records", REQUIRED, PARITY, &lost),
        [
            keyed("I-BASE-002/Owning repository#required"),
            keyed("I-BASE-002/Commit#required"),
        ]
    );
    let target = Some(format!("{IMPLEMENTATION}:I-BASE-002"));
    assert_eq!(
        targets("records", REQUIRED, PARITY, &lost),
        [target.clone(), target]
    );
}

#[test]
fn a_paired_record_gets_no_second_finding_for_the_fields_it_must_have() {
    let files = ledger()
        .edit(IMPLEMENTATION, "  - Owning repository: app\n", "")
        .edit(
            IMPLEMENTATION,
            "  - Reuses",
            "  - Owning repository: app\n  - Reuses",
        );
    assert_eq!(required(&files), records(&files));
    assert_eq!(records(&files).len(), 1);

    // Each of the five fields, missing from the paired record: with the option the run finds what it
    // finds without it, and what the other record lacks.
    let options = r#"{"required-fields":[{"fields":["Status","Blocked by","Verification items","Commit","Owning repository"]}]}"#;
    for lines in [
        "  - Status: `completed`\n".to_owned(),
        "  - Blocked by: none\n  - Verification items: `V-ALPHA-ONE-001`\n".to_owned(),
        format!("  - Commit: `{OID_A}`\n  - Owning repository: app\n"),
    ] {
        let lost = ledger().edit(IMPLEMENTATION, &lines, "");
        let (asked, plain): (Vec<crate::Seen>, Vec<crate::Seen>) =
            findings("records", options, PARITY, &lost)
                .into_iter()
                .partition(|(aspect, ..)| aspect == "required-field");
        assert_eq!(plain, records(&lost), "{lines}");
        assert!(
            plain.iter().any(|(aspect, ..)| aspect == "record-field"),
            "{lines}"
        );
        let asked: Vec<String> = asked.into_iter().map(|(.., message)| message).collect();
        assert_eq!(asked.len(), 3, "{lines}: {asked:#?}");
        assert!(
            asked
                .iter()
                .all(|message| message.contains(" I-BASE-002 has no ")),
            "{lines}: {asked:#?}"
        );
    }

    let options = r#"{"required-fields":[{"fields":["Scope"]}]}"#;
    assert_eq!(
        findings("records", options, PARITY, &ledger()),
        [
            missing(IMPLEMENTATION, 3, "I-ALPHA-ONE-001", "Scope"),
            missing(IMPLEMENTATION, 9, "I-BASE-002", "Scope"),
        ],
        "a field that only the option names"
    );
}

#[test]
fn required_field_goes_by_the_start_of_the_status() {
    let rest = "  - Blocked by: none\n  - Owning repositories: app, site\n";
    for (status, expected) in [
        ("`completed`", Some("Commit")),
        ("`completed for the first release`", Some("Commit")),
        ("`planned`", None),
        ("`not completed`", None),
        ("`Completed`", None),
    ] {
        let files = unpaired(&format!("  - Status: {status}\n{rest}"));
        assert_eq!(
            required(&files),
            expected
                .map(|name| missing(IMPLEMENTATION, 9, "I-BASE-002", name))
                .into_iter()
                .collect::<Vec<_>>(),
            "{status}"
        );
    }
    assert_eq!(
        required(&unpaired(rest)),
        [missing(IMPLEMENTATION, 9, "I-BASE-002", "Status")],
        "a record without a status meets the entries for every record"
    );
    let unreadable = unpaired(&format!("  - Status: completed\n{rest}"));
    assert_eq!(
        required(&unreadable),
        [seen(
            "required-field",
            IMPLEMENTATION,
            Some(9),
            "docs/ledger/implementation-slices.md I-BASE-002 has a Status field that names no status; write the status in backticks right after the colon, such as \"  - Status: `planned`\""
        )],
        "no entry with status-prefixes holds for it, so the status is reported"
    );
    assert_eq!(
        keys("records", REQUIRED, PARITY, &unreadable)[0].3,
        Some("I-BASE-002/Status#required".to_owned())
    );
}

#[test]
fn a_field_that_several_entries_name_is_reported_once() {
    let options = r#"{"required-fields":[{"fields":["Commit","Owning repository"]},{"status-prefixes":["planned"],"fields":["Commit","Owning repositories"]}]}"#;
    assert_eq!(
        findings("records", options, PARITY, &ledger()),
        [
            missing(IMPLEMENTATION, 9, "I-BASE-002", "Commit"),
            missing(IMPLEMENTATION, 9, "I-BASE-002", "Owning repository"),
        ]
    );
}

#[test]
fn required_field_reads_the_record_alone_and_not_its_fenced_code() {
    let files = unpaired(
        "  - Status: `completed`\n  - Blocked by: none\n  - Owning repository: app\n\n  ```text\n  - Commit: an example\n  ```\n\n- `I-BASE-003`: Next work\n  - Status: `completed`\n  - Blocked by: none\n  - Owning repository: app\n  - Commit: pending\n",
    );
    assert_eq!(
        required(&files),
        [missing(IMPLEMENTATION, 9, "I-BASE-002", "Commit")],
        "neither the fence nor the next record gives it a commit"
    );
}

#[test]
fn without_parity_a_record_of_any_prefix_needs_the_fields() {
    let files = ledger().edit(IMPLEMENTATION, "  - Owning repository: app\n", "");
    assert_eq!(
        findings("records", REQUIRED, "", &files),
        [
            missing(IMPLEMENTATION, 3, "I-ALPHA-ONE-001", "Owning repository"),
            missing(IMPLEMENTATION, 8, "I-BASE-002", "Owning repository"),
        ]
    );
}

#[test]
fn required_field_an_empty_and_a_repeated_field() {
    let kept = "  - Status: `planned`\n  - Blocked by: none\n";
    for lines in [
        "  - Owning repository:\n",
        "  - Owning repository: app\n  - Owning repositories: site\n",
    ] {
        assert_eq!(
            required(&unpaired(&format!("{kept}{lines}"))),
            [seen(
                "required-field",
                IMPLEMENTATION,
                Some(9),
                "docs/ledger/implementation-slices.md I-BASE-002 must contain exactly one non-empty Owning repository field"
            )],
            "{lines}"
        );
    }
    for lines in [
        "  - Status: `planned`\n  - Blocked by: none\n  - Blocked by: none\n",
        "  - Status: `planned`\n  - Blocked by:\n",
        "  - Status: `planned`\n  - Status: `planned`\n  - Blocked by: none\n",
        "  - Status:\n  - Blocked by: none\n",
    ] {
        let files = unpaired(&format!("{lines}  - Owning repository: app\n"));
        assert_eq!(records(&files).len(), 1, "{lines}");
        assert_eq!(
            required(&files),
            records(&files),
            "record-field reports it already: {lines}"
        );
    }

    let options = r#"{"required-fields":[{"fields":["Verification items"]}]}"#;
    let files = unpaired(&format!("{kept}  - Verification: the unit tests\n"));
    assert_eq!(
        findings("records", options, PARITY, &files),
        [],
        "Verification counts as Verification items"
    );
}

#[test]
fn required_field_names_the_file_the_record_stands_in() {
    let path = "docs/ledger/implementation-slices/area/parser.md";
    let files =
        unpaired("  - Status: `planned`\n  - Blocked by: none\n  - Owning repository: app\n").with(
            path,
            "# Parser\n\n- `I-PARSER-001`: Parser\n  - Status: `planned`\n  - Blocked by: none\n",
        );
    assert_eq!(
        required(&files),
        [missing(path, 3, "I-PARSER-001", "Owning repository")]
    );
    assert_eq!(
        targets("records", REQUIRED, PARITY, &files),
        [Some(format!("{path}:I-PARSER-001"))]
    );
}

#[test]
fn an_entry_of_required_fields_that_can_hold_for_no_record_is_an_error() {
    for (entry, message) in [
        (
            r#"{"fields":[]}"#,
            "has an entry with empty fields; name the fields or remove the entry",
        ),
        (
            r#"{"fields":[""]}"#,
            r#"has the field name ""; write the name as it stands before the colon, such as "Commit""#,
        ),
        (
            r#"{"fields":["Commit"],"status-prefixes":["`done`"]}"#,
            r#"has the status prefix "`done`"; write the start of the status without its backticks and without white space before it, such as "completed""#,
        ),
        (
            r#"{"fields":["Commit"],"status-prefixes":[" done"]}"#,
            r#"has the status prefix " done"; write the start of the status without its backticks and without white space before it, such as "completed""#,
        ),
        (
            r#"{"fields":["Commit:"]}"#,
            r#"has the field name "Commit:"; write the name as it stands before the colon, such as "Commit""#,
        ),
        (
            r#"{"fields":[" Commit"]}"#,
            r#"has the field name " Commit"; write the name as it stands before the colon, such as "Commit""#,
        ),
        (
            r#"{"fields":["Commit"],"status-prefixes":[]}"#,
            "has an entry with empty status-prefixes; write the start of a status, or remove the key to require the fields of every record",
        ),
        (
            r#"{"fields":["Commit"],"status-prefixes":["done",""]}"#,
            "has an entry with empty status-prefixes; write the start of a status, or remove the key to require the fields of every record",
        ),
    ] {
        assert_eq!(
            error(
                "records",
                &format!(r#"{{"required-fields":[{entry}]}}"#),
                PARITY,
                &ledger()
            ),
            format!("rule records: ledger/records option required-fields {message}"),
            "{entry}"
        );
    }
}

#[test]
fn record_counterpart_a_missing_verification_record() {
    let files = ledger().edit(
        VERIFICATION,
        "- `V-ALPHA-ONE-001`: First slice checks",
        "- `V-ALPHA-TWO-001`: Other checks",
    );
    let found = records(&files);
    assert!(
        found.contains(&seen(
            "record-counterpart",
            VERIFICATION,
            None,
            "docs/ledger/verification.md is missing V-ALPHA-ONE-001 for I-ALPHA-ONE-001"
        )),
        "{found:#?}"
    );
    assert!(
        found.contains(&seen(
            "record-counterpart",
            VERIFICATION,
            Some(3),
            "docs/ledger/verification.md contains V-ALPHA-TWO-001 without matching I-ALPHA-TWO-001"
        )),
        "{found:#?}"
    );
}

#[test]
fn record_commit_plan_and_implementation_differ() {
    let files = ledger().edit(
        IMPLEMENTATION,
        &format!("  - Commit: `{OID_A}`"),
        &format!("  - Commit: `{OID_B}`"),
    );
    assert_eq!(
        records(&files),
        [seen(
            "record-commit",
            PLAN,
            Some(3),
            &format!("I-ALPHA-ONE-001 commits differ: plan={OID_A}, implementation={OID_B}")
        )]
    );
}

#[test]
fn record_commit_a_closed_record_without_a_full_commit() {
    let files = ledger().edit(PLAN, &format!("`{OID_A}`"), "`abc123`").edit(
        IMPLEMENTATION,
        &format!("`{OID_A}`"),
        "`abc123`",
    );
    assert_eq!(
        records(&files),
        [
            seen(
                "record-commit",
                PLAN,
                Some(3),
                "docs/ledger/plans/alpha.md I-ALPHA-ONE-001 is closed without a backticked 40-hex Commit OID"
            ),
            seen(
                "record-commit",
                IMPLEMENTATION,
                Some(3),
                "docs/ledger/implementation-slices.md I-ALPHA-ONE-001 is closed without a backticked 40-hex Commit OID"
            ),
        ]
    );
}

#[test]
fn record_commit_an_unfinished_record_keeps_its_commit_pending_only_when_asked() {
    let files = ledger()
        .edit(PLAN, "`completed`", "`planned`")
        .edit(
            IMPLEMENTATION,
            "  - Status: `completed`",
            "  - Status: `planned`",
        )
        .edit(VERIFICATION, "`completed`", "`planned`");
    assert_eq!(records(&files), []);
    assert_eq!(
        findings(
            "records",
            r#"{"unfinished-commit-pending":true}"#,
            PARITY,
            &files
        ),
        [seen(
            "record-commit",
            PLAN,
            Some(3),
            "I-ALPHA-ONE-001 is unfinished and must keep its commit pending"
        )]
    );
}

#[test]
fn record_dependency_an_unknown_and_a_repeated_dependency() {
    let files = ledger().edit(
        IMPLEMENTATION,
        "  - Blocked by: none\n  - Reuses",
        "  - Blocked by: `I-NOPE-009`, `F-ONE`, `F-ONE`\n  - Reuses",
    );
    assert_eq!(
        records(&files),
        [
            seen(
                "record-dependency",
                IMPLEMENTATION,
                Some(9),
                "docs/ledger/implementation-slices.md I-BASE-002 references unknown dependency I-NOPE-009"
            ),
            seen(
                "record-dependency",
                IMPLEMENTATION,
                Some(9),
                "docs/ledger/implementation-slices.md I-BASE-002 contains duplicate dependency F-ONE"
            ),
        ]
    );
}

#[test]
fn record_dependency_a_paired_list_that_is_not_backticked() {
    let files = ledger().edit(
        PLAN,
        "- **Blocked by:** none",
        "- **Blocked by:** the base work",
    );
    let found = records(&files);
    assert!(
        found.contains(&seen(
            "record-dependency",
            PLAN,
            Some(3),
            "docs/ledger/plans/alpha.md I-ALPHA-ONE-001 Blocked by must be none or a comma-separated list of backticked I-* or F-* IDs"
        )),
        "{found:#?}"
    );
}

#[test]
fn dependency_cycle_two_records_that_wait_for_each_other() {
    let files = ledger()
        .edit(
            PLAN,
            "- **Blocked by:** none",
            "- **Blocked by:** `I-BASE-002`",
        )
        .edit(
            IMPLEMENTATION,
            "  - Blocked by: none\n  - Verification",
            "  - Blocked by: `I-BASE-002`\n  - Verification",
        )
        .edit(
            IMPLEMENTATION,
            "  - Blocked by: none\n  - Reuses",
            "  - Blocked by: `I-ALPHA-ONE-001`\n  - Reuses",
        );
    let found = records(&files);
    assert!(
        found.contains(&seen(
            "dependency-cycle",
            IMPLEMENTATION,
            Some(3),
            "docs/ledger/implementation-slices.md contains a cycle reachable from a Alpha slice: I-ALPHA-ONE-001 -> I-BASE-002 -> I-ALPHA-ONE-001"
        )),
        "{found:#?}"
    );
}

#[test]
fn record_closure_closed_records_with_placeholder_evidence() {
    let files = ledger().edit(
        VERIFICATION,
        "the unit tests pass on the merged branch",
        "[TBD](#later).",
    );
    assert_eq!(
        records(&files),
        [seen(
            "record-closure",
            VERIFICATION,
            Some(3),
            "docs/ledger/verification.md V-ALPHA-ONE-001 is closed without concrete verification notes"
        )]
    );

    let files = ledger().edit(BLOCKERS, "`open`", "`closed`");
    assert_eq!(
        records(&files),
        [
            seen(
                "record-closure",
                BLOCKERS,
                Some(3),
                "docs/ledger/production-blockers.md PB-ONE is closed without non-placeholder Exit evidence"
            ),
            seen(
                "record-closure",
                BLOCKERS,
                Some(3),
                "docs/ledger/production-blockers.md PB-ONE is closed with unresolved prerequisite I-BASE-002"
            ),
        ]
    );
}

#[test]
fn pending_values_and_patterns_are_options() {
    let files = ledger().edit(
        VERIFICATION,
        "the unit tests pass on the merged branch",
        "awaiting review",
    );
    assert_eq!(records(&files), []);
    assert_eq!(
        findings(
            "records",
            r#"{"pending-patterns":["^awaiting\\b"]}"#,
            PARITY,
            &files
        )
        .len(),
        1
    );
    assert_eq!(
        findings(
            "records",
            r#"{"pending-values":["awaiting review"]}"#,
            PARITY,
            &files
        )
        .len(),
        1
    );
}

#[test]
fn parity_fields_an_active_record_needs_the_reference_and_the_fields() {
    let active = |files: Files| {
        files
            .edit(PLAN, "`completed`", "`in progress`")
            .edit(
                IMPLEMENTATION,
                "  - Status: `completed`",
                "  - Status: `in progress`",
            )
            .edit(VERIFICATION, "`completed`", "`in progress`")
    };
    assert_eq!(
        records(&active(ledger())),
        [
            seen(
                "parity-fields",
                PLAN,
                Some(3),
                "docs/ledger/plans/alpha.md I-ALPHA-ONE-001 must contain exactly one non-empty Upstream reference field"
            ),
            seen(
                "parity-fields",
                PLAN,
                Some(3),
                "docs/ledger/plans/alpha.md I-ALPHA-ONE-001 must contain exactly one non-empty Parity evidence field"
            ),
        ]
    );

    let files = active(ledger()).edit(
        PLAN,
        "- **Owning repository:** app\n",
        "- **Owning repository:** app\n- **Upstream reference:** `abc`\n- **Parity evidence:** the suites match\n",
    );
    assert_eq!(
        records(&files),
        [seen(
            "parity-fields",
            PLAN,
            Some(3),
            "docs/ledger/plans/alpha.md I-ALPHA-ONE-001 must use a full Upstream reference OID"
        )]
    );
}

#[test]
fn blocker_phases_restrict_the_phase_only_when_listed() {
    assert_eq!(
        findings(
            "records",
            r#"{"blocker-phases":["SHIP"]}"#,
            PARITY,
            &ledger()
        ),
        [seen(
            "record-field",
            BLOCKERS,
            Some(3),
            "docs/ledger/production-blockers.md PB-ONE uses unsupported Phase LAUNCH"
        )]
    );
}

#[test]
fn without_parity_the_paired_checks_are_off() {
    let files = ledger().without(PLAN).without(VERIFICATION);
    assert_eq!(findings("records", "", "", &files), []);
}

#[test]
fn option_errors_name_the_option() {
    let message = error(
        "records",
        r#"{"pending-patterns":["("]}"#,
        PARITY,
        &ledger(),
    );
    assert!(message.contains("pending-patterns"), "{message}");

    let message = error("records", r#"{"pending":[]}"#, PARITY, &ledger());
    assert!(message.contains("unknown field `pending`"), "{message}");

    let message = error(
        "records",
        "",
        r#"{"parity":{"plan":"p.md","prefix":"al-pha","label":"A","reference":"R","fields":[],"active-status":"x"}}"#,
        &ledger(),
    );
    assert!(message.contains("parity.prefix"), "{message}");

    let message = error("records", "", r#"{"implementations":"x.md"}"#, &ledger());
    assert!(message.contains("[plugins] options"), "{message}");
}
