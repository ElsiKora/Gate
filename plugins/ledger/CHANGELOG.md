<!--
The lead writes a version's section before tagging it, newest first, in the format of the other
ElsiKora repositories; the release takes that section as its notes and fails without it:
a minor or major release is an `#` heading, a patch an `##` heading, each with `### Features` and
`### Bug Fixes` entries of the form `- **scope:** subject ([sha](commit link))`.
Entries link their commit from the second release on; the first release's section, 0.1.0, links
none, because the public history starts at a fresh root at 0.1.0.
The ledger plugin is versioned on its own; its releases are `plugin-ledger-v<version>`.
-->

## [0.3.7](https://github.com/ElsiKora/Gate/compare/plugin-ledger-v0.3.6...plugin-ledger-v0.3.7) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; ledger 0.3.7 needs core 0.3.4 or later, as
0.3.3 does.

An update can bring a new finding: both presets, `ledger/recommended` at `error` and `ledger/adoption` at
`warning`, and `"ledger/*"` turn on the new rule `ledger/closed-blocks`, which reports a ledger file with a code
fence or a comment that is never closed.
A project that has the rule on and no ledger file yet gets one more `input` finding, at its `implementation` path, as
from the other ledger rules. `"ledger/closed-blocks" = { level = "error", levels = { input = "off" } }` turns that one
off.

### Features

