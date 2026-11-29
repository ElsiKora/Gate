# T-119: the generated `changes` job survives a force push

| Field | Value |
| --- | --- |
| Status | in review |
| Release | the next core release |
| Writer | a writer session on `task/T-119-changes-job-unknown-base` |
| Reviewer | a session that did not write it; the lead decides after one fix round |
| Depends on | `main` at `fd293b8` |
| Touches | `crates/gate-host/src/changes.rs`, `crates/gate-host/src/sync/github.rs`, their tests, `docs/guide/` where the pushed range and the `changes` job are described, `CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

The `changes` job of the generated workflow runs
`bin/gate check --list-changed-projects --push "$GATE_RANGE"`, and the range starts at the push
event's `before`. After a force push, `before` is the replaced head, which no ref of the clone
holds. So the step stops with "names no commit; fetch the remote branch first" (exit 2). A rerun
cannot pass, because the event keeps its `before`.

The first consumer also asked what the job's `projects` output is for. It feeds the condition of
every job that lists `projects` in `[ci.github] jobs`. When no job lists any, nothing reads it, and
the listing step can only fail the run.

## Decisions (the lead's)

1. **An unknown base selects every project.** When the base of `--push` names no commit of the
   clone, the range selects every project, as an all-zero base does, and the command says so in one
   line on stderr. This holds in CI and in the local pre-push hook, because selecting everything
   never skips a check. Any other git error still stops.
   - The consumer proposed starting at the merge base with the target ref instead. That does not
     work for a push event: the target ref is the pushed branch itself, so the merge base is the new
     head, and the range would select nothing.
2. **No listing step when nothing reads it.** When no job of `[ci.github] jobs` lists `projects`,
   the generated `changes` job has no listing step and no `projects` output. It keeps the check of
   the generated files. When some job lists `projects`, the job is unchanged.
3. Nothing else in the generated workflow changes.

## Proof

- A test pushes a branch, force-pushes it over a commit the clone no longer holds, and shows that
  `--list-changed-projects --push <old>..<new>` exits 0, lists every project and prints the notice.
- A test that a base which is not a commit-ish at all still fails as today.
- Generator tests: with no job listing `projects`, there is no listing step and no output, and the
  workflow is otherwise unchanged. With one, the workflow is byte for byte as today.
- Full lane round on `6bdb59c8`: fmt, clippy, deny and the release build exit 0; `cargo test`
  exit 101, 1724 passed and 1 failed: `sync::a_job_checks_out_the_history_when_a_command_runs_a_rule_that_reads_it`
  counted the listing step among the `bin/gate` steps of a configuration where no job lists
  `projects`. That listing step, which T-119 removes there, was the only cause: the five steps
  left are the `changes` job's `sync --check` and one per job. The test now asserts that the
  workflow has no listing step and no `projects` output, then counts 5; its history-checkout
  assertions are unchanged.
- Full lane round on `97fa4596`, each code read from cargo's own `$?` on the line after it
  (`EXIT $? : <command>`): `cargo fmt --all --check` 0, `cargo clippy --locked --all-targets -j 4 -- -D warnings`
  0, `cargo test --locked -j 4 --no-fail-fast` 0 (1725 passed, 0 failed), `cargo deny --locked check`
  0, `cargo build --release --locked -j 4` 0. Review next.
- `bin/gate sync` on this repository: state what it writes.
- All cargo runs go through the lane, and each exit code is read from cargo's own status.

## Resume point

Written, pushed and green; in review.

- Focused lane run on `04110568`: `cargo test --locked -j 4 -p gate-host --test host changes`
  exit 0 (14 passed); `cargo test --locked -j 4 -p gate --test cli` exit 0 (66 passed).
- `bin/gate sync` on this repository (the released 0.3.5 core): `4 generated, 0 written`, exit 0.
- The core of this branch, `gate sync` on an export of this repository's tree: one file written,
  `.github/workflows/gate.yml`, 10 lines removed (the `projects` output and the listing step, since
  no job here lists `projects`), nothing else. The committed workflow keeps them until Gate checks
  itself with the release that carries this change.
