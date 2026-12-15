# T-126: Gate checks itself with the released 0.3.7

| Field | Value |
| --- | --- |
| Status | done (merged) |
| Release | after `v0.3.7` (configuration only; no version moves) |
| Writer | the lead (a mechanical pin move) |
| Reviewer | none beyond the lead: the change is the version line, four plugin pins and the lock |
| Depends on | `main` at `8d8889a` (T-125 merged; `v0.3.7` and the 13 plugins released) |
| Touches | `gate.toml`, `gate.lock`, `docs/plan.md`, this task file |

## Goal

Gate's own `gate.toml` uses the core and the plugins it ships: `[gate] version = "0.3.7"`, and
`git`, `agents`, `markdown` and `ci` at 0.3.1. The shape is that of T-124.

## Proof

- `bin/gate lock`: exit 0, `resolved core 0.3.7` and the four plugins at 0.3.1. The core's sha256
  values in `gate.lock` equal the release's `SHA256SUMS`, and each plugin's equals its released
  `.wasm.sha256`.
- `bin/gate sync`: exit 0, `4 generated, 0 written, 0 removed`.
- `bin/gate check`: exit 0, `7 rules, 0 errors, 0 warnings`.

## Resume point

Done.
