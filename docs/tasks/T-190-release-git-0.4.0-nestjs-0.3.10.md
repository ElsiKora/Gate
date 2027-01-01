# T-190: Release `git` 0.4.0 and `nestjs` 0.3.10

| Field | Value |
| --- | --- |
| Status | in progress |
| Release | `git` 0.4.0; `nestjs` 0.3.10 |
| Writer | the lead |
| Reviewer | an independent review session |
| Depends on | T-093, T-096 |
| Touches | every place that names a released version of the two, their changelogs, `docs/plan.md`, this task file |

## Goal

Release T-096 in `git` and T-093 in `nestjs`. The core stays at 0.3.13, the other eleven plugins keep their versions, and the
plugin interface stays as it is.

## Done when

- `scripts/release-check.sh 0.3.13`, with `--keep` for each plugin, exits 0.
- One round on the farm exits 0 on the pushed tip, with the components of all 13 plugins.
- The findings of `nestjs/wrappers` on trees in use equal those of 0.3.9 while the new option is off.
- An independent review compares the changelogs with the merged tasks.
- The workflows on `main` pass for the tagged commit itself, the two tags are pushed, and every published asset matches its
  checksum.

## Resume point

2027-01-01: the versions and changelogs are moved.