- The new rule `ledger/closed-blocks` reports a code fence that is never closed (`fence`) and a comment without
  its `-->` (`comment`), once per file, at the first one. An open fence hides the rest of the file, or of its
  list item, from every other rule, and none said so: a hidden record that nothing else names was missed in
  silence. An open comment hides the rest of the file from the reader of the page, and from the rules in the
  files they read without comments: the decision index, the ADRs, their coverage and the canonical files. A record
  file is read with its comments, so there it hides nothing from the rules. The target of a finding is the file. ([d9338ca](https://github.com/ElsiKora/Gate/commit/d9338ca5517e694a9222c2c949104230fabe2858))

  The rule reads the files `[plugins.ledger] options` names, `docs/ledger` and `docs/adr`. A project that keeps
  its ledger elsewhere names the place in the option `paths`. One that moved its ADRs or its decision files, with
  the options of `ledger/decisions`, sets `adr-directory`, `adr-template` and `decision-paths`: a rule cannot read
  the options of another. With its own `ledger-root` it names `<ledger-root>/decisions` in `decision-paths`;
  naming the root in `paths` is not enough. A written `decision-paths` replaces both defaults, so it has to keep the
  coverage file.

  To turn it off, set its level (`decision` is needed only under `[decision-policy] require-decision`):

  ```toml
  [rules]
  "ledger/closed-blocks" = { level = "off", decision = "D-LEDGER-001" }
  ```

### Performance

- Of the ledger's records, `ledger/review-progress` reads only the implementation records the execution
  queue names. It parsed every implementation record, verification record and follow-up. The table, the
  problems it reports and its options are the same. This shortens above all a run of `git/main-history`
  without stored answers, which runs the generator at many commits: by 40 to 43 % in three rounds on a
  synthetic repository with 44 MiB of documents, where 4 of the 19 commits asked about pin an older
  `ledger`. Its stored result also stays valid when only verification records or follow-ups change. A
  verification or follow-up file that cannot be read no longer stops it, nor does an implementation file
  when the queue is empty. ([6a06fc9](https://github.com/ElsiKora/Gate/commit/6a06fc9682578c4ed7c683f9761c97c675898618))

  A commit that pins an older `ledger` in its own `gate.lock` keeps the speed of that version, so a history
  with many of those gains less.

## [0.3.6](https://github.com/ElsiKora/Gate/compare/plugin-ledger-v0.3.5...plugin-ledger-v0.3.6) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; ledger 0.3.6 needs core 0.3.4 or later, as
0.3.3 does.

### Features

- `ledger/decisions` reports a decision that is written in a decisions file and missing from the index: the
  new aspect `decision-unlisted`. It reads the Markdown files below the new option `decision-directory`
  (when absent, `decisions` in `ledger-root`) and every canonical file the index names. Only an entry with a
  status line counts, so a mention of a decision is not reported. The target of a finding is
  `<path>:<identifier>`. ([a5d06b2](https://github.com/ElsiKora/Gate/commit/a5d06b263b297cb00b51dc86e4bede8312c6deae))
- `ledger/records` requires fields of every implementation record, paired or not, by its status: the new
  option `required-fields`, reported by the new aspect `required-field` with the target
  `<path>:<identifier>`. Without the option nothing changes. ([a5d06b2](https://github.com/ElsiKora/Gate/commit/a5d06b263b297cb00b51dc86e4bede8312c6deae))
- The new rule `ledger/roadmap-rows` reads the feature table of a roadmap. Each row names an implementation
  record that exists or is marked as not built, by a heading or by the value of a cell, and a row that
  names a record has no state of its own. Its option `path` is required, and no preset turns the rule on. ([a5d06b2](https://github.com/ElsiKora/Gate/commit/a5d06b263b297cb00b51dc86e4bede8312c6deae))

A project that turns on every rule of the plugin with `"ledger/*"` sets `path` for `ledger/roadmap-rows` or
turns that rule `off`; without either the run stops with exit 2.

The aspect `decision-unlisted` is on wherever `ledger/decisions` is, at the rule's level, so a ledger that
passed 0.3.5 can get new findings: one for each file that has an entry with a status line of a decision
the index does not list. To turn it off, set its level
(`decision` is needed only under `[decision-policy] require-decision`):

```toml
[rules]
"ledger/decisions" = { level = "error", levels = { decision-unlisted = "off" }, decision = "D-LEDGER-001" }
```

### Bug Fixes

- Every rule now finds fenced code as CommonMark does. The reader before did not know list items: it missed
  a fence indented by four or more, and it took a line that starts with an inline span of three
  backticks, or the closing line of a fence that opens on a list marker's line, for the start of a
  fence that hid the rest of the file. ([a5d06b2](https://github.com/ElsiKora/Gate/commit/a5d06b263b297cb00b51dc86e4bede8312c6deae))
- `ledger/review-progress` had a reader of its own and now uses the same one. A line that starts with an
  inline span of three backticks, or a marker indented by four outside a list, no longer hides the rest of
  the roadmap. ([a5d06b2](https://github.com/ElsiKora/Gate/commit/a5d06b263b297cb00b51dc86e4bede8312c6deae))
- `ledger/decision-counts` read rows in fenced code and in HTML comments, which `ledger/decisions` ignores.
  It leaves them out now, and so do the decision rows of `ledger/review-progress`. ([a5d06b2](https://github.com/ElsiKora/Gate/commit/a5d06b263b297cb00b51dc86e4bede8312c6deae))

No finding text, key, target or option changes, but these files can get new findings:

- a file with a line that starts with an inline span of three backticks, with a fence on a list marker's
  line, or with a fence left open in a list item: the text after it is read now;
- a file with a fence indented by four or more inside a list item: its content is no longer read, so a
  field or a record that stood only there is now missing;
- a file whose fence opens inside a list item and closes with an unindented marker: Markdown opens a new
  fence there, so the text after it is no longer read;
- a file with a fence right below an HTML tag such as `<details>`: that is raw HTML and no fence, so an
  example record in it now counts as a record. When the example has a blank line, the HTML ends there, and
  the closing marker opens a fence that hides the rest of the file, records included, often without a
  finding. Write a blank line after the tag;
- a file with a comment whose fenced example holds `-->`: the comment ends there, and the closing marker of
  the example opens a fence that hides the text after it. Take the `-->` out of the example.

A decision index with rows in fenced code or in a comment, and a roadmap that counts such an index, get
another table from the next `gate sync`; until then `gate/sync` reports the block.

### Documentation

- the pages of `ledger/decision-counts` and `ledger/review-progress` name their findings in
  full, `gate/sync#ledger/decision-counts` and `gate/sync#ledger/review-progress`, as Gate prints them.
  The example of `ledger/review-progress` has its options in `options = { ... }`; as it stood, Gate
  refused it. ([685d787](https://github.com/ElsiKora/Gate/commit/685d787f927e4c9a94448d989a9beb6f6d3a3651))

## [0.3.5](https://github.com/ElsiKora/Gate/compare/plugin-ledger-v0.3.4...plugin-ledger-v0.3.5) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; ledger 0.3.5 needs core 0.3.4 or later, as
0.3.3 does.

### Features

- `ledger/decisions` compares each decision's status in the index with the status in its canonical
  file: the new aspect `decision-body-status` reports a canonical file with no entry for the
  decision, an entry with no status or an unknown one, and an entry whose status is not the index's.
  An entry is a top-level `- ` item or a heading that starts with the identifier. The new option
  `status-prefix` (default `"- Status:"`) is the start of the status line. The target of a finding
  is `<canonical path>:<identifier>`. ([b897045](https://github.com/ElsiKora/Gate/commit/b8970453286158f6156f717554607a983b215b63))

The aspect is on wherever `ledger/decisions` is, at the rule's level, so a ledger that passed 0.3.4
can get new findings. A ledger whose status lines start another way sets `status-prefix`. To turn the
aspect off, set its level (`decision` is needed only under `[decision-policy] require-decision`):

```toml
[rules]
"ledger/decisions" = { level = "error", levels = { decision-body-status = "off" }, decision = "D-LEDGER-001" }
```

### Bug Fixes

- A fenced code block closes at a line with a Windows line ending. Until now every ledger rule that
  skips fenced code also skipped the rest of such a file after its first fence. ([b897045](https://github.com/ElsiKora/Gate/commit/b8970453286158f6156f717554607a983b215b63))

A ledger file with Windows line endings can therefore get new findings from any of those rules, for
text they did not read before.

## [0.3.4](https://github.com/ElsiKora/Gate/compare/plugin-ledger-v0.3.3...plugin-ledger-v0.3.4) (2026-12-15)

Built for the plugin interface `gate:plugin@0.3.0`; ledger 0.3.4 needs core 0.3.4 or later, as
0.3.3 does. No rule id, aspect, option or finding message changes, and no rule changes behaviour.

### Security

- **deps:** `serde_json` moves from 1.0.154 to 1.0.157, out of RUSTSEC-2026-0649 (deserializing
  `RawValue` from a `Map` skips JSON validation), RUSTSEC-2026-0650 (parsing a `Value` from
  untrusted input can overflow the stack) and RUSTSEC-2026-0659 (deserializing a `bool` map key can
  produce a non-UTF-8 error message). None of the three reaches a rule: RUSTSEC-2026-0649 and
  RUSTSEC-2026-0650 need `serde_json`'s `raw_value` feature, which no crate of Gate enables, and
  RUSTSEC-2026-0659 needs a map with `bool` keys, which no rule reads. ([66ca3fc](https://github.com/ElsiKora/Gate/commit/66ca3fc0ea9ec37a63398f8699704ee7e479afb1))

## [0.3.3](https://github.com/ElsiKora/Gate/compare/plugin-ledger-v0.3.2...plugin-ledger-v0.3.3) (2026-11-26)

Built for the plugin interface `gate:plugin@0.3.0`. ledger 0.3.3 needs core 0.3.4, and core 0.3.4
needs ledger 0.3.3: upgrade both together. On a synthetic root project with a nested project, ledger
0.3.3 on core 0.3.3 judged only the nested file, which has a decided exception, and missed the
completed owner in the root file; ledger 0.3.2 on core 0.3.4 reported each of the 3 exceptions that
name no decision as an unlisted decision. The mismatch is harmless when every exception names a
decision, as under `[decision-policy] require-decision`.

### Breaking Changes

- **ledger:** `ledger/exception-owners` is repository-scope and judges the owner of every exception
  of every `gate.exceptions.toml` of the workspace once, at its own file and line, whether or not the
  root is a project. It replaces `ledger/root-exception-owners`, which is gone: use
  `ledger/exception-owners` in the root `gate.toml`, and remove every project-level entry for it,
  where a repository-scope rule is a configuration error. Its option `exceptions` is gone too: the
  rule takes the files the core reads. `ledger/recommended` and `ledger/adoption` turn it on at the
  level the two had. Set the merged rule at the root at the level your projects ran
  `ledger/exception-owners` at, not at the level of a root `ledger/root-exception-owners`: a root
  `off` now turns owner checks off for the whole workspace, every project's exceptions included.
  ([71fa332](https://github.com/ElsiKora/Gate/commit/71fa3326b8317668cbafdbc1d66bb0164cbbdf09))

### Bug Fixes

- **ledger:** the owner an exception of a nested project names was looked up in the implementation
  records at a path read inside the nested folder. It is now looked up in the records the root's
  `[plugins.ledger]` names, relative to the repository root. ([71fa332](https://github.com/ElsiKora/Gate/commit/71fa3326b8317668cbafdbc1d66bb0164cbbdf09))
- **ledger:** `ledger/config-decisions` skips an exception that names no decision, which the core
  now lists with an empty one. ([71fa332](https://github.com/ElsiKora/Gate/commit/71fa3326b8317668cbafdbc1d66bb0164cbbdf09))

## [0.3.2](https://github.com/ElsiKora/Gate/compare/plugin-ledger-v0.3.1...plugin-ledger-v0.3.2) (2026-11-26)

Built for the plugin interface `gate:plugin@0.3.0`. ledger 0.3.2 needs core 0.3.3 or later, and core
0.3.3 needs ledger 0.3.2: upgrade both together. With core 0.3.2, ledger 0.3.2 checks no decision
under a root project, and only the root gate.toml's rule entries under a root that is not a project.
With ledger 0.3.1, core 0.3.3 reports each exception's decision twice.

### Breaking Changes

- **ledger:** one repository-scope rule, `ledger/config-decisions`, judges every decision the
  workspace's configuration writes, once, against the index of the root's `[plugins.ledger]`: the
  rule entries, families and `[[profiles]]` rules of the root `gate.toml` and of every project's
  `gate.toml`, and the exceptions of every `gate.exceptions.toml`, each at its own file and line. It
  replaces `ledger/rule-decisions`, `ledger/root-rule-decisions`, `ledger/exception-decisions` and
  `ledger/root-exception-decisions`, which are gone: use `ledger/config-decisions` in the root
  `gate.toml`, whether or not the root is a project. `ledger/recommended` and `ledger/adoption`
  turn it on at the level the four had. ([376a9c9](https://github.com/ElsiKora/Gate/commit/376a9c976b8fbaf8a8438cdb637b03381b61ad6c))
- **ledger:** `ledger/config-decisions` and `ledger/root-exception-owners` are repository-scope, so
  a project that turns them on, by extending `ledger/recommended` or `ledger/adoption` or with a
  `ledger/*` family, needs the root to name them too: under core 0.3.3 a project-only ledger is a
  configuration error. Declare `[plugins.ledger]` in the root `gate.toml`, with the index by its
  repository path, and turn the rules on there, or set them `off` there on purpose. ([376a9c9](https://github.com/ElsiKora/Gate/commit/376a9c976b8fbaf8a8438cdb637b03381b61ad6c))

### Bug Fixes

- **ledger:** a decision named in a nested project's `gate.toml` or `gate.exceptions.toml` was
  judged against an index path read inside the nested folder, so every one, valid or not, was
  reported as unlisted. It is now judged against the workspace's index, at its own file and line. ([376a9c9](https://github.com/ElsiKora/Gate/commit/376a9c976b8fbaf8a8438cdb637b03381b61ad6c))

## [0.3.1](https://github.com/ElsiKora/Gate/compare/plugin-ledger-v0.3.0...plugin-ledger-v0.3.1) (2026-11-23)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in a 0.3.0, 0.3.1 or 0.3.2 core. The
findings are the same as 0.3.0's; only the time changes.

### Performance

- One catalog and one record read per call: each ledger file is read and fenced-blanked once, and
  the ledger's records are computed once, shared by every rule of the call instead of once per
  rule. On a large tree the plugin's fuel went from 38.83e9 to 21.04e9 (-45.8 %) and its host reads
  from 13020 to 11585. ([e8eade1](https://github.com/ElsiKora/Gate/commit/e8eade14021b9eaf80cdb40dd94f1b5592e1c696))
- Its regular expressions run on `regex-automata` built with its faster engines (the lazy DFA,
  the bounded backtracker, the one-pass DFA and literal prefilters), which report the same matches.
  ([45eda36](https://github.com/ElsiKora/Gate/commit/45eda36e3e5c54bb11ab6885169898c87b76df34))

# [0.3.0](https://github.com/ElsiKora/Gate/compare/plugin-ledger-v0.2.0...plugin-ledger-v0.3.0) (2026-11-21)

Built for the plugin interface `gate:plugin@0.3.0`; it loads only in a 0.3.0 core.

### Breaking Changes

- **ledger:** an enabled rule fails when a file it reads is not tracked, instead of reporting
  nothing: each such file is a finding of the new aspect `input` of every rule that reads it, at
  the file's path and keyed by it, naming the option that points there. The manifest itself is
  `ledger/manifest#input`. A project without its ledger now fails; add the files, point the options
  at them, or set `levels = { input = "off" }` with a decision.
- **ledger:** options without which an enabled rule did nothing are required, and leaving one out
  stops the run with exit 2: `field` of `ledger/closing-notes` and `catalog` of `ledger/reuses`
  have no default, and `ledger/record-status` needs the shared `parity`.

### Features

- **ledger:** the presets `ledger/recommended` and `ledger/adoption`: `decisions`, `manifest`,
  `records`, `blockers`, `exception-owners`, `exception-decisions`, `rule-decisions`,
  `root-exception-owners`, `root-exception-decisions` and `root-rule-decisions`, at `error` and at
  `warning`.
  They leave out `closing-notes`, `reuses` and `record-status`, which need the project's `field`
  and `catalog` and the plugin option `parity`.
- **ledger:** rebuilt for the plugin interface `gate:plugin@0.3.0`, whose `generate` call also
  passes the `[plugins.ledger]` options and whose `check` call carries the rule decisions of the
  scope's own `gate.toml`. Its generators and the files they write are unchanged; its rules change
  as the entries of this section and of Breaking Changes say. Pin `ledger@0.3.0` with the 0.3.0
  core.
- **ledger:** `ledger/rule-decisions` reports a decision a rule entry names, in `[rules]` or in a
  profile's `rules`, that the decision index (`decisions`) does not list as accepted, as
  `ledger/exception-decisions` does for exceptions. It reads the decisions the core hands it, never
  `gate.toml`.
- **ledger:** the generator `layout` seeds an empty ledger at the paths of
  `[plugins.ledger] options`: the manifest (the five shared files under their common root, no
  identifier family, no forbidden reference) and the five shared files, each with a title, the
  decision index with the block of `ledger/decision-counts` and its table header; with a tracked
  manifest, also each canonical file it lists. Every file is a seed, written only where nothing
  exists, and a tracked file is never seeded.
- **ledger:** three repository-scope rules hold the root files of a workspace whose root is not a
  project to the same judgement as a project's own: `ledger/root-rule-decisions` for the decisions
  of the root `gate.toml`'s entries, `ledger/root-exception-decisions` and
  `ledger/root-exception-owners` for the decisions and owners of the root `gate.exceptions.toml`.
  Their options are read relative to the repository root. Under a root project they report nothing,
  since the project rules check the root files there.

# [0.2.0](https://github.com/ElsiKora/Gate/compare/plugin-ledger-v0.1.0...plugin-ledger-v0.2.0) (2026-11-19)

Built for the plugin interface `gate:plugin@0.2.0`; it loads only in a 0.2.0 core.

### Features

- **plugin-ledger:** the ledger rules (records, record status, decisions, manifest, reuses, closing notes, blockers,
  exceptions and the review-progress generator) give each finding whose message names a line, a
  path or an option value a stable key (what it is about, never a line or column), so an edit
  above a finding or a reworded message keeps its fingerprint. These findings' fingerprints change
  once, with this release; `gate baseline prune` re-keys their baseline entries when the
  repository upgrades. ([c688b5d](https://github.com/ElsiKora/Gate/commit/c688b5df1c1e379e4189f0b65accef02a1d3e883))
- **plugin-ledger:** a wrong option, or an exceptions file the options name that is not valid TOML, ends the run as a
  configuration error (exit 2, `configuration error`), not as an environment error. A file the rule
  cannot read stays an environment error. ([23a2719](https://github.com/ElsiKora/Gate/commit/23a2719a93bbdfdf9c4e61354c20a702d7501339))

# 0.1.0

### Features

- **plugin-ledger:** the rules `blockers`, `closing-notes`, `decisions`, `exception-decisions`,
  `exception-owners`, `manifest`, `record-status`, `records` and `reuses`, with the shared
  `[plugins.ledger] options`, whose schema the plugin declares so the core checks them when the
  plugin loads.
- **plugin-ledger:** the generators `decision-counts` and `review-progress`, which write the counts
  of a decision index and the review progress of a roadmap into their managed blocks.
