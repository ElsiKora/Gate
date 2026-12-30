# T-152: `ledger/records` requires fields of every implementation record

| Field | Value |
| --- | --- |
| Status | reviewed; waiting for the full round |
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

## Design (approved by the lead, 2026-12-30)

### The option

`required-fields`, an option of `ledger/records`: a list of entries, each with field names and, if the
fields depend on the status, the starts of the statuses. Absent, nothing changes.

```toml
[rules."ledger/records"]
level = "error"
options = { required-fields = [
    { fields = ["Status", "Blocked by", "Owning repository"] },
    { status-prefixes = ["completed", "done"], fields = ["Commit"] },
] }
```

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `fields` | array of string, not empty | required | Field names as the record writes them, before the colon. |
| `status-prefixes` | array of string, not empty | absent: every record | The entry holds for a record whose status starts with one of these, compared as written, like the plugin options `planned-prefixes` and `started-prefixes`. |

A prefix and not a whole status, because real statuses go on after their first words
(`in progress; the second part waits`). A record without a readable status meets only the entries without
`status-prefixes`, so a ledger that uses prefixes also requires `Status` of every record.

- The option covers every record of the `implementation` collection, paired or not. The five fields that a
  paired record must have already (`Status`, `Blocked by`, `Verification items`, `Commit`,
  `Owning repository`) stay with `record-field` there, so a paired record gets no second finding.
- `Owning repositories` counts as `Owning repository`, and `Verification` as `Verification items`, as in
  paired records.
- The record has the field exactly once and not empty. An empty or repeated `Status` or `Blocked by` is
  already a `record-field` finding on every record, so for these two only a missing field is new.
- Configuration errors (exit 2): an empty list, an empty name or prefix, a name with a colon.

### The aspect

A new aspect, `required-field`. `record-field` could hold it, but its findings have no target of their own,
so an exception there covers a whole file. An exception should cover one record, and `record-field` has to
keep its targets. An aspect of its own also has its own level.

| | |
| --- | --- |
| Location | the record's first line |
| Key | `<id>/<field>#required` |
| Target | `<path>:<id>` |
| Message, missing | `docs/ledger/implementation-slices.md I-API-003 has no Commit field; write "  - Commit: <value>" below the record's line` |
| Message, empty or repeated | `docs/ledger/implementation-slices.md I-API-003 must contain exactly one non-empty Commit field` |
| Message, a `Status` that cannot be read (the lead's decision after the review) | ``docs/ledger/implementation-slices.md I-API-003 has a Status field that names no status; write the status in backticks right after the colon, such as "  - Status: `planned`"`` |

`<path>` is the file the record stands in. The older messages of the rule name the entry file even for a
record in the directory of the same name; they stay as they are.

### Old records

| Way | What it costs |
| --- | --- |
| Activation by commit | `ledger/records` would read history: a second reading of the whole collection at the activation commit, a full clone in CI, and a rule that a push without changed files must run again. An old record that loses a field later is still excused. |
| A list of excepted records in the option | The configuration guide says that data which exempts something is an exception and not an option, and nothing would report an entry that is no longer needed. |
| `gate.exceptions.toml`, target `<path>:<id>` | One entry and one reason per record. An unused entry is reported. It also excuses the record's other fields. Right for a few records that stay as they are. |
| `gate baseline write` | One command and one entry per finding. The key names the record and the field, so an old record that loses another field is reported, and a repaired one has to leave the baseline. `write` accepts every finding of that moment, so the tree has to be clean otherwise. |

The design adds nothing for this: the baseline for the old records, an exception for one that stays. The
page says so.

### Measured on real ledgers

Read-only, with a port of the reader. Five consumer trees have implementation records, 1,986 in all. In
four of them (787 records) every record has the five fields. The fifth has 1,199 records, of which 157 are
paired. With the option as in the example above, 157 of the other 1,042 are incomplete, by chance the same
number:

| Field | Missing | Empty or repeated |
| --- | --- | --- |
| `Status` | 0 | 0 |
| `Blocked by` | 4 | 0 |
| `Owning repository` | 144 | 0 |
| `Commit`, statuses that start with `completed` or `done` | 11 | 1 |

That is 160 findings, which a baseline takes. Of the records `in progress` that are not paired, 30 of 76
have no `Commit`, so a `Commit` required of every status would be wrong there. In the last 240 commits of
that ledger, three have records that lost a field: three times `Owning repository`, twice `Commit`.

### Existing users

Nothing changes without the option. No existing text, key or target changes.

### What stays unseen

- Fields of plan headings, verification records and follow-ups.
- Whether a value is right: `Commit: pending` is a value. `record-commit` judges paired records only.
- A record the grammar does not read; `record-shape` reports it.

### Code

`RecordsOptions` gets the option and its check. `Tracking` carries it, and `check_all` judges it in its pass
over all implementation records, after `Status` and `Blocked by` are read.

### Tests

- A record that is not paired and loses its last two lines, `Owning repository` and `Commit`: two findings,
  with line, key and target. The same for a paired record: exactly the findings of a run without the option,
  which are the two of `record-field` and, for a completed record, the one of `record-commit`.
- By status: `Commit` missing from a `completed` record, from a `completed for ...` one and from a planned one.
- No option: a record without fields passes.
- An empty and a repeated field; an empty and a repeated `Status` give one finding.
- `Owning repositories` and `Verification` count; a field that only a listed name requires, on a paired
  record too; a record in the directory of the collection has its own file as target.
- Each configuration error.

### The lead's answers

Yes to all three. The page has an example of the baseline for old records and says that `Commit: pending`
counts as a value.

### The questions were

1. The shape of `required-fields`, a list with optional `status-prefixes`: yes?
2. A new aspect `required-field` with the target `<path>:<id>`, and `record-field` untouched: yes?
3. Old records through the baseline and exceptions, with no mechanism of their own: yes?

### Changes after the review

The independent review found nothing that must be fixed, four things that should be, and six small ones. All
are fixed.

- A required `Status` without backticks is reported under the same key. Until then such a record met only the
  entries without `status-prefixes`, so its lost `Commit` was reported by nothing. In the five ledgers no
  record has such a status.
- A status prefix with backticks or with white space before it can hold for no record and is a
  configuration error.
- The page puts the exceptions before the baseline, since an exception takes the finding of a baseline entry.
- Both spellings of one field are judged once, under the first one.
- Tests for the cases the design lists and the first version left out, for a record between two others, for
  fenced fields and for a ledger without `parity`.

### Results of the short run

The run on `fb474af2` is in the task file of T-147. Without the option the seven trees have the findings of 0.3.5.
With the example of the page the component gives 160 `required-field` findings on 157 records of the largest
ledger, as the port said.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `ledger` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from a consumer's ask.

2026-12-30: the design above is written on `task/T-152-ledger-required-record-fields`, a branch cut from
`task/T-140-ledger-decisions-not-indexed`. No product code before the lead's yes.

2026-12-30: approved; the code, tests, page and changelog are written on top of T-140. Nothing is compiled
yet. Next: a short run on the farm, then the review.

2026-12-30, later: reviewed; the fix round is written, on top of T-140's. Next: the full round on the final
tip.

2026-12-30, last: the short run and the comparison are done, see the results above. Next: the full round on the top
of the stack, together with other finished tasks; then the lead merges.
