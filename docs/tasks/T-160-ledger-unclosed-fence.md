# T-160: A code fence that is never closed in a ledger file is reported

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, not released yet) |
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

## Design (approved by the lead, 2026-12-30, with comments taken in)

### One rule of its own: `ledger/closed-blocks`

An aspect on the rules that exist would not be reported once per file. The records are read by five rules,
an identifier family of the manifest may name the same files, and `ledger/decisions` reads the index that
`ledger/config-decisions` and `ledger/reuses` read too. A project that turns one of them off would lose
the report or get it from another rule. So the check is a rule of its own, with one thing to turn off and one
target to except. A comment that is never closed is the same fault, so the rule takes both.

| | |
| --- | --- |
| Title | Every code fence and comment in a ledger file is closed |
| Scope | project |
| Aspects | `fence`, `comment`, `input` |
| Finding | one per file, at the line of the first fence or comment that is not closed |
| Key and target | the key is `unclosed`, the target is the path |
| Presets | `recommended` at `error`, `adoption` at `warning`, as every rule that needs no option |

The first one is enough. After a fence that runs to the end of the file there is no other. After one that ends
with its list item, the usual second one is the marker that was to close it: it stands outside the item and opens
a fence of its own. Closing the first corrects both.

### Which files it reads

1. The files `[plugins.ledger] options` name: `decisions`, and `implementation`, `verification`, `follow-ups`,
   `blockers` and `parity.plan`, each of these with the Markdown files of its same-stem directory.
2. The option `paths`: files, and directories whose Markdown files are read at any depth. Absent, it is
   `docs/ledger`.
3. The option `adr-directory`, absent `docs/adr`. As in `ledger/decisions`, a file numbered `NNNN-title.md` that is
   not the template is an ADR and is read without its comments; the others, such as a README, with them. The
   option `adr-template`, absent `0000-template.md`, names the template.
4. The option `decision-paths`: the other files that `ledger/decisions` reads without their comments. Absent, it is
   `docs/ledger/decisions` and `docs/adr/decision-coverage.md`; a written list replaces both.
5. Without their comments always: the decision index, and the canonical files it names, relative to its directory.

Whether a comment mark in a line hides text depends on the file, and the paths of the ADRs and the decisions are
options of `ledger/decisions`, which another rule cannot read. So a project that moved them names them here too.

### What counts as never closed

As in CommonMark and as T-147 reads:

- A fence that no closing marker ends before the end of the file, or before its list item, block quote or
  footnote ends. The second hides the rest of a record, its fields included.
- A comment that starts an HTML block and runs to the end of the file, in every file.
- In a file that is read without its comments, any `<!--` outside of a fence that no `-->` follows. Markdown
  shows such a mark in the middle of a line as text, but the rules read nothing below it. In a file that is read
  with its comments it hides nothing and is not reported.

One parse finds the fences and what is not closed. The parser gives no word on the closing marker, but the
text of a fence covers every line of its content, so a closed fence has its marker between the end of that
text and the end of the block, and an unclosed one has nothing there. A document keeps the result, so a record
file is still parsed once.

### Finding texts

A fence that runs to the end of the file:

```text
error ledger/closed-blocks#fence docs/ledger/verification.md:41
  the code fence that opens here is never closed, so the rest of the file is code and no ledger rule reads it; close it with its marker on a line of its own, or, if this line was to close a fence, see why the one above did not open
```

A fence that ends with its list item, block quote or footnote:

```text
error ledger/closed-blocks#fence docs/ledger/verification.md:41
  the code fence that opens here is not closed before its list item, block quote or footnote ends, so the rest of that block is code and no ledger rule reads it; indent the closing marker like the opening one, because further out it opens a fence of its own
```

A comment that runs to the end of the file in Markdown:

```text
error ledger/closed-blocks#comment docs/ledger/verification.md:41
  the comment that opens here is never closed, so the rest of the file is a comment: Markdown does not show it, and the rules that ignore comments do not read it; close it with -->
```

A comment mark that Markdown shows as text, in a file that is read without its comments:

```text
error ledger/closed-blocks#comment docs/adr/0004-storage.md:12
  the <!-- on this line is never closed, so the rules that ignore comments do not read the rest of the file, although Markdown shows it; close it with -->, or take it out
```

A path of `paths`, `adr-directory` or `decision-paths` that holds no file:

```text
error ledger/closed-blocks#input docs/decisions
  docs/decisions holds no tracked Markdown file, and ledger/closed-blocks reads it (its option decision-paths); correct the path, or turn the input off with a decision: "ledger/closed-blocks" = { levels = { input = "off" }, decision = "<record>" }
```

### `input` and existing users

A path that the project writes and that holds no tracked file is reported. A default directory that a project does
not have is left alone. Only when there is no file to read at all, the untracked `implementation` file is
reported, with the text every rule of the plugin has for it.

