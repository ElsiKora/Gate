# Changelog of the cdk plugin

The plugin is versioned on its own; its source is `ElsiKora/Gate:cdk@<version>`. A rule id, aspect,
option or finding message that changes is a breaking change.

## [0.3.3](https://github.com/ElsiKora/Gate/compare/plugin-cdk-v0.3.2...plugin-cdk-v0.3.3) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.10.

In a project whose alias stands only in a tsconfig that the configured one references,
the rules that follow an import to its file did not follow the alias. An update can bring:

- **New findings**, and findings that go: `cdk/stack-names#id`, for one, reported an id whose naming function is imported
  by such an alias. A baseline entry or an exception for a finding
  that goes is then reported as matching nothing: run `bin/gate baseline prune`, and remove the exception.

In every project whose tsconfig has `references`, also one with the alias in the tsconfig itself, an update can also bring:

- **A finding about a base** that a referenced tsconfig `extends` and that the plugin cannot read, as for the
  configured tsconfig. Grant it with `reads`, as the help says.
- **An error that stops the run** when a referenced tsconfig is not valid JSON. It names the file, once an import asks for it.

A project whose tsconfig has no `references` gets the same findings as before from this. The [guide](../../docs/guide/configuration.md#languages) says which
tsconfig answers for which file.

**In any project** a rule can report a use it missed when a file takes a name from `await import("x", { with: … })` or
`await (import("x"))`; see Bug Fixes.

No rule id, aspect, option or finding message changes.

### Bug Fixes

- The module resolver follows the `references` of the tsconfig, for an import that the tsconfig itself leaves open. ([6318afb](https://github.com/ElsiKora/Gate/commit/6318afb2c37f2c5768bb40d527a99dee9958a518))
- A construct or a function taken from `await import("aws-cdk-lib", { with: … })` or `await (import("aws-cdk-lib"))` is
  known for what it is, as one from `await import("aws-cdk-lib")` is; the same holds for the other packages the rules
  follow. So every rule that asks which construct a name is can report a use it missed, and can accept one it did not
  know. A name taken from `await import.source("…")` is not followed any more: that is the module's source, not its
  exports. ([69376c6](https://github.com/ElsiKora/Gate/commit/69376c6621d8ef8b987f37abce957c264c40e91e))

## [0.3.2](https://github.com/ElsiKora/Gate/compare/plugin-cdk-v0.3.1...plugin-cdk-v0.3.2) (2026-12-15)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.7.
No rule id, aspect, option or finding message changes, and no rule changes behaviour.

It is also the first release built on the TypeScript language library as T-114 reshaped it
([f1540f5](https://github.com/ElsiKora/Gate/commit/f1540f597acd508322e43c8aba9aa66ada38299d)):
the plugin's code and tests are as in 0.3.1, and its tests pass.

### Security

- **deps:** `serde_json` moves from 1.0.154 to 1.0.157, out of RUSTSEC-2026-0649 (deserializing
  `RawValue` from a `Map` skips JSON validation), RUSTSEC-2026-0650 (parsing a `Value` from
  untrusted input can overflow the stack) and RUSTSEC-2026-0659 (deserializing a `bool` map key can
  produce a non-UTF-8 error message). None of the three reaches a rule: RUSTSEC-2026-0649 and
  RUSTSEC-2026-0650 need `serde_json`'s `raw_value` feature, which no crate of Gate enables, and
  RUSTSEC-2026-0659 needs a map with `bool` keys, which no rule reads. ([66ca3fc](https://github.com/ElsiKora/Gate/commit/66ca3fc0ea9ec37a63398f8699704ee7e479afb1))

## [0.3.1](https://github.com/ElsiKora/Gate/compare/plugin-cdk-v0.3.0...plugin-cdk-v0.3.1) (2026-11-23)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in a 0.3.0, 0.3.1 or 0.3.2 core. The
findings are the same as 0.3.0's; only the time changes.

### Performance

- The TypeScript call state the rules share keeps a parsed file's bytes, so a rule that reads a
  parsed file's bytes gets them from memory instead of a second host read, and a parsed file builds
  its line index when a line is first asked for, so a file that reports nothing and has no syntax
  error never builds it. ([5f34882](https://github.com/ElsiKora/Gate/commit/5f348825ab0d8f9b0db44381f7725a606ec7346a), [80518fe](https://github.com/ElsiKora/Gate/commit/80518fe35472aa6a90cbdf8da5a190b5de16cfa2), [a15a318](https://github.com/ElsiKora/Gate/commit/a15a3180e86866a2bb59ecb7d673d32f442f64c7))

# 0.3.0 (2026-11-21)

Built for the plugin interface `gate:plugin@0.3.0`; it loads only in a 0.3.0 core.

### Added

- The `cdk` plugin: one standard for every AWS CDK app written in TypeScript, checked without running
  the app. Fifteen rules: `layout`, `file-names`, `declarations`, `barrels`, `app`, `environment`,
  `stack-names`, `construct-ids`, `physical-names`, `properties`, `tags`, `removal-policy`, `nag`,
  `container-health` and `tests`; the options `extra`, `extra-tags`, `regions` and `nag-packs`, each
  extension with its job and the reserved names refused; the presets `recommended` and `adoption`,
  both with every rule.
- `cdk/nag` wants cdk-nag 3 in `package.json` and each declared pack registered as a validation
  plugin of the App, `Validations.of(app).addPlugins(new AwsSolutionsChecks(app, { verbose: true }))`;
  it reports a pack registered on anything but the App, an acknowledgment without a reason, and the
  cdk-nag 2 form.
- `cdk/container-health` wants a `healthCheck` on every ECS container definition, following props
  through same-file constants and helpers.
- `cdk/removal-policy` allows `DESTROY` only as one branch of a choice whose other branch keeps the
  data, and `autoDeleteObjects: true` exactly beside such a `DESTROY`.
- `cdk/declarations` reads the code of the whole app (`bin/`, `lib/`, `test/`, `scripts/`) and
  `cdk/barrels` the folders of `lib/`: they take over the checks of the CDK barrels and declaration
  files from the `nestjs` plugin, whose `layout.cdk-root` option is removed in the same release.
