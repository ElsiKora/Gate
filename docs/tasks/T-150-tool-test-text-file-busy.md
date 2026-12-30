# T-150: The test that runs an installed tool no longer meets "Text file busy"

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, tests only) |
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

## Cause

`install_for` copies the download with a write handle of the test's own process and closes it before it
returns. The other tests of the binary start `git`, `sh` and `tar` from the same process. A child forked
between the open and the close inherits the write handle and keeps it until it starts its own program,
because the handle is only closed on exec. Linux refuses to run a file that any process holds open for
writing, and answers error 26.

The process that installed the file has closed it before the test goes on, so no child forked later can
inherit it. The refusal therefore ends by itself, and once the file has run it cannot come back.

## Fix

`output_of` in `tools.rs` runs an installed file and tries again on `ExecutableFileBusy` alone, every
5 ms and for 10 s at most; any other error fails the test at once. Four tests run an installed file:

- `a_matching_download_is_installed_once_and_then_served_from_the_cache`, the one that failed;
- `a_changed_unpacked_executable_or_link_is_replaced_by_the_verified_one`;
- `two_concurrent_first_installs_both_succeed_with_one_complete_entry`;
- `a_run_installs_only_the_tools_of_the_steps_that_run_and_each_step_sees_its_own`. Here the step's shell
  runs the file and does not try again, so the test runs each tool once through `output_of` after its
  install and before the step.

## Other tests that write a file and run it

Read in the source, not measured. No other test of `gate-host` runs a file it wrote. In `crates/gate/tests`
the test writes a script itself and a child runs it, so the same race exists; the start of `gate`, `git` or
`sh` lies between the two, which makes it less likely. No failure of these is recorded.

- `cli.rs`: the launcher `bin/gate` where a hook or a job's command runs it, the heavy wrappers, the
  stand-in git of `doctor_asks_for_the_git_the_readme_names`, the `pre-commit` hook of `pre_commit`.
- `plugins.rs`: the launcher and hooks of `the_commit_msg_hook_checks_the_message_being_written` and
  `a_pre_commit_hook_that_skips_main_history_does_not_run_it`, the git wrapper of the merge answers, the
  stand-in git of `check_merges_with_git`.
- `distribution.rs`: the stand-in `gh`, `curl` and git. The core archive is not affected: another process
  unpacks it.

These have no single place to try again, because a child runs the file. They would be immune if a child
also wrote it (`sh -c 'cat > "$1" && chmod 755 "$1"'`): the test's process then never has a write handle to
inherit. That is T-158, after the branches that edit these files are merged.

## Done when

- 200 runs of the test binary on the farm pass.

## Results of the final round

On the farm, at `5c588d93`, with git 2.54.0 (2026-12-30):

- `cargo clippy --locked -p gate-host --all-targets -- -D warnings` exits 0;
- `cargo test --locked -p gate-host --test host`: 197 passed, 0 failed;
- the built test binary, whole, 200 times with 4 threads: no "Text file busy", no other failure, 507 s.
  Before the change it was 1 of 40.

The lead read the change as its reviewer. It touches one test file, so no full round was run for it alone;
the rounds of the tasks after it include it.

## Resume point

2026-12-30: merged by the lead. The release is none: only a test changed.
