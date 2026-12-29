# T-142: Every call into a plugin runs on a thread with room for its stack

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-29, not released yet) |
| Release | next core (0.3.8) if it is ready in time, else the one after |
| Writer | the writer session of T-141, on `task/T-142-guest-calls-on-a-large-stack` |
| Reviewer | an independent review session |
| Depends on | T-141 merged |
| Touches | `crates/gate-runtime`, `crates/gate-host` (a re-export), `crates/gate` (`main`), their tests and the probe plugin, `docs/architecture.md`, `CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

A plugin that recurses without end should trap, and Gate should report the plugin's error. Wasm may
use 8 MiB of native stack, but only the threads that run checks have a 16 MiB stack. By reading the
code, `describe` runs on threads with Rust's default of 2 MiB, and `generate` on the thread that calls
it. There the thread's own stack can end first, and the process then dies without the plugin's error.
The results below reproduce it.

## Scope

1. Reproduce it first: a probe that recurses in `describe`, and one in `generate`. Record what the
   present core does. If neither crashes, say why here and stop.
2. Run every call into a guest on a thread whose stack is larger than the wasm limit, in one place, so
   a new kind of call cannot miss it.
3. Tests: both probes give the plugin's error and the usual exit code, as a recursing check does.
4. No change to the plugin interface, and none to the limits.

## The present core

The three tests at `5d3143df`, on the core of `67b5c637`, run by the lead on the farm:
`cargo test -p gate --test plugins recurses_without_end` exits 101, 1 passed, 2 failed.

| Recursion in | Thread | Result |
| --- | --- | --- |
| `check` (the control) | a worker, 16 MiB | passed: exit code 2, "call stack exhausted" |
| `describe` | one of `compile_all`, 2 MiB | SIGABRT, "thread '<unknown>' has overflowed its stack" |
| `generate` | the main thread, 8 MiB | SIGABRT, "thread 'main' has overflowed its stack" |

## The fix

- **One place.** Every call into a plugin already goes through `Runtime::invoke`. It now runs the call
  through `with_room_for` (`crates/gate-runtime/src/stack.rs`), whatever kind of call it is.
- **What it measures.** A thread the runtime made knows about where its stack ends. A call runs there
  when 12 MiB are left: 8 MiB for WebAssembly and 4 MiB for the host's answers on top of it. On
  any other thread, or deeper in the stack, the call gets a thread of its own, of 16 MiB. That also
  covers a call inside a call, such as a check that asks for `sync-state`, which runs generators: a
  flag "this thread is large" would not.
- **No thread per call in bulk.** The workers of `check_all` are such threads, as they already were by
  size. `main` runs each command on one, for `gate sync` and for the questions a run asks again before
  it starts. What still takes a thread each is `describe`: once for each plugin loaded.
- **Limits.** Unchanged, and the plugin interface too.
- **Deep recursion within the limit.** It ended the process too, in `describe` past 2 MiB and in a
  generator past what the main thread had left. Now it succeeds; a test loads a plugin whose
  `describe` needs more than 2 MiB and less than 8 MiB.

## Review

`e902198c`: nothing that must be fixed, two points that should be, six small ones. Fixed: the
changelog's account of who could meet the crash; what to do when a thread cannot start; the reason
for 4 MiB beside the number; the estimate of the stack's end; `describe` in the architecture page; two
test comments. Left, with the reasons given to the lead: the advice to run again after a stack
overflow in the `describe` of a plugin another commit pins (N3, a follow-up), and an overflow of the
size for a limit no caller sets (N6).

## The first compile of the fix

`73cd2384`, before `main` was merged in, run by the lead on the farm with git 2.54.0. Each exits 0:

- `cargo clippy --locked --workspace --all-targets --keep-going -- -D warnings`;
- `cargo test --locked -p gate-runtime`: 39 passed, 1 ignored;
- `cargo test --locked -p gate recurses_without_end`: the three tests above, all passed;
- the stack tests of `gate-runtime` with a release host and with an unoptimised one: 3 passed each.

## Done when

- One round on the farm exits 0 on the pushed tip for fmt, clippy, test, deny and the release build.
- The result on the old code is recorded here.
- No tag is pushed. The lead releases.

## Results of the final round

On `441066b6`, on the farm with git 2.54.0: fmt 0, clippy 0, `cargo deny` 0, the release build 0,
`cargo test --locked -p gate` 0 and `cargo test --locked --workspace --exclude gate` 0; 1,788 passed,
0 failed, 7 ignored. The reviewer confirmed the fix round and found nothing new.

## Resume point

2026-12-29: merged by the lead. The release is core 0.3.8.
