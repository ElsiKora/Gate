# T-151: Gate checks itself with the released 0.3.8

| Field | Value |
| --- | --- |
| Status | done |
| Release | none |
| Writer | the lead |
| Depends on | T-149 released |
| Touches | `gate.toml`, `gate.lock`, `docs/plan.md`, this task file |

## Goal

The repository is checked by its own released core and plugins. After 0.3.8 the core moves to 0.3.8 and
`git` to 0.3.2; `agents`, `markdown` and `ci` stay at 0.3.1, their latest releases.

## Results

On 2026-12-30, with the launcher `bin/gate` on macOS: `gate lock` exits 0 and pins the core for both
targets and `git.wasm` at the sha256 that the releases publish; `gate --version` says 0.3.8; `gate sync`
exits 0 and writes nothing; `gate check` exits 0 with 7 rules, 0 errors and 0 warnings.
