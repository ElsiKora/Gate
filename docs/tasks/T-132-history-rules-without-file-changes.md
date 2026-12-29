# T-132: A push that changes no file still runs the rules that read history

| Field | Value |
| --- | --- |
| Status | planned |
| Release | next core (0.3.8) |
| Writer | a writer session on `task/T-132-history-rules-without-file-changes` |
| Reviewer | an independent review session |
| Depends on | `main` at `651f7623` or later. T-127 also changes `crates/gate-host`; whichever merges second rebases on the other. |
| Touches | `crates/gate-host` (project and repository selection in `changes.rs` and its callers), the configuration guide, `CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

`check --push` runs no rule when the pushed range changes no file. The summary says
`skipped ...: no change`, and the `Selection` makes repository-scope rules run only "when any path
changed". A push whose commits change no file still brings commits, for example after a commit is
only reworded, which `git/commit-message` itself advises. So `git/commit-message`, `git/no-ci-skip`,
`git/main-history` and every other rule that declares `reads-history` must still judge them. A
consumer found this when the reworded commit's push passed with no rule run.

## Scope

1. Design first. Write the shape in this file and message the lead before any code.
   - **What runs.** On a run with a git range (`--push`, `--rev`, the hooks), which rules run when
     no path changed: those that declare `reads-history`, in the repository scope and in each
     project that the range touches. Say how a project is touched when no file is, or why
     history rules run once, in the repository call only.
   - **Unchanged.** Rules that read only the tree stay skipped, so a push with no file change
     stays fast.
   - **Reports.** What the text and JSON summaries say for such a run.
2. After the lead's yes, implement it. Write tests for each:
   - a push of a reworded commit (no file change) that a history rule refuses;
   - the same push with a good message;
   - a push with no file change, where a tree rule does not run;
   - a full run, unchanged.
3. Update the configuration guide, and add an `## Unreleased` entry to `CHANGELOG.md`.
4. Change nothing else: no plugin, and no change to the interface.

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny and the release build. Run
  tests with `-j 4` and `-- --test-threads=4`.
- Each exit code is read from cargo's own status.
- The agreed design, the tests and the round's exit codes are in this file.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: planned by the lead. Next: the writer writes the design and messages the lead.
