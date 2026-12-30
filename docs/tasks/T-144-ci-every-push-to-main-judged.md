# T-144: The generated workflow judges every push to main

| Field | Value |
| --- | --- |
| Status | design, waiting for the lead |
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

Waiting for the lead's yes. GitHub's behaviour is quoted from the source of its public documentation, read
on 2026-12-30: the page
[Control workflow concurrency](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-workflow-concurrency)
and the [workflow syntax](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#concurrency).
Nothing here was tried on GitHub.

### What GitHub does

- A group has at most one running run. By default "any existing `pending` job or workflow in the same
  concurrency group will be canceled" when a new one is queued. `cancel-in-progress` decides only about
  the running one. So the goal above is right: of three quick pushes, the second one's run is dropped.
- `queue: max` lets up to 100 runs wait. With `cancel-in-progress: true` it is "a workflow validation
  error".
- `github.run_id` is documented as a group name for a run that shares its group with no other: "both
  unique and defined for the run".
- The order in a group is by the time each run began to wait, and "ordering is not guaranteed".

### The shapes compared

| Shape | Every push judged | Cost | Verdict |
| --- | --- | --- | --- |
| **A. A group per run on the default branch** | yes | runs of quick pushes overlap (below) | **recommended** |
| A2. The same with `github.sha`, a group per commit | all but one case: main moved back to a commit and forward again gives two runs of one commit with different ranges, and those share a group | as A | no: `run_id` has no such case at the same size |
| B. `queue: max` | yes, up to 100 waiting | main waits for each run in turn. The other refs need `cancel-in-progress` to be true, and GitHub does not say whether an expression that gives true counts as the forbidden pair, nor whether `queue` takes an expression. Wrong either way, every pull request's run is invalid | no, unless GitHub documents it |
| C. A range that starts at the last judged commit | the commits yes, each push no: a dropped run leaves its commit without a result | the job must find that commit: `actions: read` and a call to GitHub's API in every run, or a ref the workflow writes. Then an answer for a failed, cancelled or missing run, a force push, and two runs at once | no: much more to go wrong, and a check of the range then depends on the state of a service |

### The change

One line of the generated file:

```yaml
concurrency:
  group: .github/workflows/gate.yml@${{ github.ref == format('refs/heads/{0}', github.event.repository.default_branch) && github.run_id || github.ref }}
  cancel-in-progress: ${{ github.ref != format('refs/heads/{0}', github.event.repository.default_branch) }}
```

- On the default branch each run has a group of its own. It waits for nothing, and nothing drops or
  cancels it. A rerun keeps its run id, so it is alone too.
- Every other ref keeps its group, letter for letter, and a newer run still cancels the older one.
- `cancel-in-progress` stays as it is, although no run of the default branch can meet another now. A
  literal `true` would be shorter, but the shared rule `ci/concurrency` reports it in a workflow that
  runs on pushes, and rightly: nothing in that line would then protect the default branch.
- The range does not change. Each push is judged from its own previous tip, `github.event.before`, so
  the ranges of quick pushes follow each other without a gap.

### What it costs

- Runs of quick pushes to the default branch run at the same time, not one after the other. They use as
  many minutes as the same runs would in turn. More jobs are asked for at once, which counts against
  the account's limit of concurrent jobs.
- With `cache = true`, a run that starts before the previous one ends does not find that run's entry and
  starts from an older one. It is slower, never wrong.
- **A job that writes outside its run**, one that deploys or publishes with an `environment`, could
  overlap with itself on the default branch, and an older push could deploy last. Today the group keeps
  them apart and drops the ones in between. The generated workflow has no setting for this. The guide
  says it, with the way out: put such a job in a workflow of its own, with a group of its own.

### What changes for a user

`gate sync --check` reports the workflow as drift after the upgrade, and `gate sync` rewrites the one
line. The changelog says so, as it did in 0.3.2 for the `cancel-in-progress` line. A workflow without
`[ci.github]` does not change.

### What stays unseen

- Superseded pushes to any other branch are still cancelled, a `release/*` in `branches` included. A
  pull request is judged from its base, so only a long-lived branch that is pushed to directly leaves
  commits unjudged. This is as the guide says today.
- A run that a person cancels, or that GitHub never starts, is not made up for.

### Code, documents, tests

- `concurrency_group` in `crates/gate-host/src/sync/github.rs`, and its comment.
- The paragraph on concurrency in the `[ci.github]` section of the configuration guide, and the one in
  the architecture. The sentence on the third push goes; the cost for a job that deploys comes in.
- Tests in `crates/gate/tests/cli.rs`:
  1. the generated `concurrency` block, letter for letter (the existing test, with its name and the
     two drift cases kept);
  2. a workflow of 0.3.8, which has the group per ref, is drift in `gate sync --check`, and `gate sync`
     rewrites that line alone;
  3. the comparison with the workflow of 0.3.0 gets the second line that differs.

  The expression is not evaluated in a test: the first test holds its whole text, and the evaluator the
  tests have for a job's `if:` gives only true and false.

### Open questions

1. A job that deploys on the default branch: is the guide's sentence enough? The design says yes. The
   other way is a job-level group for a job with an `environment`, which adds lines to the workflow and
   lets GitHub drop a waiting deployment as it drops a waiting run today.
2. Nothing in this repository can run the workflow before a release. Is the first push to `main` after
   the upgrade enough as the proof on GitHub?

## Done when

- One round on the farm exits 0 on the pushed tip.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: the design is written and waits for the lead's yes; no product code yet. T-153 comes first.
