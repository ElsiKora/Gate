# T-180: The double build runs for main and for releases only

| Field | Value |
| --- | --- |
| Status | in progress |
| Release | none (CI of this repository) |
| Writer | a writer session on `task/T-180-reproducible-on-main-and-releases` |
| Reviewer | an independent review session |
| Depends on | - |
| Touches | `.github/workflows/reproducible.yml`, the documents that describe when it runs, this task file |

## Goal

`Reproducible` builds every component twice on each push to a task branch, on a macOS runner too. These runs hold the
macOS runners that a release waits for, and were cancelled by hand before the last releases.

## Scope

1. The workflow starts on a push to `main` and when a release workflow calls it, no longer on a push to `task/**`.
2. The comparison before a release publishes its files stays as it is.
3. What only served task branches goes too: the condition of `cancel-in-progress`, the comments, the text in the documents.
4. The task file says what a task branch no longer proves, and where a difference shows now.

## The change

- `on: push` of `reproducible.yml` names `main` alone. `workflow_call`, the jobs and the comparison are not
  touched, so both release workflows build and compare as before.
- `cancel-in-progress` is `false`: its condition was true for task branches only. The group stays. It keeps
  two builds of `main` from running at once, and GitHub lets only the newest waiting push wait, as before.
- The comments of the workflow and the sentence in `docs/architecture.md`, section 12, say when it runs. No
  other page says it.
- The dry run of the release-plugin action keeps its `task/**`: it runs only when its own files change, on
  Ubuntu.

## What a task branch no longer proves

- A push of a task branch starts no workflow at all. `Gate` runs on a push to `main` and on pull requests. The
  one exception is the dry run of the release-plugin action, when the push changes one of its own files.
- **That a component builds to the same bytes twice.** A difference shows on the run of `main` after the merge,
  and again in the release workflow, which publishes nothing before its own comparison passes.
- **That the core builds on macOS.** No other run builds it there before a merge. A core that fails on macOS
  shows on the run of `main`. No tag is pushed before that run is green, so nothing broken is released. The
  lead accepted this on 2026-12-31; there is no other macOS check.

## Done when

- A push of the task branch starts no `Reproducible`; the task file says how that was seen.
- `bin/gate check` exits 0.

## Resume point

2026-12-31: the change is written and pushed at `c296fe24`. Some 45 seconds after the push,
`gh run list --branch task/T-180-reproducible-on-main-and-releases` listed no run of any workflow, while the
push to `main` before it had started `Gate` and `Reproducible` (run 52871098138). `bin/gate check` of the whole
tree has not been run yet; the hooks' checks pass. Next: the review.
