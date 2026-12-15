# T-125: `serde_json` 1.0.157 against three advisories, version 0.3.7, and the plugins it rebuilds

| Field | Value |
| --- | --- |
| Status | in progress (writer) |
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
- The plugins parse repository files with `serde_json`. *Corrected by the writer:* none of the
  three advisories reaches Gate. RUSTSEC-2026-0649 and -0650 need `serde_json`'s `raw_value`
  feature, which no crate in the graph enables, and RUSTSEC-2026-0659 needs a map with `bool` keys,
  which the repository does not have (see "What changes in `serde_json`" below). The move is
  needed for `cargo deny` and for consumers who build on `gate-sdk`.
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
- The dependency commit `66ca3fc0` (2026-12-15T19:20:54+00:00): exit 1, `advisories FAILED`. The
  three `serde_json` advisories are gone; it names only the same 15 `wasmtime` 50.0.3 advisories.

So the `serde_json` move alone does not make `cargo deny check` pass on the tip: the `wasmtime`
advisories remain. The lead approved a second dependency commit.

## The `wasmtime` move

Commit `240a3a08`, `fix(deps): wasmtime 50.0.4, out of RUSTSEC-2026-0633 to -0648`, approved by the
lead on 2026-12-15.

- `wasmtime` and `wasmtime-wasi` move from `=50.0.3` to `=50.0.4` in the workspace `Cargo.toml`.
- `cargo update -p wasmtime -p wasmtime-wasi` (one lane job, 2026-12-15T19:27:09+00:00, exit 0)
  moved 30 crates, each one patch up, and nothing else. They are the crates of the `wasmtime` family
  that the two pins require at the same version. The list equals, line for line, a dry run made
  before the lead's approval (`cargo update -p wasmtime -p wasmtime-wasi --dry-run`, exit 0).

  | Crate | From | To |
  | --- | --- | --- |
  | `Updating` | cranelift-assembler-x64 | -> |
  | `Updating` | cranelift-assembler-x64-meta | -> |
  | `Updating` | cranelift-bforest | -> |
  | `Updating` | cranelift-bitset | -> |
  | `Updating` | cranelift-codegen | -> |
  | `Updating` | cranelift-codegen-meta | -> |
  | `Updating` | cranelift-codegen-shared | -> |
  | `Updating` | cranelift-control | -> |
  | `Updating` | cranelift-entity | -> |
  | `Updating` | cranelift-frontend | -> |
  | `Updating` | cranelift-isle | -> |
  | `Updating` | cranelift-native | -> |
  | `Updating` | cranelift-srcgen | -> |
  | `Updating` | pulley-interpreter | -> |
  | `Updating` | pulley-macros | -> |
  | `Updating` | wasmtime | -> |
  | `Updating` | wasmtime-environ | -> |
  | `Updating` | wasmtime-internal-cache | -> |
  | `Updating` | wasmtime-internal-component-macro | -> |
  | `Updating` | wasmtime-internal-component-util | -> |
  | `Updating` | wasmtime-internal-core | -> |
  | `Updating` | wasmtime-internal-cranelift | -> |
  | `Updating` | wasmtime-internal-fiber | -> |
  | `Updating` | wasmtime-internal-jit-debug | -> |
  | `Updating` | wasmtime-internal-jit-icache-coherence | -> |
  | `Updating` | wasmtime-internal-unwinder | -> |
  | `Updating` | wasmtime-internal-versioned-export-macros | -> |
  | `Updating` | wasmtime-internal-wit-bindgen | -> |
  | `Updating` | wasmtime-wasi | -> |
  | `Updating` | wasmtime-wasi-io | -> |

- `wasmtime` is a dependency of the core only (`gate-runtime`). No plugin depends on it, so no
  plugin's bytes change from it, and no plugin changelog names it.
- After this move, `cargo deny check advisories` names none of the 18 advisories.

## The yanked releases

Commit `049f6674`, `fix(deps): serde 1.0.230 and pin-project-lite 0.2.19, off yanked releases`,
approved by the lead on 2026-12-15.

After the `wasmtime` move, `cargo deny --offline --locked check advisories` still exited 1. The
failures were not advisories but `error[yanked]`, which `deny.toml` turns into errors with
`yanked = "deny"`. `main` has the same four crates. The earlier runs did not show them because the
local crates.io index cache was older; the online `cargo update` of the `wasmtime` move refreshed
it.

- The workspace `serde` pin moves from `=1.0.229` to `=1.0.230`.
- `cargo update -p serde -p pin-project-lite` (one lane job, 2026-12-15T19:29:39+00:00, exit 0)
  moved four crates and nothing else:

  | Crate | From | To | Reason |
  | --- | --- | --- | --- |
  | `serde` | 1.0.229 | 1.0.230 | 1.0.229 is yanked; `yanked = "deny"` |
  | `serde_core` | 1.0.229 | 1.0.230 | 1.0.229 is yanked; `yanked = "deny"`; follows `serde` |
  | `serde_derive` | 1.0.229 | 1.0.230 | 1.0.229 is yanked; `yanked = "deny"`; follows `serde` |
  | `pin-project-lite` | 0.2.17 | 0.2.19 | 0.2.14 to 0.2.18 are yanked; `yanked = "deny"` |

