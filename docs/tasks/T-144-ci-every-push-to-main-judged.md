# T-144: The generated workflow judges every push to main

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, not released yet) |
| Release | a later core |
| Writer | a writer session on `task/T-144-ci-every-push-to-main-judged` |
| Reviewer | an independent review session |
| Depends on | T-131 merged |
| Touches | `crates/gate-host/src/sync` (the generated workflow), its tests and guide page, `CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

The workflow that `gate sync` generates puts every run of a branch in one concurrency group. On the
default branch a running job is not cancelled, but GitHub keeps only one waiting run in a group and
drops the older one. So when three pushes to main come quickly, the second push's run can be dropped,
and the rules that judge a pushed range never see its commits.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Compare at least a
   group per commit on the default branch with a range that starts at the last judged commit. Say
   what each costs, and check GitHub's documentation for the behaviour named above.
2. After the lead's yes, implement it, with a test of the generated file, and say in the changelog
   that `gate sync` rewrites it.

## Design

Approved by the lead as a choice of the project, not as the new default. GitHub's behaviour is quoted from the source of its public documentation, read
on 2026-12-30: the page
[Control workflow concurrency](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-workflow-concurrency)
and the [workflow syntax](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#concurrency).
The shapes were not run on GitHub; both files were read by actionlint 1.7.12.

### What GitHub does

- A group has at most one running run. By default "any existing `pending` job or workflow in the same
  concurrency group will be canceled" when a new one is queued. `cancel-in-progress` decides only about
  the running one. So the goal above is right: of three quick pushes, the second one's run is dropped.
- `queue: max` lets more than one run wait; see [below](#queue-max).
- `github.run_id` is documented as a group name for a run that shares its group with no other: "both
  unique and defined for the run".
- The order in a group is by the time each run began to wait, and "ordering is not guaranteed".

### The shapes compared

| Shape | Every push judged | Cost | Verdict |
| --- | --- | --- | --- |
| **A. A group per run on the default branch** | yes | each push takes a full run's minutes, and runs of quick pushes overlap (below) | **taken, as an option** |
| A2. The same with `github.sha`, a group per commit | all but one case: main moved back to a commit and forward again gives two runs of one commit with different ranges, and those share a group | as A | no: `run_id` has no such case at the same size |
| B. `queue: max` | yes, up to 100 waiting | main waits for each run in turn; GitHub allows the key only without cancelling, which every other ref needs; not on GitHub Enterprise Server; actionlint refuses it | no |
| C. A range that starts at the last judged commit | the commits yes, each push no: a dropped run leaves its commit without a result | the job must find that commit: `actions: read` and a call to GitHub's API in every run, or a ref the workflow writes. Then an answer for a failed, cancelled or missing run, a force push, and two runs at once | no: much more to go wrong, and a check of the range then depends on the state of a service |

### `queue: max`

- **Since when.** GitHub announced it on
  [2026-05-07](https://github.blog/changelog/2026-05-07-github-actions-concurrency-groups-now-allow-larger-queues);
  its documentation has it since the day before. The documentation shows it for github.com and Enterprise
  Cloud only: the feature flag of that text names no version of GitHub Enterprise Server.
- **Limits.** "Up to 100 jobs or workflow runs can be `pending`" in a group, and beyond that "any
  additional jobs or workflow runs are canceled". The
  [limits page](https://docs.github.com/en/actions/reference/limits) says "rejected" for the same case and
  that support cannot raise the limit.
- **With cancelling.** `queue: max` with `cancel-in-progress: true` is "a workflow validation error". The
  announcement allows it "when cancel-in-progress is false or not set". The generated workflow sets an
  expression that is false on the default branch and true on every other ref. GitHub does not say what
  it does with that, nor whether `queue` takes an expression. If the pair is refused, the workflow is
  invalid or the runs of every pull request are.
- **Other tools.** actionlint 1.7.12 refuses the key: `unexpected key "queue" for "concurrency" section`.
  A repository that runs it over its workflows would fail on the generated file. It passes the file of
  shape A.

So B needs a second workflow for the default branch or gives up cancelling on the other refs, and it asks
every user for a GitHub and a linter that know the key. A asks for neither: a `group` expression and
`github.run_id` are in GitHub's documentation for Enterprise Server as well (3.17 and 3.21 read).

### The change

One key in `[ci.github]`, `default-branch-runs`:

- `"latest"`, the default, writes the block of 0.3.8, letter for letter.
- `"every-push"` changes its `group` line alone:

```yaml
concurrency:
  group: .github/workflows/gate.yml@${{ github.ref == format('refs/heads/{0}', github.event.repository.default_branch) && github.run_id || github.ref }}
  cancel-in-progress: ${{ github.ref != format('refs/heads/{0}', github.event.repository.default_branch) }}
