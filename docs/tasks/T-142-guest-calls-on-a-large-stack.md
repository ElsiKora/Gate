# T-142: Every call into a plugin runs on a thread with room for its stack

| Field | Value |
| --- | --- |
| Status | planned |
| Release | next core (0.3.8) if it is ready in time, else the one after |
| Writer | the writer session of T-141, on `task/T-142-guest-calls-on-a-large-stack` |
| Reviewer | an independent review session |
| Depends on | T-141 merged |
| Touches | `crates/gate-runtime`, `crates/gate-host` (the callers), their tests and the probe plugin, `CHANGELOG.md`, this task file |

## Goal

A plugin that recurses without end should trap, and Gate should report the plugin's error. Wasm may
use 8 MiB of native stack, but only the threads that run checks have a 16 MiB stack. By reading the
code, `describe` runs on threads with Rust's default of 2 MiB, and `generate` on the thread that calls
it. There the thread's own stack can end first, and the process then dies without an error text. This is
not reproduced yet.

## Scope

1. Reproduce it first: a probe that recurses in `describe`, and one in `generate`. Record what the
   present core does. If neither crashes, say why here and stop.
2. Run every call into a guest on a thread whose stack is larger than the wasm limit, in one place, so
   a new kind of call cannot miss it.
3. Tests: both probes give the plugin's error and the usual exit code, as a recursing check does.
4. No change to the plugin interface, and none to the limits.

## Done when

- One round on the farm exits 0 on the pushed tip for fmt, clippy, test, deny and the release build.
- The result on the old code is recorded here.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: planned by the lead, from a finding of T-141's writer.
