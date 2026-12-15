# Changelog of the docs plugin

The plugin is versioned on its own; its source is `ElsiKora/Gate:docs@<version>`.

## [0.3.1](https://github.com/ElsiKora/Gate/compare/plugin-docs-v0.3.0...plugin-docs-v0.3.1) (2026-12-15)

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

- The plugin: one documentation layout for every project, a standard per kind (`service`,
  `frontend`, `infrastructure`, `library`, `monorepo-root`), set by `kind` in the
  `[plugins.docs]` options. The standards differ only where a kind's nature demands it, each
  difference with its reason: a monorepo root has no `modules/` and no `ledger/`, and a library
  requires `releases/`.
- `docs/layout` (rule): the required entries, unknown and reserved names, declared extensions
  (`extra`), the delegated entries a project lists (`delegated`), the indexes of optional and
  declared entries, the index's entry table and its order, each index's required sections, and
  seeded pages not yet filled.
- `docs/layout` (generator): seeds the required index pages of the kind, the index linking the
  delegated entries listed; `gate sync` writes a seed only where nothing exists.
- The presets `docs/recommended` (every rule at error) and `docs/adoption` (every rule at
  warning).
