# T-138: `ledger/roadmap-rows`: every roadmap row names its record or stands as not built

| Field | Value |
| --- | --- |
| Status | reviewed twice; waiting for the full round |
| Release | a later `ledger` |
| Writer | a writer session on `task/T-138-ledger-roadmap-rows` |
| Reviewer | an independent review session |
| Depends on | T-130 merged (both touch `plugins/ledger`) |
| Touches | `plugins/ledger` (a new rule, its page and tests, the README), `plugins/ledger/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

Consumers keep a roadmap in a plan file: a table of features, each row naming the implementation
record that builds it. Some rows also carry a state written by hand. When a row names a record, the
record already holds the state, so the two drift apart, and two consumers' roadmaps have drifted
already. `ledger/review-progress` is a generator: it writes a table from the roadmap and judges
nothing. So the check gets a rule of its own.

The rule demands two things:

- Each row of the feature table either names an implementation record that exists, or stands under
  a heading that an option lists as "not built".
- A row that names a record carries no state of its own. The record is the only place for the
  state.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. It covers:
   - **Options.** The plan file, the table's heading, the column that names the record, the record
     source, the "not built" headings, and the column or pattern that counts as a hand-written
     state. Name each one and its default.
   - **Records.** How records are read: from `implementation`, as the other ledger rules read
     them.
   - **Aspects.** For example:
     - `row-record`: the row names no record and stands under no "not built" heading;
     - `unknown-record`: the row names a record that does not exist;
     - `row-state`: the row names a record and also carries a state of its own.
     Name each aspect's target and its message.
   - **Old data.** A consumer's existing rows may fail. Say how it moves its roadmap to the new
     shape, or keeps the rule off until it has.
2. After the lead's yes, implement it, with synthetic fixtures for each aspect and for a passing
   roadmap, including a row under a "not built" heading.
3. Write the rule page, add the rule to the README, and add an `## Unreleased` entry to the
   changelog. The rule goes in no preset.

## Design (approved by the lead with one change, 2026-12-30)

### What real roadmaps look like

Read-only, three consumer roadmaps with a table that names implementation records:

| | Rows | Name a record | Others |
| --- | --- | --- | --- |
| Feature table, record column `Record` | 128 | 93 | 35, marked `later` or `no` in a column `Decision`; `later` names a follow-up |
| Queue, record column `Implementation owner` | 66 | 66 | 0 |
| Queue, record column `Implementation owner`, the identifier followed by a link | 193 | 193 | 0 |

A fourth table, of 4 rows, has a column that tells the state in prose beside the record.

The feature table keeps all its rows under one heading, so headings alone cannot say what is not built.
The design adds a second way: values of a column.

### Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `path` | string | required | The plan file, relative to the project, in normal form. |
| `heading` | string | `"## Features"` | The heading line of the section whose tables are read, up to the next heading of its level or above. |
| `record-column` | string | `"Record"` | The header of the column that names the record. |
| `not-built-headings` | array of string | `[]` | Heading lines inside the section; the rows below one, up to the next heading of its level or above, need no record. |
| `not-built-cells` | table of arrays | `{}` | By column header, the cell values that mark a row as not built, such as `{ Decision = ["later", "no"] }`, compared as written, with or without backticks. |
| `state-columns` | array of string | `["State", "Status"]` | Columns that hold a state written by hand. |
| `state-patterns` | array of string | `[]` | Patterns that find a state in any cell of the row, in the dialect of `pending-patterns`. |

The records are those of `[plugins.ledger] options` `implementation`, read as the other rules read them.
Without `path` the run stops with a configuration error (exit 2), as `ledger/closing-notes` does without
`field`. So the rule stays off until a project names its roadmap, and no preset turns it on.

### How a table is read

- Fenced code and HTML comments are ignored. A table is a header line, a delimiter line and the lines below
  that start with `|`. `\|` does not split a cell.
- Tables of the section without the record column are left alone, so a legend can stand there.
- A row names every identifier `I-...` in its record cell: bare, in backticks or as a link's text. One row may
  name several records.
- A row is known by its first cell, with links reduced to their text and markup removed. When two rows have
  the same first cell, an exception for it covers both.

### Aspects

