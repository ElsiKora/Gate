# T-130: `ledger/decisions` compares the decision's own status

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-29, not released yet) |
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
- An entry starts at a top-level `- ` item that starts with the backticked identifier
  (``- `D-AREA-001`: ...``), or at a heading of any level that starts with the identifier, with or
  without backticks (`## D-AREA-001`). The identifier matches whole: `D-AREA-0010` is not
  `D-AREA-001`.
- All entries of an identifier in the file count. One without a status line is a mention, as long as
  another has one. The first status that is not the one in the index is reported, even when another
  entry agrees. When no entry has a status line, the first one is reported.
- An item's entry ends at the next top-level list item or heading; a heading's entry ends at the next
  heading of any level.
- The status line is the first child line that starts with `status-prefix`, wherever it is among the
  children. The children of an item are its lines at the smallest indentation of a list item below it
  (of any line, when the prefix does not start a list item), and a tab goes to the next multiple of
  four; the children of a heading are its unindented lines. So a `- Status:` nested under another child is not read.
- The status is the longest of the rule's `statuses` that the text after the prefix starts with, after
  an optional opening backtick, and that ends there or before a character other than a letter, a
  digit, `-` or `_`. So `` `accepted`. ``, `accepted`, `` `accepted` for the first release `` and
  `` `superseded by D-AREA-002` `` are read, and `acceptedish` is not.

New option: `status-prefix`, a string, default `"- Status:"`. An empty value, one that starts
with white space and a heading are configuration errors.

### The aspect

One aspect, `decision-body-status`. All its findings are in the canonical file, where the fix
usually is, with the target `<canonical path>:<identifier>`, so an exception covers one decision and
not the whole file.

| Finding | Location | Key | Message |
| --- | --- | --- | --- |
| No entry | the canonical file | `<id>#entry` | `docs/ledger/decisions/api.md has no entry for D-API-001, although docs/ledger/decision-index.md names it as the canonical file; start one with a "- `D-API-001`: <title>" item or a "## `D-API-001`" heading` |
| No status | the entry's line; the status line when nothing follows the prefix | `<id>#status` | `D-API-001 has no status in its entry; write "- Status: `<status>`" directly below the entry's first line or beside its other fields, with the status docs/ledger/decision-index.md gives it (one of accepted, deferred, proposed, rejected, superseded)` |
| Unknown status | the status line | `<id>#status` | `D-API-001 has the status "Accepted" in its entry, which is not one of accepted, deferred, proposed, rejected, superseded; write the status docs/ledger/decision-index.md gives it` |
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

### Changes after the review

The independent review of `37e449ef` found nothing that must be fixed, four things that should be, and
nine nits. The lead decided the four:

- `blank_fenced`, which every ledger rule shares, closes a fence at a line with a Windows line ending.
  Rules that read such files can report text they skipped before; the changelog says so.
- The first entry of an identifier no longer simply wins (see "The entry").
- The depth of an item's children comes from its list items, not from a wrapped title, and a tab
  counts as in Markdown.
- A status that is none of `statuses` has a message of its own.

Eight nits are fixed: an item ends at any list marker, a heading is refused as `status-prefix`, the
no-entry message offers a heading with backticks, a test holds the targets, and four texts are
corrected. Left as it was: a fence indented by four spaces or more is not read as a fence, and three
backticks that open a line inside a sentence are. That is older code every ledger rule shares, and a
change can move findings of all of them, so it needs a task of its own; the page states the limit.

The prototype with the new rules gives the same 11 findings on the tree they came from, and no
decision in the four trees has more than one entry.

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny, the release build and the
  `ledger` component. Run tests with `-j 4` and `-- --test-threads=4`.
- Each exit code is read from cargo's own status.
- The agreed design, the tests and the round's exit codes are in this file.
- No tag is pushed. The lead releases.

## Results of the final round

On `614ad0ed`, on the farm with git 2.54.0: fmt 0, the release build 0, the `ledger` component 0,
`cargo test --locked -p gate` 0 and `cargo test --locked --workspace --exclude gate` 0; 1,774 passed,
0 failed, 7 ignored. Clippy found one function a line too long. `cargo deny` exits 1 only for the
three advisories that T-141 fixed on `main`.

On `940f9332`, with that function split and `main` merged in: clippy 0, the plugin's tests 0, and the
`gate` tests with the filters `ledger decision` 0. The reviewer confirmed the fix round.

## Resume point

2026-12-29: merged by the lead. The release is `ledger` 0.3.5.
