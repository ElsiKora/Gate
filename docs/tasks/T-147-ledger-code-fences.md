# T-147: The `ledger` rules read code fences as Markdown does

| Field | Value |
| --- | --- |
| Status | reviewed twice; waiting for the full round |
| Release | a later `ledger` |
| Writer | a writer session on `task/T-147-ledger-code-fences` |
| Reviewer | an independent review session |
| Depends on | T-130 merged |
| Touches | `plugins/ledger` (`text.rs`, its tests, the pages that describe fences), `plugins/ledger/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

Every `ledger` rule blanks fenced code before it reads a file, through one shared function. That
function differs from Markdown in two cases, found in the review of T-130:

- A fence indented by four or more spaces, as inside a list item whose children are indented by four,
  is not seen as a fence. Its content is read, so a `- Status:` inside an example counts.
- A line that starts with an inline span of three backticks is taken for an opening fence that never
  closes. The rest of the file is blanked, and a rule passes or reports what it should not.

## Scope

1. Compare the function with the CommonMark rules for fences, and list every difference here.
2. Correct them, with a test for each. Measure on real ledgers, read-only, which findings change, and
   record counts only.
3. Say in the changelog which files can get new findings.

## Design (approved by the lead, 2026-12-30)

### What differs from CommonMark today

`blank_fenced` in `plugins/ledger/src/text.rs` reads lines and knows no containers (list items, block
quotes, footnotes). Each case ran through a port of the function and through a CommonMark parser
(`micromark`). `F` stands for three backticks.

| Case | Today | CommonMark |
| --- | --- | --- |
| `F` indented by four or five inside a `- ` item, or by a tab | no fence; its content is read | a fence |
| `F` on the line of the marker (`- F`) | its closing line opens a fence, and the rest of the file is blanked | a fence, closed by its closing line |
| An item ends while its fence is open | the rest of the file is blanked | the fence ends with the item |
| An unindented `F` after a fence opened inside an item | closes the fence | ends the item and opens a new fence |
| A line that starts with an inline span of three backticks, or a backtick in the info string | opens a fence, and the rest of the file is blanked | text |
| A closing `F` indented further than three columns, but not further than three inside its item | not read as closing | closes |
| A fence in a block quote | not seen; only a pattern of the ledger manifest could match a line that starts with `>` | a fence |
| A fence in a footnote | not seen | a fence |
| A fence line inside an HTML comment, for the rules that read comments as text | a fence | part of the comment |
| A fence line right below an HTML tag such as `<details>`, without a blank line | a fence | raw HTML up to the next blank line |

The same in both: an indented code block is not a fence and stays readable; a tilde fence may have
backticks after it; an unclosed fence at the top level runs to the end of the file.

### The change

`blank_fenced` keeps its name, its arguments and its promise (same length, same lines). It takes the
fences from `pulldown-cmark`, which the workspace already pins at one version for four other plugins,
instead of a scanner of its own. A scanner that tracks containers would be a second Markdown parser.

1. A text without three backticks or three tildes in a row has no fence and is not parsed.
2. Otherwise the parser runs with GitHub footnotes on. Every byte of a fenced block except line feeds
   becomes a space, from its opening marker to the end of its closing line. What stands before the
   marker, such as `- `, stays, so a record boundary is kept.
3. Comments are blanked after that, as today, for the callers that ask for it.
4. For the callers that read comments as text, a comment's inside is read as Markdown of its own, so a
   fenced example in a comment stays unread, as today. This differs from CommonMark on purpose: the
   other way, a commented template would become a record.
5. The parser does not close a fence at a line that ends in a tab, which CommonMark and today's function
   do. The text it gets has tabs at a line's end as spaces; the length stays.

`sections` in `catalog.rs` returns the blanked text of a record instead of the original, and
`records.rs` no longer blanks each record a second and a third time. A record cut out of its file has
lost its containers, so blanking it again could differ from the file.

`ledger/review-progress` has a third reader, `fenced_lines`. It goes, and the generator uses
`blank_fenced`. `ledger/decision-counts` skips no fences at all, so it counts a row of an example that
`ledger/decisions` ignores; one call corrects it (question 3).

No finding text, key, target, aspect or option changes.

### Measured on real ledgers

Seven consumer trees, read-only, at their `origin/main`: 589 ledger and ADR files, 32 of them with a
fence marker, 170 fences.

| | Count |
| --- | --- |
| Files read differently | 5, in two trees |
| Lines that are read today and will be blanked | 456, all in fences indented by four inside an item |
| Of these, lines that look like a record, a field, a heading or a decision row | 0 |
| Lines that are blanked today and will be read | 0 |
| Fences inside a comment | 0 |
| Identifier families of the two manifests with another number of matches | 0 of 18 |
| Decision index rows inside a fence | 0 |

None of the 17 places is inside a field that `ledger/closing-notes` or `ledger/reuses` reads. So no finding
is expected to change in these trees. The run of the built plugin on them is still to be done.

### Which files can get new findings

For the changelog:

- a file with a line that starts with an inline span of three backticks, with a fence on a list marker's
  line, or with a fence left open in a list item: the text after it is read now;
- a file with a fence indented by four or more inside a list item: its content is no longer read, so a
  field or a record that stood only there is now missing;
- a file whose fence opens inside a list item and closes with an unindented marker: Markdown opens a new
  fence there, so the text after it is no longer read.

### What stays unseen

- A fence that is never closed hides the rest of the file, as in every Markdown viewer. No rule says so.
- `<!--` inside a code span still starts a comment. That is the comment reader, not the fence reader.
- Indented code blocks are still read.

### Tests

In `text.rs`, each with the exact blanked text: every row of the first table; a tab after a closing
marker; Windows line endings; a multi-byte character in a fence; a comment opener in a fence and a fence
in a comment, with comments blanked and not; a text without a marker. The two existing fence tests stay
as they are. One test per kind of caller: a record whose nested fence holds a `- Status:` keeps its own;
a record below an inline span of three backticks is found; a decision's entry the same way; and the
two generators.

The page of `ledger/decisions` drops "A fence is indented by at most three spaces". The README of the
rules says that fences are read as CommonMark reads them, and that a comment's inside counts as text for
the record rules.

### Questions for the lead

1. `pulldown-cmark` as a dependency of `ledger`: yes? The writer recommends it.
2. Step 4, a fenced example inside a comment stays unread for the record rules: yes?
3. `ledger/review-progress` and `ledger/decision-counts` read fences through the same function, in this
   task: yes? The counts of the seven trees stay as they are.
4. An unclosed fence that hides the rest of a ledger file: leave it, or a task of its own?

### The lead's answers

1. Yes, at the version the workspace pins.
2. Yes; the README of the rules names the departure from CommonMark and its reason.
3. Yes, in this task; the changelog names both generators.
4. A task of its own, T-160.

The fence scanners of `markdown`, `nestjs` and `agents` have the inline-span defect too: T-161. So
`blank_fenced` and its helpers hold nothing about ledgers.

### How often a file is parsed

`Document` made its blanked text when it was read, even for a rule that wants only the original. It is now
made at the first use and kept, so in one call:

| Reader | Parses of one file |
| --- | --- |
| Records, manifest families and the other rules over the shared catalog | one, whichever rule asks first |
| `ledger/decisions` | one each for the index, the coverage, an ADR and a canonical file |
| `ledger/config-decisions` and `ledger/reuses` | the index once more each; `reuses` also its catalog once |
| A generator | its own file once; `review-progress` also the index |

A decisions file that a manifest family also names is parsed twice, with comments blanked and without.

### Changes after the review

The independent review of `dccba731` found two things that must be fixed, two that should be, and four
small ones. All are fixed except the row in `docs/plan.md`, which is the lead's.

- A lone carriage return after a closing marker ended the parser's line but not the range, so two ranges
  overlapped and `blank` panicked. The range now ends where the parser's line ends, and `blank` accepts any
  ranges. A test feeds every text of four pieces out of sixteen (markers, line endings, tabs, list items,
  comments, HTML, multi-byte characters), every text of five and six out of the six pieces that broke it,
  and 20,000 longer ones.
- A fence in a comment inside a list item was read at the indentation of the file and missed. The lines
  of a comment now lose the comment's own indentation first, and a comment inside other HTML, such as
  `<details>`, is read too.
- The changelog names a fence right below an HTML tag and a comment whose example holds `-->`, and says of
  each generator what changes. The README says by file, not by rule, where comments are ignored.

An example with a blank line right below `<details>`, or in a comment there, ends the HTML block at that line,
as in CommonMark, and its closing marker opens a fence that hides the rest of the file. The README and the
changelog say so, a test holds it, and T-160 is to report such a fence.

The second look found nothing that must be fixed. Its other points are fixed as well: a fence in a comment no
longer takes the tab before the line after it, a comment without markers is not parsed, and the README says
what `ledger/manifest` reads.

### Results of the short run

On `fb474af2`, the top of the stack with T-140, T-152 and T-138, on the farm: the plugin's tests 0 (27 and 149
passed, 0 failed), the `gate` tests with the filters `ledger decision repository_scope` 0 (22 passed), the
component built. Clippy refused one field name of T-140, which is renamed.

The component against the released 0.3.5, with the released core 0.3.8, on exports of the seven trees that hold
their Markdown files and the ledger manifest: `gate check --format json` gives the same findings, 201 in all,
fingerprints included, and `gate sync --check` the same result. 196 of them name source paths that the exports
leave out, and 5 are inputs that two of the ledgers do not have.
The largest ledger takes 31.39 billion units of fuel a call, 31.74 with 0.3.5 (measured by the lead); the
limit is 1,000 billion.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `ledger` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: planned by the lead, from T-130.

2026-12-30: the design above is written on `task/T-147-ledger-code-fences`. No product code before the
lead's yes. Next: the answers to the questions, then `text.rs`.

2026-12-30: approved, and the code, tests, pages and changelog are written. Nothing is compiled yet. Next:
a short run on the farm, then the seven trees with the built component, then the review.

2026-12-30, later: reviewed, and the fix round is written. Next: the full round on the final tip, and the seven
trees with the built component.

2026-12-30, last: the short run and the comparison are done, see the results above. Next: the full round on the top
of the stack, together with other finished tasks; then the lead merges.
