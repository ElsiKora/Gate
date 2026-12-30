# T-153: The staged index is judged in every hook run, whatever a commit touches

| Field | Value |
| --- | --- |
| Status | planned, second batch |
| Release | a later core |
| Writer | a writer session on `task/T-153-whole-files-for-every-hook-run` |
| Reviewer | an independent review session |
| Depends on | nothing |
| Touches | `crates/gate-host`, `crates/gate`, their tests, the configuration guide, `CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

The guide advises `gate run <name> --staged` before a tool that stages files itself, with the tool as a
step. A consumer's trial of 0.3.8 found where that falls short:

- With `--staged`, a step of the root project is left out when the commit touches no file of that
  project. A commit that touches a nested project alone then runs no lint-staged.
- Without `--staged`, `[staged] whole-files` judges the index only when a step has `files = "staged"`.

The consumer now puts an empty step with `files = "staged"` in front of the suite, only to have the index
judged. No configuration should need that.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Compare at least:
   the switch on a suite; the index judged in every `gate run` that a commit hook starts; and a step
   that runs whatever the commit touches. Say what a run by hand does in each, and what changes for a
   repository that already sets `whole-files`.
2. After the lead's yes, implement it, with tests for a commit that touches a nested project alone.
3. Correct the guide's advice, including the case above.

## Done when

- One round on the farm exits 0 on the pushed tip.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from a consumer's trial of 0.3.8.
