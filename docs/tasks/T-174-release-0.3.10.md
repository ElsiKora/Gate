# T-174: Release 0.3.10 of the core and seven plugins

| Field | Value |
| --- | --- |
| Status | done: released 2026-12-30 |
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

## Results

- **The round on `a9c2d53e`**, on the farm (2026-12-30): fmt, clippy, `cargo deny`, the release build and the components of
  all 13 plugins exit 0, and so does `cargo test --locked` for the whole workspace: 2,199 passed, none failed, 7 ignored.
  After it only changelogs, the README, the plan and task files changed.
- **The independent review of the release**: no fault in code or versions, one point in the texts that must be fixed (the
  family `nestjs/*` turns the new rule on) and six smaller ones. All are taken in.
- `scripts/release-check.sh 0.3.10`, with `--keep` for each plugin, exits 0: 147 places agree.

## Released

The tags stand on `fed67259`, whose two workflows on `main` passed. All eight release runs succeeded. Each downloaded
asset matches its published checksum, and the seven components equal the farm's build of `a9c2d53e` byte for byte.
`v0.3.10` is the latest release.

## Resume point

2026-12-30: done.
