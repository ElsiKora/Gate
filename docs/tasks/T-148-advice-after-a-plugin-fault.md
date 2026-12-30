# T-148: The advice after a plugin's own fault does not say "run again"

| Field | Value |
| --- | --- |
| Status | design, waits for the lead's yes |
| Release | a later core |
| Writer | a writer session on `task/T-148-advice-after-a-plugin-fault` |
| Reviewer | an independent review session |
| Depends on | T-142 merged |
| Touches | `crates/gate-host` (how a failed plugin load is classed and stored), its tests, `CHANGELOG.md`, `docs/plan.md`, this task file |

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
2. `LoadFailure.lasting: bool` becomes an enum of three: `Lasting`, `Fault` (the runtime's `Trap`) and
   `Passing` (`Setup`, the deadline, a panic of the thread). Only `Lasting` marks a plugin unloadable.
3. `commit_plugins` words each:
   - `Passing`, as today: ``plugin <name>, which this commit's gate.lock pins, did not load in a way
     that may pass (<error>); run again``
   - `Fault`: ``plugin <name>, which this commit's gate.lock pins, fails while it describes itself
     (<error>); it is the plugin's own fault and comes back on every run, unless this machine was out of
     memory: report it to the plugin's authors``. When this run's configuration declares the plugin, it
     goes on: ``, or pass --plugin <name>=<path.wasm> with a build that loads``. Otherwise the hint is
     left out, because `--plugin` refuses a plugin no `gate.toml` declares.
   - when a commit pins two plugins that fail, a `Fault` is named before a `Passing` failure: running
     again cannot get past it.
4. The text around a failed download loses "run again with network access". Each download error already
   says what to do, and for a wrong checksum the addition contradicts it. It becomes: ``a plugin this
   commit's gate.lock pins cannot be fetched or does not match its pin: <error>; or pass --plugin
   <name>=<path.wasm> for it``.

For an existing user: two error texts change, both with exit code 2. They are not findings, so no
baseline matches on them. No configuration, stored answer or cache format changes.

Not changed: a run's own plugin that traps. Its error gives no wrong advice.

Seen, and left for the lead: during a load, "cannot instantiate" is lasting too, although a machine
without memory can cause it, and the answer without the plugin is then stored. After the load, the same
error counts as passing. That changes what is stored, so it is not part of this task.

## Tests

- `crates/gate`, with the probe builds that exist:
  - `describe-traps` and `describe-recurses`, pinned by another commit: exit code 2, the fault's text,
    no "run again", nothing stored. This changes the assertion of
    `a_component_whose_describe_fails_in_a_way_that_may_pass_fails_the_call` and its name.
  - the same with the plugin declared by the run: the `--plugin` hint is there; not declared: it is not.
  - a pinned download whose server refuses the connection: exit code 2, the network advice, no text of a
    fault, nothing stored. Then the server answers, and the same command succeeds.
  - a pinned download with another checksum: the text does not say to run again.
- `crates/gate-host`, a unit test: the class of each `ErrorKind` of the runtime.

## Done when

- One round on the farm exits 0 on the pushed tip.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: the design above is written and no code is. Next: the lead's yes, then the code.
