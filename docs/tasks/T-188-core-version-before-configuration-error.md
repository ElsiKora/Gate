# T-188: a configuration of another core version says so before any other error

| Field | Value |
| --- | --- |
| Status | reviewed |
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

## Design

Read at `011c5a35`. The lead approved it with three changes of text; the texts below are the changed ones.

### What happens today

- `check` (and `baseline write` and `baseline prune`, which run it), `list` and `explain` read the configuration and
  then compare the version. An error of the reading comes first, so the comparison is never reached.
- `sync`, `sync --take-pins`, `run` and `doctor` read the configuration and compare nothing. The comment of
  `check_core` says that every command but `init` and `lock` compares; that is not so.
- `init` (with a `gate.toml` already there) and `lock` read the configuration and compare nothing, on purpose.
- `Workspace::from_snapshot` gives a configuration error for the root file, a project's file, the settings, the
  exceptions, the baseline and the core's outputs. All of them pass through its one result.
- **The exit code does not change.** `main` ends with 2 for a configuration error and for an environment error
  (`EXIT_FAILURE`, `error.rs`). What changes is the text, and its first words: `environment error` in the place of
  `configuration error`.

### How the version is read

Only when `from_snapshot` ended with a configuration error. An environment error (git, a file that cannot be
read) stays what it is.

`from_snapshot` takes the snapshot and drops it when it fails. Its body moves to a private function that takes an
`Arc<Snapshot>`, which the workspace holds already, so the caller still has the snapshot after a failure. The
text of `gate.toml` comes from the contents the snapshot keeps: no second listing and no second read of the file,
and nothing at all when the configuration reads well.

The text is parsed as a plain `toml::Table`, and `gate.version` is taken when it is a string that `is_version`
accepts. Unknown keys and tables beside it do not matter. No `gate.toml`, a text that is not UTF-8, broken TOML, no
`[gate]`, no `version`, a wrong type, or a word such as `"latest"` give no version, and then the configuration
error stays word for word. It stays too when the version is the running one.

### Which command does what

| Command | Configuration reads well | Configuration error, another version asked for |
| --- | --- | --- |
| `check`, `baseline write`, `baseline prune`, `list`, `explain` | compares, as today | version error |
| `sync`, `sync --check`, `sync --take-pins`, `run`, `doctor` | does not compare, as today | version error |
| `lock`, `init` | does not compare, as today | the configuration error, with what to do after it |
| `git.sync-state` | as today | as today: the run's configuration answers |

- `doctor` prints no line of its own in this case, as today: it ends before its first check.
- `sync --take-pins` opens the workspace a second time, after it wrote `gate.toml`. That one stays as it is: it
  puts the file back and says why.
- `cache prune` and `schema` open no workspace.

### The texts

`0.3.12` is the running core and `9.9.9` the one asked for.

1. The configuration reads well, working tree or index: the text of today, unchanged.
2. The configuration does not read, working tree or index:

   ```text
   gate: environment error: this is gate 0.3.12, and gate.toml asks for gate 9.9.9 ([gate] version), so this core cannot judge it; run bin/gate, which runs the core gate.lock pins; if gate.lock still pins 0.3.12, run gate lock, which names what to take out first
   ```

   `bin/gate` goes by `gate.lock`, not by `gate.toml`. Somebody who moved the version and has not locked yet runs
   the old core with `bin/gate`, and "run bin/gate" alone would send them in a circle.
3. A commit (`--push`, `--rev`), whether its configuration reads or not:

   ```text
   gate: environment error: this is gate 0.3.12, and gate.toml of commit <full id> asks for gate 9.9.9 ([gate] version); with that commit checked out, run bin/gate, which runs the core its gate.lock pins; if that lock does not pin 9.9.9, run gate lock there and commit it
   ```

   It is true when that commit is the one checked out and when it is not, so it does not say which.

4. `lock` and `init`, when the configuration does not read:

   ```text
   gate: configuration error: <the error of today, word for word>; this is gate 0.3.12, and gate.toml asks for gate 9.9.9 ([gate] version), which may accept it: if gate.lock pins 9.9.9 already, run bin/gate; if not, take out what is refused here, run gate lock, then put it back
   ```

