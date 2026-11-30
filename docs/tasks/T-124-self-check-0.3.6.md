# T-124: Gate checks itself with the released 0.3.6

| Field | Value |
| --- | --- |
| Status | done (merged) |
| Release | after `v0.3.6` (configuration only; no version moves) |
| Writer | the lead (a mechanical pin move) |
| Reviewer | none beyond the lead: the change is the version line, the lock and the regenerated workflow |
| Depends on | `main` at `2b22069` (T-123 merged; `v0.3.6` released) |
| Touches | `gate.toml`, `gate.lock`, `.github/workflows/gate.yml`, `docs/plan.md`, this task file |

## Goal

Gate's own `gate.toml` uses the core it ships: `[gate] version = "0.3.6"`. Its four plugins, `git`,
`agents`, `markdown` and `ci`, have no release after 0.3.0, so their pins stay. It declares no
`nestjs`, so nestjs 0.3.4 does not concern it. The shape is that of T-118.

## Proof

- `bin/gate lock`: exit 0, `resolved core 0.3.6`, the four plugins kept. `gate.lock` changes only
  the core's version, URLs and sha256, which equal the release's `SHA256SUMS`.
- `bin/gate sync`: exit 0, `4 generated, 1 written, 0 removed`. The written file is
  `.github/workflows/gate.yml`: no job of this repository lists `projects`, so T-119 drops the
  `changes` job's listing step and its `projects` output (10 lines). Nothing else changes.
- `bin/gate check`: exit 0, `7 rules, 0 errors, 0 warnings`.

## Resume point

Done.
