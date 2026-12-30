# T-158: Tests of `gate` that write a script and run it do not meet "Text file busy"

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30) |
| Release | none: tests only |
| Writer | a writer session on `task/T-158-busy-scripts-in-gate-tests` |
| Reviewer | an independent review session |
| Depends on | T-146, T-148, T-153 and T-157 merged (they edit the same test files) |
| Touches | `crates/gate/tests`, this task file |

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

## The helper

`write_script(path, contents)` in `crates/gate/tests/support/script.rs` starts one `sh`, which writes the
file with its own `printf` and then sets the mode 755:

```sh
printf %s "$2" >"$1" && chmod 755 "$1"
```

- The test's process never opens the file, so a child that another test forks has no handle to inherit.
  `sh` has closed the file and ended before the helper returns.
- The text is an argument and not the child's standard input. A pipe would be one more open file that a
  forked child can inherit, and `cat` would then wait for that child. The largest text is the launcher.
- The three files use this one helper. `cli.rs` has `Repo::script` for a path of the repository.

Every script that a test of `cli.rs`, `plugins.rs` or `distribution.rs` makes executable goes through it,
those that no child runs included (a launcher that `gate doctor` only reads, the core of the test
archive), so that there is one way to write one.

The test's process still writes a few scripts itself, and none of them can be busy: a shell reads the file
(`sh bin/gate`), only `gate doctor` reads it, or the launcher replaces it by a rename before it runs (the
core a test tampers with).

Added since T-150 listed the places, or not named there:

- `cli.rs`: the hooks of `git_hook`, the launcher and the hook of
  `a_check_before_a_tool_that_stages_files_refuses_when_git_does_not_mark_the_hook`;
- `plugins.rs`: the `pre-commit` hook that leaves the `git` rules out and has `[staged] whole-files`.

`node.rs` and `release.rs` write no script. What still sets a mode in the test's process is no file that
runs: the page whose mode a test stages, and a cache directory made read-only.

## Done when

- One round on the farm exits 0 on the pushed tip, and 50 runs of each of the three test binaries pass.
- No tag is pushed.

## Results of the final round

- **The short run on `9497be85`** (2026-12-30, on the farm): clippy exits 0, and the tests of `cli`, `distribution` and
  `plugins` pass: 364, none failed.
- **The full round on `9f2527c9`**, joined with T-167: fmt, clippy, `cargo deny`, the release build and every test of the
  workspace exit 0; tests passed 2040 failed 0 ignored 7.
- **The independent review of `9497be85`**: merge, one minor point and one small one, both in this file and taken in.
- **50 repeated runs of each binary on `9497be85`**, on the farm, with eight test threads: `cli` in 182 s, `distribution` in 2,058 s and
  `plugins` in 5,405 s (two jobs of 25). None of the 150 runs failed, and none met "Text file busy".

## Resume point

2026-12-30: merged by the lead. The release is none: tests only. The repeated runs passed the same day.
