# `ledger/roadmap-rows`

Every roadmap row names its implementation record or is marked as not built, and leaves the state to the record.

## What it checks and why

A roadmap lists features, and its rows name the implementation records that build them. A row without
a record is a feature that nobody builds and nobody misses. A state written beside a record, such as
`done`, repeats what the record says and is wrong as soon as only one of the two changes. So the record is
the only place for the state.

The rule reads the tables of one section (`heading`) of one file (`path`). `path` is required: enabled
without it, the run stops with a configuration error (exit 2).

- `input`: a file the rule reads that is not tracked (`path` and `[plugins.ledger] options`
  `implementation`), reported at its path; the rule checks nothing else until it is. Create it, point the
  option at it, or turn the input off with `levels = { input = "off" }` and a `decision`.
- `roadmap-shape`: the file has no such heading, no table below it has the record column, the tables that
  have it hold no row, or a line of the section starts with `|` and stands in no table. That is so below a
  blank line that cuts a table in two, and right below an HTML tag such as `<details>`, which needs a blank
  line after it. Otherwise the rule would go quiet about rows it does not read.
- `row-record`: a row that names no implementation record and is not marked as not built.
- `unknown-record`: a row that names an implementation record that does not exist.
- `row-state`: a row that names a record and has a state of its own: a text in one of `state-columns`, a
  cell that one of `state-patterns` matches, or a mark that says the row is not built.

A row is marked as not built by a heading of `not-built-headings` above it or by a cell value of
`not-built-cells`. `later` beside a record is a state written by hand like any other, so such a row has to
lose the mark or the record.

The file is read as GitHub shows it:

- The section ends at the next heading of its level or above. A "not built" heading holds up to the next
  heading of its own level or above. When `heading` stands twice, both sections are read. Headings in a
  quote or a list do not count. A line of `---` right below a line of text makes that text a heading, too.
- Fenced code and HTML comments are ignored.
- A table may stand in a quote or a list item, and its lines may leave out the outer `|`. A table without the
  record column is left alone, so a legend can stand in the section. A cell beyond the header is dropped.
- A cell and a column header are their text, without links, backticks and emphasis, and are compared with
  their letter case: `status` is not `Status`.
- A row names every `I-` identifier in its record cell, and may name several.
- A state cell that is empty or holds only dashes has no state.
- A row is known by its first cell that is not empty. The target of a finding is `<path>:<row>`, so an
  exception covers one row, or every row with the same first cell; that of `roadmap-shape` is the path.

What the rule does not see: a state in prose or in a column that neither `state-columns` nor
`state-patterns` names, a record that no row names, and a line without a first `|` that stands in no table.

The records are the implementation records of the [plugin page](README.md#records).

Scope: project. Reads history: no. Aspects: `input`, `roadmap-shape`, `row-record`, `row-state`,
`unknown-record`.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `path` | string | required | The plan file that holds the roadmap, relative to the project, in normal form. |
| `heading` | string | `"## Features"` | The heading line of the section whose tables are read. |
| `record-column` | string | `"Record"` | The header of the column that names the implementation record. |
| `not-built-headings` | array of string | `[]` | Heading lines inside the section, below its level; the rows below one need no record. |
| `not-built-cells` | table of arrays of string | `{}` | By column header, the texts of a cell that mark a row as not built, without markup. |
| `state-columns` | array of string | `["State", "Status"]` | The headers of the columns that hold a state written by hand. |
| `state-patterns` | array of string | `[]` | Patterns that find a state in the text of any cell of a row; `\d`, `\w` and `\b` are ASCII. |

```toml
[rules]
"ledger/roadmap-rows" = { level = "error", options = { path = "docs/ledger/plans/site.md", not-built-cells = { Decision = ["later", "no"] } } }
```

## Example finding

`docs/ledger/plans/site.md`:

```markdown
## Features

| No | Feature | Decision | State | Record |
| --- | --- | --- | --- | --- |
| 1 | Home page | yes | done | `I-SITE-HOME-001` |
| 2 | Search | yes | | |
| 3 | Night mode | later | | |
```

```text
error ledger/roadmap-rows#row-state docs/ledger/plans/site.md:5
  row "1" names I-SITE-HOME-001 and also has a state of its own in "State": "done"; the record holds the state, so remove it here
error ledger/roadmap-rows#row-record docs/ledger/plans/site.md:6
  row "2" names no implementation record in "Record"; name the record that builds it, or mark the row as not built the way not-built-headings or not-built-cells says
```

## How to fix it

Name in each row the record that builds the feature. Mark the other rows as not built, by a heading or by a
cell, and name that heading or cell value in the options. Then delete the state column: whoever wants the
state reads the record.

A roadmap with many rows to correct starts with the rule at `warning`, or with a
[baseline](../../../docs/guide/configuration.md#baselines) whose entries fall away row by row.
