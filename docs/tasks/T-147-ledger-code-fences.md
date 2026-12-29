# T-147: The `ledger` rules read code fences as Markdown does

| Field | Value |
| --- | --- |
| Status | planned, after the first batch (T-127 to T-135) |
| Release | a later `ledger` |
| Writer | a writer session on `task/T-147-ledger-code-fences` |
| Reviewer | an independent review session |
| Depends on | T-130 merged |
| Touches | `plugins/ledger` (`text.rs`, its tests, the pages that describe fences), `plugins/ledger/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

Every `ledger` rule blanks fenced code before it reads a file, through one shared function. That
function differs from Markdown in two cases, found in the review of T-130:

- A fence indented by four or more spaces, as inside a list item whose children are indented by four,
  is not seen as a fence. Its content is read, so a `- Status:` inside an example counts.
- A line that starts with an inline span of three backticks is taken for an opening fence that never
  closes. The rest of the file is blanked, and a rule passes or reports what it should not.

## Scope

1. Compare the function with the CommonMark rules for fences, and list every difference here.
2. Correct them, with a test for each. Measure on real ledgers, read-only, which findings change, and
   record counts only.
3. Say in the changelog which files can get new findings.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `ledger` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: planned by the lead, from T-130.
