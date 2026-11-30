# T-120: every action pin of the generated workflow comes from `gate.toml`

| Field | Value |
| --- | --- |
| Status | done (reviewed, one fix round; gates green on `b213ebb2`; merged) |
| Release | the next core release, with T-119 |
| Writer | a writer session on `task/T-120-action-pins-in-config` |
| Reviewer | a session that did not write it; the lead decides after one fix round |
| Depends on | T-119 merged (both change `crates/gate-host/src/sync/github.rs`) |
| Touches | `crates/gate-host/src/sync/` and the configuration of `[ci.github]`, the `gate sync` command, their tests, `docs/guide/configuration.md`, `CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

`gate sync` writes the CI workflow, and `gate/sync` refuses a committed workflow that differs from
the generated text. The action pins of that workflow live in two places:

- `gate.toml` holds the pins of the actions it names (checkout and the steps of each job);
- the core itself writes the pins of `actions/cache/restore` and `actions/cache/save`, so those
  move only with a Gate release.

Dependabot updates action pins in `.github/workflows/*.yml`, the generated file included. A
Dependabot pull request on that file therefore always fails `gate/sync`. Today it has no recorded
way through: someone ports the pin into `gate.toml` by hand, or waits for a Gate release.

## Required outcome

1. Every action pin in the generated workflow comes from `gate.toml`. The cache actions get options
   of their own under `[ci.github]`, defaulting to the pins the core ships today.
2. **A recorded way for a pin update made in the generated file.** When the committed workflow
   differs from the generated text only in the pins of actions that `gate.toml` names or defaults,
   `gate sync` names each moved pin and says how to take it. A `gate sync` option writes those
   pins into `gate.toml`, keeping its comments and layout, and regenerates the workflow. The result
   is the commit that makes such a pull request pass.
3. A pin taken this way is checked like any other pin: `ci/actions-pinned`, a 40-hex commit and its
   release comment.
4. Any other difference is refused as today.
5. Nothing changes for a configuration whose workflow already matches.

## First step: the design, to the lead

Before writing code, send the lead a short design covering:

- the option names;
- how a pin difference is told apart from any other difference;
- how `gate.toml` is edited in place;
- what the guide tells a product to do with a Dependabot pull request on the generated file.

## Proof

- A test commits a generated workflow, moves one checkout pin and one cache pin in it as Dependabot
  would, and shows three things:
  - `gate sync` names both;
  - the option writes both into `gate.toml` and the workflow matches again;
  - `gate/sync` then passes.
- A test that any other edit of the generated file is still refused.
- A test that a configuration without the new options generates exactly what it does today.
- All cargo runs go through the lane, and each exit code is read from cargo's own status.

## Resume point

The design below was accepted by the lead on 2026-11-29, with three additions (2, 3 and 4 of its
answer, folded in). The code, tests, guide and CHANGELOG entry are written on the branch. It
holds main after T-119, T-121 and T-122 merged (merge `96535d31`), as the lead asked.

Focused lane run on `96535d31` (clippy and the sync, host and CLI tests of `gate-host` and
`gate`): `cargo clippy` EXIT 101, two `unused_qualifications` errors in `sync/pins.rs`;
`cargo test ... --lib sync::` EXIT 0, `--test host` EXIT 0 (192 passed), `--test cli` EXIT 0
(72 passed, the five T-120 tests among them). Fixed in `06cf94e8`.

Full lane round on `06cf94e8` (2026-11-29T14:40:57+00:00 to 15:34:52+00:00), each exit code from
cargo's own `$?`: `cargo fmt --all --check` EXIT 0; `cargo clippy --locked --all-targets -j 4 --
-D warnings` EXIT 101, `clippy::manual_assert_eq` at an `assert!` with `==` in the cache-pin CLI
test; `cargo test --locked -j 4 --no-fail-fast` EXIT 0 (1750 passed, 0 failed); `cargo deny
--locked check` EXIT 0; `cargo build --release --locked -j 4` EXIT 0. Fixed in `2f682fa3` with
`assert_eq!`. Since the fix is one assertion in a test file, the lead asked for two commands on
`2f682fa3` (2026-11-30T12:45:31+00:00 to 12:46:39+00:00): `cargo clippy --locked --all-targets -j 4
-- -D warnings` EXIT 0; `cargo test --locked -j 4 -p gate --test cli` EXIT 0 (72 passed, 0 failed).

Review of `06cf94e8` (no High): the fix round, on the lead's points:

- **M1.** `pins::Github` reads `cache`; a `cache-restore`/`cache-save` key is added only with
  `cache = true`. Without it, a cache default held by a step is taken as that step's pin alone.
- **M2.** `gate.toml` is written through `files::replace`. Then the workspace is opened again, the
  core outputs are generated, and the workflow must equal the committed one byte for byte; on any
  failure `gate.toml` is put back and the first differing line is named (`@<commit>#v4.3.0` is
  refused so). A failed put-back says so, with the path and the error.
- **L1, L2.** No line scan: a new key goes after the line of `checkout`, else of `cache`, found by
  their parsed spans, and only when that line holds the bare key and its one-line value alone (a
  comment at most). `cache` is always set when a key is added (M1), so the end of the table is
  never needed. An inline `[ci]` or `[ci.github]`, in any layout, is told by its span starting at
  `{`, and refused.
- **L3.** The no-place error names every key with its value, and says to run
  `gate sync --take-pins` after adding them; so does the "no key holds" error.
- **L4.** CLI tests: a pin moved to two values, a missing workflow, the regenerated-workflow mismatch
  (which puts `gate.toml` back), M1 with `cache` off, both cache pins with no place. Unit tests: each
  L1/L2 refusal, the reviewer's multi-line string after `cache`, a file with no final line break,
  CRLF with escaped and multi-line values. The "does not load" branch stays as a guard: with M1, L1
  and L2, no pin that `check_pinned` admits reaches it; its put-back is the mismatch test's.
- **Nits.** A key added to a CRLF file ends in CRLF; `literal()` is gone; the guide says where a
  defaulted cache pin goes and that the workflow must match.

Left as they are, by the lead's decision:

- Two pins of one action swapped between keys are taken as two moves; the result is consistent.
- A `gate.toml` pin that `check_pinned` admits but the YAML writer trims (`"a/b@<sha> # v1 "`)
  differs from the generated value, so its update is refused as a pin gate.toml does not name.

The fix round is `fb34e8a6`. Its focused lane run had `cargo clippy` EXIT 101
(`clippy::format_collect` in `sync/pins.rs`, fixed in `b213ebb2`) and the sync, host and CLI tests
EXIT 0 (9, 192 and 75 passed).

Full lane round on `b213ebb2`, a clean tree (2026-11-30T13:01:32+00:00 to 13:20:41+00:00), each exit
code from cargo's own `$?`: `cargo fmt --all --check` EXIT 0; `cargo clippy --locked --all-targets
-j 4 -- -D warnings` EXIT 0; `cargo test --locked -j 4 --no-fail-fast` EXIT 0 (1756 passed,
0 failed); `cargo deny --locked check` EXIT 0; `cargo build --release --locked -j 4` EXIT 0.

Next: the lead decides on the fix round and merges; anything left goes to the backlog.

Design, as built:

- **Options.** `[ci.github] cache-restore` and `cache-save`, in the form of `checkout`, checked by
  the same `check_pinned`; they need `cache = true` and default to the pins the core shipped
  before. `gate sync --take-pins`, refused together with `--check`.
- **A pin difference.** The committed workflow and the generated one have the same lines but
  `uses:` lines with the same indent and action, each holding in the generated text a pin
  `gate.toml` names or defaults (`checkout`, `cache-restore`, `cache-save`, a `uses` of `setup`, of a
  job's `steps` or `after`); each such pin moves to one value, at every line that holds it. The new
  value is the `uses:` value with its trailing comment as the file holds it, normalized to
  `<pin> # <release>`, and admitted only when `check_pinned` admits it. Anything else is no pin move.
- **Where it is said.** `gate sync --check` (the `gate/sync#ci` finding) names each moved pin and
  `--take-pins` on a pin move; any other difference keeps its message. A plain `gate sync` writes
  from `gate.toml` as before and prints one line on stderr per pin it put back, naming both pins and
  `--take-pins`.
- **Editing `gate.toml` in place.** No new dependency: the root `gate.toml` is read again with
  `toml::Spanned` for the byte span of each pin value, and every value holding a moved pin is
  replaced by the new one as a basic string; no other byte changes. With `cache = true`, a cache pin
  `gate.toml` only defaults gets a key line after the `checkout` line, else after the `cache` line,
  with that line's key prefix and line ending. An inline table in any layout, or no such line, stops
  it: the error names every key and value to add by hand. The edited file must load and generate the
  committed workflow byte for byte, or it is put back.
- **Refusals.** Not a pin move, no place for a key, no `[ci.github]`, a missing workflow, and
  `--check` with `--take-pins`: each writes nothing and says what to do in one line.
- **The guide** (`configuration.md`, "Pin Updates of the Generated Workflow"): on a Dependabot pull
  request on the generated workflow, check out its branch, run `bin/gate sync --take-pins` and
  commit `gate.toml`; to keep the old pin, close it.
