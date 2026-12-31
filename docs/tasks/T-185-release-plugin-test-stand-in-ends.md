# T-185: the stand-in for `bin/gate` in the release-plugin tests ends by itself

| Field | Value |
| --- | --- |
| Status | written; the whole script waits for its run on the farm |
| Release | none (test only) |
| Writer | a writer session on `task/T-185-test-stand-in-ends` |
| Reviewer | a session that did not write it; the lead decides after one fix round |
| Depends on | - |
| Touches | `actions/release-plugin/tests/bin/gate`, `actions/release-plugin/tests/run.sh` if needed, this task file |

## Goal

In the scenarios of a signal, `check` of the stand-in waits for the file `go` in the state directory
of the test. The wait has no end. When the test is stopped and its directory is removed, the file
never comes, and the process stays for ever. Two such processes were found on 2026-12-31, about 21
hours after their tests.

## Required outcome

1. The stand-in ends with an error when its state directory is gone, and after a bound of time when
   the directory is still there but `go` never comes.
2. The bound is longer than the wait of the scenario itself, so a slow machine fails no good test.
3. The scenarios of `HUP`, `INT` and `TERM` still prove what they prove today.

## Proof

- The whole test script passes.
- The stand-in, started by hand with `wait` set, ends by itself in both cases: the directory
  removed, and the bound reached. The commands and their exit codes stand in this file.

Run by hand on 2026-12-31, each in a directory of its own with `wait` set, under `timeout 170`, on a machine
with a load of about 140:

| Case | Command | Result |
| --- | --- | --- |
| the directory is removed after 2 s | `repo/bin/gate check`, then `rm -rf` of the whole case | exit 3 after 2 s, "the state directory is gone" |
| the directory stays, no `go` | `repo/bin/gate check` | exit 4 after 146 s, "go did not come" |
| `go` comes after 2 s | `repo/bin/gate check`, then `: > state/go` | exit 0 after 2 s |

The bound is 600 waits of 0.1 s, at least a minute. The scenario gives `check` 300 such waits to start and writes
`go` right after it sees that. Both count waits and not seconds, so a slow machine stretches both.

## Resume point

2026-12-31: written and proven by hand. `run.sh "puts the files back"` exits 0 with 11 passed, `HUP`, `INT` and
`TERM` among them. The whole script did not end within 175 s on the loaded machine, so it runs
on the farm. Next: that run, then the review.
