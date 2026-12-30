# T-159: A plugin that cannot be instantiated for lack of memory is not stored as broken

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, not released yet) |
| Release | a later core |
| Writer | a writer session on `task/T-159-instantiate-failure-not-stored` |
| Reviewer | an independent review session |
| Depends on | T-146, T-148 and T-157 merged |
| Touches | `crates/gate-host`, `crates/gate-runtime`, their tests, `CHANGELOG.md`, `docs/architecture.md`, this task file |

## Goal

When a plugin that another commit pins does not load, the core stores the answer without it if the failure
is one that comes back every time. "Cannot instantiate" counts as such a failure. A machine without memory
can cause it as well, and then a wrong answer stays stored until the core's version changes. The rule
`git/main-history` then reports more than it should, never less; T-148's file describes how.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Say which causes of a
   failed instantiation the runtime can tell apart, such as a missing import against a refused allocation.
   Whatever it cannot tell apart is not stored.
2. After the lead's yes, implement it, with a test for each class.

## Design

Approved by the lead at `a8a69d55`. Read from the source at `dd74d69e` and from wasmtime 50.0.5.

### What happens today

`Runtime::load` has four steps, and an error of any of the first three is of the kind `Load`. While a
plugin loads, the host takes `Load` for a failure that comes back every time, so the answer without the
plugin is stored.

| Step | What can fail | Can the machine cause it? |
| --- | --- | --- |
| 1. compile (`Component::new`) | the bytes are no component; a feature or size the compiler refuses | **yes**: the memory for the machine code cannot be mapped or made executable |
| 2. link (`instantiate_pre`, `PluginPre::new`) | an import or export that is missing or of another type | only as wasmtime's own `OutOfMemory` |
| 3. instantiate | see the next table | **yes** |
| 4. `describe` | sorted by T-148 | a trap, already not stored |

A missing import is therefore no problem of step 3: step 2 refuses it, before any memory is asked for.

### What the runtime can tell apart

In step 3, in the order the code asks:

| Cause | How it is known | Kind today | Kind then | Stored |
| --- | --- | --- | --- | --- |
| the deadline | `Trap::Interrupt` | `Deadline` | `Deadline` | no |
| the core's fuel, in a start function | `Trap::OutOfFuel` | `Load` | `OutOfFuel` | yes: the limit is the core's |
| the core's memory limit, by a memory's first size or in a start function | the store's limiter recorded that it refused (`limits.hit`) | `Load` | `OutOfMemory` | yes: the same |
| any other trap, in a start function or while data is copied in | a wasmtime `Trap` | `Load` | `Trap` | no: as for a trap in `describe`, a guest whose allocation fails traps too |
| a host function that a start function called and that failed, WASI's `exit` among them | the error as the host gave it, with wasmtime's `WasmBacktrace` | `Load` | `Trap`, or `Plugin` when the core refused the call | as in a call: no for `Trap`, yes for `Plugin` |
| everything else: memory, a table or the instance itself cannot be allocated | none of the above, or wasmtime's `OutOfMemory` | `Load` | `Setup` | **no** |

The limits are asked first, then `OutOfMemory`, then whether the plugin's code ran. wasmtime 50.0.5 adds the
backtrace to every error that is raised while WebAssembly runs, unless `wasm_backtrace_max_frames` is `None`;
the core's engine leaves it at its default.

"Everything else" also holds one cause that comes back every time: a component with more than 100 core
instances, 16 memories or 100 tables. wasmtime reports it as plain text, which this design does not read. No
released core could ever run such a plugin, so a commit that pins one never passed its own gate. It is not
stored either, as the scope asks.

In step 1, the error's type does not say which side failed. On a failure, the runtime compiles the component
once more into plain memory (`Engine::precompile_component`), which maps no code:

- it fails too: the component is at fault, `Load`, stored as today;
- it succeeds: the machine refused the mapping, `Setup`, not stored.

This second compile runs only after a failure. For a broken plugin of an older commit that is once for each
pin and core, since the answer is stored. A `Setup` result stores nothing, and a run's own broken plugin
has no stored answer, so these two compile twice on every run until the cause is gone.

In steps 1 and 2, wasmtime's `OutOfMemory` anywhere in the error's chain is `Setup`.

### Behaviour

