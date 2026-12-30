# Changelog of the typescript plugin

The plugin is versioned on its own; its source is `ElsiKora/Gate:typescript@<version>`.

## [0.3.6](https://github.com/ElsiKora/Gate/compare/plugin-typescript-v0.3.5...plugin-typescript-v0.3.6) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.10.

In a project whose alias stands only in a tsconfig that the configured one references, as in
a stock Vite app, `typescript/barrel-imports` was silent about every import by the alias. An update can bring:

- **New findings** of `typescript/barrel-imports`, `#deep-path` and `#not-exported`, for static imports and, with
  `late-imports`, for late ones. Their texts, targets and keys are those of every other such finding.

In every project whose tsconfig has `references`, also one with the alias in the tsconfig itself, an update can also bring:

- **A finding about a base** that a referenced tsconfig `extends` and that the plugin cannot read, as for the
  configured tsconfig. Grant it with `reads`, as the help says.
- **An error that stops the run** when a referenced tsconfig is not valid JSON. It names the file, once an import asks for it.

A project whose tsconfig has no `references` gets the same findings as before. The [guide](../../docs/guide/configuration.md#languages) says which
tsconfig answers for which file.

### Bug Fixes

- The module resolver follows the `references` of the tsconfig, for an import that the tsconfig itself leaves open. ([6318afb](https://github.com/ElsiKora/Gate/commit/6318afb2c37f2c5768bb40d527a99dee9958a518))

## [0.3.5](https://github.com/ElsiKora/Gate/compare/plugin-typescript-v0.3.4...plugin-typescript-v0.3.5) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.10.

Nothing changes for a project that does not set the new option.

### Features

- `typescript/barrel-imports` takes the option `late-imports`, `false` by default. With `true` it also judges
  `import("…")` of a fixed path, with options or a phase too, and Vite's `import.meta.glob()`, by the tracked files
  each pattern matches. Tests are judged like other files: most late imports stand in tests, so a project may
  want to name them in `exempt`. The [rule's page](rules/barrel-imports.md#late-imports) says what stays unseen. ([10a4784](https://github.com/ElsiKora/Gate/commit/10a4784b9269505b28f1a9917581325419050966))

## [0.3.4](https://github.com/ElsiKora/Gate/compare/plugin-typescript-v0.3.3...plugin-typescript-v0.3.4) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.9.

No rule id, aspect or option of an existing rule changes. `typescript/forbidden-calls` reports more, and
a finding whose receiver is read through a constant key gets another name, so its message, target and
key change. `typescript/barrel-imports` reports one more form of import.

### Features

- `typescript/forbidden-calls` reads a computed key that is a `const` of the same file with a string
  literal as its value. With `const KEY = "query"`, `dataSource[KEY]()` is a `#call` of
  `dataSource.query`, and `const { [KEY]: run } = dataSource` is a `#reference`. An imported constant, a
  `let` and a computed value stay unseen; the
  [rule's page](rules/forbidden-calls.md#a-constant-key) lists them. ([d74e492](https://github.com/ElsiKora/Gate/commit/d74e49234e7c48879cff87e1ce1d8956cdd86fa6))
- `typescript/tsconfig-parts`: a type check split into one tsconfig per part covers each file of the
  project once. `#uncovered` reports a file in no part and `#covered-twice` one in two; `#outside-project`,
  `#shared-missing`, `#part-keys` and `#part-extends` report a part that does not fit the project, and
  `#config` a tsconfig whose files cannot be known. The rule computes the list of files as `tsc` does and
  does not run it; the [rule's page](rules/tsconfig-parts.md) says what it does not see. It is in no
  preset, because `parts` has no default. ([7617c83](https://github.com/ElsiKora/Gate/commit/7617c836264c6689850252758b2d69953dda8a19))
- `typescript/barrel-imports` reads `export import name = require("x")` as it reads the same line without
  `export`, so it can report such an import that it did not see before. ([2107410](https://github.com/ElsiKora/Gate/commit/21074107c1fe9579636932d5db476944cef98025))

What to do on the upgrade:

- A project that turns the plugin on with `"typescript/*"` turns `typescript/tsconfig-parts` on too, and
  without `parts` the run stops with a configuration error. Set `"typescript/tsconfig-parts" = "off"`
  there, or give it its options.
- A use that a constant key hid is a new finding. The key of a finding counts the uses of one name in
  a file, so a new finding above an accepted one takes its number, and the baseline shows the later
  use as the new one.
- The receiver's key is read the same way. With `const MANAGER = "manager"`, an entry without
  `receivers` already reported `source[MANAGER].query()`, `source[MANAGER]().query()` and
  `const { [MANAGER]: { query } } = source`, all under the name `query`. They are now under
  `manager.query`:

  | | Before | After |
  | --- | --- | --- |
  | target | `src/reports/store.ts:query` | `src/reports/store.ts:manager.query` |
  | key | `query#1` | `manager.query#1` |

  Write the exception for the new target, and the baseline again. An entry whose `receivers` list
  `manager` did not report these forms and now does.

## [0.3.3](https://github.com/ElsiKora/Gate/compare/plugin-typescript-v0.3.2...plugin-typescript-v0.3.3) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.8.

No rule id, aspect, option or finding message of an existing rule changes.

### Features

- `typescript/forbidden-calls`: no call of a named member below a path. Each entry of `calls` gives
  the `paths`, the `members`, the `receivers` if only some are meant, and the `help` a finding prints.
  `#call` reports a direct call, `#reference` the member read without being called, and
  `#unused-path` a glob that matches no source file. The match is by name, not by type; the
  [rule's page](rules/forbidden-calls.md) says what that catches and what it misses. The rule is in no
  preset, because `calls` has no default. ([7be51ec](https://github.com/ElsiKora/Gate/commit/7be51ec916c35707ce30630b547db29d05921d10))

A project that turns the plugin on with `"typescript/*"` turns this rule on too, and without `calls` the
run stops with a configuration error. Set `"typescript/forbidden-calls" = "off"` there, or give it its
options.

## [0.3.2](https://github.com/ElsiKora/Gate/compare/plugin-typescript-v0.3.1...plugin-typescript-v0.3.2) (2026-12-15)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.7.
No rule id, aspect, option or finding message changes, and no rule changes behaviour.

### Security

- **deps:** `serde_json` moves from 1.0.154 to 1.0.157, out of RUSTSEC-2026-0649 (deserializing
  `RawValue` from a `Map` skips JSON validation), RUSTSEC-2026-0650 (parsing a `Value` from
  untrusted input can overflow the stack) and RUSTSEC-2026-0659 (deserializing a `bool` map key can
  produce a non-UTF-8 error message). None of the three reaches a rule: RUSTSEC-2026-0649 and
  RUSTSEC-2026-0650 need `serde_json`'s `raw_value` feature, which no crate of Gate enables, and
  RUSTSEC-2026-0659 needs a map with `bool` keys, which no rule reads. ([66ca3fc](https://github.com/ElsiKora/Gate/commit/66ca3fc0ea9ec37a63398f8699704ee7e479afb1))

### Code Refactoring

- Internal: the export map of `barrel-imports` and its reading of a file's loads move to the
  TypeScript language library, which the `nestjs` plugin shares; no finding changes. ([f1540f5](https://github.com/ElsiKora/Gate/commit/f1540f597acd508322e43c8aba9aa66ada38299d))

## [0.3.1](https://github.com/ElsiKora/Gate/compare/plugin-typescript-v0.3.0...plugin-typescript-v0.3.1) (2026-11-23)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in a 0.3.0, 0.3.1 or 0.3.2 core. The
findings are the same as 0.3.0's; only the time changes.

### Performance

- The TypeScript call state the rules share keeps a parsed file's bytes, so a rule that reads a
  parsed file's bytes gets them from memory instead of a second host read, and a parsed file builds
  its line index when a line is first asked for, so a file that reports nothing and has no syntax
  error never builds it. ([5f34882](https://github.com/ElsiKora/Gate/commit/5f348825ab0d8f9b0db44381f7725a606ec7346a), [80518fe](https://github.com/ElsiKora/Gate/commit/80518fe35472aa6a90cbdf8da5a190b5de16cfa2), [a15a318](https://github.com/ElsiKora/Gate/commit/a15a3180e86866a2bb59ecb7d673d32f442f64c7))

# [0.3.0](https://github.com/ElsiKora/Gate/compare/plugin-typescript-v0.2.0...plugin-typescript-v0.3.0) (2026-11-21)

Built for the plugin interface `gate:plugin@0.3.0`; it loads only in a 0.3.0 core.

### Breaking Changes

- `typescript/string-enums` replaces `nestjs/string-enums`, and no alias keeps the old id: a
  `[rules]` entry or a profile that names `nestjs/string-enums` is a configuration error (exit 2);
  rename each one to `typescript/string-enums` and declare this plugin. Its option
  `shim-enum-names` is gone; the check is the rule `nestjs/error-string-shim`.

### Added

- `typescript/string-enums`, moved from the `nestjs` plugin: string-literal variant contracts use
  enums (`#literal-union`, `#test-literal-union`, `#raw-enum-value`, `#raw-discriminant`,
  `#keyof-typeof-alias`, `#unsupported-namespace`). It reads every tracked `.ts` file of the project
  outside `[languages.typescript] skip-folders`, so a CDK app or a script is covered as the
  application is. The new option `test-roots` (default `["test"]`) names the test folders; a root
  that is empty, absolute or not normalized is a configuration error (exit 2). The aspect
  `error-string-shim` stays in `nestjs` as the rule `nestjs/error-string-shim`.

### Features

- The presets `typescript/recommended` and `typescript/adoption`: `parse`, `barrel-imports` and
  `string-enums`, at `error` and at `warning`.

### Bug Fixes

- A project tsconfig that extends a base above the project root, such as
  `"extends": "../../tsconfig.base.json"` in a monorepo, no longer stops every rule that resolves
  imports with an environment error (exit 2). The module resolver reads each base of the `extends`
  chain through the plugin's tree, so a base outside the project is read when it is tracked and
  granted with `reads = ["tsconfig.base.json"]` in the plugin's entry, and its `paths` that lead
  back into the project resolve. A base the plugin cannot read is one finding of the call, at the
  tsconfig that names it, with the grant to add; resolution goes on without it. So are a base named
  by an absolute path, an empty entry and a `#` entry whose `package.json` `imports` target cannot
  be read. A base from an untracked package (`@tsconfig/node22`), or a `#` entry that maps to one,
  is skipped, as an import of one is.

# [0.2.0](https://github.com/ElsiKora/Gate/compare/plugin-typescript-v0.1.0...plugin-typescript-v0.2.0) (2026-11-19)

Built for the plugin interface `gate:plugin@0.2.0`; it loads only in a 0.2.0 core.

### Added

- `typescript/barrel-imports`: a file outside a folder with a barrel (`barrel-name`, `index.ts` by
  default) imports from that folder only through its barrel (`#deep-path`), and only names the
  barrel exports, through `export *` and renames (`#not-exported`). Kind children of an owner
  folder (`owners`) import each other directly; importers `exempt` matches are not checked. ([ce7b20c](https://github.com/ElsiKora/Gate/commit/ce7b20caf276c8e0933d20622f0018d99d493f5d))

### Changed

- `typescript/parse` gives each finding whose message names a line, a path or an option value a
  stable key (what it is about, never a line or column), so an edit above a finding or a reworded
  message keeps its fingerprint. These findings' fingerprints change once, with this release;
  `gate baseline prune` re-keys their baseline entries when the repository upgrades. ([c688b5d](https://github.com/ElsiKora/Gate/commit/c688b5df1c1e379e4189f0b65accef02a1d3e883))
- A wrong option, or a `[languages.typescript] tsconfig` that names an untracked file, ends the run
  as a configuration error (exit 2, `configuration error`), not as an environment error. A file the
  rule cannot read stays an environment error. The language library's error carries that kind and
  converts into the SDK's error with it. ([7164aa8](https://github.com/ElsiKora/Gate/commit/7164aa823886fabb6d504701e6dc69934aca7b33))

# 0.1.0

- The TypeScript language: `.ts`, `.tsx`, `.mts`, `.cts`, `.js`, `.jsx`, `.mjs` and `.cjs` files,
  parsed with oxc into the syntax trees other plugins' rules read.
- `typescript/parse`: every tracked TypeScript or JavaScript source file of a project parses; a file
  oxc cannot recover from, or one that is not UTF-8 text, is reported once, at the first error.
