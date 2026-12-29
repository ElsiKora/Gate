# T-144: The generated workflow judges every push to main

| Field | Value |
| --- | --- |
| Status | planned, after the first batch (T-127 to T-135) |
| Release | a later core |
| Writer | a writer session on `task/T-144-ci-every-push-to-main-judged` |
| Reviewer | an independent review session |
| Depends on | T-131 merged |
| Touches | `crates/gate-host/src/sync` (the generated workflow), its tests and guide page, `CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

The workflow that `gate sync` generates puts every run of a branch in one concurrency group. On the
default branch a running job is not cancelled, but GitHub keeps only one waiting run in a group and
drops the older one. So when three pushes to main come quickly, the second push's run can be dropped,
and the rules that judge a pushed range never see its commits.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Compare at least a
   group per commit on the default branch with a range that starts at the last judged commit. Say
   what each costs, and check GitHub's documentation for the behaviour named above.
2. After the lead's yes, implement it, with a test of the generated file, and say in the changelog
   that `gate sync` rewrites it.

## Done when

- One round on the farm exits 0 on the pushed tip.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: planned by the lead, from the review of T-131.
