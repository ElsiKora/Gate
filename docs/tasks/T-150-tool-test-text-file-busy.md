# T-150: The test that runs an installed tool no longer meets "Text file busy"

| Field | Value |
| --- | --- |
| Status | planned, after the first batch (T-127 to T-135) |
| Release | none: tests only |
| Writer | a writer session on `task/T-150-tool-test-text-file-busy` |
| Reviewer | an independent review session |
| Depends on | nothing |
| Touches | `crates/gate-host/tests/host/tools.rs` and its helpers, `docs/plan.md`, this task file |

## Goal

`tools::a_matching_download_is_installed_once_and_then_served_from_the_cache` installs an executable
and runs it. The tests of that binary run in parallel in one process. While the file is open for
writing, another test may fork a child, which holds the file until it starts its own program, and
Linux then refuses to run the installed one: "Text file busy", os error 26.

Measured on the farm for release 0.3.8: 1 of 40 runs of the whole test binary failed so, and 0 of 100
runs of the test alone. `gate run` is not affected: it installs its tools before any step runs, and
starts no other child meanwhile.

## Scope

1. Make the tests that run an installed file immune, for example by trying again on this one error
   within a short limit. The core does not change.
2. Look for other tests of the workspace that write a file and run it.

## Done when

- 200 runs of the test binary on the farm pass.

## Resume point

2026-12-29: planned by the lead, from T-149.
