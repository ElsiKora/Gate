# T-148: The advice after a plugin's own fault does not say "run again"

| Field | Value |
| --- | --- |
| Status | planned, after the first batch (T-127 to T-135) |
| Release | a later core |
| Writer | a writer session on `task/T-148-advice-after-a-plugin-fault` |
| Reviewer | an independent review session |
| Depends on | T-142 merged |
| Touches | `crates/gate-host` (how a failed plugin load is classed and stored), its tests, `CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

When a plugin that another commit pins traps in `describe`, the error advises running again. A trap
such as endless recursion comes back every time, so the advice sends the reader in a circle. The review
of T-142 found it; the run fails closed and names the plugin, so only the text is wrong.

## Scope

1. List the ways a plugin load can fail, and for each whether running again can help. Write the list
   in this file and message the lead before any code, because the classes are also stored.
2. Give each class its own advice, with a test for a trap and for a failure that can pass on its own,
   such as a download.

## Done when

- One round on the farm exits 0 on the pushed tip.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: planned by the lead, from T-142.
