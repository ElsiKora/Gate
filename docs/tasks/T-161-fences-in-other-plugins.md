# T-161: `markdown`, `nestjs` and `agents` read code fences as Markdown does

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, not released yet) |
| Release | later releases of the three plugins |
| Writer | a writer session on `task/T-161-fences-in-other-plugins` |
| Reviewer | an independent review session |
| Depends on | T-147 (merged), and T-160, which changes the reader this task moves; the branch is cut from the tip of T-160 |
| Touches | `languages/markdown` (new), `plugins/markdown`, `plugins/nestjs`, `plugins/agents`, their pages, tests and changelogs, `plugins/ledger/src` (the reader moves out), `Cargo.toml`, `Cargo.lock`, the layout in `README.md` and `docs/architecture.md`, `docs/plan.md` (the lead), this task file |

## Goal

T-147 makes the `ledger` rules read fences with a Markdown parser. By its writer's reading, three more
plugins have a scanner of their own with the same fault: a line that starts with an inline span of three
backticks is taken for a fence that never closes, and the rest of the file is not read.

## Scope

1. Confirm the fault in each plugin with a failing test.
2. Design first. Write the shape in this file and message the lead before any code: where the shared reader
   lives, what it costs each component in size and fuel, and which findings can change.
3. After the lead's yes, move the three plugins to it and remove their scanners.

## Design (approved by the lead, 2026-12-30)

### The fault is confirmed

The released components, `markdown` 0.3.1, `nestjs` 0.3.7 and `agents` 0.3.1 with the core 0.3.9, ran on two
synthetic trees that differ in one line: a sentence, or one that starts with an inline span of three backticks.
What the rules look for stands below that line in both.

| Rule | With the sentence | With the span |
| --- | --- | --- |
| `markdown/required-sections` | 0 findings | 1, wrong: the section is there |
| `nestjs/module-registry` | 0 findings | 2, wrong: `registry-shape` and `registry-coverage` |
| `agents/rule-registry` | 1, right: a stray `Enforcement:` line | 0: the line is not seen |

The same page is a test in each plugin. The commit `12eff1fc` holds only the new tests, and on the farm exactly the
five that were to fail did: two in `agents`, two in `markdown` and one in `nestjs`. They pass on `ae690ed2`.

### Where the shared reader lives

A library crate `languages/markdown`, package `gate-markdown`, beside `languages/typescript`, which is the
place the architecture gives to a language that several plugins read. It depends on `pulldown-cmark` only.

- `fences(text)`: the ranges of the fences, those inside comments included.
- `blank_fenced(text, blank_comments)`: the text with its fences, and if asked its comments, as spaces.
- `read(text, blank_comments)`: the same, with the first fence or comment that nothing closes (T-160).
- `without_trailing_tabs(text)`: what `ledger/roadmap-rows` needs for its own use of the parser.

They move there from `plugins/ledger/src/text.rs` with their tests, unchanged. `ledger` uses them from
there, so the workspace has one reader. Not in the SDK: every plugin would then depend on a Markdown
parser, and the core and the SDK name no language. Not a copy in each plugin: that is how the fault came to
stand in four places.

### What each plugin does with it

| Plugin | Today | Then |
| --- | --- | --- |
| `markdown` | `blank_fences_and_comments` in `text.rs`, for `required-sections` | `blank_fenced(text, true)` |
| `nestjs` | `blank_fenced` in `module_registry/registry.rs` | `blank_fenced(text, true)` |
| `agents` | `fenced_lines` in the crate `gate-agents-format`, for the stray `Enforcement:` lines of `rule-registry` | the lines of `fences` over the text below the front matter |

The three scanners and their helpers go. `local-links`, the chapter links of `module-registry`, and the headings
and code spans of `agents` use the parser already and do not change. `git` links `gate-agents-format` for
`git/main-history`, but takes only the rules of a file, not the stray lines, so its findings do not change.

### Which findings can change

No text, key, target, aspect or option changes. `R` is `required-sections`, `N` is `module-registry`, `A` is
`rule-registry`. "Read" and "hidden" are about the text below or inside.

| Case | `R` and `N` today | `A` today | Then |
| --- | --- | --- | --- |
| A line that starts with an inline span of three backticks | the rest is hidden | the rest is hidden | read |
| A fence on the line of a list marker | its closing line hides the rest | the same | read below the fence |
| A list item that ends while its fence is open | the rest is hidden | the rest is hidden | read below the item |
| A closing marker further in than three columns, inside its item | the rest is hidden | closes | closes |
| A closing marker before a Windows line ending | the rest is hidden | closes | closes |
| A marker in an indented code block | text | the rest is hidden | text |
| A closing marker indented by four outside of a list | does not close | closes | does not close: hidden to the next marker |
| A fence in an item and an unindented closing marker | closes | closes | opens a fence of its own: the rest is hidden |
| A fence right below an HTML tag such as `<details>` | hidden | hidden | read, as raw HTML, up to a blank line |
| The same with a blank line in the example, for the text below it | read | read | hidden: the HTML ends at the blank line, and the closing marker opens a fence |
| A comment that starts in a line of text and holds a fence | the comment hides it | a fence | a fence; one that `-->` stands in runs on |
| A marker in the front matter | opens a fence | opens a fence | `R` and `N` as today; `A` reads the text below the front matter |

