# T-183: Release 0.3.11 of the core and `frontend` 0.4.5

| Field | Value |
| --- | --- |
| Status | in progress |
| Release | core 0.3.11; `frontend` 0.4.5 |
| Writer | the lead |
| Reviewer | an independent review session |
| Depends on | T-179 to T-182 |
| Touches | every place that names a released version of the two, their changelogs, `docs/plan.md`, this task file |

## Goal

Release what the fifth batch brought: T-179 in the core, T-181 and T-182 in `frontend`. T-180 changes this repository's CI
alone. The other twelve plugins keep their versions, and the plugin interface stays as it is.

## Done when

- `scripts/release-check.sh 0.3.11`, with `--keep` for each plugin, exits 0.
- One round on the farm exits 0 on the pushed tip, with the components of all 13 plugins.
- T-182's counts on the trees of its consumers are written down and hold no surprise.
- An independent review compares the changelogs with the merged tasks.
- The workflows on `main` pass for the tagged commit itself, the two tags are pushed, and every published asset matches its
  checksum.

## Resume point

2026-12-31: the versions and changelogs are moved.