Of the seven trees, five take `ledger/recommended`, each at its root, and each has a ledger there. No nested
project takes a preset of the plugin. So none of them gets `input`. A project elsewhere that takes the preset
without a ledger has the `input` findings of the other rules for the same file already.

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
| Files below a `docs/ledger` or `docs/adr` | 588 |
| Fences in them | 170 |
| Fences that are never closed | 0 |
| Files with a `<!--` | 13 |
| Of these, files that are read without their comments | 10 |
| Comments that run to the end of the file in Markdown | 0 |
| Comment marks without an end in a file that is read without its comments | 0 |

### What changes for an existing user

- A project with `ledger/recommended` or `ledger/adoption` gets the rule with the update. It gets a finding
  only for a file with a fence or a comment that is never closed, so none in the seven trees. A project that names its
  rules one by one gets nothing until it names this one, and one that uses `"ledger/*"` gets it. The changelog opens with this.
- No finding text, key, target, aspect or option of another rule changes.
- The cost is one parse of each file that holds a marker and that no record rule reads: 137 units of fuel a
  byte, by `gate check --timings` on a synthetic file of 1,010,052 bytes with and without a fence. The files
  with a marker in the largest ledger have 9.6 million characters, so about 1.3 billion units more, if no other
  rule reads any of them, on a call of 31.39 billion (T-147) with a limit of 1,000 billion. Measured with the
  component below: 0.44 billion.

### What stays unseen

- A fence in an HTML comment that ends with the comment. It hides nothing outside the comment.
- A comment that ends with its list item, in a file that is read with its comments.
- A fence that closes, but later than its author meant: one marker is missing and the next fence's marker closes
  it. The last marker of the file is then left alone and is reported, at that line and not at the cause.
- A ledger file outside the rule's own options and the shared ones.
- A comment mark in a line of a canonical file, when `ledger-root` is not the directory of the index and
  `decision-paths` does not name the file.

### Tests

- `text.rs`: closed or not for a fence at the top level, in a list item, a quote and a footnote; one that
  closes at the last line, with and without a line feed; a marker that does not close (too short, of the other
  character, with text after it, indented by four); an empty fence; a tilde in the info string; Windows line
  endings; comments in both readings; and which of two comes first.
- The rule: a pass; each finding text; one finding in a file with two; each source of files and a file outside
  of them; `input` for a written path and none for a default one; key and target; a path not in normal form.
- The tests of an absent, a seeded and a complete ledger, of the presets and of the shared call take the new rule in.
  Two end-to-end tests run the component: without a ledger, and a fence left open with an exception for the file.

### The lead's answers

1. A rule of its own: yes. 2. In both presets: yes, and the changelog says it in its first line. 3. A fence that ends
with its list item, with its own text: yes. 4. A comment that is never closed: into this rule. One that
runs to the end of the file in Markdown is reported in every file, since it hides the text from a reader of the
page, although not from the rules in a record file; a mark that Markdown shows as text only in a file the rules
read without comments.

### Changes after the review

The review of `50408374` found one thing that must be fixed: every Markdown file below `docs/adr` was read without its
comments, so a README or the template with a `<!--` in a code span would have been a finding without a fault. The
option `adr-directory` and the rule for the numbered files correct it. The canonical files now come from the
index, every file is read through the call's catalog and so fetched once, and the texts on comments say what an
open comment hides where. The second look asked for the option `adr-template` and for two sentences on the page.

### Results of the component

The component of `ae690ed2`, the tip of T-161, which holds this task whole, against the released 0.3.6 (core 0.3.9),
on exports of the seven trees that hold their Markdown files and the ledger manifest:

| | |
| --- | --- |
| Size | 2,655,651 bytes, 2,596,254 with 0.3.6 |
| `gate check --format json` without the new rule | the same findings in each tree, 201 in all |
| `gate sync --check` | the same result in each tree |
| The same with the new rule, at its defaults | no finding added or gone |
| Fuel of a call on the largest ledger | 31.39 billion with 0.3.6, 31.69 without the rule, 32.13 with it |

The limit of a call is 1,000 billion. The component of `9c51ebc9`, from before the review, gave the same findings.

On the farm, `ae690ed2` passes clippy and every test of the run: 866 passed, 0 failed (2026-12-30).

## Done when

- One round on the farm exits 0 on the pushed tip, with the `ledger` component.
- No tag is pushed. The lead releases.

## Results of the final round

- **The short run on `ae690ed2`**, with T-161: clippy exits 0, and 866 tests pass, none fails.
- **The independent review of `9c51ebc9`**: fix first, one major point (a finding without a fault in a README beside the ADRs),
  three minor and two small ones. All are taken in, and the second look says merge.
- **The full round on `49e25cf8`**, joined with the other tasks of the batch (2026-12-30, on the farm): fmt, clippy, `cargo deny`, the release
  build, the components of all 13 plugins and every test of the workspace exit 0; tests passed 2199 failed 0 ignored 7.

## Resume point

2026-12-30: merged by the lead. The release is `ledger` 0.3.7 (T-174).
