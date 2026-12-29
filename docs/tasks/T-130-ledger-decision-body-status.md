# T-130: `ledger/decisions` compares the decision's own status

| Field | Value |
| --- | --- |
| Status | in progress |
| Release | next `ledger` (0.3.5) |
| Writer | a writer session on `task/T-130-ledger-decision-body-status` |
| Reviewer | an independent review session |
| Depends on | `main` at `3d306116` or later |
| Touches | `plugins/ledger` (`ledger/decisions`, its page and tests), `plugins/ledger/CHANGELOG.md`, one end-to-end test in `crates/gate/tests/plugins.rs`, `docs/plan.md`, this task file |

## Goal

`ledger/decisions` compares the decision index with the ADR coverage table, including each
decision's status. Each decision is also written in its canonical file, which the index names, and
that entry carries a status of its own:

```markdown
- `D-AREA-001`: Short title.
  - Status: `proposed`.
```

Nobody compares that status. A consumer set a decision to `proposed` in its canonical file but left
`accepted` in the index and in the coverage. The check passed, and every rule that trusts the
index, such as `agents/rule-owner`, went on treating the decision as accepted.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. It covers:
   - **The entry.** How the rule finds a decision's entry in its canonical file: a list item that
     starts with the backticked identifier, or a heading that starts with the identifier, with or
     without backticks. The entry's status line is the first child line that starts with a
     configurable prefix, `- Status:` by default; the status is read by its first words, and its
     backticks are optional.
   - **Aspect.** One new aspect, for example `decision-body-status`, with three findings:
     - the canonical file has no entry for the decision;
     - the entry has no status line;
     - the entry's status differs from the index.
     Name the target for each, and write the messages.
   - **Old data.** Whether the aspect is on by default. A consumer whose canonical files are
     written another way would get new findings, so the lead decides. If it is on, the changelog
     says how to turn it off.
2. After the lead's yes, implement it, with synthetic fixtures for each finding and for a passing
   tree. Include an entry whose status line is not the first child, and a canonical file that holds
   several decisions.
3. Update the rule page, and add an `## Unreleased` section to `plugins/ledger/CHANGELOG.md`.
4. Change nothing else: not the core, not the interface, and no other aspect of `ledger/decisions`.

## Design (approved by the lead, 2026-12-29)

### What real ledgers look like

A throwaway script read the decision index and the canonical files of four consumer trees (three
projects, one of them counted before and after a move), 901 decisions in all, and counted the
findings each shape would give:

| Shape | Tree 1 (8) | Tree 2 (7) | Tree 3 (843) | Tree 4 (43) |
| --- | --- | --- | --- | --- |
| List item, whole backticked status (as Scope 1 first said) | 8 | 7 | 17 | 43 |
| List item or heading, whole backticked status | 8 | 7 | 17 | 2 |
| List item or heading, status read by its first words | 0 | 0 | 11 | 0 |

Three of the four trees write a decision as a heading, not as a list item, and two of them write the
status without backticks:

```markdown
## D-AREA-001

- Status: accepted
```

So the shape Scope 1 first asked for would report every decision of those three trees. The design is
the third row, and Scope 1 now says so. Its 11 findings are true ones: 8 decisions with no entry in their canonical file (only a table
row), and 3 entries with no status line.

### The entry

- The rule reads the canonical file the index names, `<ledger-root>/<canonical>`, once per file, with
  fenced code and HTML comments blanked. It goes by the index alone, so a decision the coverage does
  not list is still compared.
- An entry starts at a top-level list item that starts with the backticked identifier
  (``- `D-AREA-001`: ...``), or at a heading of any level that starts with the identifier, with or
  without backticks (`## D-AREA-001`). The identifier matches whole: `D-AREA-0010` is not
  `D-AREA-001`. The first entry of an identifier wins, as in the records.
- An item's entry ends at the next top-level `- ` item or heading; a heading's entry ends at the next
  heading of any level.
- The status line is the first child line that starts with `status-prefix`, wherever it is among the
  children. The children of an item are its lines at the smallest indentation below it; the children
  of a heading are its unindented lines. So a `- Status:` nested under another child is not read.
- The status is the longest of the rule's `statuses` that the text after the prefix starts with, after
  an optional opening backtick, and that ends there or before a character other than a letter, a
  digit, `-` or `_`. So `` `accepted`. ``, `accepted`, `` `accepted` for the first release `` and
  `` `superseded by D-AREA-002` `` are read, and `acceptedish` is not.

New option: `status-prefix`, a string, default `"- Status:"`. An empty value is a configuration error.

### The aspect

One aspect, `decision-body-status`. All three findings are in the canonical file, where the fix
usually is, with the target `<canonical path>:<identifier>`, so an exception covers one decision and
not the whole file.

| Finding | Location | Key | Message |
| --- | --- | --- | --- |
| No entry | the canonical file | `<id>#entry` | `docs/ledger/decisions/api.md has no entry for D-API-001, although docs/ledger/decision-index.md names it as the canonical file; start one with a "- `D-API-001`: <title>" item or a "## D-API-001" heading` |
| No status | the entry's line; the status line when it holds no known status | `<id>#status` | `D-API-001 has no status in its entry; write "- Status: `<status>`" directly below the entry's first line or beside its other fields, with the status docs/ledger/decision-index.md gives it (one of accepted, deferred, proposed, rejected, superseded)` |
| Another status | the status line | `<id>#differs` | `D-API-001 is proposed in its entry and accepted in docs/ledger/decision-index.md; write the same status in both` |

Nothing is reported twice:

- a canonical file that is not tracked is left to `decision-canonical-file` and `decision-coverage`,
  which report it already;
- an index status outside `statuses` is not compared; `decision-status` reports it.

### Old data

On, at the level of the rule, like every other aspect. A plugin gives an aspect no level of
its own, and a preset that turned it off would leave the gap this task closes open for everyone who
extends it. The first consumer trees get 0, 0, 11 and 0 findings. A ledger written another way sets
`status-prefix`, or turns the aspect off; the changelog says so under its own heading:

```toml
[rules]
"ledger/decisions" = { level = "error", levels = { decision-body-status = "off" }, decision = "D-AREA-001" }
```

(`decision` is needed only under `[decision-policy] require-decision`.)

### Code

`plugins/ledger/src/rules/decisions.rs` gets the option, the aspect and the comparison; a new module
`plugins/ledger/src/entry.rs` reads the entries of a file; `Findings` in `catalog.rs` gets an
optional target. The existing fixture's canonical file has an entry with no status, so it gains one.

### The lead's answers

Yes to both entry forms, to the status read by its first words with optional backticks, and to the
aspect on by default at the rule's level. The lead added: the page says that a heading's entry ends at
the next heading of any level; tests for a status that goes on after its word, for an identifier that
starts another one, and for an exception by target that covers one decision of a file.

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny, the release build and the
  `ledger` component. Run tests with `-j 4` and `-- --test-threads=4`.
- Each exit code is read from cargo's own status.
- The agreed design, the tests and the round's exit codes are in this file.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: the design is approved; the code, tests, page and changelog are on
`task/T-130-ledger-decision-body-status`. Nothing has been compiled or tested yet: the two queued runs
were stopped before they started, because builds move to a build farm. Next: the lead sends the farm
command; run the round on the pushed tip, record its exit codes here, then the lead starts the
independent review.
