# `ledger/decisions`

ADRs have their sections and linked decisions, and the decision index agrees with the ADR coverage.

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
- `decision-canonical-file`: a canonical file, relative to `ledger-root`, that is not tracked.
- `adr-sections`: an ADR (`<adr-directory>/**/NNNN-*.md`, not `adr-template`) without exactly one
  line equal to each of `adr-sections`. `adr-linked-ids`: an ADR whose line starting with
  `linked-ids-prefix` names no backticked `D-` identifier.

Scope: project. Reads history: no. Aspects: `adr-linked-ids`, `adr-sections`,
`decision-body-status`, `decision-canonical-file`, `decision-coverage`, `decision-status`, `input`,
`record-shape`, `record-unique`.

### The decision's own status

The rules that trust the index would take a decision for accepted while its own text says it is only
proposed. So `decision-body-status` reads the entry of every decision of the index in its canonical
file, and reports one of these there:

- the file has no entry for the decision;
- the entry has no status, or one that is none of `statuses`;
- the entry's status is not the one in the index.

An entry is a top-level list item that starts with the backticked identifier, or a heading of any
level that starts with the identifier, with or without backticks:

```markdown
- `D-API-001`: Versioned routes.
  - Date: 2026-01-02
  - Status: `accepted`.

## D-API-002

- Status: superseded by `D-API-001`
```

- The first entry of an identifier wins. Fenced code and HTML comments are ignored.
- An item's entry ends at the next top-level `- ` item or heading.
- A heading's entry ends at the next heading of any level, a subheading included. A status line under
  a subheading is not read, and the finding is then that the entry has no status.
- The status line is the first child line that starts with `status-prefix`. The children of an item
  are its lines at the smallest indentation below it; the children of a heading are its lines without
  indentation. A status line nested under another child is not read.
- The status is the longest of `statuses` that the line gives after the prefix, with or without
  backticks. Text may follow it: `` `accepted` for the first release `` is `accepted`, and
  `` `superseded by D-API-001` `` is `superseded`.

A canonical file that is not tracked, or an index status outside `statuses`, is left to the aspects
that report it. The target of a finding is `<canonical path>:<identifier>`, such as
`docs/ledger/decisions/api.md:D-API-001`, so an exception covers one decision.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `ledger-root` | string | `"docs/ledger"` | The directory canonical files are relative to. |
| `adr-directory` | string | `"docs/adr"` | The directory of the ADRs. |
| `coverage` | string | `"docs/adr/decision-coverage.md"` | The ADR coverage table. |
| `adr-sections` | array of string | `["## Context", "## Decision", "## Consequences", "## Alternatives Considered", "## Verification"]` | The heading lines every ADR has once. |
| `statuses` | array of string | `["accepted", "deferred", "proposed", "rejected", "superseded"]` | The statuses a row may have. |
| `adr-template` | string | `"0000-template.md"` | The ADR template's file name, which is not an ADR. |
| `linked-ids-prefix` | string | `"- Linked ledger IDs:"` | The start of the ADR line that links decisions. |
| `status-prefix` | string | `"- Status:"` | The start of a decision's status line in its canonical file, without its indentation. |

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

## How to fix it

Make the index and the coverage list the same decisions with the same status and canonical file, give
each decision an entry with that status in its canonical file, add the missing ADR sections or the
`Linked ledger IDs` line, and create or rename the files the rows name.
