# T-189: Release 0.3.13 of the core

| Field | Value |
| --- | --- |
| Status | released 2026-12-31 |
| Release | core 0.3.13 |
| Writer | the lead |
| Reviewer | an independent review session |
| Depends on | T-188 |
| Touches | every place that names the released version of the core, `CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

Release T-188. No plugin changes, and the plugin interface stays as it is.

## Done when

- `scripts/release-check.sh 0.3.13`, with `--keep` for each plugin, exits 0.
- One round on the farm exits 0 on the pushed tip, with the components of all 13 plugins.
- An independent review compares the changelog with the merged task.
- The workflows on `main` pass for the tagged commit itself, the tag is pushed, and every published asset matches its
  checksum.

## Results

- **The round on `d2cf42fd`**, on the farm (2026-12-31): fmt, clippy, `cargo deny`, the release build, the components of all 13
  plugins and every test of the workspace exit 0; tests passed 2317 failed 0 ignored 7. After it only this file changed.
- **The independent review** of the fix round, the joined code and the changelog: no finding.
- `scripts/release-check.sh 0.3.13`, with `--keep` for each plugin, exits 0: 147 places agree.

## Released

The tag stands on `3ad2ef7e`, whose two workflows on `main` passed. The release run succeeded, and each downloaded asset
matches its published checksum. `v0.3.13` is the latest release. Gate checks itself with it: `gate lock`, `gate sync`,
`gate sync --check` and `gate check` exit 0, and sync writes no file.

## Resume point

2026-12-31: done.
