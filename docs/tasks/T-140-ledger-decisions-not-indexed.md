# T-140: `ledger/decisions` reports a decision that the index does not list

| Field | Value |
| --- | --- |
| Status | reviewed; waiting for the full round |
| Release | a later `ledger` |
| Writer | a writer session on `task/T-140-ledger-decisions-not-indexed` |
| Reviewer | an independent review session |
| Depends on | T-130 merged: it adds the reader of a decision's entry |
| Touches | `plugins/ledger` (`ledger/decisions`, its page and tests), `plugins/ledger/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

`ledger/decisions` starts from the decision index: with T-130 it follows each row to the decision's
entry in its canonical file. The other direction is open. A decision written in a decisions file but
missing from the index passes every rule, so nobody who reads the index knows it exists. A consumer
carried such a decision through six commits before another check found it by chance.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. It covers:
   - **Files.** Which files hold decisions: those the index names as canonical, or those below an
     option's folder. A new file that no row names is exactly the missed case, so the folder is
     probably needed. Name the option and its default.
   - **Entries.** T-130's two forms, a list item or a heading that starts with the identifier. Say how
     a mention of another decision in the same form, such as a list of related decisions, is told
     apart from an entry. Measure it on real ledgers, read-only, and record only counts here.
   - **Finding.** The aspect, its location, target and message, and whether it is on by default.
2. After the lead's yes, implement it. Fixtures: an entry with no row, in a named file and in a file
   that no row names; a mention that is no entry; a passing tree.
3. Update the rule page and the changelog.

## Design (approved by the lead, 2026-12-30)

### Files

The rule reads the Markdown files below a new option, `decision-directory`, and every canonical file the
index names, wherever it is. The directory is what finds a new file that no row names.

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `decision-directory` | string | `"docs/ledger/decisions"` | The directory whose Markdown files hold decisions, relative to the project. |

It is checked like `adr-directory`: a path in normal form. A directory without files is no finding, since a
small ledger may keep its decisions in one named file. Not chosen: deriving the directories from the
canonical files needs no option, but one canonical file in the ledger's root would make the rule read
every ledger file.

### Entries and mentions

An entry is what `decision-body-status` reads: a top-level `- ` item that starts with the backticked
identifier, or a heading that starts with the identifier, outside fenced code and comments. For this check
it must also have a status line (`status-prefix`). A decision has one, and a list of related decisions has
none, so a mention is never reported.

The price: a decision that has neither a row nor a status line is not seen. A mention of a decision that
does not exist is not seen either.

### The finding

A new aspect, `decision-unlisted`, at the rule's level like every other aspect.

| | |
| --- | --- |
| When | an entry with a status line whose identifier has no row in the index |
| Location | the first such entry of the identifier in the file, at its first line |
| Key | `<id>#unlisted` |
| Target | `<path>:<id>`, as `decision-body-status` has it |
| Message | `D-API-009 has an entry here and no row in docs/ledger/decision-index.md; add its row there and in docs/adr/decision-coverage.md, or remove the entry` |

One finding for each identifier and file. Nothing is reported twice:

- an identifier in a malformed row of the index is left to `record-shape`;
- an identifier that the coverage lists is left to `decision-coverage`, which already says that the index
  is missing it.

### Measured on real ledgers

Read-only, with a port of the reader, on seven consumer trees at their `origin/main`:

| | Count |
| --- | --- |
| Decisions in the seven indexes | 942 |
| Files below `docs/ledger/decisions` | 36 |
| Entries in them, all with a row that names their file | 942 |
| Entries without a row, with or without a status line | 0 |
| Lines of an entry's form in the other ledger files, all of listed decisions | 4 |

All seven trees keep their decisions in the default directory, and no canonical file is outside it. In
their history, 939 commits that touch the index or the directory, one commit has a decision with a status
line and no row, a true case, and none has an entry's form without a status line and without a row.

### Existing users

A ledger that passes today can get new findings, one for each decision missing from its index. The
changelog says so, and how to turn the aspect off, as 0.3.5 does for `decision-body-status`. A template or
an example in the directory belongs in a fence. No existing text, key or target changes.

### What stays unseen

- An entry in a file outside the directory that no row names.
- A second entry of a listed decision in a file that is not its canonical one, even with another status.
- An entry whose status line is under another heading or below another child.

### Code

`rules/decisions.rs` gets the option, the aspect and the check. The files that `body_statuses` reads move
to a map both checks share, so each file is parsed once. `entry.rs` stays as it is.

### Tests

- An entry with no row: as an item and as a heading, in a canonical file and in a file that no row names,
  with line, key and target.
- Two entries of one identifier in one file give one finding; in two files, two.
- No finding: a mention without a status line, an example in a fence and in a comment, a listed decision
  mentioned in another file, a directory without files.
- An identifier in a malformed row, and one that only the coverage lists: only the older finding.
- `decision-directory` moved, and written in a form that is a configuration error.
- An exception by target covers one decision of a file, in `crates/gate/tests/plugins.rs` beside the test
  T-130 added.

### The lead's answers

Yes to all three. The page names the price of the second and the way out: give the decision a status line.

### The questions were

1. The option `decision-directory` with the default `docs/ledger/decisions`: yes?
2. Only entries with a status line count: yes? The writer recommends it, because a finding is then
   always a decision.
3. The aspect is on at the rule's level: yes? The seven trees get no finding.

### Changes after the review

The independent review found nothing that must be fixed, three things that should be, and five small ones.
All are fixed except the row in `docs/plan.md`, which is the lead's.

- A malformed row without the closing backtick of its identifier is left to `record-shape`, too.
- `decision-directory` has no fixed default. When it is absent it is `<ledger-root>/decisions` (the lead's
  decision), so a ledger elsewhere is covered. An empty value is a configuration error.
- A heading without backticks counts only when the last part of its identifier starts with a digit, so
  `# D-API decisions` is no decision. All 942 identifiers of the seven indexes have such a part. A
  heading or an item with the identifier in backticks counts as before, and `decision-body-status` reads
  entries as before.
- The page names what stays unseen and how to turn the check off, and the changelog counts exactly.

### Results of the short run

The run on `fb474af2` is in the task file of T-147. The component reports no `decision-unlisted` on the seven
trees. Clippy refused the field `rows` of the struct `Rows`; it is now `by_id`.

## Done when

- One round on the farm exits 0 on the pushed tip for fmt, clippy, test, deny, the release build and
  the `ledger` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: planned by the lead, from a consumer's ask. It starts after the first batch.

2026-12-30: the design above is written on `task/T-140-ledger-decisions-not-indexed`, a branch cut from
`task/T-147-ledger-code-fences`. No product code before the lead's yes.

2026-12-30: approved; the code, tests, page and changelog are written on top of T-147. Nothing is compiled
yet. Next: a short run on the farm, then the review.

2026-12-30, later: reviewed; the fix round is written, on top of T-147's. Next: the full round on the final
tip.

2026-12-30, last: the short run and the comparison are done, see the results above. Next: the full round on the top
of the stack, together with other finished tasks; then the lead merges.
