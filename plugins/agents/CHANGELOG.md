# Changelog of the agents plugin

The plugin is versioned on its own; its source is `ElsiKora/Gate:agents@<version>`.

## [0.3.2](https://github.com/ElsiKora/Gate/compare/plugin-agents-v0.3.1...plugin-agents-v0.3.2) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.10.

An update can bring a new finding: `agents/rule-registry` reports an `Enforcement:` line that follows no rule
heading where it did not see the line before.

### Bug Fixes

- `agents/rule-registry` sees a stray `Enforcement:` line below a line that only looks like a code fence.
  It now reads fences with a Markdown parser, as GitHub does. The scanner it had took such a line for a fence
  that never closes: a line that starts with an inline span of three backticks, the closing line of a fence that
  opens on a list marker's line, and a marker in an indented code block or in the front matter. A fence left
  open in a list item hid the rest of the file too, although it ends with the item. ([d9338ca](https://github.com/ElsiKora/Gate/commit/d9338ca5517e694a9222c2c949104230fabe2858))

Put a reported line below its heading, or remove it. A line right below an HTML tag such as `<details>` is read too,
since a fence there needs a blank line before it.

Some lines are no longer reported, because they stand in a fence for Markdown: a line below a fence that opens in a
list item and closes with an unindented marker, and a line below an example right below an HTML tag that has a blank
line in it. The HTML ends at that blank line, and the marker that was to close the example opens a fence. So is a line below a
fence whose closing marker is indented by four or more outside of a list: that marker closes nothing.

## [0.3.1](https://github.com/ElsiKora/Gate/compare/plugin-agents-v0.3.0...plugin-agents-v0.3.1) (2026-12-15)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.7.
No rule id, aspect, option or finding message changes, and no rule changes behaviour.

### Security

- **deps:** `serde_json` moves from 1.0.154 to 1.0.157, out of RUSTSEC-2026-0649 (deserializing
  `RawValue` from a `Map` skips JSON validation), RUSTSEC-2026-0650 (parsing a `Value` from
  untrusted input can overflow the stack) and RUSTSEC-2026-0659 (deserializing a `bool` map key can
  produce a non-UTF-8 error message). None of the three reaches a rule: RUSTSEC-2026-0649 and
  RUSTSEC-2026-0650 need `serde_json`'s `raw_value` feature, which no crate of Gate enables, and
  RUSTSEC-2026-0659 needs a map with `bool` keys, which no rule reads. ([66ca3fc](https://github.com/ElsiKora/Gate/commit/66ca3fc0ea9ec37a63398f8699704ee7e479afb1))

# [0.3.0](https://github.com/ElsiKora/Gate/compare/plugin-agents-v0.2.0...plugin-agents-v0.3.0) (2026-11-21)

Built for the plugin interface `gate:plugin@0.3.0`; it loads only in a 0.3.0 core.

### Breaking Changes

- `agents/no-claude-md` is a repository-scope rule: it runs once, sees every tracked path, and
  reports every `CLAUDE.md` in any case, a root one included when the workspace lists only nested
  projects. Set it in the root `gate.toml`'s `[rules]`; a project's file may no longer set it.
  Delete any `CLAUDE.md` that only imports `AGENTS.md`, and move the instructions of any other into
  `AGENTS.md` or a rule file.
- An enabled rule fails when its input is missing, instead of reporting nothing: the rules that
  read the rule files (`agents/rule-registry`, `agents/rule-ids`, `agents/rule-file-size`,
  `agents/rule-enforcement`, `agents/rule-owner`, `agents/rule-references`) report an empty
  `<root>/rules` as their aspect `input`, and `agents/instruction-references` reports a missing
  `entry` the same way. Add the agent documents, or set `levels = { input = "off" }` with a
  decision.
- The `agents-block` generator reports a `<root>/rules` with no rule file as
  `gate/sync#agents/agents-block` in `gate sync` and `gate sync --check`; before, it wrote nothing
  and said nothing. An `entry` that is not tracked is seeded (see Features). A project that does not
  want the block removes the generator from `[generate]`.

### Features

- The presets `agents/recommended`, all nine rules at `error`, and `agents/adoption`, the same at
  `warning`.
- `agents/agents-block` seeds the entry (`AGENTS.md`) when it is not tracked: a title, one line, and
  the managed block filled from the rule files. `gate sync` writes the seed only where nothing
  exists. With nothing tracked under `root`, it also seeds `<root>/context-map.md`, the agents'
  reading map, so a delegated `agents/` entry of the docs book exists. An empty `<root>/rules` stays
  a finding of `gate/sync#agents/agents-block`; rule files are not seeded.

# [0.2.0](https://github.com/ElsiKora/Gate/compare/plugin-agents-v0.1.0...plugin-agents-v0.2.0) (2026-11-19)

Built for the plugin interface `gate:plugin@0.2.0`; it loads only in a 0.2.0 core.

### Changed

- `agents/rule-ids`, `rule-registry`, `skills`, `instruction-references`, `rule-enforcement`,
  `adapters` and `rule-file-size` give each finding whose message names a line, a path or an
  option value a stable key (what it is about, never a line or column), so an edit above a finding
  or a reworded message keeps its fingerprint. These findings' fingerprints change once, with this
  release; `gate baseline prune` re-keys their baseline entries when the repository upgrades. ([c688b5d](https://github.com/ElsiKora/Gate/commit/c688b5df1c1e379e4189f0b65accef02a1d3e883))
- A wrong option ends the run as a configuration error (exit 2, `configuration error`), not as
  an environment error. A file the rule cannot read stays an environment error. ([eaa4f37](https://github.com/ElsiKora/Gate/commit/eaa4f3770f96227855b6a1b7c438d966d9dbf24a))

# 0.1.0

- `agents/rule-registry`, `agents/rule-ids`, `agents/rule-enforcement`, `agents/rule-references`:
  the rule-file format, its ids, enforcement claims and references.
- `agents/instruction-references`: backticked paths and commands in the agent instructions exist;
  in a project, a path cited from the repository root resolves among the granted paths.
- `agents/skills`: skills follow the Agent Skills specification.
- `agents/rule-file-size`, `agents/rule-owner`, `agents/no-claude-md`.
- Generators `agents/adapters` (Claude Code adapters and skill copies) and `agents/agents-block`
  (the rule-file table of `AGENTS.md`).
