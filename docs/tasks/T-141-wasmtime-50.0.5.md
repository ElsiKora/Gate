# T-141: wasmtime 50.0.5

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-29, not released yet) |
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

## The move

- `wasmtime` and `wasmtime-wasi` move from `=50.0.4` to `=50.0.5` in the workspace `Cargo.toml`.
- `cargo update -p wasmtime -p wasmtime-wasi --precise 50.0.5` moved these 30 crates, each one patch
  up, and nothing else: a comparison of the two lock files finds 30 packages removed and the same
  30 names added.

  | Crate | From | To |
  | --- | --- | --- |
  | `cranelift-assembler-x64` | 0.137.4 | 0.137.5 |
  | `cranelift-assembler-x64-meta` | 0.137.4 | 0.137.5 |
  | `cranelift-bforest` | 0.137.4 | 0.137.5 |
  | `cranelift-bitset` | 0.137.4 | 0.137.5 |
  | `cranelift-codegen` | 0.137.4 | 0.137.5 |
  | `cranelift-codegen-meta` | 0.137.4 | 0.137.5 |
  | `cranelift-codegen-shared` | 0.137.4 | 0.137.5 |
  | `cranelift-control` | 0.137.4 | 0.137.5 |
  | `cranelift-entity` | 0.137.4 | 0.137.5 |
  | `cranelift-frontend` | 0.137.4 | 0.137.5 |
  | `cranelift-isle` | 0.137.4 | 0.137.5 |
  | `cranelift-native` | 0.137.4 | 0.137.5 |
  | `cranelift-srcgen` | 0.137.4 | 0.137.5 |
  | `pulley-interpreter` | 50.0.4 | 50.0.5 |
  | `pulley-macros` | 50.0.4 | 50.0.5 |
  | `wasmtime` | 50.0.4 | 50.0.5 |
  | `wasmtime-environ` | 50.0.4 | 50.0.5 |
  | `wasmtime-internal-cache` | 50.0.4 | 50.0.5 |
  | `wasmtime-internal-component-macro` | 50.0.4 | 50.0.5 |
  | `wasmtime-internal-component-util` | 50.0.4 | 50.0.5 |
  | `wasmtime-internal-core` | 50.0.4 | 50.0.5 |
  | `wasmtime-internal-cranelift` | 50.0.4 | 50.0.5 |
  | `wasmtime-internal-fiber` | 50.0.4 | 50.0.5 |
  | `wasmtime-internal-jit-debug` | 50.0.4 | 50.0.5 |
  | `wasmtime-internal-jit-icache-coherence` | 50.0.4 | 50.0.5 |
  | `wasmtime-internal-unwinder` | 50.0.4 | 50.0.5 |
  | `wasmtime-internal-versioned-export-macros` | 50.0.4 | 50.0.5 |
  | `wasmtime-internal-wit-bindgen` | 50.0.4 | 50.0.5 |
  | `wasmtime-wasi` | 50.0.4 | 50.0.5 |
  | `wasmtime-wasi-io` | 50.0.4 | 50.0.5 |

- `wasmtime` is a dependency of the core only (`gate-runtime`): no plugin's bytes change from it.
- Text that names 50.0.4 is history (the 0.3.7 changelog section, T-125, T-135) and stays. Nothing
  else names the current patch version.

## Can a released Gate meet them?

No released Gate, 0.1.0 to 0.3.7, can meet any of the three. Every tag has the same `wasmtime` and
`wasmtime-wasi` features and the same two stack settings, and its `gate-runtime` calls no `_async`
function. The features below are those `cargo metadata --locked` resolves for both release targets.

- **RUSTSEC-2026-0691, a nested entry on an async fiber: no, though the settings alone match.** The
  advisory asks for three things at once: a component that runs on an async fiber, a host that
  re-enters it there, and `max_wasm_stack` above about half of `async_stack_size`. Gate has the last
  two: both settings are 8 MiB, and every list or string a host call returns is lowered through the
  guest's `realloc`. It never has the first. `wasmtime-wasi`'s `p2` feature turns on `wasmtime/async`,
  but only the `_async` functions reach `on_fiber`, and the code that runs calls as tasks on
  fibers is behind `component-model-async`, which is off. Gate instantiates with `instantiate` and
  calls the plugin's exports through synchronous bindings; both refuse a store that needs async
  (`validate_sync_call`). The WASI functions come from `add_to_linker_sync`, which waits for its
  futures on the calling thread (`in_tokio`) and not on a fiber. Off a fiber `can_block` is false, and
  there a nested entry on the same stack already keeps the first stack limit; 50.0.5 does so on a
  fiber too. The callers of `on_fiber` and this condition were read in `wasmtime`'s source at 50.0.1,
  50.0.2, 50.0.3 and 50.0.4, the versions the releases were built with.
- **RUSTSEC-2026-0692, Winch: no.** `wasmtime`'s `winch` feature is off, no Winch crate is in the
  lock, and the engine keeps the default compiler, Cranelift.
- **RUSTSEC-2026-0693, a collection on another thread: no.** `wasmtime`'s `gc` feature is off, so the
  runtime has no collector and a plugin can hold no GC reference (`wasmtime-environ` has its own `gc`
  feature on, for the compiler's tables). Besides, Gate's host functions get the plugin's state, not
  the `Store` or a `Caller`, so none can move it to another thread.

## Done when

- One round on the farm exits 0 on the pushed tip for fmt, clippy, test, deny and the release build,
  and every plugin's component builds.
- No tag is pushed. The lead releases.

## Results

- **The round on `fc37f1da`**, on the farm with git 2.54.0: fmt 0, clippy 0, `cargo deny` 0, the release
  build 0, `cargo test --locked -p gate` 0 and `cargo test --locked --workspace --exclude gate` 0;
  1,764 passed, 0 failed, 7 ignored. The components of all 13 plugins build, each with exit 0.
- **The independent review** confirmed the 30 crates and their checksums against the public index, and
  the answers on all three advisories.

## Resume point

2026-12-29: merged by the lead. The release is core 0.3.8.
