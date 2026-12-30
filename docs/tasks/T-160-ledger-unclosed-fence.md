# T-160: A code fence that is never closed in a ledger file is reported

| Field | Value |
| --- | --- |
| Status | in progress: design |
| Release | a later `ledger` |
| Writer | a writer session on `task/T-160-ledger-unclosed-fence` |
| Reviewer | an independent review session |
| Depends on | T-147 (merged, released in ledger 0.3.6) |
| Touches | `plugins/ledger`, its pages and tests, `plugins/ledger/CHANGELOG.md`, the ledger section of `docs/guide/plugins.md`, the end-to-end test of the ledger rules in `crates/gate/tests/plugins.rs`, `docs/plan.md` (the lead), this task file |

## Goal

A fence that is never closed runs to the end of the file, in Markdown and in the `ledger` rules. Everything
below it is hidden from every rule, and none says so. A ledger can lose half its records from the checks
through one missing line.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Say which rule reports
   it and with which aspect, once per file, and what else a record that is hidden this way gives today.
   Measure on real ledgers, read-only, and record counts only here.
2. After the lead's yes, implement it, with tests for a fence at the top level, one inside a list item that
   ends with the item, and one that closes at the last line.

## Design (waits for the lead's yes)

### One rule of its own: `ledger/closed-fences`

An aspect on the rules that exist would not be reported once per file. The records are read by five rules,
an identifier family of the manifest may name the same files, and `ledger/decisions` reads the index that
`ledger/config-decisions` and `ledger/reuses` read too. A project that turns one of them off would lose
the report or get it from another rule. So the check is a rule of its own, with one thing to turn off and one
target to except.

| | |
| --- | --- |
| Title | Every code fence in a ledger file is closed |
| Scope | project |
| Aspects | none for the fence itself, and `input` |
| Finding | one per file, at the line of its first fence that is never closed |
| Key and target | the key is `fence`, the target is the path |
| Presets | `recommended` at `error`, `adoption` at `warning`, as every rule that needs no option |

The first one is enough. After a fence that runs to the end of the file there is no other. After one that ends
with its list item, the usual second one is the marker that was to close it: it stands outside the item and opens
a fence of its own. Closing the first corrects both.

### Which files it reads

1. The files `[plugins.ledger] options` name (`decisions`, `implementation`, `verification`, `follow-ups`,
   `blockers` and `parity.plan`), each with the Markdown files of its same-stem directory.
2. The option `paths`: files, and directories whose Markdown files are read at any depth. Absent, it is
   `docs/ledger` and `docs/adr`, the defaults of `ledger/decisions`. A project that has its ledger, its ADRs,
   its roadmap or its catalog of shared mechanisms elsewhere names them here: a rule cannot read another
   rule's options.

`input` keeps the rule from passing over nothing: a path of `paths` that the project wrote and that holds no
tracked file is reported at that path, and with the default the rule reports `docs/ledger` when there is
no file to read at all. A default directory that a project does not have is left alone, and so is a missing file
of the shared options, which the rules that need it report.

### What counts as never closed

As in CommonMark and as T-147 reads: a fence that no closing marker ends before the end of the file, or before its
list item, block quote or footnote ends. Both hide text. The second hides the rest of a record, its
fields included.

`fences` in `text.rs` says of each fence whether it is closed. The parser gives no such word, but the
text of a fence covers every line of its content, so a closed fence has its marker between the end of that
text and the end of the block, and an unclosed one has nothing there. A document keeps the fences it was read
with, so a record file is still parsed once.

### Finding texts

At the end of the file:

```text
error ledger/closed-fences docs/ledger/verification.md:41
  the code fence that opens here is never closed, so the rest of the file is code and no ledger rule reads it; close it with its marker on a line of its own, or, if this line was to close a fence, see why the one above did not open
```

In a list item, a block quote or a footnote:

```text
error ledger/closed-fences docs/ledger/verification.md:41
  the code fence that opens here is not closed before its list item, block quote or footnote ends, so the rest of that block is code and no ledger rule reads it; indent the closing marker like the opening one, because further out it opens a fence of its own
```

