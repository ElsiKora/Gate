# T-188: a configuration of another core version says so before any other error

| Field | Value |
| --- | --- |
| Status | open |
| Release | the next core |
| Writer | a writer session on `task/T-188-core-version-first` |
| Reviewer | a session that did not write it; the lead decides after one fix round |
| Depends on | - |
| Touches | `crates/gate-host` (the opening of a workspace, `lock::check_core`), `crates/gate` where a command opens a workspace, their tests, `docs/guide/` where the version pin is described, `CHANGELOG.md`, this task file |

## Goal

`[gate] version` says which core reads a `gate.toml`. A core compares it with its own version only after the
whole configuration was read. So a core that meets a configuration of a newer one, with a word it does not
know, stops at that word: `configuration error: ... is shell syntax`. The user looks for a mistake in a
correct file. It happens at a push: the hook runs the core of the checkout, and the pushed commit has a
configuration for a later core.

## Required outcome

1. When the configuration cannot be read and the root `gate.toml` asks for another core, the command ends with
   the version error, not with the configuration error. This holds for an error in the root file, in the file of
   a project and in any later step of the opening.
2. The configuration error stays, word for word, when the versions are the same, when the file names no version,
   and when the version itself cannot be read (broken TOML, a wrong type).
3. The text tells the user something they can do. A pushed commit is not mended by "run bin/gate" when
   `bin/gate` of the checkout is what runs: for the configuration of a commit the text names the commit and says
   that the checkout has another core.
4. `gate init` and `gate lock` write the pin and still work on every configuration they work on today. The design
   says what `gate lock` prints when an older core meets the words of the version it is asked to lock.
5. `git.sync-state` on a commit whose configuration this core does not read behaves as today.
6. A configuration that reads well gives the same result, the same exit code and the same text as today, but for
   the text of point 3.

## Proof

- Tests: each case of points 1 to 5, with the exit codes.
- The full round is green.

## Resume point

Not started. Next: the design in this file.