**The configuration error is left out of texts 2 and 3**: this core cannot judge the file, and one error with one
thing to do is clearer. **It stays in text 4**: there the user has to take the new word out, so they must know
which one it is. This is the way the guide describes already ("run `gate lock`, and only then add a key that the
new core brings"). `lock` cannot go on without a full reading, since it needs the plugins of every project.

### The code

- `crates/gate-host/src/workspace.rs`: the body of `from_snapshot` in a private function over `Arc<Snapshot>`.
  `from_snapshot` and `open` keep their signatures and results, so `git.sync-state` and the host tests that read a
  fixture with an invented version are not touched.
- `crates/gate-host/src/lock/mod.rs`, beside `check_core`:
  - `other_core(error, snapshot, running)`, private: the tolerant reading.
  - `open_snapshot(snapshot, running)`: `from_snapshot`, with text 2 or 3 in the place of a configuration error. Used by
    `gate_host::check`.
  - `open(start, running)`: the same for the working tree. Used by `list`, `explain`, `sync`, `run` and `doctor`.
  - `open_to_lock(start, running)`: the same with text 4. Used by `lock` and `init`.
  - `check_core`: text 3 for a commit; its comment says which commands compare.
- `crates/gate/src/main.rs` and `distribution.rs`: the call sites, one line each.
- `docs/guide/getting-started.md`, where the upgrade is described: what a push of a commit for another core prints
  and what to do. `CHANGELOG.md`: the changed first words, and that the exit code stays 2.

### Tests

With the built `gate`, exit code 2 and the text in each, unless another is named:

1. A root file that asks for `9.9.9` and has a hook entry this core refuses: `check`, `baseline`, `list`, `explain`,
   `sync`, `sync --check`, `sync --take-pins`, `run` and `doctor` print text 2, and the text of the configuration
   error is nowhere in it. `check --staged` does too when only the index has that file.
2. The same with the unknown word in a project's `gate.toml`, and with an error in `gate.exceptions.toml` (a later
   step): `check` prints text 2.
3. The configuration error stays word for word, compared with the whole line, for `check`, `sync` and `lock`: the
   running version; no `[gate]`; no `version`; `version = 9`; `version = "latest"`; broken TOML after a good
   `[gate]`.
4. `check --push` from a checkout with a good configuration, over a commit that asks for `9.9.9`: text 3 with the
   full id, once with an unknown word and once with a configuration that reads well. The same with the pushed commit
   checked out, and both with `check --rev`.
5. `lock` and `init` with an unknown word and `9.9.9`: text 4, with the whole error of today in it, and
   `gate.lock` keeps its bytes. With the running version: the error of today alone. With the refused word taken
   out, `lock` pins `9.9.9` from a release on a local server.
6. `git.sync-state` over a commit that asks for `9.9.9` and has an unknown word: the same answer as today, by the
   run's configuration.
7. The existing test `a_core_other_than_the_pinned_one_refuses_to_run` stays unchanged, and gets a test beside
   it: `sync --check` and `doctor` with a readable configuration for `9.9.9` print no version error, as today.

Test 1 must fail without the change for each command, and test 5 without `open_to_lock`.

### The lead's answer

Yes to the design.

1. `lock` and `init` keep the configuration error in front.
2. `sync`, `run` and `doctor` stay as they are for a configuration that reads well. Only the comment of
   `check_core` is corrected. The lead keeps a note of the rest.
3. Text 2 says what `gate lock` will do, text 3 is true for a commit that is checked out too, and text 4 says what
   to take out. Point 3 of the outcome asked the text to say that the checkout has another core; the lead dropped
   that part, since it is not always so.

## Proof

- Tests: each case of points 1 to 5, with the exit codes.
- The full round is green.

## Resume point

The short run of `288e9f8e` (clippy and the tests of `gate-host` and `gate`) is green, and the review found no fault
in the code. Its three findings are mended: the guide says when the versions are compared, the staged test reads
the file from the index alone, and this file is current. Next: the full round on the release branch and the
release with core 0.3.13.