- The same job then ran `cargo deny --offline --locked check`: exit 0, with advisories, bans,
  licenses and sources all ok, and `ignore = []` unchanged.
- No plugin's own `Cargo.toml` names `serde`; each takes the workspace pin. So only the core
  changelog names this move.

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

## Plugin bytes

Every plugin built as released (`scripts/build-component.sh <package> wasm32-wasip2`, one cargo run
each, each exit code read from its own `$?`) on this machine (macOS host), `shasum -a 256` of each
wasm. `main` is `4c4dc908` (one lane job, 2026-12-15T19:17:45+00:00 to 19:20:34+00:00); the
dependency commit is `66ca3fc0` (one lane job, 19:20:55+00:00 to 19:22:20+00:00); the tip is `e6b858c8`, the
lane round below. All 39 builds exited 0.

| Plugin | `main` `4c4dc908` | dependency commit `66ca3fc0` | tip `e6b858c8` | Size in bytes, `main` to `66ca3fc0` |
| --- | --- | --- | --- | --- |
| agents | `981d4b0c4a728cd80af13998864524634b5899bd58936b441d45f9eab221e1ed` | `1f5536a8bebdee4336e32110787ce82f27562c6c27f8311f327568c595ae8edb` | `1388dbf509a686afd3d267e2114f1ac702a855feaeec7a12535571fa7dea93ae` | 2213094 to 2222495 |
| cdk | `63df71e452df45138b9e34c5865b2812ea21251d29e5df8441f1578a424d6f28` | `544f44b858af1f00d950f3be619fb499a9c17e316dcfa58a2467f840febe2135` | `4eb5eecb812ae0aff968e1dd39b72dadfa503f2e6f46fe1dcafe170dcfed800e` | 1994656 to 2004012 |
| ci | `70c073ccadcbca708e352bb29a43d417bd11b3d2cdf0a4321484cdea15266daf` | `d4c0d1ce6363dc2a207a23b91b3670366492df58ca86a15a86dd2dbdee91558b` | `65a9d90ec2901a59a7aa37026142e7a3b8d15cb570ddb69b3849a3e1d59fd4fb` | 1802692 to 1812029 |
| docker | `8c8121303d1c45a511666ca881c8333b01d2f98528b3dd6cac01cbd744e5387d` | `0976a86a32c0b61c7475e98ee76ef725bb4224144b1708d1e4a6834a091ec699` | `f563274b13204687bdb5507c0f887680d290cf792e9adcf71685c419cb3e51e0` | 553622 to 563023 |
| docs | `0fafab859781a7832fc2262f41ab455f5614cd3c34f13c98053ea8a337f78058` | `9e7fab08b976436c9938cbd11efd9d4fb608cd00313ae34fcdc8818c2b56a7fa` | `da2dbd41b258919d5a4c4a17217f50bb406268e0bd36feadf88b094607b0404a` | 639235 to 648636 |
| frontend | `33839111dcb615517f33ec5a8c734b138ee2e28ef73a2d15e57a78c4a9a77ee6` | `7c1597f9d74c684da1ea5f696f12df148d52b58405c6c296909fef48ba05dd62` | `8a9d0accbc3b9c0c74e65f278bb357b7226cd020249713daa1900542e4a5a1fb` | 3304403 to 3313759 |
| git | `cbd478915f4ac2fd4fb493ee17c5a8c11c0a96728121477cab346e76fa5bc69c` | `4a9b6f7f060710326cc27a75fb41addfcf082a2ca6a707d396779c15d774762b` | `f7b5b0e4211b4cbc8b2f851eca5ba52caf95f770f63f7a68b55b3e3f0ade9dab` | 2512881 to 2522290 |
| ledger | `61196f1691a1919af1b2dcf27c46c32ad96b324ed96d3caaeabec3262c6103e6` | `d63629c770ef0249294af4a01293b175349372c4d5671944a502ff8ed1bf10a8` | `9e0b43fc0d0fed69887ff6e468f4e6e5197ab3b343446256ae401df560045312` | 2229867 to 2239345 |
| markdown | `6bdbcc3e675181453edd054980f6015f430ace8a9b67edab779bcfd83ffe9348` | `cdcd1820d624d657195146913466970a64c564cb7dc0738006e6a7ff28b4df35` | `c124332ab6898ed7640a88d928aab3be7d850268066f63d7500a2dfeac37ef69` | 1789754 to 1799091 |
| nestjs | `83bb50560739fa96fd3c45c81bcca68d0e9428a7ac9f1074a24d382872d658f3` | `8f21e9dc2c50366b8ad17c2c92330a2701f649277fd5b427f11cb01bb4fe37d7` | `6730b85e56c6182a6b8a8e02ff04484ceac6602bf32f07cb0f6feb589426b446` | 7066885 to 7076305 |
| node | `135e30f2dfc5f2faae8a1eed7b8407aaf260c0b288e247a2a72edb2e1755f32f` | `6b87855b9c86cb5ac14cc97119e740869c121f517087eb5729ca7b730836ccfa` | `e7df5986bfd468ae44164e60b7e58402f06aa98570343114b84ee080b8b1d8dd` | 1470925 to 1480326 |
| repository | `3885ec2607a59cde0b6759d9f9df000cadf1ce0c38a995dc7b5888a255af1baa` | `a835bc9059aa20c257aa3a6a48af8231ba3743bbbe3882f7fc05640887f1c12a` | `d191bef71991f0ad94e5659d032e098f5886a30d482c5b2e9f607548fb7aabdb` | 1505410 to 1514824 |
| typescript | `b8f10224612c8fd900a054aa505141f9a35ea9d49c5ee32724b76140a270f43d` | `98328e3dedadcbf20604d6aaffbff736d99ea39cfd2857e8e479fb5f3f634181` | `9dac41859a492fe86753fc94df9b58c0cb7764287ba82e5843e197401624ee1c` | 2767986 to 2777406 |

