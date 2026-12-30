//! `ledger/roadmap-rows`.

use crate::{Files, IMPLEMENTATION, error, findings, input, keys, ledger, seen, targets};

const ROADMAP: &str = "docs/ledger/plans/site.md";

/// The options of the passing roadmap: a "not built" heading and a "not built" cell.
const OPTIONS: &str = r####"{"path":"docs/ledger/plans/site.md","not-built-headings":["### Later"],"not-built-cells":{"Decision":["later","no"]}}"####;

const TEXT: &str = "\
# The site

| No | Record |
| --- | --- |
| 9 | |

## Features

| Word | Meaning |
| --- | --- |
| later | wanted, and not built |

| No | Feature | Decision | Record |
| :-- | --- | --- | --- |
| 1 | Home page | yes | `I-ALPHA-ONE-001` |
| 2 | Search \\| filter | yes | [I-BASE-002](../implementation-slices.md), I-ALPHA-ONE-001 |
| 3 | Partner page | `later` | `F-ONE` |

```text
| No | Record |
| --- | --- |
| 8 | an example |
```

<!--
| No | Record |
| --- | --- |
| 10 | in a comment |
-->

### Later

| No | Feature | Decision | Record |
| --- | --- | --- | --- |
| 4 | Night mode | | |

#### Much later

| No | Record |
| --- | --- |
| 5 | |

### Done

| No | Record |
| --- | --- |
| 6 | I-BASE-002 |

## Questions

| No | Record |
| --- | --- |
| 7 | none |
";

fn roadmap(text: &str) -> Files {
    ledger().with(ROADMAP, text)
}

fn rows(options: &str, files: &Files) -> Vec<crate::Seen> {
    findings("roadmap-rows", options, "", files)
}

