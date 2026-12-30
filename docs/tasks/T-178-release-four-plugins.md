# T-178: Release four plugins

| Field | Value |
| --- | --- |
| Status | done: released 2026-12-30 |
| Release | `cdk` 0.3.3, `frontend` 0.4.4, `nestjs` 0.3.9, `typescript` 0.3.6 |
| Writer | the lead |
| Reviewer | an independent review session |
| Depends on | T-172, T-173 and T-177 |
| Touches | every place that names a released version of the four, their changelogs, `docs/plan.md`, this task file |

## Goal

Release what the fourth batch brought. The core stays at 0.3.10, and the other nine plugins keep their versions: none of them
uses the module resolver or the readers of `import()` that changed. `node` got a comment and a test alone.

## Done when

- `scripts/release-check.sh 0.3.10`, with `--keep` for each plugin, exits 0.
- One round on the farm exits 0 on the pushed tip, with the components of all 13 plugins.
- An independent review compares the changelogs with the merged tasks.
- The workflows on `main` pass, the four tags are pushed, and every published asset matches its checksum.

## Results

- **The round on `0b0b38bd`**, on the farm (2026-12-30): fmt, clippy, `cargo deny`, the release build, the components of all 13
  plugins and every test of the workspace exit 0; tests passed 2291 failed 0 ignored 7. After it only documents changed.
- **The independent review**: no fault in the joined code, one point in the texts that must be fixed (what the update brings to a
  project that only profiles describe) and six smaller ones. All are taken in.
- `scripts/release-check.sh 0.3.10`, with `--keep` for each plugin, exits 0: 147 places agree.

## Released

The tags stand on `2af98bae`, whose two workflows on `main` passed. All four release runs succeeded. Each downloaded asset
matches its published checksum and equals the farm's build of `0b0b38bd` byte for byte.

## Resume point

2026-12-30: done.
