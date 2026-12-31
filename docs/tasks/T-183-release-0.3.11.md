# T-183: Release 0.3.11 of the core and `frontend` 0.4.5

| Field | Value |
| --- | --- |
| Status | done: released 2026-12-31 |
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

## Results

- **The round on `f3abb727`**, on the farm (2026-12-31): fmt, clippy, `cargo deny`, the release build, the components of all 13
  plugins and every test of the workspace exit 0; tests passed 2297 failed 0 ignored 7. After it only documents changed.
- **The independent review**: no fault in the joined code, one false sentence in the upgrade note (compiled plugins are not
  compiled again) and five smaller points in the texts. All are taken in.
- **T-182's counts**: no finding changes on the trees of its two consumers.
- `scripts/release-check.sh 0.3.11`, with `--keep` for each plugin, exits 0: 147 places agree.

## Released

The tags stand on `be56c480`, whose two workflows on `main` passed. Both release runs succeeded. Each downloaded asset
matches its published checksum, and `frontend` equals the farm's build of `f3abb727` byte for byte. `v0.3.11` is the latest
release. Gate checks itself with it: `gate lock`, `gate sync` and `gate check` exit 0, and sync writes no file.

## Resume point

2026-12-31: done.
