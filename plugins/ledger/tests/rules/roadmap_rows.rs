//! `ledger/roadmap-rows`.

use crate::{Files, IMPLEMENTATION, error, findings, input, keys, ledger, seen, targets};

const ROADMAP: &str = "docs/ledger/plans/site.md";

/// The options of the passing roadmap: a "not built" heading and a "not built" cell.
const OPTIONS: &str = r####"{"path":"docs/ledger/plans/site.md","not-built-headings":["### Later"],"not-built-cells":{"Decision":["later","no"]}}"####;

const TEXT: &str = "\
# The site

| No | Outside the section |
| --- | --- |
| 9 | no record |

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
        [no_record(17, "3"), no_record(29, "4"), no_record(35, "5")]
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

    let pattern = r#","state-columns":[],"state-patterns":["(?i)\\bmerged\\b"]"#;
    assert_eq!(
        one(header, "| 1 | `I-BASE-002` | done | |", pattern),
        [],
        "no state column"
    );
    assert_eq!(
        one(
            header,
            "| 1 | `I-BASE-002`, `I-ALPHA-ONE-001` | done | Merged in May |",
            pattern
        ),
        [state(
            "1",
            "I-BASE-002, I-ALPHA-ONE-001",
            "Note",
            "Merged in May"
        )]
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
                Some(29),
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
fn a_mark_in_a_state_column_is_reported_once() {
    let more = r#","not-built-cells":{"State":["later"]}"#;
    let header = "| No | Record | State |";
    assert_eq!(one(header, "| 1 | none | later |", more), []);
    assert_eq!(one(header, "| 1 | I-BASE-002 | later |", more).len(), 1);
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
            r####"option not-built-headings has "## Later", which is no heading line below "## Features"; write a heading of the section, such as "### Later""####,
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
