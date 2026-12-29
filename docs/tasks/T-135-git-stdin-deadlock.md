# T-135: The core no longer waits for ever on a git child

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-29, not released yet) |
| Release | next core (0.3.8) |
| Writer | a writer session on `task/T-135-git-stdin-deadlock` |
| Reviewer | an independent review session |
| Depends on | `main` at `d89855c9` or later |
| Touches | `crates/gate-host/src/git.rs`, `plugins.rs` (the start of the merge process), `doctor/mod.rs` (`MINIMUM_GIT`) and `lock/mod.rs` (the check for an old git moves to `git.rs`); tests in `crates/gate-host` and `crates/gate`; `README.md`, `docs/architecture.md`, `CHANGELOG.md`, `docs/plan.md`, this task file |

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

The first round found a second hang of the same kind, older than this task, and the lead added it.
`Git::merges` keeps one `git merge-tree --stdin` open for the merges of a run and waits for each
answer. A git before 2.49 holds its answers in a buffer until its input closes, so `gate check` waits
for ever when a rule asks for a merge (`git/main-history`, its `tree` check). `Git::merges` is in
every release since 0.2.0, and git 2.43 is the stock git of Ubuntu 24.04.

## Scope

1. No design round; the fix is small. Write the input from a separate thread, or otherwise read
   standard output and standard error while writing, so neither side can wait on a full pipe. A
   write error from git closing its input early must not hide git's own exit status and message.
2. Test it with a real temporary repository: a `.gitattributes` and enough paths that the
   `check-attr` output exceeds any pipe buffer (several thousand paths, long names), and a hard
   timeout in the test so a regression fails instead of hanging. Show that the test hangs, or
   times out, on the old code.
3. Add an `## Unreleased` entry to `CHANGELOG.md`.
4. Ask the one `merge-tree --stdin` process only with a git that flushes each answer; otherwise use a
   git process per merge. The guard is git's version, never a timeout alone.
5. Check every other long-lived git child for the same assumption, and write down why it is safe.
6. Test it with a stand-in `git` that reports an old version and holds its answers until its input
   closes, within a hard limit, whatever git is installed.
7. Make `MINIMUM_GIT` of `gate doctor` and the README agree.
8. Change nothing else. T-127 and T-132 also touch `crates/gate-host`, but not this function;
   whichever merges later rebases.

## Findings

- **The first git that flushes is 2.49.0.** Commit `344a107b5576` ("merge-tree --stdin: flush stdout
  to avoid deadlock", 2025-02-18) adds the flush. GitHub's comparison of that commit with git's tags
  has it in `v2.49.0-rc0` and `v2.49.0`, and not in `v2.48.1` or `v2.48.2`; the 2.49.0 release notes
  name the fix. A vendor's older git with the fix backported takes the slower way, which is safe, and
  so does a git whose version does not parse.
- **The version alone does not prove the flush.** `GIT_FLUSH=0` in the environment turns it off in
  2.49 and later too (`maybe_flush_or_die` in `write-or-die.c`), found by the review. The core sets
  `GIT_FLUSH=1` for the merge process. `cat-file` does not use that function.
- **`cat-file --batch` and `--batch-check` are safe** (`CatFile`, `ObjectSizes`). Without `--buffer`,
  which the core never passes, git writes each answer straight to its output (`write_or_die`) or
  flushes after it: read in `builtin/cat-file.c` at 2.25.0, 2.36.0, 2.43.0 and 2.54.0. A question for
  many objects at once writes the names from a second thread while the answers are read.
- **No other git child is long-lived.** `output_with_input` closes the input when the write ends and
  reads meanwhile; every other call runs git to its end with no input. The steps of `gate run` get
  their input from a thread, and gate waits for the step's end, not for an answer.
- **The README was right: git 2.36.** `gate cache prune` reads `git worktree list -z`, new in 2.36
  (its release notes), so 2.25 in doctor was too low. The README's number was not the whole truth
  either: `git merge-tree --write-tree` is new in 2.38 (commit `1f0c3a29da35` is in `v2.38.0`, not in
  `v2.37.0`), so a rule that compares merges needs 2.38. The README now says so. Doctor asks for 2.36,
  since only such a rule needs more; with an older git the merge itself fails and names 2.38.

## Results

- **The first two tests on the old code** (`5ead9902` with `git.rs` from `main`), run by the lead with
  git 2.54.0: `cargo test --locked -p gate-host --test host` for the two exited 101, both failed. The
  many-paths test hit its two-minute limit (120.16 s for the run); the test of a git that stops early
  got `Broken pipe (os error 32)` instead of git's message.
- **Review of `401f751e`**: nothing that must be fixed, one point that should be (`GIT_FLUSH`), four
  small ones (the error of a git before 2.38, the command's name in the broken-pipe error, the
  changelog's wording, two test helpers). All five are fixed in the one fix round.
- **The round on `0d2653e0`**, on the farm with git 2.54.0: fmt 0, clippy 0, the release build 0,
  `cargo test --locked -p gate` 0 and `cargo test --locked --workspace --exclude gate` 0; 1,764
  passed, 0 failed, 7 ignored.
- **The `gate` and `gate-host` tests on `0d2653e0` with git 2.43.0**, the git with which the core
  hung before: both exit 0.
- **The merge and doctor tests on the old core** (`crates/gate-host/src` from `5c3f4839`): all four
  failed, exit 101. Two of them stopped at their limit, "gate did not end within three minutes".
- **Second look of the reviewer** at the fix round: all five points fixed, nothing new.
- **`cargo deny`** exits 1 for three new advisories against `wasmtime` 50.0.4 (RUSTSEC-2026-0691 to
  0693), which this task does not touch; T-141 updates it.

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny and the release build. Run
  tests with `-j 4` and `-- --test-threads=4`.
- Each exit code is read from cargo's own status.
- The tests, their results on the old code, and the round's exit codes are in this file.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: merged by the lead. T-141 follows; the release is core 0.3.8.
