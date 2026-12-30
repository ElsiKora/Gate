# `ledger/decisions`

ADRs have their sections and linked decisions, and the decision index agrees with the ADR coverage and the canonical files.

## What it checks and why

The decision index (`[plugins.ledger] options` `decisions`) lists every decision with its status and
canonical file; the ADR coverage table (`coverage`) lists the same decisions with the ADRs that cover
them. When the two drift apart, a reader cannot tell which ADR explains a decision, or whether a
decision still holds.

- `input`: the decision index or the coverage table is not tracked, reported at its path; the rule
  checks nothing else until both are. Create it, point the option at it, or turn the input off with `levels = { input = "off" }` and a `decision`.

- Rows of both tables start with `` | `D-``; each has four cells: the backticked identifier, the
  backticked status, the title (index) or a comma-separated list of backticked ADR file names
  (coverage), and the backticked canonical file. Fenced code and HTML comments are ignored.
- `record-shape`: a row without those four cells. `decision-status`: a status outside `statuses`.
  `record-unique`: an identifier listed twice in one table.
- `decision-coverage`: a decision only one table lists; a status or canonical file the tables
  disagree on; an ADR the coverage names that does not exist; an ADR that does not link the decision.
- `decision-body-status`: a decision whose status in its canonical file is not the one in the index.
  See [the decision's own status](#the-decisions-own-status).
- `decision-unlisted`: a decision that has an entry in a decisions file and no row in the index.
  See [decisions the index does not list](#decisions-the-index-does-not-list).
- `decision-canonical-file`: a canonical file, relative to `ledger-root`, that is not tracked.
- `adr-sections`: an ADR (`<adr-directory>/**/NNNN-*.md`, not `adr-template`) without exactly one
  line equal to each of `adr-sections`. `adr-linked-ids`: an ADR whose line starting with
  `linked-ids-prefix` names no backticked `D-` identifier.

Scope: project. Reads history: no. Aspects: `adr-linked-ids`, `adr-sections`,
`decision-body-status`, `decision-canonical-file`, `decision-coverage`, `decision-status`,
`decision-unlisted`, `input`, `record-shape`, `record-unique`.

### The decision's own status

The rules that trust the index would take a decision for accepted while its own text says it is only
proposed. So `decision-body-status` reads the entry of every decision of the index in its canonical
file, and reports one of these there:

- the file has no entry for the decision;
- the entry has no status line, or one that names none of `statuses`;
- the entry's status is not the one in the index.

An entry is a top-level `- ` item that starts with the backticked identifier, or a heading of any
level that starts with the identifier, with or without backticks:

```markdown
- `D-API-001`: Versioned routes.
  - Date: 2026-01-02
  - Status: `accepted`.

## D-API-002

- Status: superseded by `D-API-001`
```

- Fenced code and HTML comments are ignored. What a fence is stands on the [plugin page](README.md#fenced-code).
- A file may start several entries with one identifier, such as a list of its decisions above their
  headings. An entry without a status line is only a mention when another one has a status line.
  The first status that is not the one in the index is reported, even when another entry agrees.
- An item's entry ends at the next top-level list item of any kind or heading.
- A heading's entry ends at the next heading of any level, a subheading included. A status line under
  a subheading is not read, and the finding is then that the entry has no status.
- The status line is the first child line that starts with `status-prefix`. The children of an item
  are the lines indented like its outermost nested list items, or, when `status-prefix` does not
  start a list item, like its least indented line; a tab goes to the next multiple of four. The
  children of a heading are its lines without indentation. A status line nested under another child
  is not read.
- The status is the longest of `statuses` that the text after the prefix starts with, with or without
  backticks. Letter case counts: `Accepted` is not `accepted`. Text may follow it: `` `accepted` for the first release `` is `accepted`, and
  `` `superseded by D-API-001` `` is `superseded`.

A canonical file that is not tracked, or an index status outside `statuses`, is left to the aspects
that report it. The target of a finding is `<canonical path>:<identifier>`, such as
`docs/ledger/decisions/api.md:D-API-001`, so an exception covers one decision.

### Decisions the index does not list

A decision that is written down but missing from the index is unknown to everyone who reads the index.
So `decision-unlisted` reads the entries, in the two forms above, of every Markdown file below
`decision-directory` and of every canonical file the index names, and reports an entry whose identifier
has no row in the index.

- Only an entry with a status line counts. An entry without one is taken for a mention, such as a line
  in a list of related decisions.
- So a decision that has neither a row nor a status line is not seen. Give each decision a status line
  when you write it down; the rule then asks for its row.
- A heading without backticks counts only when the last part of its identifier starts with a digit, as in
  `## D-API-001`. `# D-API decisions` names an area.
- A second entry of a listed decision in a file that is not its canonical one is not reported, even with
  another status.
- One finding is reported for each identifier and file, at the first entry with a status line. Its target
  is `<path>:<identifier>`, so an exception covers one decision.
- An identifier in a malformed row of the index is left to `record-shape`, and one that only the
  coverage lists to `decision-coverage`.
- An example or a template in the directory belongs in fenced code or a comment.
- To turn the check off, set `levels = { decision-unlisted = "off" }` on the rule.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `ledger-root` | string | `"docs/ledger"` | The directory canonical files are relative to. |
| `decision-directory` | string | absent: `<ledger-root>/decisions` | The directory whose Markdown files hold decisions, relative to the project. A directory that does not exist or holds no Markdown file is no finding. |
| `adr-directory` | string | `"docs/adr"` | The directory of the ADRs. |
| `coverage` | string | `"docs/adr/decision-coverage.md"` | The ADR coverage table. |
| `adr-sections` | array of string | `["## Context", "## Decision", "## Consequences", "## Alternatives Considered", "## Verification"]` | The heading lines every ADR has once. |
| `statuses` | array of string | `["accepted", "deferred", "proposed", "rejected", "superseded"]` | The statuses a row may have. |
| `adr-template` | string | `"0000-template.md"` | The ADR template's file name, which is not an ADR. |
| `linked-ids-prefix` | string | `"- Linked ledger IDs:"` | The start of the ADR line that links decisions. |
| `status-prefix` | string | `"- Status:"` | The start of a decision's status line in its canonical file, without its indentation; not a heading. |

```toml
[rules]
"ledger/decisions" = { level = "error", options = { adr-directory = "docs/decisions" } }
```

## Example finding

`docs/adr/decision-coverage.md`:

```markdown
| `D-API-001` | `accepted` | `0001-api.md` | `decisions/api.md` |
```

with `docs/ledger/decisions/api.md` untracked:

```text
error ledger/decisions#decision-canonical-file docs/adr/decision-coverage.md:1
  D-API-001 references missing canonical file decisions/api.md
```

With `docs/ledger/decisions/api.md` tracked and its entry still proposed:

```text
error ledger/decisions#decision-body-status docs/ledger/decisions/api.md:2
  D-API-001 is proposed in its entry and accepted in docs/ledger/decision-index.md; write the same status in both
```

With an entry `D-API-009` in the same file, and no row for it:

```text
error ledger/decisions#decision-unlisted docs/ledger/decisions/api.md:3
  D-API-009 has an entry here and no row in docs/ledger/decision-index.md; add its row there and in docs/adr/decision-coverage.md, or remove the entry
```

## How to fix it

Make the index and the coverage list the same decisions with the same status and canonical file, give
each decision an entry with that status in its canonical file, add the row of an unlisted decision, add
the missing ADR sections or the `Linked ledger IDs` line, and create or rename the files the rows name.
