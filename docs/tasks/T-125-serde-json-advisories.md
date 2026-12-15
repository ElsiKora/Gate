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

## Dependency move

Commit `66ca3fc0`, `fix(deps): serde_json 1.0.157, out of RUSTSEC-2026-0649, -0650 and -0659`.

- `cargo update -p serde_json --precise 1.0.157` (one lane job, 2026-12-15T19:17:20+00:00, exit 0)
  printed `Updating serde_json v1.0.154 -> v1.0.157` and nothing else. `Cargo.lock` changes only the
  `serde_json` entry's version and checksum.
- No other crate moves. Every dependency minimum of 1.0.157 is already met by the lock:

  | Dependency of `serde_json` 1.0.157 | Requires | Locked |
  | --- | --- | --- |
  | `foldhash` | `0.2` | unchanged |
  | `indexmap` | `2.2.3` | `2.14.2` |
  | `itoa` | `1.0` | `1.0.18` |
  | `memchr` | `2` | `2.8.3` |
  | `serde_core` | `1.0.220` | `1.0.229` |
  | `zmij` | `1.0` | `1.0.23` |

  The only change in its manifest's dependencies from 1.0.154 is the dev-dependency `trybuild`.

## Advisories

`cargo deny --offline --locked check advisories`, one lane job each, against the local advisory
database (it holds the serde_json advisories and, since 2026-12-07, the wasmtime ones below).

- `main` at `4c4dc908` (2026-12-15T19:17:44+00:00): exit 1, `advisories FAILED`. It names 18
  advisories:
  - the three `serde_json` 1.0.154 advisories of the goal: RUSTSEC-2026-0649, -0650 and -0659;
  - 15 against `wasmtime` 50.0.3, each patched in 50.0.4: RUSTSEC-2026-0633 to RUSTSEC-2026-0648,
    except -0645, which affects only 51.0.0.
- The branch at `66ca3fc0`: see below.

So the dependency move alone does not make `cargo deny check` pass on the tip: the `wasmtime`
advisories remain. Moving `wasmtime` is outside this task's scope ("keep every other pin as it
is"), so the writer has asked the lead.

## What changes in `serde_json` from 1.0.154 to 1.0.157

Read from the published sources of both versions (`diff -ru` of the two crates as cargo
unpacks them).

- **The advisories do not reach Gate's build.** No crate in the graph enables `raw_value` or
  `arbitrary_precision` (`cargo tree --offline --locked -i serde_json -e features --target all`
  lists `default`, `std`, `alloc`, `indexmap`, `preserve_order` and `float_roundtrip`).
  - RUSTSEC-2026-0649 and -0650 go through `RawValue`, which only exists with `raw_value`.
  - RUSTSEC-2026-0659 needs a map with `bool` keys deserialized from text. No such map is in the
    repository (`git grep -nE 'Map<bool|<bool,' -- '*.rs'` finds only `Result<bool, _>`).

  The move is still needed: `cargo deny` fails without it, and a consumer's lock cannot leave
  1.0.154 while a Gate tag pins it.
- **`preserve_order` key order**: unchanged. The map and `indexmap` code is not touched.
- **Number formatting**: unchanged. The serializer is not touched. The one change in
  `number.rs` is under `arbitrary_precision`.
- **Error text**: no existing message changes. Two new error codes exist only under
  `raw_value`. The two texts the tests quote, in `plugins/ledger/tests/rules/manifest.rs` and
  `plugins/nestjs/tests/advisory_lock_manifest.rs`, start with "EOF while parsing", which stays
  the same.
- **Recursion limit**: unchanged at 128.
- **Code that does change and that Gate compiles**:
  - `ignore_value` (skipping an unknown field) loses a branch that popped the scratch stack when
    no frame was open.
  - Deserializing a `bool` map key peeks before it consumes.
  - `Display` for `Value` buffers its writes in 128 bytes before passing them on; the text it
    produces is the same.
  - A `#[doc(hidden)]` module named after the patch version is generated by `build.rs`.

## Resume point

2026-12-15T19:20:00+00:00: dependency commit `66ca3fc0` pushed. The advisory check on `main` is
recorded. The 13 components at `main` and at `66ca3fc0` are building in the lane. Waiting on the
lead about the `wasmtime` advisories. Next: the sha256 table, then scope step 3.
