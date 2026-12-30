# T-160: A code fence that is never closed in a ledger file is reported

| Field | Value |
| --- | --- |
| Status | planned, after the second batch |
| Release | a later `ledger` |
| Writer | a writer session on `task/T-160-ledger-unclosed-fence` |
| Reviewer | an independent review session |
| Depends on | T-147 merged |
| Touches | `plugins/ledger`, its pages and tests, `plugins/ledger/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

A fence that is never closed runs to the end of the file, in Markdown and in the `ledger` rules. Everything
below it is hidden from every rule, and none says so. A ledger can lose half its records from the checks
through one missing line.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Say which rule reports
   it and with which aspect, once per file, and what else a record that is hidden this way gives today.
   Measure on real ledgers, read-only, and record counts only here.
2. After the lead's yes, implement it, with tests for a fence at the top level, one inside a list item that
   ends with the item, and one that closes at the last line.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `ledger` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from T-147.
