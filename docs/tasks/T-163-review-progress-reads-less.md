# T-163: `ledger/review-progress` reads only what its table needs

| Field | Value |
| --- | --- |
| Status | planned, if its measurement shows at least a third less |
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

## Resume point

2026-12-30: planned by the lead, from T-157's proposal. The measurement is queued.
