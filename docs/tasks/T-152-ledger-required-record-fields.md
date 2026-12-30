# T-152: `ledger/records` requires fields of every implementation record

| Field | Value |
| --- | --- |
| Status | planned, second batch |
| Release | a later `ledger` |
| Writer | a writer session on `task/T-152-ledger-required-record-fields` |
| Reviewer | an independent review session |
| Depends on | nothing; T-138, T-140 and T-147 touch the same plugin |
| Touches | `plugins/ledger` (`ledger/records`, its page and tests), `plugins/ledger/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

`ledger/records` requires `Status`, `Blocked by`, `Commit` and `Owning repository`, but only of paired
records: those of the one plan that `[plugins.ledger] options` `parity` names. Any other implementation
record may lose any of them, and every rule passes. A consumer met this: the replay of a branch dropped the last two lines
of a neighbouring record, `Owning repository` and `Commit`, without a conflict, because two records
ended alike. Of its 905 implementation records, 865 have a `Commit`.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. It covers:
   - **Options.** The fields required of every implementation record, by its status. Absent, nothing
     changes.
   - **Old records.** How a ledger with older records starts without repairing them all. An activation by
     commit, as the `git` plugin has, needs history, which `ledger/records` does not read. Compare it
     with a list of excepted records and with the baseline, and say what each costs.
   - **Aspect.** Whether `record-field` covers it, since its keys and targets must not change for paired
     records.
   - Measured read-only on real ledgers, with counts only recorded here.
2. After the lead's yes, implement it. Tests: a record that loses its last two lines, by status, paired
   and not paired, and a ledger without the option.
3. Update the page and the changelog.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `ledger` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from a consumer's ask.