So `R` and `N` lose wrong findings in the cases where the rest is read, and can get new ones in the cases where the
text is hidden. `A` is the other way round: a line that is read now can be a new finding. The changelogs
list the cases by plugin.

### Measured

Eight trees, read-only, the ledgers left out: 1,704 Markdown files, 416 with a marker, 1,649 fences. Ports of
the scanners against a CommonMark parser (`micromark`):

| | Count |
| --- | --- |
| Files the scanner of `markdown` and `nestjs` reads differently | 3, with 23 lines |
| Of these lines, level-two headings or table rows | 0 |
| Rule files of `agents` with a marker | 20 |
| Rule files the scanner of `agents` reads differently | 0 |

So no finding is expected to change in these trees.

### What it costs

| Component | Released | Bytes before | Bytes on `ae690ed2` | What is parsed more |
| --- | --- | --- | --- | --- |
| `markdown` | 0.3.1 | 1,799,160 | 1,836,975 | each page that an entry of `sections` matches and that holds a marker |
| `agents` | 0.3.1 | 2,222,495 | 2,259,723 | each rule file that holds a marker; the headings take one parse already |
| `nestjs` | 0.3.7 | 7,243,672 | 7,234,036 | the registry page, if it holds a marker |
| `git` | 0.3.3 | 2,543,699 | 2,581,542 | each rule file `git/main-history` reads that holds a marker; it links `gate-agents-format` |
| `ledger` | 0.3.6 | 2,596,254 | 2,655,651 | nothing: the same reader from another crate; the bytes include the new rule of T-160 |

The bytes hold every change since the release, not only this task's. All five components linked `pulldown-cmark`
before. A parse takes about 137 units of fuel a byte (measured for T-160), and a text without a marker is not
parsed.

Fuel of a call on the largest of the trees below, all rules of the plugin that the tree turns on, in billions:

| Plugin | Released | `ae690ed2` |
| --- | --- | --- |
| `agents` | 7.495 | 7.525 |
| `markdown` | 6.372 | 6.472 |
| `nestjs`, `module-registry` alone | 3.331 | 3.335 |

The limit of a call is 1,000 billion. The fuel of `git` was not measured.

### The built components on real trees

The components of `ae690ed2` against the released ones (core 0.3.9), on exports of six trees with their own options
for these rules, without `norm` and `decision`:

| | Trees | Result |
| --- | --- | --- |
| Every rule of `markdown` and `agents` that the tree configures | 6 | the same findings |
| `nestjs/module-registry` | 4 of the 6 | the same findings |
| All findings together | 6 | 263 before and after, none of them from the three rules this task changes |
| `ledger`, on the seven trees of T-147 | 7 | the same 201 findings and the same `gate sync --check` |

### What stays unseen

- `required-sections` and `module-registry` still read headings and rows by line, so in a file with
  Windows line endings they are seen as badly as today: only the fence closes now.
- A fence that is never closed hides the rest of the file, and none of the three says so. T-160 reports it
  for ledger files only.

### Tests

- `gate-markdown`: the tests of the reader, moved.
- Each plugin: the confirming test above; a fence on a list marker's line; an item that ends with its fence
  open; a fence that still hides a heading, a row or an `Enforcement:` line. For `agents` also a marker in the
  front matter and one in an indented code block.
- The tests of the scanners go with them; what they hold about closing and comments is in the moved ones.

### The lead's answers

1. `languages/markdown`, package `gate-markdown`: yes, named wherever `languages/typescript` is. 2. `ledger` moves to
the crate in this task: yes, its component goes into the round, and its findings on the trees of T-147 stay the
same. The changelog of `agents` opens with the new finding, and each of the three pages has one sentence on how
fences are read.

## Done when

- One round on the farm exits 0 on the pushed tip, with the components of `markdown`, `nestjs`, `agents`, `git` and
  `ledger`.
- No tag is pushed. The lead releases.

## Results of the final round

- **The short run on `ae690ed2`**: clippy exits 0, and 866 tests pass, none fails. On `12eff1fc`, which holds the new tests
  alone, exactly five fail.
- **The independent review of `50408374`**: no fault in the code, two minor points and one small one in the texts. All are taken in.
- **The full round on `49e25cf8`**, joined with the other tasks of the batch (2026-12-30, on the farm): fmt, clippy, `cargo deny`, the release
  build, the components of all 13 plugins and every test of the workspace exit 0; tests passed 2199 failed 0 ignored 7.

## Resume point

2026-12-30: merged by the lead. The release is `agents` 0.3.2, `markdown` 0.3.2, `nestjs` 0.3.8 and `ledger` 0.3.7 (T-174).
