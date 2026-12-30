# T-148: The advice after a plugin's own fault does not say "run again"

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, not released yet) |
| Release | a later core |
| Writer | a writer session on `task/T-148-advice-after-a-plugin-fault` |
| Reviewer | an independent review session |
| Depends on | T-142 merged |
| Touches | `crates/gate-host` (how a failed plugin load is classed and stored), its tests, a comment of the probe plugin and one in `crates/gate-sdk`, `docs/architecture.md`, `CHANGELOG.md`, this task file; `docs/plan.md` by the lead |

## Goal

When a plugin that another commit pins traps in `describe`, the error advises running again. A trap
such as endless recursion comes back every time, so the advice sends the reader in a circle. The review
of T-142 found it; the run fails closed and names the plugin, so only the text is wrong.

## Scope

1. List the ways a plugin load can fail, and for each whether running again can help. Write the list
   in this file and message the lead before any code, because the classes are also stored.
2. Give each class its own advice, with a test for a trap and for a failure that can pass on its own,
   such as a download.

## How a load fails today

Read in the source at `5213b133`; nothing was run. The advice to run again is written in one function,
`GitHistory::commit_plugins`, for the plugins another commit pins. A run's own plugins fail with the
runtime's error alone, and nothing there says "run again" but the deadline's own text.

`LoadFailure.lasting` has two effects. A lasting failure marks the plugin unloadable, the commit is
answered without it, and that answer is stored in the cache. Any other failure stops the call with exit
code 2 and stores nothing.

| Failure | Class today | Can running again help? | What the user reads today |
| --- | --- | --- | --- |
| The download fails on the network, runs out of time, or meets a server error | stops the call | yes | the download's own advice, then "run again with network access, or pass --plugin" |
| The download is refused or missing (HTTP 401, 403, 404), or its URL is not one Gate fetches | stops the call | no | the download's own advice, then the same "run again" |
| The download does not hash to its pin | stops the call | no | "Do not use the download", then the same "run again" |
| The cache cannot be written, or the runtime cannot start | stops the call | after the cause is gone | the cause, without "run again" |
| A thread for `describe` cannot start (`Setup`) | not lasting | yes | "did not load in a way that may pass (...); run again" |
| The thread that loads the plugin panics in the host | not lasting | perhaps | the same |
| `describe` runs past the deadline | not lasting | yes, on a machine that is less busy | the same |
| **`describe` traps**: a panic, endless recursion, an access out of bounds | not lasting | **no** | the same: this is the defect |
| `describe` uses up its fuel or its memory limit | lasting | no | no error |
| The component does not compile, link or instantiate, or its declaration is wrong | lasting | no, but see below | no error |
| It is another plugin than its name says, or an options schema is not a JSON Schema | lasting | no | no error |

A trap comes back because `describe` has nothing that differs between two runs: no input, an empty
tree, no history, no environment, a constant clock and constant randomness. One exception is known: when
the machine has no memory left, the plugin's own allocation fails and it traps as well. The core cannot
tell the two apart.

## The change

1. **What is stored does not change.** A trap stays "not lasting": the call fails closed and nothing is
   stored. To make it lasting would let the commit pass without the plugin, for good, and a trap from a
   full machine would be stored as well.
2. `LoadFailure.lasting: bool` becomes `next_run`, an enum of three: `Same`, `SameUnlessNoMemory` (the
   runtime's `Trap`) and `MayPass` (`Setup`, the deadline, a panic of the thread). Only `Same` marks a
   plugin unloadable.
3. `commit_plugins` words each:
   - `MayPass`, as before: ``plugin <name>, which this commit's gate.lock pins, did not load in a way
     that may pass (<error>); run again``
   - `SameUnlessNoMemory`: ``plugin <name>, which this commit's gate.lock pins, fails while it describes
     itself (<error>); it is the plugin's own fault and comes back on every run, unless this machine was
     out of memory: report it to the plugin's authors``
   - when a commit pins two plugins that fail, the trap is named first: running again cannot get past it.
4. The text around a failed download loses "run again with network access". Each download error already
   says what to do, and for a wrong checksum the addition contradicts it. One did not: HTTP 408, 429 and
   5xx said to check the URL or run `gate lock` again. They say "try again later" now, in `http_failure`,
   so also for a run's own plugins.
5. The trap and the download end with a sentence of their own, ``. To use a build of your own, pass
   --plugin <name>=<path.wasm>``, with the plugin's name. It is left out when the run's configuration does
   not declare the same plugin under that name, because `--plugin` cannot help then.

For an existing user: three error texts change, all with exit code 2. They are not findings, so no
baseline matches on them. No configuration, stored answer or cache format changes.

Not changed: a run's own plugin that traps. Its error gives no wrong advice.

Not part of this task, planned as T-159: during a load, "cannot instantiate" counts as lasting too,
although a machine without memory can cause it. After the load, the same error counts as passing. What
the wrong answer then does, read in `state_in` and in `git/main-history`:

- When the run's configuration still has a generator of that plugin, the paths it writes there are
  answered as drift, so the rule reports a change of one as "differs from gate sync at that commit".
- Otherwise those paths are not known as generated, and the rule reports them as code.
- The CI workflow is answered as drift in both cases.

So the rule reports more, never less. The answer stays until the core's version changes. When a
generator of that plugin is part of the commit, it also ends when the run's configuration or the paths
its generators write change, because it is stored under those as well.

## Tests

- `crates/gate`, with the probe builds that exist, a plugin that another commit pins:
  - it traps in `describe` by a panic, and by endless recursion: exit code 2, the text of a fault, no "run
    again", nothing stored; the `--plugin` sentence only when the run declares the plugin;
  - with `--plugin` and a build that loads, the commit is answered (this holds on the old code too: it
    proves the advice, not the fix);
  - its download is refused: exit code 2, the advice about the network, nothing stored, and the same
    command succeeds once the download is in the cache;
  - its download has another checksum: the text does not say to run again.
- `crates/gate-host`, unit tests: what the next run meets for each `ErrorKind` of the runtime, and which
  of several failures is reported; and a test of the fetcher for the advice of seven HTTP statuses.

No test covers the wording of a load that may pass: a deadline in `describe` takes minutes to reach.

## Done when

- One round on the farm exits 0 on the pushed tip.
- No tag is pushed. The lead releases.

## Results of the final round

On the farm, at `d90bba25`, with git 2.54.0 (2026-12-30), the full round: `cargo fmt --all --check`,
`cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo deny --locked check`, the release
build and `cargo test --locked` for the whole workspace exit 0; tests passed 1895 failed 0 ignored 7.

An independent review at `9689691b` found no change to what is stored, to which failure marks a plugin
unloadable or to exit codes. Its points were taken in at `d90bba25`.

## Resume point

2026-12-30: merged by the lead. The release is a later core.
