# T-176: Gate checks itself with the released 0.3.10

| Field | Value |
| --- | --- |
| Status | done |
| Release | none |
| Writer | the lead |
| Depends on | T-174 released |
| Touches | `gate.toml`, `gate.lock`, `docs/plan.md`, this task file |

## Goal

The repository is checked by its own released core and plugins. The core moves to 0.3.10, `agents` and `markdown` to 0.3.2;
`git` stays at 0.3.3 and `ci` at 0.3.1, their latest releases.

## Results

On 2026-12-30, with the launcher `bin/gate` on macOS: `gate lock` exits 0 and pins the core for both targets and the two
plugins at the sha256 that the releases publish; `gate --version` says 0.3.10; `gate sync` exits 0 and writes no file;
`gate sync --check` exits 0; `gate check` exits 0 with 7 rules, 0 errors and 0 warnings.
