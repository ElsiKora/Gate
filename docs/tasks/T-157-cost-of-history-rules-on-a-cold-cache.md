# T-157: The cost of the history rules on a cold cache

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, not released yet) |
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

## Measurement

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

### The numbers (farm, 2026-12-30, main at `5213b133`)

`gate check --rule git/main-history --timings`, one run each, on 16 cores beside other jobs. The three
runs gave the same findings.

| Run | Wall | in `git.sync-state` | Calls that computed |
| --- | --- | --- | --- |
| `empty` | 23,129 ms | 18,163 ms | 19 |
| `cold` | 15,664 ms | 14,598 ms | 19 |
| `warm` | 1,621 ms | 1,286 ms | 0 |

Where the 14,598 ms of the cold run go, over all 19 calls:

| Part | Time |
| --- | --- |
| `ledger/review-progress`, on the commits' trees | 12,111 ms |
| the run's own generators on the head's tree, for a cache key | about 980 ms |
| loading the plugins two sets of pins name, their modules in the cache | 320 ms |
| listing the commits' trees | 275 ms |
| `agents/adapters`, `agents/agents-block`, `ledger/decision-counts` | 478 ms |
| all other steps (configuration, lock, validation, comparison, the run's context) | under 200 ms |

- One call takes 0.4 to 1.6 s here. The report's 3 s are of another machine, and its repository has
  larger records.
- `ledger/review-progress` read 506 MiB in 20 runs. Reading took 2.0 s in all; the rest is its own work.
- In the `empty` run, loading the two sets of pins took 4,426 ms instead of 320 ms: that is the compiling
  the budget leaves out now.
- What successive commits share already: the listing and the file contents by id, one `git cat-file`,
  the loaded plugins of a set of pins, and a generator's result when every file it read is the same. The
  last answered 17 of 80 generator runs, but none of `ledger/review-progress`: each commit changes a
  record file.
- The warm run is not free: 1,179 of its 1,621 ms are `ledger/review-progress` on the head's tree. An
  answer under the run's configuration is stored under a key that holds the paths the run's generators
  write, so they run to build the key. Their stored result was gone, because the cold run's old commits
  overwrite it. A second warm run would find it, until a commit changes a record file.

## Proposal (accepted by the lead)

| Part | Cold | Warm | Can an answer differ from one computed alone? |
| --- | --- | --- | --- |
| now | 14.6 s in `sync-state` | 1.3 s | |
| 1. The run's outputs only when a generator failed (core) | about 1.0 s less | about 1.2 s less, so near 0 | no |
| 2. `ledger/review-progress` reads only what it counts (`ledger`) | being measured | none after part 1 | no: the same table from the same text |
| 3. The compiling left out of the budget (core, written) | 4.1 s less counted on an empty cache | none | no |

**1. The run's outputs only when a generator failed.** An answer under the run's configuration depends on
that configuration, and on the paths its generators write on the head's tree only when a generator
failed at the commit: those paths then stand in for what it could not produce. Today every such answer
is keyed by both. It would be stored under the hash of the configuration alone, and the outputs' paths
would join the key only for an answer that used them. The entry of the first kind says which it is. The
answers do not change, so `SYNC_STATE_VERSION` stays; answers stored under the old key are computed once
more. Tests: a second run with stored answers runs no generator; a changed output path of the run still
gives a new answer where a generator failed, and none where all of them ran.

**2. The generator reads only what it counts.** It parses every record of the implementation and
verification files and the follow-ups, with all their fields. Its table needs the `Status` of the
implementation records. Reading only these halves the files, and a change of a verification file then
leaves the stored result valid. This is a change in `plugins/ledger`, where other tasks are open, so it
would be cut from their merged result, or go to their writer. Only commits that the run's configuration
answers, or that pin the new version, gain from it.

**Not proposed.** Running a commit's generators side by side: the others take 25 ms a commit together.
Computing several commits at once: the rule asks for one at a time, and asking for a list needs another
plugin interface.

### Would asking for the changed paths alone avoid the generator?

Yes, but not under the interface `gate:plugin@0.3.0`.

- `sync-state(commit)` promises every path `gate sync` produces and every one that differs. The core
  does not know which paths the rule will look up. It also cannot narrow the answer to the commit's own
  changes: for a path a commit removes, the rule asks about the parent.
- With the paths in the question, the core could run only the generators that can write them. All it
  knows of that before a run is `owns`. A path under a glob that a generator owns is that generator's.
  For any other path, each generator that owns no glob might write it, so all of those still run.
- In the repository the report fits, all 19 commits change only paths that `agents/adapters` owns. There
  the cold run would drop from 14.6 s in `sync-state` to about 1 s: `agents/adapters` (0.2 s), the
  listings (0.3 s) and loading (0.3 s).
- One answer would differ from today's: when a second generator also writes a path another one owns.
  `gate sync` refuses such a configuration, and today both generators count as failed there.
- The price is a new function in `wit/gate.wit`. A core loads only plugins built for its interface, so a
  new version means that all 13 plugins, and those consumers build, are released again. Added without a
  new version, it would give a `git` plugin that older 0.3 cores fail to load. Stored answers would need
  the set of generators in their key.

So it is the largest single gain, and not worth an interface change of its own. It belongs in the next
one that is made for other reasons, together with a way for a generator to declare what it writes without
owning it, which would also help a commit that changes a path nobody owns.

### What is left of the 4.4 s after the budget part?

About 0.3 s: fetching and reading the components (307 ms) still counts. The compiling, about 4.1 s, does
not. The `empty` run took 22.9 s by its `total` phase (23.1 s of wall time), of which 3.4 s, the run's own
compiling, were left out before; about
15.4 s count now, against 19.5 s.

**The guide and the rule's page** then say: the cost of a cold run grows with the direct commits since
`activation` that change a path outside `documentation`, and with what the generators read; such a rule
gets a CI job of its own (`--rule 'git/main-history'` there, `--skip-rule git/main-history` in the job
with the tight `fail-after`); `cache = true` keeps the answers between runs; and moving `activation`
forward shortens the history.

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

## Decisions of the lead (2026-12-30)

- Part 1 is written on this branch. `SYNC_STATE_VERSION` is not raised here; T-146 raises it to 9, which
  covers the new layout of the keys too, since no release had 9.
- Part 2 becomes a task of its own, T-163, on a branch cut after the open `ledger` tasks are merged. It goes
  ahead if the second measurement shows that it takes at least a third off the cold time.
- Part 3 is accepted.
- What is not proposed stays out, for the reasons given.

As written, part 1 keeps an answer under one of three keys: the commit's; the commit's with a hash of what
the answer takes from the run's configuration; and, where a generator failed, with that hash and the paths
the run's generators write. An entry under a shorter key says that the next one holds the answer. The two
run-dependent keys have their own names, so no key of the earlier layout is read as one of them.

### What an answer under the run's configuration reads of the run

Followed through `compute`, `state_in` and what they call:

| Read | Where | Key that holds it |
| --- | --- | --- |
| the paths of the hooks and the workflow | `sync::core_outputs` | the configuration's hash |
| the text of these files, and which CI jobs read history | the same | none: it decides drift only, and such an answer has no drift |
| the `[generate]` entries, and the project of each | `sync::generator_entries` | the configuration's hash |
| an entry's options, its plugin's options, the project's root and the plugin's `reads` | `PluginGenerators::generate` and `owns` | the configuration's hash, through the key of a stored generator output |
| the bytes of the entry's plugin | the same | the same key: the sha256 pinned in `gate.lock`, or of the `--plugin` build |
| the globs a generator owns | `owns` | the same: they follow from the plugin's bytes and the project's root |
| the projects without an entry | nowhere | none |
| the paths the run's generators write on the run's tree | `run_outputs`, only when a generator failed | the third key |
| rule settings, exceptions, the baseline, pins of other plugins | nowhere in an answer | none |
| the rule filter | `run_context`, for a check that can fail but changes no answer | none |
| the core's version and the `--plugin` builds | every call | every key |

The tree itself is the commit's, which its id names. A commit whose generator options are wrong is
answered this way since T-146, like one whose `gate.lock` or rule options do not fit: it reads the same
of the run, under the same key. Whether they are wrong follows from the commit and the `--plugin` builds,
which are in every key.

The guide and the rule's page say what a cold run costs and give the rule a job of its own.
`git/no-ci-skip` may stay in the job with the budget: on the synthetic repository a cold call of it took
274 ms over 1,180 commits, with the released 0.3.8 on a loaded workstation (`gate check --rule
git/no-ci-skip --timings`).

### The review's findings and what became of them

The independent review of `46f29560` found 1 M, 3 S and 6 N. This is the one fix round.

- **M1, fixed.** The set of projects was in the old key through the outputs, and in none after part 1, so
  an answer could be stale when a project without a `gate.toml` came or went. The new hash holds each
  entry with its project's name and root. A test lets one go and another come.
- **S1, fixed in the code rather than in the text.** The key no longer holds the configuration files, but
  what an answer reads of them (the table above). So an exception, the baseline, a rule's level or
  another plugin's pin keep the stored answers. The guide lists what does not. Tests for both sides.
- **S2, fixed.** The guide's hook example leaves `git/main-history` out of `pre-push` too.
- **S3, fixed.** `--timings` prints the line on modules whenever some were loaded for `sync-state`.
- **N1, fixed.** The hash needs no plugin loaded, so a run with every answer stored loads none for it.
- **N2, fixed.** Every load for a commit's configuration is counted, also a second one for the same pins.
- **N3, fixed.** Tests for a changed configuration with a failed generator and for each missing entry,
  which is also what an entry of the earlier layout looks like.
- **N4 to N6, fixed:** the question about the parent, this file's status and times, the changelog of
  `git`.

The reviewer went through the new key once more on `0c877ade`, before reading the table above, and found
no input that is read and stands in no key: 0 M, 0 S and 4 N.

- **N1, N2, fixed:** the guide says that a commit whose `gate.lock` or plugin options do not fit follows
  the run's configuration too, and the architecture leaves `git/main-history` to CI like the guide.
- **N3, left:** when two calls compile the same pins at the same moment, both compile times are left out
  of the budget. It needs two rules that ask `sync-state` at once in a first run, and never fails one.
- **N4, fixed:** one test changes the plugin's options, its `reads`, the workflow's path and a project's
  root under the same name, and expects one more stored answer for each.

## Before and after (farm, 2026-12-30)

The same synthetic repository and command, `gate check --rule git/main-history --timings`; before is main at
`5213b133` with the timing lines, after is `0c877ade` without them, cold and warm twice each. The machine
carried more load in the second run. All runs gave the same findings.

| Run | Wall before | Wall after | Counted toward the budget before | after |
| --- | --- | --- | --- | --- |
| `empty` | 23,129 ms | 22,380 ms | 19,534 ms | 14,968 ms |
| `cold` | 15,664 ms | 14,820 and 14,776 ms | 15,576 ms | 14,745 and 14,714 ms |
| `warm` | 1,621 ms | 271 and 268 ms | 1,595 ms | 249 and 255 ms |

Counted is the `total` phase without the compiling that `--timings` names. A warm run ran no generator.
What is left of a cold run is almost all `ledger/review-progress` on the commits' trees, which T-163 is about.

## Results of the final round

Thirteen tasks went through one full round together, joined on `task/T-146-merge` at `93f3ba84`: T-136 to
T-140, T-143 to T-147, T-152, T-153 and T-157. On the farm, with git 2.54.0 (2026-12-30), every step exits 0:
`cargo fmt --all --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`,
`cargo deny --locked check`, the release build, the components of `frontend`, `git`, `ledger`, `nestjs` and
`typescript`, and `cargo test --locked` for the whole workspace: 2,027 passed, 0 failed, 7 ignored.

## Resume point

2026-12-30: merged by the lead. The release is v0.3.9 and its plugins, T-164.
