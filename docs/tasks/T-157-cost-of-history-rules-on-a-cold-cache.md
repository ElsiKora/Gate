# T-157: The cost of the history rules on a cold cache

| Field | Value |
| --- | --- |
| Status | planned, second batch |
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

## Resume point

2026-12-30: planned by the lead, from a consumer's report. Its times were not measured again here.
