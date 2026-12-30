# T-159: A plugin that cannot be instantiated for lack of memory is not stored as broken

| Field | Value |
| --- | --- |
| Status | planned, after the second batch |
| Release | a later core |
| Writer | a writer session on `task/T-159-instantiate-failure-not-stored` |
| Reviewer | an independent review session |
| Depends on | T-146, T-148 and T-157 merged |
| Touches | `crates/gate-host`, `crates/gate-runtime`, their tests, `CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

When a plugin that another commit pins does not load, the core stores the answer without it if the failure
is one that comes back every time. "Cannot instantiate" counts as such a failure. A machine without memory
can cause it as well, and then a wrong answer stays stored until the core's version changes. The rule
`git/main-history` then reports more than it should, never less; T-148's file describes how.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Say which causes of a
   failed instantiation the runtime can tell apart, such as a missing import against a refused allocation.
   Whatever it cannot tell apart is not stored.
2. After the lead's yes, implement it, with a test for each class.

## Done when

- One round on the farm exits 0 on the pushed tip.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from T-148.
