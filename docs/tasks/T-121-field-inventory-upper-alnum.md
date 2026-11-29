# T-121: `nestjs/field-inventory` admits upper-case alphanumeric codes

| Field | Value |
| --- | --- |
| Status | in review (asked by the first consumer for two products; no date asked) |
| Release | the next `nestjs` release |
| Writer | a writer session, branch `task/T-121-field-inventory-upper-alnum` |
| Reviewer | a session that did not write it; the lead decides after one fix round |
| Depends on | `main` at `fd293b8` |
| Touches | `plugins/nestjs/src/rules/structure/field_inventory/`, its page, its tests, `plugins/nestjs/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

`nestjs/field-inventory` has eight code kinds. None admits a code of upper-case letters and digits
only, such as a code a user types in:

- `UPPER_SNAKE` admits an underscore and needs a leading letter;
- `MARKET_TICKER` is three to five letters.

## Decision (the lead's)

The new kind is general, not named after one product's field: `UPPER_ALNUM`, with the grammar
`^[A-Z0-9]+$`. It is one more kind beside the eight, and no existing kind, grammar or message
changes. The consumer's field takes this name.

## Proof

- The rule's tests show a field of kind `UPPER_ALNUM` that passes. The same field fails on a
  lower-case letter, an underscore, a hyphen and an empty value, each with the rule's existing
  message for a code that does not match its kind.
- The page lists the kind and its grammar. The CHANGELOG has an Unreleased entry.
- All cargo runs go through the lane, and each exit code is read from cargo's own status.

## Lane round

On `f3b53fa9`, `one-gate.sh` in Gate's lane, in this branch's worktree, from
2026-11-29T10:38:38+00:00 to 2026-11-29T11:31:31+00:00. The log's first line is
`git rev-parse HEAD`, `f3b53fa9`, and the tree was clean. Each code is cargo's own status, echoed
on the line right after its call, with no pipe.

| Command | Exit |
| --- | --- |
| `cargo test --locked -j 4 -p gate-plugin-nestjs --test field_inventory` | 0 (9 passed) |
| `cargo fmt --all --check` | 0 |
| `cargo clippy --locked --all-targets -j 4 -- -D warnings` | 0 |
| `cargo test --locked -j 4 --no-fail-fast` | 0 (1723 passed, 0 failed, 7 ignored) |
| `cargo deny --locked check` | 0 |
| `cargo build --release --locked -j 4` | 0 |

The leak scan printed nothing before the push.

## Resume point

In review. The code is `f3b53fa9`; this commit only records the lane round. Next: the review's
one fix round, if any.
