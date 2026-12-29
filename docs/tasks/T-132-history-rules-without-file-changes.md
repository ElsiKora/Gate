# T-132: A push that changes no file still runs the rules that read history

| Field | Value |
| --- | --- |
| Status | in work: reviewed, `main` merged in, waits for the full round |
| Release | next core (0.3.8) |
| Writer | a writer session on `task/T-132-history-rules-without-file-changes` |
| Reviewer | an independent review session |
| Depends on | `main` at `651f7623` or later. T-127 also changes `crates/gate-host`; whichever merges second rebases on the other. |
| Touches | `crates/gate-host` (project and repository selection in `changes.rs` and its callers), a rule of the test plugin in `crates/gate-runtime/tests/probe`, the configuration guide, one sentence each in `docs/architecture.md` and `docs/guide/monorepo.md`, `CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

`check --push` runs no rule when the pushed range changes no file. The summary says
`skipped ...: no change`, and the `Selection` makes repository-scope rules run only "when any path
changed". A push whose net change is empty still brings commits: a commit with no file change, that
commit reworded, or a commit and its revert. (A reworded commit that changes a file is judged
already, because the diff starts at the merge base; see [When it happens](#when-it-happens).) So
`git/commit-message`, `git/no-ci-skip`, `git/main-history` and every other repository-scope rule
that declares `reads-history` must still judge them. A consumer found this when a reworded commit's
push passed with no rule run.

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

## Design

Approved by the lead on 2026-12-29, with the repository call only, the two sentences outside the
first `Touches` row, and three additions: the changelog names the pushes that can newly fail, the
guide describes the `history` field, and a test covers an empty range.

### When it happens

Measured with the released core 0.3.7 and `git@0.3.1` on a synthetic repository, `git/commit-message`
on, `check --push <base>..HEAD --target-ref refs/heads/feat/x`:

| Range | Changed paths | 0.3.7 |
| --- | --- | --- |
| a pushed commit that changes a file, reworded | that file: the diff starts at the merge base, the commit's parent | the rules run, exit 1 |
| a commit with no file change (`--allow-empty`) | none | 0 rules, exit 0 |
| the same commit, reworded | none | 0 rules, exit 0 |
| a commit and its revert | none | 0 rules, exit 0 |
| no commit: the tip is the base | none | 0 rules, exit 0 |

So a reworded commit is missed only when it changes no file itself. The gap is every range whose net
change is empty, and `--rev <rev> --changed --base <rev>` has it too. The tests use these ranges.

### What runs

- **Condition.** The run has a commit range, and no path changed. A run has a range under `--push`
  and under `--rev`, the runs where a rule gets `git.range`; the generated pre-push hook and CI pass
  `--push`. `--rev` alone is a full run already.
- **Rules.** Then the repository call runs the enabled repository-scope rules that declare
  `reads-history`, and no other rule. `--rule` and `--skip-rule` apply as always.
- **Only the repository call.** Each project stays skipped with `no change`, its history rules
  included. A commit belongs to no project, and no file says which project the range touches. A
  project's history rules are skipped today when a push changes only another project, so this keeps
  one meaning for a skipped project. A rule about the history as a whole is repository-scope, as
  `docs/guide/writing-a-rule.md` says, and all four shared history rules are (`git/branch-name`,
  `git/commit-message`, `git/main-history`, `git/no-ci-skip`).
- **An empty range runs them too.** `git/branch-name` judges the pushed ref and `git/main-history`
  judges main, whatever the range holds. One condition, with no count of commits.

### Unchanged

- Rules that read only the tree stay skipped, and a plugin with no history rule gets no call. The
  history calls go through the result cache as in any push.
- `--staged`, and `--changed` on the working tree, have no range: with no path changed they run no
  rule, as today. A full run, `--commit-message`, and any run with a changed path are the same.
- `gate run` steps: `Selection::repository` keeps its meaning and stays false, so no repository step
  starts.

### Code

- `Selection` gets a second field, `history: bool`: whether the repository scope's history rules
  run. It is true whenever `repository` is, and true when the run has a range and no path changed.
  `Selection::select` sets it equal to `repository`; `lib.rs` sets it for a run with a range, which
  is a run whose source is a commit.
- `plugins::needed` and `Loaded::run` take the repository scope when `history` is true.
  `Loaded::run` keeps only the rules that declare `reads-history` when `repository` is false.
- No plugin and no interface change.

### Reports

- **Text.** One new line after the `skipped` lines, printed only when `history` is true and
  `repository` is false: `repository: only the rules that read history (no change)`. A repository
  without a project gets it too, although it has no `skipped` line. The summary
  line keeps its form and counts the rules that ran:
  `gate check (push <range>): 4 rules, 0 errors, 0 warnings; projects: ran none; skipped a, b`.
- **JSON.** `projects` gets `"history": true` or `false` beside `"repository"`, in every report.
  `rules` counts the rules that ran.
- **`--list-changed-projects`.** The text form prints the line above in place of
  `repository: skipped`; the JSON form gets `selection.history`. The `github-output` form is
  unchanged (`repository=false`): it decides which jobs start, and none is needed.
- SARIF and GitHub formats: no new line; the findings and the summary show it.

### Tests

- `gate`, through the built `git` plugin: a push of a reworded commit with no file change is refused
  (exit 1, the finding names the commit), and with a good message passes with the rule counted.
- The same push with a tree rule on that would fail: it does not run, and no project runs.
- The same range under `--rev` with `--changed --base`; `--staged` with nothing staged still runs no
  rule.
- A project-scope history rule stays skipped with its project.
- Two repository-scope rules of one plugin: only the one that reads history runs. The runtime's probe
  gets a rule for it, `probe/whole-history`.
- An exception and a baseline entry of a tree rule that was left out are not reported as unused; a
  full run reports both.
- A push that moves a branch back to an older commit runs the history rules.
- `gate-host`: `history` and `repository` for a full run, a changed path and no path; the text and
  JSON reports and the listing for such a run. The full-run tests stay as they are.

### Documents

`docs/guide/configuration.md` (what runs when a push changes no file) and the `CHANGELOG.md` entry.
Two sentences elsewhere become incomplete, "Repository-scope rules run when any path changed" in
`docs/architecture.md` and its twin in `docs/guide/monorepo.md`; each gets the exception.

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny and the release build. Run
  tests with `-j 4` and `-- --test-threads=4`.
- Each exit code is read from cargo's own status.
- The agreed design, the tests and the round's exit codes are in this file.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: the code, tests, guides and changelog entry are written and pushed on the branch. A first
remote run at `52556f4f`:

| Command | Exit |
| --- | --- |
| `cargo clippy --locked --workspace --all-targets --keep-going -- -D warnings` | 101: `similar_names` in one `gate-host` test, two variables |
| `cargo test --locked -p gate-host --no-fail-fast` | 0 |
| `cargo test --locked -p gate --no-fail-fast` with the filters `history push changes` | 0: 36 tests, the four new ones among them |

`cfc1f083` renames the variable. The independent review of that commit found nothing that must be
fixed (M 0, S 3, N 4). The commits after it fix all seven: the report line in a repository without a
project; what `--rev` judges, in the guide and the changelog; tests of one plugin with both kinds of
rule and of a left-out rule's exception and baseline entry; and four additions to the guide, the
changelog and the empty-range test.

The reviewer confirmed the fixes with nothing new. `main` at `3fec0f6e`, which has T-135, is merged
into the branch; the one conflict was in the changelog, whose entries both stay.

Nothing has been compiled or tested since `52556f4f`. No cargo command runs on the local machine.
Next: one full round (fmt, clippy, all tests, deny, release build) on the merged tip, then its exit
codes here. `cargo deny` fails on `main` too, for three advisories against wasmtime 50.0.4, until
T-141 is merged.
