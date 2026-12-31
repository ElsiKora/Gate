# T-186: Release 0.3.12 of the core

| Field | Value |
| --- | --- |
| Status | released 2026-12-31 |
| Release | core 0.3.12 |
| Writer | the lead |
| Reviewer | an independent review session |
| Depends on | T-116 |
| Touches | every place that names the released version of the core, `CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

Release T-116. No plugin changes, and the plugin interface stays as it is.

## Done when

- `scripts/release-check.sh 0.3.12`, with `--keep` for each plugin, exits 0.
- One round on the farm exits 0 on the pushed tip, with the components of all 13 plugins.
- An independent review compares the changelog with the merged task.
- The workflows on `main` pass for the tagged commit itself, the tag is pushed, and every published asset matches its
  checksum.

## Results

- **The round on `d7f4c1d1`**, on the farm (2026-12-31): fmt, clippy, `cargo deny`, the release build, the components of all 13
  plugins and every test of the workspace exit 0; tests passed 2309 failed 0 ignored 7. After it only this file changed.
- **The independent review** of the joined code and of the changelog: no finding.
- `scripts/release-check.sh 0.3.12`, with `--keep` for each plugin, exits 0: 147 places agree.

## Released

The tag stands on `df8416f2`, whose two workflows on `main` passed. The release run succeeded, and each downloaded asset
matches its published checksum. `v0.3.12` is the latest release. Gate checks itself with it: `gate lock`, `gate sync`,
`gate sync --check` and `gate check` exit 0, and sync writes no file.

## Resume point

2026-12-31: done.
