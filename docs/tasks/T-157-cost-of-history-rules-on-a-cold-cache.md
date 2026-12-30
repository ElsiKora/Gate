# T-157: The cost of the history rules on a cold cache

| Field | Value |
| --- | --- |
| Status | the budget part is written; the measurement runs on the farm |
| Release | a later core; a later `git` if the rule changes |
| Writer | a writer session on `task/T-157-cold-history-rules` |
| Reviewer | an independent review session |
| Depends on | nothing |
| Touches | `crates/gate-host` (`git.sync-state`), perhaps `plugins/git` (`git/main-history`), `docs/guide/configuration.md`, `plugins/git/rules/main-history.md`, the changelogs, `docs/plan.md`, this task file |

## Goal

A consumer reports a run of `git/main-history` on a fresh clone that took 78 seconds, 57 of them in
`git.sync-state`: 19 calls of about 3 seconds, one for each commit asked about. With the stored answers
the whole run took 9 seconds. Its CI job had `fail-after = 30`, so the job failed without a finding of
any rule.

The rule asks `sync-state` for each direct commit since `activation` that changes a path outside the
documentation. So the cost of a cold run grows with the history until `activation` moves. The guide says
that a cold run "takes seconds", and shows the history rules left out of `pre-commit` only. It does not
warn about a CI job with a budget.

## Scope

1. Measure first, on the farm, on a synthetic repository with a comparable tree and 20 such commits:
   where the 3 seconds of one call go (the snapshot, loading the commit's plugins, its generators, the
   comparison), and what successive commits share already. Write the numbers in this file and message the
   lead with a proposal before any code.
2. If a large part is repeated between commits with the same pins and mostly the same files, share it.
   An answer must stay the same as one computed alone.
3. The guide and the rule's page say what a cold run costs and what it grows with, that a history rule
   does not belong in a job with a tight `fail-after`, how to give it a job of its own with
   `--skip-rule` and `--rule`, and what `cache = true` changes.

The budget itself stays as it is: it measures what the run took, and only compiling plugins is left out.
A budget that also left out a cold cache would no longer say that a job is slow.

## Done when

- The cold time before and after is in this file, with the command that measured it.
- One round on the farm exits 0 on the pushed tip, with the `git` component.
- No tag is pushed. The lead releases.

## Measurement (prepared)

### The synthetic repository

A script makes it from a fixed seed. Its size follows counts of a repository where the rule asks for 19
commits, as in the report; no content is taken from it.

- 1,180 commits on main and 16,378 files at its head, 44 MiB of them documents, most in ledger record
  files. The first commit asked about has 9,300 files and 18 MiB of documents.
- 19 direct commits change a file under `.claude/`, which `documentation` does not match, so the rule
  asks for each. Between two of them the tree grows through a merge, and 60 direct commits change
  documents only.
- The first 15 of the 19 have a `gate.toml` that is no configuration of this core, so the run's
  configuration and generators answer for them. The last 4 have their own, in two sets of pins, and the
  head has a third. Each set has eight plugins, and four generators run: `agents/adapters`,
  `agents/agents-block`, `ledger/decision-counts` and `ledger/review-progress`.

### The runs

The core is built from main with timing lines around each step of `sync_state_at`, `compute`,
`at_own_configuration`, `commit_plugins` and `state_in`, and around each generator that runs, its
reads apart. That patch is for the measurement only and is not on this branch. Each run is `gate check
--rule git/main-history --timings`:

- `empty`: an empty cache, as on a fresh clone;
- `cold`: plugins fetched, compiled and declared before, but no stored answer or result;
- `warm`: the cache of the cold run.

A trial of the `empty` run with the released 0.3.8 on a loaded workstation, only to check the script:
exit 0, 35,920 ms in all, 25,034 ms of it in `git.sync-state` in 19 calls, 63 generators run and 17
answered from the cache. The numbers to decide on come from the farm.

### Read in the code, to be measured

- An answer under the run's configuration runs every generator on that commit's tree. A generator's
  stored result is used only when every file it read is the same, so one changed record file makes
  `ledger/review-progress` read all of them again.
- Plugins an old commit pins are fetched and compiled inside `git.sync-state`. The compile time the
  budget leaves out is that of the run's own plugins only (`Loaded::loads`), so this compiling counts
  toward `--fail-after`, although the guide says compiling does not count.

## The budget leaves out everything compiled

Decided by the lead on 2026-12-30: whatever is compiled stays out of `--warn-after` and `--fail-after`,
wherever it happens. At the end of a run, `GitHistory::finish` adds the modules that `sync-state` loaded
to `Loads`: those of the commits' own configurations, and the run's plugins loaded again with their
generators. `over_budget` does not change.

- `--timings` counts these modules, and names them: `modules: 3 from the cache, 2 compiled (4 of the 5
  for sync-state)`.
- Compile times are added up. Where `sync-state` compiles while another plugin's call runs, the budget
  leaves that time out for both. This only happens in a run that compiles, so it can let a first run pass
  and never fails one.
- Downloading and reading a plugin still count, as for the run's own plugins.
- Tests, both without a clock: `Loads` adds the parts up, and a run whose `sync-state` compiles a plugin
  the run left out reports it in `--timings`.

## Resume point

2026-12-30: the budget part is written and not compiled yet. The measuring job runs on the farm. Next:
its numbers and a proposal for the rest in this file, then the lead's yes. No other product code before.