| Aspect | When | Location | Key | Message |
| --- | --- | --- | --- | --- |
| `input` | `path` or the implementation file is not tracked | the file | as in the other rules | as in the other rules |
| `roadmap-shape` | the file has no such heading | the file | `heading` | `docs/ledger/plans/site.md has no heading "## Features"; write it above the feature table, or set the option heading` |
| `roadmap-shape` | no table of the section has the record column | the heading | `record-column` | `docs/ledger/plans/site.md has no table with the column "Record" under "## Features"; add the column, or set the option record-column` |
| `row-record` | the row names no record and is not marked as not built | the row | `<row>#record` | `row "17" names no implementation record in "Record"; name the record that builds it, or mark the row as not built the way not-built-headings or not-built-cells says` |
| `unknown-record` | a named record does not exist | the row | `<row>/<id>#unknown` | `row "17" names I-SITE-HOME-016, which has no record in docs/ledger/implementation-slices.md; correct the identifier or write the record` |
| `row-state` | the row names a record, and a state column has text or a pattern matches, or the row is marked as not built (the lead's change) | the row | `<row>/<column>#state`, `<row>/<heading>#state` for a heading | `row "17" names I-SITE-HOME-016 and also has a state of its own in "State": "done"; the record holds the state, so remove it here` |

The target of the row aspects is `<path>:<row>`, so an exception covers one row; that of `roadmap-shape` is
the path. A state cell that is empty or holds only dashes has no state. A row without the record cell, because
it is too short, is a `row-record` finding.

`roadmap-shape` is not in the scope's examples. Without it, a renamed heading or column would turn the rule
off without a word.

### Old data

- The rule is off until a project names its roadmap.
- To move: name the record in each row that has one, mark the other rows by a heading or by a cell, then
  delete the state column.
- To start before that: the level `warning`, or `gate baseline write`, whose entries fall away row by row.
- With `Decision = ["later", "no"]` the 128 rows of the feature table pass, and so do the 66 and the 193 rows
  of the queues. Every record they name exists. In the fourth table one row of 4 names no record.

### What stays unseen

- A state in prose, unless a pattern finds it. A state column with another name, unless it is listed.
- A record that no row names.
- A table without a `|` at the start of its lines.
- Records of another repository: a table of those would only give `unknown-record`.

### Code

A new module `rules/roadmap_rows.rs` with the table reader, and the rule's entry in `lib.rs`. The records come
from the call's shared `Ledger`. `ledger/review-progress` keeps its own options and its own reading of the
queue.

### Tests

Synthetic fixtures: a passing roadmap with a row under a "not built" heading, one marked by a cell and one with
two records; each finding of the table above with line, key and target; a missing `path` as an error; a legend
table; an escaped `|`; an identifier as a link; a table in a fence; a section that ends at the next heading of its
level; an empty and a dashed state cell; a pattern that does not compile. The preset test lists the rule among
those left out.

### The lead's answers

Yes to all three, with one change: a row that is marked as not built and names a record is a `row-state`
finding, for a cell and for a heading alike, and the message offers both ways out. Measured before the
code: of the 35 marked rows of the one roadmap that marks rows, 0 name a record.

A project that turns on `"ledger/*"` has to set `path` or turn the rule off, as for the other rules with a
required option. The changelog says so.

### The questions were

1. `not-built-cells` beside `not-built-headings`: yes? Without it the largest feature table has to be cut into
   three.
2. `roadmap-shape` as a fourth aspect: yes?
3. One roadmap for each project (`path` is one string): enough?

### Changes after the review

The independent review of `c6389582` found two things that must be fixed, four that should be, and nine
small ones. The first two, rows that the reader dropped without a finding, came from a table reader of its
own. The rule now reads the file through `pulldown-cmark`, which T-147 brought into the plugin, and not
through a better reader of lines: the rule then sees the tables a reader of the page sees, and only a `|`
line outside every table is left to report. The roadmap is one file and is parsed once. That replaces the
section "How a table is read" above:

- Headings, tables, quotes, lists, comments and escaped `|` are what GitHub reads. A row without its first
  `|` belongs to its table, a table in a quote or a list item is read, and a setext or indented heading ends
  the section.
- A line of the section that starts with `|` and stands in no table is a `roadmap-shape` finding (key
  `unread/<first cell>`), and so is a section whose tables hold no row (key `rows`).
- An identifier counts whole, as it is written: `I-BASE-002-b` is not `I-BASE-002`.
- The marks of a row, a heading and a cell, give one finding. A row of empty cells is named `(empty)`.
- A heading option with white space around it and a value of `not-built-cells` with backticks are
  configuration errors, since neither could match.
- The page says what the rule does not see and that headers are compared with their letter case.

After the second look: a table right below an HTML tag is reported, `<br>` separates two records, a tab after
a closing fence hides nothing, and a table without its delimiter line gives one finding.

Left: `**later**` as a value of `not-built-cells` loads and never matches, but its rows are then reported.
Also the row in `docs/plan.md`, which is the lead's, and N5, `\\|`, where the parser decides now. The review's N6, `<!--` in inline code that starts a
comment, no longer concerns this rule; the shared function `comments` still has it.

### Results of the short run

The run on `fb474af2` is in the task file of T-147. The component gives no finding on the feature table (128 rows)
and on the two queues (66 and 193 rows), each with its columns named in the options. A synthetic roadmap of 9,000
rows with 9,000 records takes 0.73 billion units of fuel (measured by the lead); the limit is 1,000 billion.

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny, the release build and the
  `ledger` component.
- No tag is pushed.

## Resume point

2026-12-29: planned by the lead, from the consumer's ask. It starts after the first batch.

2026-12-30: the design above is written on `task/T-138-ledger-roadmap-rows`, a branch cut from
`task/T-152-ledger-required-record-fields`. No product code before the lead's yes.

2026-12-30: approved; the rule, its tests, page, README, guide and changelog are written on top of T-152.
Nothing is compiled yet. Next: a short run on the farm, then the review.

2026-12-30, later: reviewed; the fix round is written, on top of T-152's. Next: a run on the farm.

2026-12-30, last: the short run and the comparison are done, see the results above. Next: the full round on the top
of the stack, together with other finished tasks; then the lead merges.
