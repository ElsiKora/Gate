# T-185: the stand-in for `bin/gate` in the release-plugin tests ends by itself

| Field | Value |
| --- | --- |
| Status | open |
| Release | none (test only) |
| Writer | not assigned |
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

## Resume point

Not started.
