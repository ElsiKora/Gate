# Changelog

All notable changes to the `nestjs` plugin are recorded here. The plugin follows semantic versioning;
a rule id, aspect, option or finding message that changes is a breaking change.

## [0.3.10](https://github.com/ElsiKora/Gate/compare/plugin-nestjs-v0.3.9...plugin-nestjs-v0.3.10) (2027-01-01)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.13.

Nothing changes until a project sets the new option.

### Features

- `nestjs/wrappers` has a new aspect, `dynamic-message-argument`, that is off by default. With
  `message-factory = { static-arguments = true }` in the rule's options it reports a message factory call, the message of a Nest
  exception, that is given a value which is not static: a parameter, a variable, a call or a template with a substitution. Such a
  value builds an error code that stands nowhere in the source. Literals, enum members, classes, constants made of them and a
  conditional between them pass. A project that turns it on should expect findings in code that passes today; the
  [page of the rule](rules/wrappers.md#dynamic-message-argument) lists each form and the target for an exception. ([d11e4f3](https://github.com/ElsiKora/Gate/commit/d11e4f346414902a874c7c11f5499616e9710ae6))

## [0.3.9](https://github.com/ElsiKora/Gate/compare/plugin-nestjs-v0.3.8...plugin-nestjs-v0.3.9) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.10.

In a project whose alias stands only in a tsconfig that the configured one references,
the rules that follow an import to its file did not follow the alias. An update can bring:

- **New findings**, and findings that go: `nestjs/typeorm-lock-owner`, for one, reported a lock whose owner is imported by
  such an alias. The rules are `barrel-exports`, `raw-config-access`, `controller-owners`, `automator-metadata`,
  `field-inventory`, `notification-egress`, `process-clock`, `entity-descriptions`, `native-functions`,
  `native-repository`, `typeorm-read-order`, `typeorm-lock-owner` and the wrapper rules. A rule that reads
  `layout.path-aliases` alone is not affected. A baseline entry or an exception for a finding
  that goes is then reported as matching nothing: run `bin/gate baseline prune`, and remove the exception.

In every project whose tsconfig has `references`, also one with the alias in the tsconfig itself, an update can also bring:

- **A finding about a base** that a referenced tsconfig `extends` and that the plugin cannot read, as for the
  configured tsconfig. Grant it with `reads`, as the help says.
- **An error that stops the run** when a referenced tsconfig is not valid JSON. It names the file, once an import asks for it.

A project whose tsconfig has no `references` gets the same findings as before from this. The [guide](../../docs/guide/configuration.md#languages) says which
tsconfig answers for which file.

**Nine rules can report a late import they passed before**, with the aspects, messages and keys that a plain
`import("x")` has. `nestjs/adapter-boundary`, `nestjs/import-direction`, `nestjs/import-aliases` and
`nestjs/notification-egress` read `import("x", { with: … })`, `import.defer("x")` and `import.source("x")`.
`nestjs/entity-descriptions`, `nestjs/module-registry`, `nestjs/owner-boundaries`, `nestjs/raw-config-access` and
`nestjs/runtime-factory` follow a name taken from `await import("x", { with: … })` or `await (import("x"))`.

**Some rules can also find less:** `nestjs/runtime-factory` and `nestjs/module-registry` when a file takes the factory or
the module decorator from an import with options, the five rules that follow a name for one taken from
`await import.source("x")`, and `stale-owner` of `nestjs/notification-egress` for what only such an import uses. A baseline
entry or an exception for a finding that goes is then reported as matching nothing: run `bin/gate baseline prune`, and
remove the exception.

**In a project that only profiles of the root describe**, seven rules no longer place a finding about inline options at a
`gate.toml` that is not there; it has no location now. A baseline entry for such a finding is stale, and the finding is
reported again. Before you run `bin/gate baseline prune` there, read the last entry of Bug Fixes: you need the list that it
prints.

No rule id, aspect, option, finding message or key changes.

### Bug Fixes

- The module resolver follows the `references` of the tsconfig, for an import that the tsconfig itself leaves open. ([6318afb](https://github.com/ElsiKora/Gate/commit/6318afb2c37f2c5768bb40d527a99dee9958a518))
- `nestjs/adapter-boundary`, `nestjs/import-direction`, `nestjs/import-aliases` and `nestjs/notification-egress` did not
  see an `import()` with options or a phase. For `nestjs/notification-egress` such an import is also a use: an owner, a
  transport module or a platform client that nothing else loads is no longer stale. ([69376c6](https://github.com/ElsiKora/Gate/commit/69376c6621d8ef8b987f37abce957c264c40e91e))
- A name taken from `await import("x", { with: … })` or `await (import("x"))` is followed to its package. So
  `nestjs/entity-descriptions`, `nestjs/module-registry`, `nestjs/owner-boundaries`, `nestjs/raw-config-access` and
  `nestjs/runtime-factory` can see a use they missed. A name taken from `await import.source("x")` is not followed any
  more: that is the module's source, not its exports. ([69376c6](https://github.com/ElsiKora/Gate/commit/69376c6621d8ef8b987f37abce957c264c40e91e))
- A finding about inline options no longer names a `gate.toml` that is not there. In a project that only profiles of the
  root describe, it has no location now; that concerns `nestjs/advisory-lock-boundary`, `nestjs/automator-metadata`,
  `nestjs/controller-owners`, `nestjs/field-inventory`, `nestjs/notification-egress`, `nestjs/process-clock` and
  `nestjs/typeorm-lock-owner`. A baseline entry matches on the path, so in such a project an entry for one of these
  findings is stale and the finding is reported again. Then, in this order: run `bin/gate baseline prune`, which prints
  the entries it removes; run `bin/gate check` and pair each reported finding with a removed entry by rule, aspect and
  message; fix a finding that pairs with none, since it is new (an exception would need a `gate.toml` in that project); and only when every one that is
  left pairs, run `bin/gate baseline write`, which accepts every finding it sees. A project with a `gate.toml` of its own
  sees no change. One thing stays wrong there: inline options that come from a profile of
  the root are still placed at the project's own file, because the host does not say where they came from. ([69376c6](https://github.com/ElsiKora/Gate/commit/69376c6621d8ef8b987f37abce957c264c40e91e))

## [0.3.8](https://github.com/ElsiKora/Gate/compare/plugin-nestjs-v0.3.7...plugin-nestjs-v0.3.8) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.10.

An update can bring new findings in two ways. `nestjs/module-registry` can miss a table that it found before, see
the end of this section. And a project that turns on the whole family with `"nestjs/*"` gets the new rule
`nestjs/typeorm-read-order`, which reports each `order` of several columns written as one object. To leave it out:

```toml
[rules]
"nestjs/*" = "error"
"nestjs/typeorm-read-order" = "off"
```

No preset turns the new rule on, and no existing rule id, aspect, option or finding message changes.

### Features

- `nestjs/typeorm-read-order`, a new rule: the order of a database read does not hang on the order of
  object keys. `TypeORM` sorts by the first key of `order` first, so a lint fix that sorts the keys of an
  object changes the read. An `order` with two columns or more in one object is a finding in `find`,
  `findAndCount`, `findOne`, `findOneOrFail`, `get`, `getList`, `getMany` and `setFindOptions`, and so is
  such an object given to a query builder's `orderBy`. Write the order as a list of steps with one key each
  and let a function of the project build the object; the rule's page has one to copy. The option `roots`
  names the folders to read, and `read-methods` adds methods of the project. Turn the rule on by name:
  `"nestjs/typeorm-read-order" = "error"`. ([ce1ccf6](https://github.com/ElsiKora/Gate/commit/ce1ccf67053119f677e1aaca13ff31d33c40e6b2))

### Bug Fixes

- `nestjs/module-registry` no longer misses the table below a line that only looks like a code fence. It now
  reads the fences of the registry page with a Markdown parser, as GitHub does. The scanner it had took such a line for a
  fence that never closes: a line that starts with an inline span of three backticks, the closing line of a
  fence that opens on a list marker's line, and a fence left open in a list item, although it ends with the
  item. A closing marker indented with its list item was not seen. ([d9338ca](https://github.com/ElsiKora/Gate/commit/d9338ca5517e694a9222c2c949104230fabe2858))

A registry page can also get a new finding: when its table stands below a fence that opens in a list item and closes
with an unindented marker, which opens a fence of its own in Markdown, or below a comment that starts in a line of text
and holds a fence. So can a page with an example right below an HTML tag such as `<details>`, where a fence needs a blank
line before it. The example is raw HTML: a table in it is read now, and when it has a blank line, the HTML ends there
and its closing marker opens a fence that hides the table below.

## [0.3.7](https://github.com/ElsiKora/Gate/compare/plugin-nestjs-v0.3.6...plugin-nestjs-v0.3.7) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.9.

**One new finding can reach a project that changes nothing:** `nestjs/migrations#installed-list`, when
`single-baseline` is off, as it is by default, and `generated-folder` holds a migration. It has the
level of the rule: an error with `nestjs/recommended`, a warning with `nestjs/adoption`. Answer it in
one of three ways:

- A release has installed migrations: list each one in the new option `installed`.
- Nothing is installed yet, and one baseline still changes in place: set `single-baseline = true`.
- Nothing is installed yet, and the project already adds migrations: record an exception for
  `nestjs/migrations#installed-list` with `generated-folder` as its target. Gate reports the exception
  as unused once a generated migration is listed.

No existing rule id, aspect, option or finding message changes.

### Features

- `nestjs/migrations` keeps installed migrations unchanged. Each entry of the new option `installed`
  names a file, its SHA-256 and the release that installed it, for the generated migrations, for any
  hand-written history and for the files a migration reads. Four new aspects: `installed` reports a
  listed file that is missing or changed, with the target `<file>:installed`; `installed-import` a
  listed file that loads a value from another module or a package, with the target
  `<file>:<specifier>`; `installed-list` a generated history of which nothing is listed; and
  `installed-order` a generated migration that is not listed and does not sort after the listed ones.
  When a new migration has the timestamp of a listed one, `timestamp` reports the new one. The rule's
  page says when to add an entry, how to compute a hash and what the rule does not see. ([2107410](https://github.com/ElsiKora/Gate/commit/21074107c1fe9579636932d5db476944cef98025))

### Bug Fixes

- `nestjs/kind-imports` can report a load it did not see before: `export import x = require("…")`, and
  an `import("…", { … })` with options or an `import.defer("…")`. ([2107410](https://github.com/ElsiKora/Gate/commit/21074107c1fe9579636932d5db476944cef98025))
- A path option that holds a backslash is a configuration error that says so: in a rule, in `layout` of
  `[plugins.nestjs] options` and in `nestjs/advisory-lock-registry`. Gate reads no path with one, so such an
  option matched nothing, or failed later with an error that blamed the plugin. ([2107410](https://github.com/ElsiKora/Gate/commit/21074107c1fe9579636932d5db476944cef98025))

## [0.3.6](https://github.com/ElsiKora/Gate/compare/plugin-nestjs-v0.3.5...plugin-nestjs-v0.3.6) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.8.

No rule id, aspect, option or finding message changes, and no rule changes behaviour.

### Features

- `nestjs/advisory-lock-registry`, the plugin's first generator: `gate sync` writes the family enum
  and the registry constant of the database advisory locks from the manifest that
  `nestjs/advisory-lock-manifest` checks, byte for byte as Prettier formats them, and
  `gate sync --check` reports either file when it is stale. A manifest it cannot write from is one
  finding of `gate/sync#nestjs/advisory-lock-registry`, and neither file changes. Turn it on in
  `[generate]`, with `print-width` and `tab-width` set to the project's Prettier settings:
  `"nestjs/advisory-lock-registry" = { options = { print-width = 100, tab-width = 4 } }`. ([e295ac3](https://github.com/ElsiKora/Gate/commit/e295ac378227b9bf46c48b34cdef7e05bbc06ab5))

## [0.3.5](https://github.com/ElsiKora/Gate/compare/plugin-nestjs-v0.3.4...plugin-nestjs-v0.3.5) (2026-12-15)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.7.
No rule id, aspect, option or finding message changes, and no rule changes behaviour.

### Security

- **deps:** `serde_json` moves from 1.0.154 to 1.0.157, out of RUSTSEC-2026-0649 (deserializing
  `RawValue` from a `Map` skips JSON validation), RUSTSEC-2026-0650 (parsing a `Value` from
  untrusted input can overflow the stack) and RUSTSEC-2026-0659 (deserializing a `bool` map key can
  produce a non-UTF-8 error message). None of the three reaches a rule: RUSTSEC-2026-0649 and
  RUSTSEC-2026-0650 need `serde_json`'s `raw_value` feature, which no crate of Gate enables, and
  RUSTSEC-2026-0659 needs a map with `bool` keys, which no rule reads. ([66ca3fc](https://github.com/ElsiKora/Gate/commit/66ca3fc0ea9ec37a63398f8699704ee7e479afb1))

## [0.3.4](https://github.com/ElsiKora/Gate/compare/plugin-nestjs-v0.3.3...plugin-nestjs-v0.3.4) (2026-11-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.6. One
new rule, in no preset, so a project that does not turn it on gets the same findings as from 0.3.3;
no rule id, aspect, option or message of an existing rule changes.

- Turn `nestjs/process-clock` on in `[rules]` with its options, its owners and decisions among them:
  `"nestjs/process-clock" = { level = "error", options-file = "gate/options/nestjs/process-clock.json" }`.

### Features

- `nestjs/field-inventory` has a ninth code kind, `UPPER_ALNUM`, with the grammar `^[A-Z0-9]+$`:
  upper-case letters and digits only, with no separator, such as a code a user types in. A `CODE`
  entry of this kind passes when the field's Automator `pattern` is `/^[A-Z0-9]+$/`; any other
  pattern is a `#code-format` finding with the existing message. The page lists the grammar of
  every kind. ([6d9ff47](https://github.com/ElsiKora/Gate/commit/6d9ff4737f3b3b5979dc8bd2233b1cef593fb00f))
- `nestjs/process-clock`, a new rule in no preset: every read of the process clock below the
  source root lies below a registered clock owner, a root with its classes from the closed
  `owner-classes` and the decision that admits it. A read is the member `now` of the unshadowed
  global `Date`, called or not; `new Date` with no argument; a call of `Date` with any
  arguments; and each global path of `reads`, such as `performance.now`, off by default. Aspects
  `unknown-class`, `unowned-read` and `unused-owner`; options `owner-classes`, `owners`, `reads`,
  `exempt` and `decisions`. `exempt` lists the globs of the files the rule does not scan, by default
  `**/*.spec.ts` and `**/*.test.ts`, the test files beside the sources; `[]` scans every file.
  ([8d0a2eb](https://github.com/ElsiKora/Gate/commit/8d0a2eb192edfbbd2edf7c1ded377019d3e0b737))

## [0.3.3](https://github.com/ElsiKora/Gate/compare/plugin-nestjs-v0.3.2...plugin-nestjs-v0.3.3) (2026-11-28)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.5. Two
new rules, both in no preset, so a project that does not turn them on gets the same findings as
from 0.3.2; no rule id, aspect, option or message of an existing rule changes.

- Turn `nestjs/kind-imports` on in `[rules]`, with `kinds` when `layout.exclusive-kind-folders`
  does not list the project's kind folders:
  `"nestjs/kind-imports" = { level = "error", options = { kinds = ["dto", "function"] } }`. Where
  `typescript/barrel-imports` is on too, give it `owners = ["src"]` and `exempt = ["test/**"]` (the
  project's `layout.source-root` and `layout.test-root`), so that the two rules agree:
  `"typescript/barrel-imports" = { level = "error", options = { owners = ["src"], exempt = ["test/**"] } }`.
- Turn `nestjs/typeorm-lock-owner` on in `[rules]` with `owner`, the file that exports the lock
  function, which has no default:
  `"nestjs/typeorm-lock-owner" = { level = "error", options = { owner = "src/lock/row-lock.ts" } }`.

### Features

- `nestjs/typeorm-lock-owner`, a new rule in no preset: every TypeORM row lock of a read takes its
  options from the one function the `owner` file exports, through the read shapes the rule
  recognises (a repository or entity-manager read of `read-methods`, a query builder's
  `setFindOptions`, and a service read of `service-read-methods`), with the repository the read runs
  on as its first argument. Aspects `builder`, `lock-object`, `lock-value`, `owner`, `receiver`,
  `row-list` and `unreadable`; options `owner`, `roots`, `framework-package`, `service-base`,
  `service-read-methods`, `step-context-method`, `read-methods` and `lock-modes`. ([250e9e7](https://github.com/ElsiKora/Gate/commit/250e9e792e76c42163280e32bd94e6bf07b2f9aa))
- `nestjs/kind-imports`, a new rule in no preset: every source and test file loads each declaration
  from the barrel of the kind folder that declares it, or from its file when it sits in no kind
  folder, in the importer's own kind folder, or behind no barrel. Aspects `kind-barrel`,
  `own-kind-folder`, `resource-relative`, `index-segment`, `dynamic-import` and `mock-target`;
  options `kinds`, `barrel-name`, `internal-folder`, `registry`, `registry-import`, `mock-calls`,
  `hoisted-mock-calls`, `entity-folder`, `enum-kind` and `enum-folder`. Its page says how it
  relates to `barrel-exports`, `import-aliases`, `migrations` and `typescript/barrel-imports`.
  ([f1540f5](https://github.com/ElsiKora/Gate/commit/f1540f597acd508322e43c8aba9aa66ada38299d))

## [0.3.2](https://github.com/ElsiKora/Gate/compare/plugin-nestjs-v0.3.1...plugin-nestjs-v0.3.2) (2026-11-24)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in a 0.3.0, 0.3.1 or 0.3.2 core.
`raw-config-access` reports fewer findings; no rule id, aspect, option or message changes.

### Bug Fixes

- `raw-config-access` names a key bound by an element callback over a literal array of strings,
  as it names the variable of a `for ... of` loop over one: the first parameter, a plain name, of an
  arrow function or function expression passed directly to `map`, `flatMap`, `forEach`, `filter`,
  `find`, `findIndex`, `findLast`, `findLastIndex`, `some` or `every` on the array, with or without
  optional chaining. Such a read is no longer `dynamic`, and the example lines of its keys are no
  longer `unread`. The first parameter of `reduce` and `reduceRight`, a callback passed by name, a
  later parameter and a method on any other value still name no key, nor does a loop variable or
  parameter that anything assigns, updates or redeclares. A read through an empty array, by a loop
  or a callback, is `dynamic` instead of no read at all. ([7a5854e](https://github.com/ElsiKora/Gate/commit/7a5854e09998f41ab2f7d284dc876f738eb0d7f0), [ed67864](https://github.com/ElsiKora/Gate/commit/ed6786498080fc934807e14d6ef4d251183113de))
- `raw-config-access` no longer counts a getter call whose first argument can never be a key (an
  object, array, function or class expression, or a numeric, bigint, boolean, `null` or
  regular-expression literal) as a key read, so a configuration store's `get({ ... })` is not
  `dynamic`. A name, call, member or other unknown expression is still `dynamic`, and `process.env`
  reads and `boundary` do not change. ([7a5854e](https://github.com/ElsiKora/Gate/commit/7a5854e09998f41ab2f7d284dc876f738eb0d7f0))

## [0.3.1](https://github.com/ElsiKora/Gate/compare/plugin-nestjs-v0.3.0...plugin-nestjs-v0.3.1) (2026-11-23)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in a 0.3.0, 0.3.1 or 0.3.2 core. The
findings are the same as 0.3.0's; only the time changes.

### Performance

- The TypeScript call state the rules share keeps a parsed file's bytes, so a rule that reads a
  parsed file's bytes gets them from memory instead of a second host read, and a parsed file builds
  its line index when a line is first asked for, so a file that reports nothing and has no syntax
  error never builds it. A source root's import bindings are built once per call and shared by the
  six rule sites that used to build their own. ([5f34882](https://github.com/ElsiKora/Gate/commit/5f348825ab0d8f9b0db44381f7725a606ec7346a), [80518fe](https://github.com/ElsiKora/Gate/commit/80518fe35472aa6a90cbdf8da5a190b5de16cfa2), [a15a318](https://github.com/ElsiKora/Gate/commit/a15a3180e86866a2bb59ecb7d673d32f442f64c7))
- Its regular expressions run on `regex-automata` built with its faster engines (the lazy DFA,
  the bounded backtracker, the one-pass DFA and literal prefilters), which report the same matches.
  ([45eda36](https://github.com/ElsiKora/Gate/commit/45eda36e3e5c54bb11ab6885169898c87b76df34))
- The costliest rules lose repeated work: `advisory-lock-boundary` tests registered identifiers
  against a set of the file's numbers, builds each file's interpreter once, passes non-digits at
  once in its literal scan and checks UTF-8 once, with FxHash for its sets and maps;
  `module-registry` reads each chapter's source map once; `raw-config-access` uses FxHash for its
  maps; `asset-storage` computes a file's tokens once and borrows the names of the syntax tree.
  ([b836856](https://github.com/ElsiKora/Gate/commit/b836856eafa493edce988bbcfbfe9465ca274a07), [9f0054f](https://github.com/ElsiKora/Gate/commit/9f0054fbf1db231a96dfd5574776bed2c858ea23), [60a1469](https://github.com/ElsiKora/Gate/commit/60a14694129ec2c93a967e350761511d763ceab6), [55d7322](https://github.com/ElsiKora/Gate/commit/55d7322013572620470073407d652c6c5e102d27), [542150f](https://github.com/ElsiKora/Gate/commit/542150f1ee1faa9ba4cfb3a9f4282bc33417b0c4), [570c94a](https://github.com/ElsiKora/Gate/commit/570c94a3e61fd85db496988b451b580c811ea7e4), [fbb2fa4](https://github.com/ElsiKora/Gate/commit/fbb2fa44ef4919caf08ec676a6da99ae036d292b))
- On a large tree (about 11 thousand tracked files) the plugin's fuel went from 57.04e9 to 34.07e9
  (-40.3 %) and its host reads from 15267 to 10789; its call, the critical path of a cold check
  without the history rules, took 2843 to 3960 ms in seven cold runs against 6572 ms on 0.3.0.

# [0.3.0](https://github.com/ElsiKora/Gate/compare/plugin-nestjs-v0.2.1...plugin-nestjs-v0.3.0) (2026-11-21)

Built for the plugin interface `gate:plugin@0.3.0`; it loads only in a 0.3.0 core.

### Breaking Changes

- The plugin holds no knowledge of AWS CDK apps; a CDK app is a project of the `cdk` plugin.
  - `layout.cdk-root` and `layout.cdk-code-folders` are removed; a configuration that sets them is a
    configuration error.
  - `barrel-exports` and `declaration-files` no longer read the CDK app (`cdk/barrels` and
    `cdk/declarations` check it).
  - `error-logging`'s default `roots` is `layout.source-root` alone, and `field-inventory`'s default
    `contract-roots` no longer names `<cdk-root>/lib/config/`.
  - `kind-layout`'s `unit-exempt-prefixes` defaults to `[]`.
  - `asset-storage`'s aspect `cloudfront-cdk-only` is `cloudfront-infrastructure-only`; its message
    says CloudFront belongs to the infrastructure-as-code project.
- `nestjs/string-enums` moves to the `typescript` plugin as `typescript/string-enums`, which reads
  every tracked `.ts` file and takes `test-roots`. No alias keeps the old id: a `[rules]` entry or a
  profile that names `nestjs/string-enums` is a configuration error (exit 2); rename each one to
  `typescript/string-enums`.
- The aspect `error-string-shim` of `nestjs/string-enums` is the rule `nestjs/error-string-shim`,
  whose option `enum-names` was `shim-enum-names`; add it to `[rules]` and to every profile that had
  `nestjs/string-enums` on.
- `nestjs/raw-config-access` reports under aspects. Its finding of 0.2 is now `boundary`; a file
  outside the boundary that reads `process.env` is `process-env`; and the keys the raw configuration
  getters and `process.env` read are compared with the project's `.env.example`: `undeclared`,
  `unread`, `dynamic`, `example-missing` and `example-syntax`, with the options `example-file`,
  `getters` and `external-keys`. No finding holds a value of the example file. A baseline entry's
  fingerprint holds the aspect: after the upgrade, check that `gate check` reports the same files
  under `boundary`, then run `gate baseline write` once.
- `nestjs/wrappers#raw-nest-exception`: a construction whose arguments read a plain parameter of
  its scope's own function (no default, no destructuring, never reassigned, not redeclared) has the
  scope form of the target, with the parameter in its `parameters` list:
  `src/x.ts: findListed parameters baseUrl: new BadRequestException({ baseUrl })`. Such a
  construction had the line form `<path>:<line>: <construction>`; an exception that named it by
  that line form must name it by the scope form now. A read of a local variable, of a defaulted,
  reassigned, destructured or redeclared parameter or of `arguments` keeps the line form.
- `nestjs/wrappers` option `reporter-adapters`: an entry also matches a class that implements the
  named export, an interface port, not only one that extends it. Its field `class` is renamed
  `port`, with no alias: an entry with `class` is an options error until it says `port`.

### Features

- The presets `nestjs/recommended` and `nestjs/adoption`: 25 of the 37 rules, at `error` and at
  `warning`. The twelve they leave out take something only the project can give, such as an option
  without a default or its own inventory; the plugins guide lists them with the reason.

### Bug Fixes

- `nestjs/barrel-exports` no longer reports the entry point NestJS starts from: unset,
  `private-entrypoints` approves the source root's file named by `entrypoint-suffix`,
  `<layout.source-root>/main.ts` by default (`src/main.ts`), where it approved none and every
  service's `src/main.ts` was a `#runtime-entrypoint` error. A list replaces the default, and `[]`
  approves none. The help names `private-entrypoints` as an option of the rule's `[rules]` entry.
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

## [0.2.1](https://github.com/ElsiKora/Gate/compare/plugin-nestjs-v0.2.0...plugin-nestjs-v0.2.1) (2026-11-20)

Built for the plugin interface `gate:plugin@0.2.0`; it loads in a 0.2.0 or 0.2.1 core.

### Performance

- A walk below a folder reads the paths below it, from the source's sorted range, instead of
  filtering every tracked path: a rule that walks per folder, such as `nestjs/barrel-exports` over
  each source folder, no longer reads every path once per folder. The paths walked and their order
  are the same. ([d688aee](https://github.com/ElsiKora/Gate/commit/d688aeec796cfb8f4703300ca56f8e0fcfe41cd1))

# [0.2.0](https://github.com/ElsiKora/Gate/compare/plugin-nestjs-v0.1.0...plugin-nestjs-v0.2.0) (2026-11-19)

Built for the plugin interface `gate:plugin@0.2.0`; it loads only in a 0.2.0 core.

### Changed

- Every rule whose message names a line, a path or an option value gives each such finding a
  stable key: the field (`Class.member`), the class, the symbol, the import specifier, the module,
  the registry row or the service, with the check after `#` where one subject can fail several;
  never a line or column. A finding's fingerprint no longer follows its message, so an edit above
  it, a reworded message or the option file's path no longer makes a baseline entry stale. The
  fingerprints of these findings change once, with this release; `gate baseline prune` re-keys
  their baseline entries when the repository upgrades. ([c688b5d](https://github.com/ElsiKora/Gate/commit/c688b5df1c1e379e4189f0b65accef02a1d3e883))
- A wrong option, a file the options name that is not tracked, an option that names a file the
  rule parses (`startup-file`, `registry`, `operation-enum-path`) without a JavaScript or
  TypeScript extension, or a `[languages.typescript] tsconfig` that names an untracked file, ends
  the run as a configuration error (exit 2, `configuration error`), not as an environment error. A
  tracked source or generated file that does not parse (a `package-exports-file` included) stays an
  environment error: its fix is in the tree. ([d20eefa](https://github.com/ElsiKora/Gate/commit/d20eefaeca6e7a0abc1ae2b021c3b8cf2101b818))
- The rules of one call share the reads of the project's files, one parse of each TypeScript file
  and one resolution of each import, through the plugin's call state: a call reads and parses each
  file once, not once per rule that needs it. The findings are the same. ([fc44cf1](https://github.com/ElsiKora/Gate/commit/fc44cf148a31ef107e231e515553fea6cb2e59cd))

# 0.1.0

- The plugin crate: the `[plugins.nestjs] options` layout block, whose schema the plugin declares so
  the core checks it when the plugin loads, the source walks and syntax helpers the rules share, and
  the two rule lists.
- The structure rules: `adapter-boundary`, `advisory-lock-boundary`, `advisory-lock-manifest`,
  `asset-storage`, `automator-metadata`, `barrel-exports`, `constant-files`, `controller-owners`,
  `declaration-files`, `dto-decorators`, `enum-values`, `error-logging`, `field-inventory`,
  `import-direction`, `notification-egress`, `package-pins`, `raw-config-access`, `runtime-factory`
  and `string-enums`.
- The semantic rules: `api-readiness`, `custom-routes`, `entity-descriptions`, `entity-table-name`,
  `eslint-directives`, `import-aliases`, `kind-layout`, `migrations`, `module-names`,
  `module-registry`, `native-functions`, `native-repository`, `owner-boundaries`, `owner-roots`,
  `prefix-nesting`, `repeated-segment`, `typeorm-relation` and `wrappers`.
