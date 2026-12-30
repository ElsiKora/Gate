# T-174: Release 0.3.10 of the core and seven plugins

| Field | Value |
| --- | --- |
| Status | in progress |
| Release | core 0.3.10; `agents` 0.3.2, `frontend` 0.4.2, `ledger` 0.3.7, `markdown` 0.3.2, `nestjs` 0.3.8, `repository` 0.3.2, `typescript` 0.3.5 |
| Writer | the lead |
| Reviewer | an independent review session |
| Depends on | T-155 (step 1), T-159 to T-163, T-166 and T-168 to T-170 merged |
| Touches | every place that names a released version, the changelogs, `docs/plan.md`, this task file |

## Goal

Release what the third batch brought: the core with T-159 and T-166, and the seven plugins that changed. `git` links the
shared reader of fences through the format of the rule files, but its answers do not change, so it keeps its version with
`cdk`, `ci`, `docker`, `docs` and `node`. The plugin interface stays as it is.

Steps 2 and 3 of T-155 are not in it. They follow in a later `frontend`.

## Done when

- `scripts/release-check.sh 0.3.10`, with `--keep` for each plugin, exits 0.
- One round on the farm exits 0 on the pushed tip, with the components of all 13 plugins.
- An independent review compares the changelogs with the merged tasks.
- The workflows on `main` pass, the eight tags are pushed, and every published asset matches its checksum.

## Resume point

2026-12-30: the versions and changelogs are moved.
