# Changelog of the markdown plugin

The plugin is versioned on its own; its source is `ElsiKora/Gate:markdown@<version>`.

## [0.3.2](https://github.com/ElsiKora/Gate/compare/plugin-markdown-v0.3.1...plugin-markdown-v0.3.2) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.10.

An update can bring a new finding of `markdown/required-sections`, see the end of this section.

### Bug Fixes

- `markdown/required-sections` no longer misses the sections below a line that only looks like a code fence.
  It now reads fences with a Markdown parser, as GitHub does. The scanner it had took such a line for a fence
  that never closes: a line that starts with an inline span of three backticks, the closing line of a fence that
  opens on a list marker's line, and a fence left open in a list item, although it ends with the item. A closing marker
  indented with its list item was not seen. ([d9338ca](https://github.com/ElsiKora/Gate/commit/d9338ca5517e694a9222c2c949104230fabe2858))

A page can also get a new finding: when its section stands below a fence that opens in a list item and closes with
an unindented marker, which opens a fence of its own in Markdown, or below a comment that starts in a line of text and
holds a fence. So can a page with an example right below an HTML tag such as `<details>`, where a fence needs a blank
line before it. The example is raw HTML: a heading in it counts now, and when it has a blank line, the HTML ends there
and its closing marker opens a fence that hides the sections below.

## [0.3.1](https://github.com/ElsiKora/Gate/compare/plugin-markdown-v0.3.0...plugin-markdown-v0.3.1) (2026-12-15)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.7.
No rule id, aspect, option or finding message changes, and no rule changes behaviour.

### Security

- **deps:** `serde_json` moves from 1.0.154 to 1.0.157, out of RUSTSEC-2026-0649 (deserializing
  `RawValue` from a `Map` skips JSON validation), RUSTSEC-2026-0650 (parsing a `Value` from
  untrusted input can overflow the stack) and RUSTSEC-2026-0659 (deserializing a `bool` map key can
  produce a non-UTF-8 error message). None of the three reaches a rule: RUSTSEC-2026-0649 and
  RUSTSEC-2026-0650 need `serde_json`'s `raw_value` feature, which no crate of Gate enables, and
  RUSTSEC-2026-0659 needs a map with `bool` keys, which no rule reads. ([66ca3fc](https://github.com/ElsiKora/Gate/commit/66ca3fc0ea9ec37a63398f8699704ee7e479afb1))

# [0.3.0](https://github.com/ElsiKora/Gate/compare/plugin-markdown-v0.2.0...plugin-markdown-v0.3.0) (2026-11-21)

Built for the plugin interface `gate:plugin@0.3.0`; it loads only in a 0.3.0 core.

### Changed

- Rebuilt for the plugin interface `gate:plugin@0.3.0`. Its rules, their options and their findings
  are unchanged; pin `markdown@0.3.0` with the 0.3.0 core.

### Features

- The presets `markdown/recommended` and `markdown/adoption`: `frontmatter` and `local-links`, at
  `error` and at `warning`. They leave out `required-sections`, whose `sections` only the project
  knows.

# [0.2.0](https://github.com/ElsiKora/Gate/compare/plugin-markdown-v0.1.0...plugin-markdown-v0.2.0) (2026-11-19)

Built for the plugin interface `gate:plugin@0.2.0`; it loads only in a 0.2.0 core.

### Changed

- `markdown/frontmatter`, `local-links` and `required-sections` give each finding whose message
  names a line, a path or an option value a stable key (what it is about, never a line or column),
  so an edit above a finding or a reworded message keeps its fingerprint. These findings'
  fingerprints change once, with this release; `gate baseline prune` re-keys their baseline
  entries when the repository upgrades. ([c688b5d](https://github.com/ElsiKora/Gate/commit/c688b5df1c1e379e4189f0b65accef02a1d3e883))
- A wrong option ends the run as a configuration error (exit 2, `configuration error`), not as
  an environment error. A file the rule cannot read stays an environment error. ([eaa4f37](https://github.com/ElsiKora/Gate/commit/eaa4f3770f96227855b6a1b7c438d966d9dbf24a))

# 0.1.0

- `markdown/local-links`: local link, image and reference-definition destinations of documentation
  pages name a tracked file or directory.
- `markdown/frontmatter`: documentation pages open with front matter that holds each required key.
- `markdown/required-sections`: documentation pages have the level-two sections their path requires.
