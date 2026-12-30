# Changelog of the repository plugin

The plugin is versioned on its own; its source is `ElsiKora/Gate:repository@<version>`.

## [0.3.2](https://github.com/ElsiKora/Gate/compare/plugin-repository-v0.3.1...plugin-repository-v0.3.2) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.10.

### Features

- `repository/folder-words`, a new rule: the name of a brand, a tenant or a customer stands only in its own folder.
  The words are the names of the folders that `folders` matches, and they are looked for in the text and the names
  of all other files under `roots`. The rule is in no preset and says nothing without options, so no repository
  sees a change from the update. ([74ef229](https://github.com/ElsiKora/Gate/commit/74ef229e965c78ff51b3440a89fa7cb2c3ceb11c))
- `repository/sibling-folders`, a new rule: folders side by side, such as brands or locales, hold the same files, the
  same custom properties in a stylesheet and the same keys in a JSON file. Each thing that differs is one finding, and
  `required` lists what each folder must have, also when it is the only one. The rule is in no preset and says
  nothing without options. ([74ef229](https://github.com/ElsiKora/Gate/commit/74ef229e965c78ff51b3440a89fa7cb2c3ceb11c))

## [0.3.1](https://github.com/ElsiKora/Gate/compare/plugin-repository-v0.3.0...plugin-repository-v0.3.1) (2026-12-15)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.7.
No rule id, aspect, option or finding message changes, and no rule changes behaviour.

### Security

- **deps:** `serde_json` moves from 1.0.154 to 1.0.157, out of RUSTSEC-2026-0649 (deserializing
  `RawValue` from a `Map` skips JSON validation), RUSTSEC-2026-0650 (parsing a `Value` from
  untrusted input can overflow the stack) and RUSTSEC-2026-0659 (deserializing a `bool` map key can
  produce a non-UTF-8 error message). None of the three reaches a rule: RUSTSEC-2026-0649 and
  RUSTSEC-2026-0650 need `serde_json`'s `raw_value` feature, which no crate of Gate enables, and
  RUSTSEC-2026-0659 needs a map with `bool` keys, which no rule reads. ([66ca3fc](https://github.com/ElsiKora/Gate/commit/66ca3fc0ea9ec37a63398f8699704ee7e479afb1))

# 0.3.0 (2026-11-21)

Built for the plugin interface `gate:plugin@0.3.0`; it loads only in a 0.3.0 core.

### Features

- `repository/tracked-secrets`: no environment file other than an example, no key or credential
  file, no private key block, no token of a published shape and no literal `.npmrc` credential is
  tracked; a finding names the path, the line and the kind, never the value.
- `repository/large-files`: a tracked file over 1 MiB is `large` and over 5 MiB `huge`, unless the
  project declares it in `extra` with its job; the rule reads sizes only.
- Presets `repository/recommended` (both rules at `error`, `large-files#large` at `warning`) and
  `repository/adoption` (both at `warning`).
