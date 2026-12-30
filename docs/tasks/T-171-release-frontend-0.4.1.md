# T-171: Release `frontend` 0.4.1

| Field | Value |
| --- | --- |
| Status | done: released 2026-12-30 |
| Release | `frontend` 0.4.1 |
| Writer | the lead |
| Reviewer | the review of T-167; the lead checks the version move with `scripts/release-check.sh` |
| Depends on | T-158 and T-167 |
| Touches | every place that names the released version of `frontend`, its changelog, `docs/plan.md`, this task file |

## Goal

A consumer waits for the option `theme-files`, so `frontend` is released alone and ahead of the rest of the third
batch. The core and the other twelve plugins keep their versions.

## Done when

- `scripts/release-check.sh 0.3.9`, with `--keep` for each plugin, names one place alone: the changelog of `ledger`,
  whose unreleased entry (T-163) waits for the next release of that plugin.
- One round on the farm exits 0 on the joined tip of T-158 and T-167 with the version move, and the `frontend`
  component.
- The workflows on `main` pass, the tag is pushed, and the published component matches its checksum.

## Results

- **The round on `9f2527c9`**, on the farm (2026-12-30): fmt, clippy, `cargo deny`, the release build, the `frontend` component
  and every test of the workspace exit 0; 2,040 passed, none failed, 7 ignored.
- The tag `plugin-frontend-v0.4.1` stands on `92126332`, whose two workflows on `main` passed. The downloaded asset matches
  its published checksum and equals the farm's build byte for byte.

## Resume point

2026-12-30: done.
