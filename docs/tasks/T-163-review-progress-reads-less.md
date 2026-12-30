# T-163: `ledger/review-progress` reads only what its table needs

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, not released yet) |
| Release | a later `ledger` |
| Writer | a writer session on `task/T-163-review-progress-reads-less` |
| Reviewer | an independent review session |
| Depends on | T-138 and T-157 merged |
| Touches | `plugins/ledger` (the generator `ledger/review-progress`, its page and tests), `plugins/ledger/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

On a cold cache `git/main-history` runs this generator for almost every commit it asks about. In T-157's
measurement it took 12.1 of 14.6 seconds. It parses every record of the implementation and verification
files and the follow-ups in full, while its table needs the `Status` of the implementation records.

## Scope

1. Measure first: the generator as it is after T-147, and one that reads the statuses alone, on the
   synthetic repository of T-157. Go on only if a cold run takes at least a third less.
2. Read only what the table counts. The table stays the same byte for byte, on synthetic and on real
   ledgers, and every problem the generator reports today is still reported.

## Done when

- The times before and after are in this file, with the command that measured them.
- One round on the farm exits 0 on the pushed tip, with the `ledger` component.
- No tag is pushed. The lead releases.

## The measurement (farm, 2026-12-30)

T-157's synthetic repository, the core of main at `5213b133` with its timing lines, `gate check --rule
git/main-history --timings --plugin ledger=<build>` with every plugin compiled and no stored answer, two
rounds. Four builds of the component:

| Build | What it is | Wall | `review-progress` in all, and its runs |
| --- | --- | --- | --- |
| `base` | main at `5213b133` | 15,830 and 15,790 ms | 12,574 and 13,019 ms, 20 runs |
| `t147` | with T-147's reader | 15,921 and 16,857 ms | 13,140 and 14,037 ms, 20 runs |
| `lean` | `t147`, reading the `Status` of the implementation records only | 6,436 and 6,778 ms | 3,959 and 4,085 ms, 20 runs |
| `own` | `t147`, reading no record at all | 2,442 and 2,384 ms | 16 and 15 ms, 1 run |

- **`own` is no candidate.** It was built to show what the generator costs without its records: the roadmap
  and the decision index alone. It skips the step that looks up the queue, so it writes 0 in the four rows
  of `I/V pairs`, and it cannot report the two problems of a queue row (a record that is missing, and one
  without a status). It ran once: the commits do not change the roadmap, so its stored result answered the
  others. Reading and parsing the records is therefore nearly all of the cost.
- **What a repository gains.** `--plugin` gave the build to all 19 commits. In a real run a commit that pins
  its own older `ledger` keeps that one. In the report's shape these are 4 of the 19. Counting the saving
  on the other 15 only, from the times of each commit, the cold run falls from 15.8 s to 8.8 and 9.3 s: 44
  and 41 % less, which is more than the third the task asks for.
- **The same answers.** Without the line that names the build and its sha256, the output of all 12 checks
  is the same, and so are the lines of `gate sync`. The generated roadmap was compared byte for byte for
  `base`, `t147` and `lean`, and was the same; for `own` it was left out, since its counts are wrong.

## Design (accepted by the lead)

The generator reads the records the execution queue names, and of them the `Status`:

- **An empty queue reads no record.** Nothing else in the generator looks at the implementation files.
- **Otherwise it reads the implementation collection** (`implementation` and its same-stem directory), finds
  the record lines as now, keeps the first definition of each id the queue names, and takes the status from
  its section. It no longer reads the verification collection and the follow-ups, nor the sections of the
  other records.
- **One reader.** `records.rs` gets a function that answers the status of the named records. It uses
  `read_records`, the function the rules use, and its field pattern, with the matches filtered to these ids.
  So a record, its section, its fenced code, the first of two definitions and the leading backticked value
  are read by the same code as before. `Ledger::read` does not change.
- `queue_pairs` takes the answer instead of a `Ledger`: an id that is absent is "no implementation record",
  one without a value "no status". The texts, lines, order and keys of the problems stay.

**Can a problem go unreported?** No. The generator reports what `parse` finds in the roadmap, the untracked
roadmap or index, the block, and the two problems of a queue row. Only the last two need records, and
only implementation records: `Execution I/V pairs` has always been counted by the implementation status.
One failure goes away: a verification or follow-up file that cannot be read stopped the generator, and with
an empty queue an implementation file did too. The table does not depend on them, so it is written now. A
rule that reads the file still fails.

**What changes for a user.** The table and the problems are the same. A stored result of the generator now
stays valid when only verification or follow-up files change, so `gate sync` and the history rules run it
less often. No option, text or key changes.

**Not proposed: stopping at the last named record.** The files could be read in order until every id is
found. In the two real ledgers that configure the generator that is after 80 of 112 files (17,043 of 18,365
KiB, 195 rows) and after all 7 files (66 rows), so it saves little.

### Proof of the same table

`cmprun.sh` of T-147 runs `gate sync --check` on seven exported ledgers. Two of them configure this generator,
so on the other five it proves nothing about it. The comparison therefore has three parts, each with the
released `ledger` 0.3.6 and the new component, outside this repository, as counts here:

1. The two ledgers that configure it, as they are: `gate sync --check` finds nothing out of date, and the
   written roadmap is the same byte for byte.
2. All seven, with a made-up roadmap whose queue names every implementation record of the ledger and one that
   does not exist: the same roadmap byte for byte, and the same problems with their lines. Two of the
   seven have no such record, so they check the problem only.
3. Ten earlier states of the larger of the two ledgers, spread over its history, as in part 1.

### Tests

- The existing tests of the generator pass unchanged.
- The two problems of a queue row, a record defined twice with two statuses (the first counts), a `Status` in
  fenced code, a second `Status` line, a status without backquotes, and a record in a file of the
  same-stem directory: each row counted as `Ledger::read` would count it.
- The read set: with a filled queue no verification or follow-up file is read, with an empty queue no
  implementation file either.
- The times before and after on the farm, with main and the new component.

The page says which files a filled queue reads. The changelog says that a commit which pins an older
`ledger` keeps that version's speed.

## The comparison (2026-12-30)

`gate sync` of the released core 0.3.8, the component of the release round of 0.3.6 against the one of
`7b4ca826`, and again against the one of `31b08a49`, after the review. Both gave the same result. The
managed block was emptied first in the real roadmaps, and added to the three oldest states, which had none,
so that every table is written. In all 19 inputs the roadmap is the same byte for byte, and so is the
output, problems and lines included:

| Part | Inputs | Queue rows | Problems |
| --- | --- | --- | --- |
| 1. the two ledgers that configure the generator; also the same as the committed table | 2 | 195 and 66 | 0 |
| 2. all seven, with every implementation record and one that does not exist | 7 | 1 to 1,206 | 1 each |
| 3. earlier states of the larger ledger | 10 | 0 to 180 | 189, 66, and 0 in the others |

A record that exists without a status occurs in none of the made-up queues; the tests cover it.

## Before and after (farm, 2026-12-30)

T-157's synthetic repository, core 0.3.9, `gate check --rule git/main-history --timings` with every plugin
compiled and no stored answer. Only the head's `gate.lock` pins the component, so the 4 commits with their own
pins keep the older `ledger` they name. Before is main at `c509e953`, whose component is the one of the release
round of 0.3.6; after is `31b08a49`. Three rounds, in turn, all with the same findings:

| Round | Before, wall | After, wall | Less |
| --- | --- | --- | --- |
| 1 | 15,486 ms | 9,223 ms | 40.4 % |
| 2 | 15,331 ms | 9,111 ms | 40.6 % |
| 3 | 16,068 ms | 9,172 ms | 42.9 % |

The queue test of this branch also passes on the source of `c509e953`: its expected values are the old ones.

## The review's findings and what became of them

The independent review of `7b4ca826` found 0 M, 3 S and 5 N. This is the one fix round.

- **S1, fixed** in the texts: a file the table does not need no longer stops the generator when it cannot be
  read.
- **S2, fixed:** the reader uses the rules' own field pattern. The one for `Status` alone read a lone carriage
  return differently.
- **S3, fixed:** the changelog gives the time of the component that ships, measured as above.
- **N1 to N3, N5, fixed:** two exact phrases in the changelog; the test notes listed directories too, and has
  Windows line ends, a record named by two rows, one that ends without a line end and a lone carriage return.
  It was also run once on the old source.
- **N4, left:** `docs/plan.md` is the lead's.

## Results of the final round

On the farm, at `b84a15dc`, with git 2.54.0 (2026-12-30), the full round: fmt, clippy of the workspace, `cargo deny`,
the release build, the `ledger` component and `cargo test --locked` for the whole workspace exit 0;
tests passed 2029 failed 0 ignored 7.

## Resume point

2026-12-30: merged by the lead. The release is a later `ledger`.
