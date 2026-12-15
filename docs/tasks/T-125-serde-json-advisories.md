# T-125: `serde_json` 1.0.157 against three advisories, version 0.3.7, and the plugins it rebuilds

| Field | Value |
| --- | --- |
| Status | planned |
| Release | v0.3.7, and a patch release of each plugin whose bytes the move changes |
| Writer | a writer session on `task/T-125-serde-json-advisories` |
| Reviewer | an independent review session (the dependency move), then the lead (versions and changelogs) |
| Depends on | `main` at `b26b1d7d` or later |
| Touches | the workspace `Cargo.toml` pin and `Cargo.lock`, the workspace version, the version of each rebuilt plugin, `CHANGELOG.md` and the changelog of each rebuilt plugin, every place `scripts/release-check.sh` checks, `docs/plan.md`, this task file |

## Goal

The workspace pins `serde_json = "=1.0.154"`. Three RustSec advisories, published 2026-12-06, affect
that version:

| Advisory | Title | Patched |
| --- | --- | --- |
| RUSTSEC-2026-0649 | Deserializing `RawValue` from `Map` skips JSON validation | `>= 1.0.157` |
| RUSTSEC-2026-0650 | Parsing `Value` from untrusted input can overflow the stack | `>= 1.0.157` |
| RUSTSEC-2026-0659 | Deserialization of `bool` in a map key can produce a non-UTF-8 error message | `>= 1.0.156` |

So:

- `cargo deny check` fails on `main` once the local advisory database has them (`deny.toml` ignores
  no advisory), so no lane round passes. No CI workflow of this repository runs `cargo deny`, so CI
  stays green and does not show it.
- The plugins parse repository files with `serde_json`, which is untrusted input, so the stack
  overflow reaches a released plugin.
- A consumer's own plugin that builds on `gate-sdk`, `gate-typescript` and `gate-test` from a Gate
  tag cannot move its lock entry while that tag's workspace holds `=1.0.154`.

The fix is to pin `=1.0.157`, release the core as `0.3.7`, and give a patch release to every
plugin whose wasm bytes the move changes. The plugin interface stays `gate:plugin@0.3.0`. No rule
changes behaviour.

## Scope

1. On a branch `task/T-125-serde-json-advisories` from `main`:
   - set `serde_json = { version = "=1.0.157", features = ["preserve_order"] }` in the workspace
     `Cargo.toml`;
   - update `Cargo.lock` with `cargo update -p serde_json --precise 1.0.157`, one lane job;
   - keep every other pin as it is. If the move needs another crate to move (`deny`'s
     `multiple-versions = "deny"`, or a minimum version of `indexmap`, `itoa`, `memchr`, `ryu` or
     `serde`), move only what cargo requires. List each move with its reason in this file.
   - Commit this alone first: `fix(deps): serde_json 1.0.157, out of RUSTSEC-2026-0649, -0650 and
     -0659`.
2. Prove what the move changes.
   - Run `cargo deny --offline --locked check advisories` on `main`, then on the branch, one lane
     job each. Record both exit codes. The first is expected to fail naming the three advisories,
     and the second to pass.
   - Read the `serde_json` changelog or diff from 1.0.154 to 1.0.157 on its public repository. Say
     in this file whether anything Gate relies on changes: `preserve_order` key order, number
     formatting, error text that a test or a finding quotes, or a recursion limit that a test hits.
   - Build the 13 `wasm32-wasip2` components at `main` and at the dependency commit, one lane job
     each (`scripts/build-component.sh <package> wasm32-wasip2`). Compare each sha256 in a table.
     A plugin whose bytes change takes a patch release. A plugin whose bytes stay the same keeps
     its version.
3. The versions.
   - Set the workspace version to `0.3.7`, and run `cargo update --workspace --offline`.
   - Each rebuilt plugin moves one patch version up from what its `Cargo.toml` declares now.
   - Every other plugin keeps its version.
4. The changelogs.
   - `CHANGELOG.md` gets a `## [0.3.7]` section, and each rebuilt plugin's changelog a section for
     its new version.
   - Each section has one `Security` entry. It names the three advisories, says the pin moved from
     1.0.154 to 1.0.157, and says that no rule changes behaviour. Link the dependency commit.
   - The core section also tells consumers who build their own plugin on `gate-sdk`,
     `gate-typescript` or `gate-test` to move those to tag `v0.3.7` and their own `serde_json` pin
     to 1.0.157 or later.
   - Leave each date as "(unreleased)"; the lead dates it on merge.
5. Every place that names the current core says `0.3.7`, and every pin of a rebuilt plugin names
   its new version.
   - Check with `scripts/release-check.sh 0.3.7`, passing `--keep` for each plugin that keeps its
     version.
   - The root `gate.toml` moves after the release, in a task of its own.
6. No other change.

## Done when

- `cargo deny --offline --locked check` exits 0 on the tip, and the advisory check on `main` is
  recorded failing on the three advisories.
- `scripts/release-check.sh 0.3.7 --keep <each kept plugin>` exits 0.
- `scripts/changelog-section.sh` prints each new section.
- One lane round on the pushed tip exits 0 for each of:
  - fmt, clippy, test, deny and the release build;
  - the 13 `wasm32-wasip2` components.
- Run tests with `-j 4` and `-- --test-threads=4`; the machine is shared.
- Each exit code is read from cargo's own status, on the line right after the cargo call, never
  from a wrapper's last line.
- The sha256 table and the list of rebuilt plugins are in this file.
- No tag is pushed. The lead tags.

## Resume point

2026-12-13: planned by the lead. Next: the writer starts at scope step 1.
