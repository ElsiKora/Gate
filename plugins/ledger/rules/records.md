# `ledger/records`

Ledger records keep their fields, counterparts, commits, dependencies and closure evidence.

## What it checks and why

A record that lost a field, a closed record without evidence, or a dependency on a record that does
not exist makes the ledger say something false about the state of the work. Records are read as the
[plugin page](README.md#records) describes.

- `input`: a file the rule reads that is not tracked (`[plugins.ledger] options` `implementation` and, with `parity`, the plan `parity.plan`), reported at
  its path; the rule checks nothing else until it is. A project without its ledger fails the rule:
  create it, point the option at it, or turn the input off with `levels = { input = "off" }` and a `decision`.

- `record-shape`: a collection without a record of its kind, a line that looks like a record but does
  not parse, a record without a title. `record-unique`: an identifier defined twice in a collection.
- `record-field`: a required field missing, repeated or empty (`Status`, `Blocked by`, `Commit`,
  `Owning repository` on paired records; `Phase`, `Status`, `Exit evidence`, `Prerequisite links`,
  `Owner`, `Ledger links`, `Exit criteria` on production blockers), a `Status` or `Phase` that is not
  one backticked value, an optional field repeated, a phase outside `blocker-phases`.
- `required-field`: a field that `required-fields` asks of an implementation record and that is missing,
  repeated or empty. See [fields of every record](#fields-of-every-record).
- `record-dependency`: a `Blocked by` or `Prerequisite links` entry that names an unknown or repeated
  record, a paired `Blocked by` that is not `none` or a list of backticked `I-`/`F-` identifiers, and
  plan and implementation `Blocked by` sets that differ. `dependency-cycle`: a cycle of `Blocked by`
  reachable from a paired record.
- `record-closure`: a closed implementation record whose verification notes are a placeholder or whose
  dependency is open; a production blocker with status `closed` whose `Exit evidence` is a placeholder
  or whose prerequisite is open.
- `record-commit`: a closed paired record without a backticked 40-hex `Commit` in plan and
  implementation, plan and implementation commits that differ, and, with `unfinished-commit-pending`,
  an unfinished paired record whose commit is not `pending`.
- With `[plugins.ledger] options` `parity`: `record-counterpart` for a plan heading without its
  implementation or verification record and the reverse, and an implementation record whose
  `Verification items` is not its own `V-` record; `parity-fields` for an active plan record (status
  `active-status`) without `reference` (a backticked full commit id) and each of `fields`.

A value is a placeholder when, with links reduced to their text, markup and trailing `.`, `;` and `:`
removed, white space collapsed and in lowercase, it is one of `pending-values` or matches one of
`pending-patterns`. Statuses are compared with `closed-statuses` in lowercase, except for
`unfinished-commit-pending`, which compares them as written. The status agreement of paired records
is `ledger/record-status`.

Scope: project. Reads history: no. Aspects: `dependency-cycle`, `input`,
`parity-fields`, `record-closure`, `record-commit`, `record-counterpart`, `record-dependency`,
`record-field`, `record-shape`, `record-unique`, `required-field`.

### Fields of every record

`record-field` requires `Status`, `Blocked by`, `Verification items`, `Commit` and `Owning repository` of
paired records alone. Any other implementation record can lose one of them, for example when a merge or
a rebase drops the last lines of a record whose neighbour ends alike. `required-fields` names the fields
that every implementation record has, by its status:

```toml
[rules."ledger/records"]
level = "error"
options = { required-fields = [
    { fields = ["Status", "Blocked by", "Owning repository"] },
    { status-prefixes = ["completed", "done"], fields = ["Commit"] },
] }
```

- An entry holds for a record whose status, the text inside the backticks, starts with one of
  `status-prefixes`, letter case included, or for every record when it has none. A record without a
  readable status meets only the entries without `status-prefixes`. So require `Status` of every
  record: a missing status is then reported, and so is one that is not in backticks.
- The record has the field exactly once and not empty. `Owning repositories` counts as
  `Owning repository`, and `Verification` as `Verification items`.
- Any text is a value. `Commit: pending` counts, too. A field inside fenced code does not count, and one
  inside an HTML comment does, as [the plugin page](README.md#fenced-code) says.
- What `record-field` reports already is not reported again: the five fields above on a paired record, and
  a repeated or empty `Status` or `Blocked by` on any record.
- The target of a finding is `<path>:<identifier>`, with the file the record stands in, so an exception
  covers one record, all its fields included.

A ledger with older records starts in two steps. First write an exception for each record that stays as it is:

```toml
[[exception]]
rule = "ledger/records#required-field"
target = "docs/ledger/implementation-slices.md:I-API-001"
reason = "the commit was lost before the ledger recorded commits"
```

Then, on a tree without other findings, take the rest into a baseline:

```bash
bin/gate baseline write
git add gate/baseline.json
```

It holds one entry for each record and field. A new record without its fields is reported, and so is an
old one that loses another field. When an old record gets its field, or an exception later on, the check
asks for its entry to go, and `bin/gate baseline prune` removes it.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `pending-values` | array of string | `"", "later", "n/a", "none", "not available", "not provided", "not recorded", "not run", "not yet available", "not yet provided", "not yet recorded", "pending", "placeholder", "tbd", "todo", "unknown"` | Normalized values that are placeholders. |
| `pending-patterns` | array of string | four patterns: `pending`, `not run` and the like as the first word; `placeholder`, `tbd`, `todo`; `to be` or `will be available`; `commit`, `evidence`, `notes` or `verification` followed by `pending` | Patterns that make a normalized value a placeholder; `\d`, `\w` and `\b` are ASCII. |
| `blocker-phases` | array of string | `[]` | The phases a production blocker may have; empty allows any. |
| `unfinished-commit-pending` | boolean | `false` | An unfinished paired record keeps `Commit` `pending` in plan and implementation. |
| `required-fields` | array of table | `[]` | Fields every implementation record has. Each entry has `fields` (array of string, required), the names before the colon, and `status-prefixes` (array of string, absent: every record), the starts of the statuses it holds for. |

```toml
[rules]
"ledger/records" = { level = "error", options = { blocker-phases = ["LAUNCH", "RAMP"] } }
```

## Example finding

`docs/ledger/verification.md`, for a closed implementation record `I-CORE-API-001`:

```markdown
- `V-CORE-API-001`: API checks
  - Status: `completed`
  - Verification notes: TBD
```

```text
error ledger/records#record-closure docs/ledger/verification.md:1
  docs/ledger/verification.md V-CORE-API-001 is closed without concrete verification notes
```

With `required-fields` as above, a completed record that lost its last line:

```text
error ledger/records#required-field docs/ledger/implementation-slices.md:12
  docs/ledger/implementation-slices.md I-API-003 has no Commit field; write "  - Commit: <value>" below the record's line
```

## How to fix it

Add the missing record or field, write the concrete evidence (the command and its result, the commit
id), name only records that exist, and break dependency cycles.