- `Setup` already is "may pass" for the host, while loading and in a later call. So `NextRun`,
  `after_load_failure` and `blocking` do not change. `ErrorKind::Setup` and `ErrorKind::Load` get new
  descriptions. After the load, `Load` comes only from `Plugin::owned`: a generator owns a glob that it
  may not own in that project. That comes back every time, so `Load` leaves `passing_call_failure`, and such
  an answer is stored. Until now it was computed again in each run.
- When a plugin that another commit pins fails as `Setup`, the call ends with exit code 2 and nothing is
  stored, in the words T-148 wrote for a failure that may pass. The runtime's part of it is new:

  ```text
  plugin other, which this commit's gate.lock pins, did not load in a way that may pass (<file>: plugin other: cannot instantiate: <wasmtime's reason>; a machine without free memory can cause this, so run again, and if it recurs report it to the plugin's authors); run again
  ```

  For step 1 the same with `cannot load the component:` in place of `cannot instantiate:`.
- A trap keeps the words `cannot instantiate:` before its cause, and gets T-148's text for a trap.
- The text of the fuel limit and of the memory limit is the one a call gets today.

### What changes for an existing user

- On a machine short of memory, `git/main-history` ends with exit code 2 and says why. Until now it could
  report files of that commit wrongly, and keep doing so until the core's version changed.
- A run's own plugin that fails this way ended with exit code 2 before and still does; its text gains the
  advice.
- A plugin that an older commit pins and that traps while it starts ends the run with exit code 2, as one
  that traps in `describe`. Until now the answer without it was stored. The lead approved this.
- T-148's text for a trap says "fails while it starts or describes itself".
- An answer stored wrongly by an older core is not read again: answers are kept per core version.
- No finding, option, key or cache format changes.

### What stays unseen

- A failed allocation inside Rust's own collections ends the process, as everywhere in the core. Nothing is
  stored then. The second compile needs as much heap as the first, so on a machine that is out of memory
  altogether it can end so before the core has said why the first one failed.
- A trap keeps its two possible causes, as T-148 describes.
- A commit that pins a component over the count limits (100 core instances, 16 memories, 100 tables) ends
  with exit code 2 on every run, and not with an answer without the plugin. The text advises to run again,
  which does not help there, and then to report it to the plugin's authors, which does.

### Tests

1. `gate-runtime`, with components of a few bytes written in the test, one for each row of the second table
   that a component can cause: a start function that traps, one that never ends, a memory larger than the
   core's limit, and a 64-bit memory of 2^48 bytes under a raised limit, which no machine here can map. The
   last one stands for the machine that refuses. Also a start function whose call of the host fails.
2. `gate-runtime`: bytes that are no component stay `Load`. The decision after a failed compile is a function
   of the two results, tested for both outcomes and for `OutOfMemory`; a mapping that fails for real is not
   tested, because a test cannot cause it without limiting the whole process.
3. `gate-host`: the tables of `after_load_failure` and `passing_call_failure` with the changed kinds.
4. `gate`: the present tests of a plugin that does not load for good still find a stored answer.
5. A probe that traps while it starts, through `Runtime::load` and as a plugin that an older commit pins: exit
   code 2, T-148's text, nothing stored. The probe is a build that loads, with a small core module added at
   its end, because a constructor in Rust takes unsafe code.

### The lead's answer

- The second compile after a failure belongs to this task.
- The count limits stay untold apart, as above.
- The product's engine does not change for a test: the test of the 2^48 bytes uses an engine of its own.

## Done when

- One round on the farm exits 0 on the pushed tip.
- No tag is pushed. The lead releases.

## Results of the final round

- **The short run on `439188fb`**: clippy exits 0, and 672 tests of `gate-runtime`, `gate-host` and `gate` pass.
- **The independent review of `c2799547`**: fix first, five minor points and three small ones; one of them laid a
  plugin's own failure on the machine. All are taken in with `d96e815f`.
- **The full round on `49e25cf8`**, joined with the other tasks of the batch (2026-12-30, on the farm): fmt, clippy, `cargo deny`, the release
  build, the components of all 13 plugins and every test of the workspace exit 0; tests passed 2199 failed 0 ignored 7.

## Resume point

2026-12-30: merged by the lead. The release is core 0.3.10 (T-174).
