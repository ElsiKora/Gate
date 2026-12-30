# T-175: Release `frontend` 0.4.3

| Field | Value |
| --- | --- |
| Status | done: released 2026-12-30 |
| Release | `frontend` 0.4.3 |
| Writer | the lead |
| Reviewer | the reviews of T-155; the lead checks the version move with `scripts/release-check.sh` |
| Depends on | T-155 (steps 2 and 3), T-174 |
| Touches | every place that names the released version of `frontend`, its changelog, `docs/plan.md`, this task file |

## Goal

The rules for an app's UI kit are complete: `kit-stories`, `kit-catalog`, `story-pictures` and `colors` join the four of 0.4.2.
The core and the other twelve plugins keep their versions.

## Done when

- `scripts/release-check.sh 0.3.10`, with `--keep` for each plugin, exits 0.
- One round on the farm exits 0 on the pushed tip, with the `frontend` component.
- The workflows on `main` pass, the tag is pushed, and the published component matches its checksum.

## Results

- **The round on `bead46ba`**, on the farm (2026-12-30): fmt, clippy, `cargo deny`, the release build, the `frontend` component
  and every test of the workspace exit 0; tests passed 2246 failed 0 ignored 7. After it only documents, `gate.toml` and
  `gate.lock` changed.
- `scripts/release-check.sh 0.3.10`, with `--keep` for each plugin, exits 0: 147 places agree.

## Released

The tag `plugin-frontend-v0.4.3` stands on `f9f1dcfc`, whose two workflows on `main` passed. The downloaded asset matches its
published checksum and equals the farm's build of `bead46ba` byte for byte.

## Resume point

2026-12-30: done.
