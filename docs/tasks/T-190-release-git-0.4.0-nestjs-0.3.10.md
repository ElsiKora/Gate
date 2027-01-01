# T-190: Release `git` 0.4.0 and `nestjs` 0.3.10

| Field | Value |
| --- | --- |
| Status | done: released 2027-01-01 |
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

## Results

- **The round on `868f7f3d`**, on the farm (2027-01-01): fmt, clippy, `cargo deny`, the release build, the components of all 13
  plugins and every test of the workspace exit 0; tests passed 2336 failed 0 ignored 7. After it only documents and one
  comment changed.
- **T-093 on trees in use**: with the option off the findings of `nestjs/wrappers` equal those of 0.3.9 on three trees. With it on,
  20 of the new findings were looked at, and each was true. A chain of 3000 constants through the built plugin ends in an answer.
- **The independent review**: release, with four small points in the texts. All are taken in.
- `scripts/release-check.sh 0.3.13`, with `--keep` for each plugin, exits 0: 147 places agree.

## Released

The tags stand on `9c617d33`, whose two workflows on `main` passed. Both release runs succeeded. Each downloaded plugin matches its
published checksum and equals the farm's build of `868f7f3d` byte for byte. `v0.3.13` stays the latest release. Gate checks itself
with `git` 0.4.0: `gate lock`, `gate sync`, `gate sync --check` and `gate check` exit 0.

## Resume point

2027-01-01: done.
