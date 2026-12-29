# T-140: `ledger/decisions` reports a decision that the index does not list

| Field | Value |
| --- | --- |
| Status | planned, after the first batch (T-127 to T-135) |
| Release | a later `ledger` |
| Writer | a writer session on `task/T-140-ledger-decisions-not-indexed` |
| Reviewer | an independent review session |
| Depends on | T-130 merged: it adds the reader of a decision's entry |
| Touches | `plugins/ledger` (`ledger/decisions`, its page and tests), `plugins/ledger/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

`ledger/decisions` starts from the decision index: with T-130 it follows each row to the decision's
entry in its canonical file. The other direction is open. A decision written in a decisions file but
missing from the index passes every rule, so nobody who reads the index knows it exists. A consumer
carried such a decision through six commits before another check found it by chance.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. It covers:
   - **Files.** Which files hold decisions: those the index names as canonical, or those below an
     option's folder. A new file that no row names is exactly the missed case, so the folder is
     probably needed. Name the option and its default.
   - **Entries.** T-130's two forms, a list item or a heading that starts with the identifier. Say how
     a mention of another decision in the same form, such as a list of related decisions, is told
     apart from an entry. Measure it on real ledgers, read-only, and record only counts here.
   - **Finding.** The aspect, its location, target and message, and whether it is on by default.
2. After the lead's yes, implement it. Fixtures: an entry with no row, in a named file and in a file
   that no row names; a mention that is no entry; a passing tree.
3. Update the rule page and the changelog.

## Done when

- One round on the farm exits 0 on the pushed tip for fmt, clippy, test, deny, the release build and
  the `ledger` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: planned by the lead, from a consumer's ask. It starts after the first batch.
