# T-165: Gate checks itself with the released 0.3.9

| Field | Value |
| --- | --- |
| Status | done |
| Release | none |
| Writer | the lead |
| Depends on | T-164 released |
| Touches | `gate.toml`, `gate.lock`, `.github/workflows/gate.yml`, `docs/guide/getting-started.md`, `docs/plan.md`, this task file |

## Goal

The repository is checked by its own released core and plugins. After 0.3.9 the core moves to 0.3.9 and
`git` to 0.3.3; `agents`, `markdown` and `ci` stay at 0.3.1, their latest releases. The repository is public,
so it also turns `default-branch-runs = "every-push"` on: every push to `main` has a run of its own.

## Results

On 2026-12-30, with the launcher `bin/gate` on macOS: `gate lock` exits 0 and pins the core for both
targets and `git.wasm` at the sha256 that the releases publish; `gate --version` says 0.3.9; `gate sync`
exits 0 and rewrites one line of the workflow; `gate sync --check` exits 0; `gate check` exits 0 with
7 rules, 0 errors and 0 warnings.

`gate lock` with the new key already in `gate.toml` exits 2, because the old core runs it and does not know
the key. The guide now gives the order: versions, `gate lock`, then new keys.