- **`serde_json` 1.0.157 changes the bytes of all 13 plugins**, so every plugin is rebuilt and
  takes a patch release; none keeps its version. Each grows by 9,337 to 9,478 bytes.
- The `main` builds equal T-123's tip builds at `87eb41f2` for every plugin, so a build on this
  host repeats.
- Since its own last release tag, no plugin's code or tests changed
  (`git diff --stat plugin-<name>-v<version> HEAD -- plugins/<name>`), except:
  - `typescript`: `src/barrel_imports.rs`, the T-114 refactor kept unreleased since T-117;
  - rule pages of `ci`, `git` and `node` (documents only);
  - `node`'s `Cargo.toml`, where the version stopped following the workspace.

  `cdk`, `frontend` and `typescript` also take the TypeScript language library as T-114 reshaped
  it, which T-117 measured as a byte change they did not release. Their changelogs say so;
  `typescript`'s takes the line kept in T-117 word for word.

The tip's bytes differ from the dependency commit's for all 13 plugins: the tip also has the version
bump and `serde` 1.0.230.

## Rebuilt plugins and versions

| Plugin | From | To |
| --- | --- | --- |
| agents | 0.3.0 | 0.3.1 |
| cdk | 0.3.1 | 0.3.2 |
| ci | 0.3.0 | 0.3.1 |
| docker | 0.3.0 | 0.3.1 |
| docs | 0.3.0 | 0.3.1 |
| frontend | 0.3.1 | 0.3.2 |
| git | 0.3.0 | 0.3.1 |
| ledger | 0.3.3 | 0.3.4 |
| markdown | 0.3.0 | 0.3.1 |
| nestjs | 0.3.4 | 0.3.5 |
| node | 0.3.0 | 0.3.1 |
| repository | 0.3.0 | 0.3.1 |
| typescript | 0.3.1 | 0.3.2 |

The kept plugins: none.

## Proof

- `cargo update --workspace --offline` (one lane job, 2026-12-15T19:23:28+00:00, exit 0) moved the
  22 workspace members: the 9 that take the workspace version to 0.3.7, and the 13 plugins to the
  versions above. Nothing else moved.
- `scripts/release-check.sh 0.3.7` with `--keep` for each of the 13 plugins (each held to the
  version its `Cargo.toml` now declares): exit 0, `145 places agree with 0.3.7`; the 5 pins of the
  root `gate.toml` are `later`.
- Beyond what `release-check.sh` covers, the issue template's placeholder and the lock module's
  example name 0.3.7.
- `scripts/changelog-section.sh` exits 0 for each of the 14 sections: `CHANGELOG.md` 0.3.7, and
  each plugin's changelog at its new version. Each stays "(unreleased)" and links the dependency
  commit `66ca3fc`.

## Lane round

Lane round on `e6b858c8`, `one-gate.sh` in Gate's lane, from 2026-12-15T19:30:30+00:00 to
20:27:55+00:00. The job's first line is `git rev-parse HEAD`, `e6b858c8`, and the tree was clean. Each
code is cargo's own status, echoed on the line right after its call.

| Command | Exit |
| --- | --- |
| `cargo fmt --all --check` | 0 |
| `cargo clippy --offline --locked --workspace --all-targets --keep-going -j 4 -- -D warnings` | 0 |
| `cargo test --offline --locked --workspace -j 4 --no-fail-fast -- --test-threads=4` | 0 (1756 passed, 0 failed, 7 ignored) |
| `cargo deny --offline --locked check` | 0 (advisories, bans, licenses and sources ok; `ignore = []`) |
| `cargo build --release --offline --locked -j 4` | 0 |
| `scripts/build-component.sh <package> wasm32-wasip2`, for each of the 13 plugins | 0 each |

## Resume point

2026-12-15T21:26:09+00:00: every gate and the 13 components green on `e6b858c8`; the commit that records this changes
only this file. Next: the independent review of `e6b858c8`, then the lead reviews the versions and
changelogs, merges, dates the 14 sections and tags. The writer changes nothing until the review's
findings arrive.