```

It is a choice because of money. A dropped run costs nothing, and a private repository pays for each run
that is not dropped. An update of Gate must not raise that bill without a word.

With `"every-push"`:

- On the default branch each run has a group of its own. It waits for nothing, and nothing drops or
  cancels it. A rerun keeps its run id, so it is alone too.
- Every other ref keeps its group, and a newer run still cancels the older one.
- `cancel-in-progress` stays as it is, although no run of the default branch can meet another. A literal
  `true` would be shorter, but the shared rule `ci/concurrency` reports it in a workflow that runs on
  pushes.
- The range does not change. Each push is judged from its own previous tip, `github.event.before`, so
  the ranges of quick pushes follow each other without a gap.

An unknown value is a configuration error. The key does nothing when `branches` leaves the default branch
out; the core cannot refuse that, since only GitHub knows the default branch, so the guide says it.

### What `"every-push"` costs

- Each push takes the minutes of a full run, also the pushes whose run GitHub drops today.
- Runs of quick pushes to the default branch run at the same time, not one after the other. More jobs
  are asked for at once, which counts against the account's limit of concurrent jobs.
- With `cache = true`, a job that starts before the same job of the previous run has ended starts from an
  older entry. It is slower, never wrong.
- **A job that writes outside its run**, one that deploys or publishes with an `environment`, could
  overlap with itself on the default branch, and an older push could deploy last. Today the group keeps
  them apart and drops the ones in between. The guide says it, with two ways
  out: keep `"latest"`, or move the job to a workflow of its own that starts with `workflow_run` after a
  green run, has a group, and stops when its commit is no longer the tip of the default branch. A group
  alone keeps two deploys apart, not in order: GitHub orders by when each began to wait, which is when
  the run before it ended.

### What changes for a user

Nothing, until the key is set: `gate sync --check` passes on the workflow 0.3.8 wrote. With
`"every-push"`, `gate sync` rewrites the one line.

### What stays unseen

- With `"latest"`, a dropped push, as today. The guide now says so, and that only the rules that read
  all of main since `activation` still see its commits.
- Superseded pushes to any other branch are still cancelled, a `release/*` in `branches` included. A
  pull request is judged from its base, so only a long-lived branch that is pushed to directly leaves
  commits unjudged. This is as the guide says today.
- A run that a person cancels, or that GitHub never starts, is not made up for. GitHub starts none for a
  push whose head commit says `[skip ci]`, nor for one a workflow makes with `GITHUB_TOKEN`. The guide
  says so.

### Code, documents, tests

- `DefaultBranchRuns` in `crates/gate-host/src/config/file.rs`, and `concurrency_group` in
  `crates/gate-host/src/sync/github.rs`, which takes it.
- The guide: the key's row, and a section "Quick Pushes to the Default Branch". The architecture's
  paragraph on the group.
- One test in `crates/gate/tests/cli.rs`: without the key and with `"latest"`, the whole file is the one
  0.3.8 writes; with `"every-push"`, only the `group` line differs, letter for letter; another value is
  refused, and the error names the two that exist. The text the default is compared with was checked
  against the released 0.3.8: `bin/gate sync` on the same configuration wrote the same bytes.

  The expression is not evaluated in a test: the evaluator the tests have for a job's `if:` gives only
  true and false.

### The lead's answer

Shape A as a choice, with `"latest"` as the default. The sentence in the guide is enough for a job that
deploys. The proof on GitHub comes from this repository, which turns `"every-push"` on after the release;
the lead reads the runs of the first quick pushes.

### The review and the fix round

The review of `395847e8` found no fault in the code. S1 (the way out for a job that deploys), S2 (a push
without a run is still not judged) and N1 to N4 are taken, all in texts. N5, the row in `docs/plan.md`, is
the lead's.

## Done when

- One round on the farm exits 0 on the pushed tip.
- No tag is pushed. The lead releases.

## Results of the final round

Thirteen tasks went through one full round together, joined on `task/T-146-merge` at `93f3ba84`: T-136 to
T-140, T-143 to T-147, T-152, T-153 and T-157. On the farm, with git 2.54.0 (2026-12-30), every step exits 0:
`cargo fmt --all --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`,
`cargo deny --locked check`, the release build, the components of `frontend`, `git`, `ledger`, `nestjs` and
`typescript`, and `cargo test --locked` for the whole workspace: 2,027 passed, 0 failed, 7 ignored.

## Resume point

2026-12-30: merged by the lead. The release is v0.3.9 and its plugins, T-164.
