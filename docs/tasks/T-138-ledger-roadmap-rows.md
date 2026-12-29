# T-138: `ledger/roadmap-rows`: every roadmap row names its record or stands as not built

| Field | Value |
| --- | --- |
| Status | planned, after the first batch (T-127 to T-135) |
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

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny, the release build and the
  `ledger` component.
- No tag is pushed.

## Resume point

2026-12-29: planned by the lead, from the consumer's ask. It starts after the first batch.
