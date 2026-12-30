# T-158: Tests of `gate` that write a script and run it do not meet "Text file busy"

| Field | Value |
| --- | --- |
| Status | planned, after the second batch |
| Release | none: tests only |
| Writer | a writer session on `task/T-158-busy-scripts-in-gate-tests` |
| Reviewer | an independent review session |
| Depends on | T-146, T-148, T-153 and T-157 merged (they edit the same test files) |
| Touches | `crates/gate/tests`, `docs/plan.md`, this task file |

## Goal

T-150 fixed a race in the tests of `gate-host`: Linux refuses to run a file while any process holds it open
for writing, and a child that another test forks at that moment does. The tests of `crates/gate` write
scripts and let a child run them, so by the source they have the same race. No failure is recorded.

T-150's file lists the places in `cli.rs`, `plugins.rs` and `distribution.rs`. A child runs those files, so
there is no single place to try again.

## Scope

1. Let a child write each script, so that the test's own process never holds it open for writing. One
   helper does it, and every listed place uses it.
2. Look for places added since the list was written.

## Done when

- One round on the farm exits 0 on the pushed tip, and 50 runs of each of the three test binaries pass.
- No tag is pushed.

## Resume point

2026-12-30: planned by the lead, from T-150.
