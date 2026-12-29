# T-141: wasmtime 50.0.5

| Field | Value |
| --- | --- |
| Status | planned |
| Release | next core (0.3.8) |
| Writer | the writer session of T-135, on `task/T-141-wasmtime-50.0.5` |
| Reviewer | an independent review session |
| Depends on | T-135 merged |
| Touches | `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

`cargo deny --locked check` fails on `main` and on every branch since three advisories were published
against wasmtime 50.0.4, the version core 0.3.7 is built with:

- RUSTSEC-2026-0691: a nested Wasm entry on an async fiber gets a fresh stack limit, and a guest can
  abort the host;
- RUSTSEC-2026-0692 and RUSTSEC-2026-0693: one in Winch, wasmtime's other compiler, and one in the
  garbage collector when it runs on another thread.

All three are fixed in 50.0.5.

## Scope

1. Move `wasmtime` and `wasmtime-wasi` to `=50.0.5`, with the crates of their family that the lock
   ties to them, and nothing else. List each moved crate here with both versions.
2. For each advisory, say from the enabled features and the code whether a released Gate can meet it.
   The changelog states the result without overstating it.
3. Search the repository for text that names 50.0.4 and update what describes the current version.

## Done when

- One round on the farm exits 0 on the pushed tip for fmt, clippy, test, deny and the release build,
  and every plugin's component builds.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: planned by the lead, from the first farm round's `cargo deny`. Next: the writer starts
when T-135 is merged.