`input`, for a path of `paths`:

```text
error ledger/closed-fences#input docs/decisions
  docs/decisions holds no tracked Markdown file, and ledger/closed-fences reads it (its option paths); correct the path, or turn the input off with a decision: "ledger/closed-fences" = { levels = { input = "off" }, decision = "<record>" }
```

### What a hidden record gives today

On private copies of two real ledgers, a fence was opened before the middle record of one file and never closed,
and the released 0.3.6 ran with the core 0.3.9. New findings against the same run without the fence:

| File | Records it hides | New findings |
| --- | --- | --- |
| Follow-ups | 382 of 763 | 0 |
| Implementation, records without a plan | 110 of 220 | 0 |
| Verification of such records | 110 of 220 | 0 |
| Production blockers | 1 of 2 | 0 |
| Implementation, records paired with a plan | 106 of 211 | 107, 106 of them `record-counterpart` |
| Verification of paired records | 106 of 211 | 177 |
| The plan | 106 of 211 | 283 |
| Decision index | 22 of 43 rows | 55 |
| Decision file | 7 of 13 entries | 7 |

So a record that nothing else names vanishes without a word, and one that another file names gives a finding
for each record, which says that the record is missing and never why. These findings stay as they are; the
new one names the cause.

### Measured on real ledgers

Seven consumer trees, read-only, by `git archive`, each fence read by a CommonMark parser (`micromark`):

| | Count |
| --- | --- |
| Files below `docs/ledger` and `docs/adr` | 558 |
| Fences in them | 170 |
| Fences that are never closed | 0 |

### What changes for an existing user

- A project with `ledger/recommended` or `ledger/adoption` gets the rule with the update. It gets a finding
  only for a file with a fence that is never closed, so none in the seven trees. A project that names its
  rules one by one gets nothing until it names this one, and one that uses `"ledger/*"` gets it.
- No finding text, key, target, aspect or option of another rule changes.
- The cost is one parse of each file that holds a marker and that no record rule reads: 137 units of fuel a
  byte, by `gate check --timings` on a synthetic file of 1,010,052 bytes with and without a fence. The files
  with a marker in the largest ledger have 9.6 million characters, so about 1.3 billion units more, if no other
  rule reads any of them, on a call of 31.39 billion (T-147) with a limit of 1,000 billion. The farm
  run gives the number.

### What stays unseen

- A fence in an HTML comment that ends with the comment. It hides nothing outside the comment.
- A comment that is never closed. It hides the rest of the file in the files that are read without their
  comments, and in Markdown when it starts a line. No rule says so.
- A fence that closes, but later than its author meant: one marker is missing and the next fence's marker closes
  it. The last marker of the file is then left alone and is reported, at that line and not at the cause.
- A ledger file outside `paths` and the shared options.

### Tests

- `text.rs`: closed or not for a fence at the top level, in a list item, a quote and a footnote; one that
  closes at the last line, with and without a line feed; a marker that does not close (too short, of the other
  character, with text after it, indented by four); an empty fence; a fence with a tilde in its info string;
  Windows line endings; and on every generated text of T-147, that a fence counts as unclosed exactly when a
  marker of its own at the end closes it (top level only).
- The rule: no finding for closed fences; the three cases the scope names; two fences left open in a file give one
  finding at the first; an item's fence whose closing marker stands outside; a fence in a comment; each source
  of files (a shared option, its same-stem directory, `paths` as a file and as a directory) and a file outside of
  them; `input` for a written path and for no file at all; key and target; a path not in normal form.
- The presets and the test of an absent ledger name the new rule; one end-to-end run with the component.

### Questions for the lead

1. A rule of its own instead of an aspect: yes? The writer recommends it.
2. In both presets, so that an update can bring a finding: yes? No tree of the seven gets one, and off by
   default it would stay unknown to the ledgers that need it.
3. A fence that ends with its list item is reported too, with a text of its own: yes?
4. A comment that is never closed: leave it, or a task of its own?

## Done when

- One round on the farm exits 0 on the pushed tip, with the `ledger` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from T-147. The design above waits for the lead's yes; no code yet.