/// The findings for one row below `header`, with the default options and `more` of them.
fn one(header: &str, row: &str, more: &str) -> Vec<crate::Seen> {
    let delimiter = header
        .split('|')
        .filter(|name| !name.trim().is_empty())
        .map(|_| " --- |")
        .collect::<String>();
    rows(
        &format!(r#"{{"path":"{ROADMAP}"{more}}}"#),
        &roadmap(&format!("## Features\n\n{header}\n|{delimiter}\n{row}\n")),
    )
}

fn no_record(line: u32, name: &str) -> crate::Seen {
    seen(
        "row-record",
        ROADMAP,
        Some(line),
        &format!(
            "row \"{name}\" names no implementation record in \"Record\"; name the record that builds it, or mark the row as not built the way not-built-headings or not-built-cells says"
        ),
    )
}

fn state(name: &str, records: &str, column: &str, cell: &str) -> crate::Seen {
    seen(
        "row-state",
        ROADMAP,
        Some(5),
        &format!(
            "row \"{name}\" names {records} and also has a state of its own in \"{column}\": \"{cell}\"; the record holds the state, so remove it here"
        ),
    )
}

#[test]
fn a_roadmap_whose_rows_name_records_or_are_marked_passes() {
    assert_eq!(rows(OPTIONS, &roadmap(TEXT)), []);
    assert_eq!(
        rows(OPTIONS, &roadmap(&TEXT.replace('\n', "\r\n"))),
        [],
        "with Windows line endings"
    );
}

#[test]
fn an_untracked_roadmap_or_implementation_file_is_an_input_finding() {
    let files = ledger().without(IMPLEMENTATION);
    assert_eq!(
        rows(OPTIONS, &files),
        [
            input("roadmap-rows", ROADMAP, "its option path"),
            input(
                "roadmap-rows",
                IMPLEMENTATION,
                "[plugins.ledger] options implementation"
            ),
        ]
    );
}

#[test]
fn row_record_a_row_without_a_record_and_without_a_mark() {
    let files = roadmap(TEXT);
    let options = format!(r#"{{"path":"{ROADMAP}"}}"#);
    assert_eq!(
        rows(&options, &files),
        [no_record(17, "3"), no_record(35, "4"), no_record(41, "5")]
    );
    assert_eq!(
        keys("roadmap-rows", &options, "", &files)[0],
        (
            "row-record".to_owned(),
            ROADMAP.to_owned(),
            Some(17),
            Some("3#record".to_owned())
        )
    );
    assert_eq!(
        targets("roadmap-rows", &options, "", &files)[0],
        Some(format!("{ROADMAP}:3"))
    );
    assert_eq!(
        one("| Feature | Record |", "| **[Home](home.md)** |", ""),
        [no_record(5, "Home")],
        "a row that is too short, known by its first cell without markup"
    );
}

#[test]
fn unknown_record_a_record_that_does_not_exist() {
    let row = "| 1 | `I-BASE-002`, `I-NOPE-001`, `I-NOPE-001` |";
    assert_eq!(
        one("| No | Record |", row, ""),
        [seen(
            "unknown-record",
            ROADMAP,
            Some(5),
            "row \"1\" names I-NOPE-001, which has no record in docs/ledger/implementation-slices.md; correct the identifier or write the record"
        )]
    );
    let files = roadmap(&format!(
        "## Features\n\n| No | Record |\n| --- | --- |\n{row}\n"
    ));
    let options = format!(r#"{{"path":"{ROADMAP}"}}"#);
    assert_eq!(
        keys("roadmap-rows", &options, "", &files)[0].3,
        Some("1/I-NOPE-001#unknown".to_owned())
    );
    assert_eq!(
        targets("roadmap-rows", &options, "", &files),
        [Some(format!("{ROADMAP}:1"))]
    );
    for written in ["I-BASE-002-b", "I-BASE-002a", "I-BASE-0023"] {
        let found = one("| No | Record |", &format!("| 1 | {written} |"), "");
        assert_eq!(found.len(), 1, "{written}: {found:#?}");
        assert!(
            found[0]
                .3
                .contains(&format!("names {written}, which has no record")),
            "the identifier as it is written: {found:#?}"
        );
    }
}

#[test]
fn row_state_a_state_beside_a_record() {
    let header = "| No | Record | State | Note |";
    assert_eq!(
        one(header, "| 1 | `I-BASE-002` | `done` | |", ""),
        [state("1", "I-BASE-002", "State", "done")]
    );
    for empty in ["", "-", "---", "\u{2014}"] {
        let row = format!("| 1 | `I-BASE-002` | {empty} | |");
        assert_eq!(one(header, &row, ""), [], "{empty:?}");
    }
    assert_eq!(
        one("| Status | Record |", "| done | I-BASE-002 |", ""),
        [state("done", "I-BASE-002", "Status", "done")]
    );
    assert_eq!(
        one("| No | Record | status |", "| 1 | I-BASE-002 | done |", ""),
        [],
        "a header is compared with its letter case"
    );
    assert_eq!(
        one("| No | Record |", "| 1 | I-BASE-002 | done |", ""),
        [],
        "a cell without a header is none, as on GitHub"
    );

    let pattern = r#","state-columns":[],"state-patterns":["(?i)\\bmerged\\b"]"#;
    assert_eq!(
        one(header, "| 1 | `I-BASE-002` | done | |", pattern),
        [],
        "no state column"
    );
    let row = "| 1 | `I-BASE-002`, `I-ALPHA-ONE-001` | done | Merged in May |";
    assert_eq!(
        one(header, row, pattern),
        [state(
            "1",
            "I-BASE-002, I-ALPHA-ONE-001",
            "Note",
            "Merged in May"
        )]
    );
    let files = roadmap(&format!(
        "## Features\n\n{header}\n| --- | --- | --- | --- |\n{row}\n"
    ));
    let options = format!(r#"{{"path":"{ROADMAP}"{pattern}}}"#);
    assert_eq!(
        keys("roadmap-rows", &options, "", &files)[0].3,
        Some("1/Note#state".to_owned())
    );
    assert_eq!(
        targets("roadmap-rows", &options, "", &files),
        [Some(format!("{ROADMAP}:1"))]
    );
}

#[test]
fn a_record_in_another_column_is_not_the_record_of_the_row() {
    assert_eq!(
        one("| No | Needs | Record |", "| 1 | I-BASE-002 | |", ""),
        [no_record(5, "1")]
    );
}

#[test]
fn row_state_a_row_marked_as_not_built_that_names_a_record() {
    let files = roadmap(TEXT)
        .edit(
            ROADMAP,
            "| `later` | `F-ONE` |",
            "| `later` | `I-BASE-002` |",
        )
        .edit(
            ROADMAP,
            "| Night mode | | |",
            "| Night mode | | I-BASE-002 |",
        );
    assert_eq!(
        rows(OPTIONS, &files),
        [
            seen(
                "row-state",
                ROADMAP,
                Some(17),
                "row \"3\" names I-BASE-002 and is marked as not built by \"later\" in \"Decision\"; remove the mark, or remove the record from the row"
            ),
            seen(
                "row-state",
                ROADMAP,
                Some(35),
                "row \"4\" names I-BASE-002 and stands under \"### Later\", which marks it as not built; move the row out from under that heading, or remove the record from the row"
            ),
        ]
    );
    let found: Vec<Option<String>> = keys("roadmap-rows", OPTIONS, "", &files)
        .into_iter()
        .map(|(.., key)| key)
        .collect();
    assert_eq!(
        found,
        ["3/Decision#state", "4/### Later#state"].map(|key| Some(key.to_owned()))
    );
}

#[test]
fn the_marks_of_a_row_are_reported_once() {
    let more = r#","not-built-cells":{"State":["later"]}"#;
    let header = "| No | Record | State |";
    assert_eq!(one(header, "| 1 | none | later |", more), []);
    assert_eq!(
        one(header, "| 1 | I-BASE-002 | later |", more),
        [seen(
            "row-state",
            ROADMAP,
            Some(5),
            "row \"1\" names I-BASE-002 and is marked as not built by \"later\" in \"State\"; remove the mark, or remove the record from the row"
        )],
        "a mark in a state column"
    );

    let text = "## Features\n\n### Later\n\n| No | Record | Decision | State |\n| --- | --- | --- | --- |\n| 1 | I-BASE-002 | later | done |\n";
    let found: Vec<Option<String>> = keys("roadmap-rows", OPTIONS, "", &roadmap(text))
        .into_iter()
        .map(|(.., key)| key)
        .collect();
    assert_eq!(
        found,
        ["1/### Later#state", "1/State#state"].map(|key| Some(key.to_owned())),
        "the heading stands for the mark in the cell, and the state is another finding"
    );
}

#[test]
fn headings_are_read_as_markdown_does() {
    let table = "| No | Record |\n| --- | --- |\n| 1 | |\n";
    for text in [
        format!("## Features\n\n### Later\n\n ### Next\n\n{table}"),
        format!("## Features\n\n### Later\n\nNext\n---\n\n## Features\n\n{table}"),
        format!("## Features\n\n> ### Later\n\n{table}"),
        format!("## Work\n\n## Features ##\n\n## Features\n\n{table}"),
    ] {
        let found = rows(OPTIONS, &roadmap(&text));
        assert_eq!(found.len(), 1, "{text}\n{found:#?}");
        assert_eq!(found[0].0, "row-record", "{text}");
    }
    let row = "| No | Record |\n| --- | --- |\n| 2 | I-BASE-002 |\n";
    for end in ["Questions\n---------", " ## Questions", "# Questions"] {
        assert_eq!(
            rows(
                OPTIONS,
                &roadmap(&format!("## Features\n\n{row}\n{end}\n\n{table}"))
            ),
            [],
            "the section ends at {end}"
        );
    }
}

#[test]
fn a_line_break_separates_two_records_and_a_tab_after_a_fence_hides_nothing() {
    assert_eq!(
        one(
            "| No | Record |",
            "| 1 | `I-BASE-002`<br>`I-ALPHA-ONE-001` |",
            ""
        ),
        []
    );
    assert_eq!(
        rows(
            OPTIONS,
            &roadmap(
                "## Features\n\n```text\nx\n```\t\n\n| No | Record |\n| --- | --- |\n| 1 | |\n"
            )
        ),
        [no_record(9, "1")]
    );
}

#[test]
fn a_table_is_read_wherever_markdown_reads_one() {
    for table in [
        "No | Record\n--- | ---\n1 | none",
        "> | No | Record |\n> | --- | --- |\n> | 1 | |",
        "- The rows:\n\n    | No | Record |\n    | --- | --- |\n    | 1 | |",
        "| No | Record |\n| --- | --- |\n| 2 | I-BASE-002 |\n1 | none |",
    ] {
        let found = rows(OPTIONS, &roadmap(&format!("## Features\n\n{table}\n")));
        assert_eq!(found.len(), 1, "{table}\n{found:#?}");
        assert_eq!(found[0].0, "row-record", "{table}");
        assert!(found[0].3.starts_with("row \"1\" names no"), "{found:#?}");
    }
}

#[test]
fn roadmap_shape_a_row_that_stands_in_no_table() {
    let unread = |line: u32, first: &str| {
        seen(
            "roadmap-shape",
            ROADMAP,
            Some(line),
            &format!(
                "the line looks like the table row \"{first}\", but it stands in no table and is not read; remove what separates it from the table above, put a blank line between an HTML tag and the table, or write a header and a delimiter line with the same number of cells; if it is no row, move the | off the start of the line"
            ),
        )
    };
    let good = "## Features\n\n| No | Record |\n| --- | --- |\n| 1 | I-BASE-002 |\n";
    for (rest, expected) in [
        ("\n| 2 | |\n| 3 | I-NOPE-001 |\n", unread(7, "2")),
        ("<!-- a note -->\n| 2 | |\n", unread(7, "2")),
        ("\n| Name | Record |\n| --- |\n| 2 | |\n", unread(7, "Name")),
        ("\n      | 2 | |\n", unread(7, "2")),
        ("\n| | |\n", unread(7, "(empty)")),
        (
            "\n<details>\n<summary>More</summary>\n| No | Record |\n| --- | --- |\n| 2 | |\n</details>\n",
            unread(9, "No"),
        ),
        (
            "\n<br>\n| No | Record |\n| --- | --- |\n| 2 | |\n",
            unread(8, "No"),
        ),
        ("\nRun `ls\n| sort`.\n", unread(8, "sort`.")),
    ] {
        let files = roadmap(&format!("{good}{rest}"));
        assert_eq!(rows(OPTIONS, &files), [expected], "{rest}");
    }
    let files = roadmap(&format!("{good}\n| 2 | |\n"));
    assert_eq!(
        keys("roadmap-rows", OPTIONS, "", &files)[0].3,
        Some("unread/2".to_owned())
    );
    assert_eq!(
        targets("roadmap-rows", OPTIONS, "", &files),
        [Some(ROADMAP.to_owned())]
    );
    let headless = roadmap("## Features\n\n| No | Record |\n| 1 | I-BASE-002 |\n");
    assert_eq!(
        rows(OPTIONS, &headless),
        [unread(3, "No")],
        "one finding for a table without its delimiter line"
    );
    let outside = roadmap(&format!("| 0 | |\n\n{good}\n## Questions\n\n| 2 | |\n"));
    assert_eq!(rows(OPTIONS, &outside), [], "outside the section");
}

#[test]
fn roadmap_shape_a_table_without_a_row() {
    let files = roadmap("## Features\n\n| No | Record |\n| --- | --- |\n");
    assert_eq!(
        rows(OPTIONS, &files),
        [seen(
            "roadmap-shape",
            ROADMAP,
            Some(1),
            "docs/ledger/plans/site.md has no row in the table with the column \"Record\" under \"## Features\"; write a row for each feature, or turn the rule off"
        )]
    );
    assert_eq!(
        keys("roadmap-rows", OPTIONS, "", &files)[0].3,
        Some("rows".to_owned())
    );
}

#[test]
fn roadmap_shape_a_missing_heading_or_column() {
    let options = format!(r#"{{"path":"{ROADMAP}"}}"#);
    let files = roadmap("# The site\n\n## Work\n");
    assert_eq!(
        rows(&options, &files),
        [seen(
            "roadmap-shape",
            ROADMAP,
            None,
            "docs/ledger/plans/site.md has no heading \"## Features\"; write it above the feature table, or set the option heading"
        )]
    );
    assert_eq!(
        targets("roadmap-rows", &options, "", &files),
        [Some(ROADMAP.to_owned())]
    );
    assert_eq!(
        keys("roadmap-rows", &options, "", &files)[0].3,
        Some("heading".to_owned())
    );
    let files = roadmap("# The site\n\n## Features\n\n| No | Slice |\n| --- | --- |\n| 1 | a |\n");
    assert_eq!(
        rows(&options, &files),
        [seen(
            "roadmap-shape",
            ROADMAP,
            Some(3),
            "docs/ledger/plans/site.md has no table with the column \"Record\" under \"## Features\"; add the column, or set the option record-column"
        )]
    );
    assert_eq!(
        keys("roadmap-rows", &options, "", &files)[0].3,
        Some("record-column".to_owned())
    );
    let moved =
        format!(r###"{{"path":"{ROADMAP}","heading":"## Work","record-column":"Slice"}}"###);
    let text = "## Work\n\n| No | Slice |\n| --- | --- |\n| 1 | I-BASE-002 |\n";
    assert_eq!(rows(&moved, &roadmap(text)), []);
}

#[test]
fn option_errors_name_the_option() {
    for (options, message) in [
        (
            r#"{"path":""}"#,
            "option path is empty; name the plan file that holds the roadmap",
        ),
        (
            r#"{"path":"./site.md"}"#,
            r#"option path "./site.md" is not in normal form; write "site.md""#,
        ),
        (
            r#"{"path":"site.md","heading":"Features"}"#,
            r###"option heading "Features" is no heading line; write it as the file does, such as "## Features""###,
        ),
        (
            r###"{"path":"site.md","not-built-headings":["## Later"]}"###,
            r###"option not-built-headings has "## Later", which is no heading line below "## Features"; write a heading of the section as the file does, with more # than that"###,
        ),
        (
            r###"{"path":"site.md","heading":"## Features "}"###,
            r###"option heading "## Features " is no heading line; write it as the file does, such as "## Features""###,
        ),
        (
            r#"{"path":"site.md","not-built-cells":{"Decision":["no","`later`"]}}"#,
            r#"option not-built-cells has "`later`"; write the text of the cell without backticks and without white space around it, such as "later""#,
        ),
    ] {
        assert_eq!(
            error("roadmap-rows", options, "", &ledger()),
            format!("rule roadmap-rows: ledger/roadmap-rows {message}"),
            "{options}"
        );
    }
    let message = error(
        "roadmap-rows",
        r#"{"path":"site.md","state-patterns":["("]}"#,
        "",
        &ledger(),
    );
    assert!(
        message.contains("option state-patterns has the invalid pattern \"(\""),
        "{message}"
    );
}
