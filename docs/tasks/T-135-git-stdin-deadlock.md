# T-135: The core no longer hangs when git's output fills the pipe

| Field | Value |
| --- | --- |
| Status | in progress |
| Release | next core (0.3.8) |
| Writer | a writer session on `task/T-135-git-stdin-deadlock` |
| Reviewer | an independent review session |
| Depends on | `main` at `d89855c9` or later |
| Touches | `crates/gate-host/src/git.rs` and its tests, `CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

`Git::output_with_input` (`crates/gate-host/src/git.rs`) writes all of its input to git's standard
input before it reads anything from git's standard output. `git check-attr --stdin` answers while
it reads. With many paths, its answers fill the output pipe, so git stops reading, the core's
write blocks, and `gate check` hangs for ever.

The call is made in `converted()` in `crates/gate-host/src/snapshot.rs`. It happens whenever the
repository has an attributes file: a tracked `.gitattributes`, `core.attributesFile`, or
`info/attributes`. A consumer sampled the hang twice, and it was gone without the file. The lead
confirmed the order in the source. The helper's other caller, `hash-object --stdin`, has a small
output and does not meet the hang, but the fix covers it too.

## Scope

1. No design round; the fix is small. Write the input from a separate thread, or otherwise read
   standard output and standard error while writing, so neither side can wait on a full pipe. A
   write error from git closing its input early must not hide git's own exit status and message.
2. Test it with a real temporary repository: a `.gitattributes` and enough paths that the
   `check-attr` output exceeds any pipe buffer (several thousand paths, long names), and a hard
   timeout in the test so a regression fails instead of hanging. Show that the test hangs, or
   times out, on the old code.
3. Add an `## Unreleased` entry to `CHANGELOG.md`.
4. Change nothing else. T-127 and T-132 also touch `crates/gate-host`, but not this function;
   whichever merges later rebases.

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny and the release build. Run
  tests with `-j 4` and `-- --test-threads=4`.
- Each exit code is read from cargo's own status.
- The test, its result on the old code, and the round's exit codes are in this file.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29T19:35:47+00:00: the fix, two tests and the changelog entry are written. The first lane job was
stopped by a TERM from outside before it finished. Until then, on the old `git.rs`, the test of a git
that stops early had failed, and the hang test had no result. The round on the fix has not started.
Next: queue the lane job again, first both tests on the old `git.rs`, then the round on the tip;
record both here and message the lead.
