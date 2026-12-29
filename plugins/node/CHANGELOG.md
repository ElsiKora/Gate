# Changelog

All notable changes to the `node` plugin are recorded here. The plugin follows semantic versioning;
a rule id, aspect, option or finding message that changes is a breaking change.

## [0.3.2](https://github.com/ElsiKora/Gate/compare/plugin-node-v0.3.1...plugin-node-v0.3.2) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.8.

### Features

- `node/peer-versions`: every package a tracked `package-lock.json`, `npm-shrinkwrap.json`
  (`lockfileVersion` 2 and 3) or `pnpm-lock.yaml` (6 and 9) installs has its peers, in the versions
  it asks for, as npm reads a range, whatever `.npmrc` or the install flags say. A lockfile it does
  not read, or one without its packages, is a finding, not silence. In no preset: a project turns it
  on in `[rules]`, so no project that extends `node/recommended` or `node/adoption` gets a new finding. ([900eb5c](https://github.com/ElsiKora/Gate/commit/900eb5c8880b59d2197006642fcbb79b92f51dbd))

A root `gate.toml` with `"node/*"` turns this rule on too and can get new findings; set
`"node/peer-versions" = "off"` there to keep it out.

## [0.3.1](https://github.com/ElsiKora/Gate/compare/plugin-node-v0.3.0...plugin-node-v0.3.1) (2026-12-15)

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

### Added

- The `node` plugin: one Node toolchain for every project of a kind (`service`, `frontend`,
  `infrastructure`, `library`, `monorepo-root`, the plugin option `kind`). It does not replace
  ESLint or Prettier; it makes their configuration and the scripts that run them the same in every
  repository, so `gate run` runs them as steps of one check. Nine rules:
  `node/package-manager` (pnpm, pinned exactly, one lockfile and workspace per install root),
  `node/node-version` (one exact version per install root in its `.nvmrc`, which every
  `engines.node` below it admits),
  `node/dependency-versions` (exact versions, through the workspace catalog where there is one),
  `node/formatter` (one `.prettierrc.json` with the standard values, and no `.editorconfig` that
  changes what Prettier writes), `node/linter` (one flat
  `eslint.config.mjs` on the shared configuration, imported by every member), `node/package`
  (the manifest fields of the kind), `node/scripts` (the standard script names; a bare name
  checks, `<name>:fix` writes), `node/tsconfig` (every configuration of a project extends its
  install root's base, turns no strict flag off, and resolves modules the kind's way) and
  `node/tsconfig-base` (each install root's base carries every strict flag, checked once per
  install whether or not a project owns it). Two presets: `node/recommended` (all nine at error)
  and `node/adoption` (all nine at warning).
