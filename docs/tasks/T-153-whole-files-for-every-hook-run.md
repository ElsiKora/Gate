# T-153: The staged index is judged in every hook run, whatever a commit touches

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, not released yet) |
| Release | a later core |
| Writer | a writer session on `task/T-153-whole-files-for-every-hook-run` |
| Reviewer | an independent review session |
| Depends on | nothing |
| Touches | `crates/gate-host`, `crates/gate`, their tests, the configuration guide, `CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

The guide advises `gate run <name> --staged` before a tool that stages files itself, with the tool as a
step. A consumer's trial of 0.3.8 found where that falls short:

- With `--staged`, a step of the root project is left out when the commit touches no file of that
  project. A commit that touches a nested project alone then runs no lint-staged.
- Without `--staged`, `[staged] whole-files` judges the index only when a step has `files = "staged"`.

The consumer now puts an empty step with `files = "staged"` in front of the suite, only to have the index
judged. No configuration should need that.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Compare at least:
   the switch on a suite; the index judged in every `gate run` that a commit hook starts; and a step
   that runs whatever the commit touches. Say what a run by hand does in each, and what changes for a
   repository that already sets `whole-files`.
2. After the lead's yes, implement it, with tests for a commit that touches a nested project alone.
3. Correct the guide's advice, including the case above.

## Design

Approved by the lead at `48b1bbc6`, with the additions under "The lead's answer". The git answers below were read with git 2.54.0 and the released core 0.3.8 in
throwaway repositories: a hook of every kind that prints `GIT_INDEX_FILE`, and a root project with a
nested project `web`.

### What happens today

`[staged] whole-files = true`, a root step `fix` that stages files itself, and a commit that touches
`web` alone:

| Hook entry | `web/a.txt` staged whole | `web/a.txt` staged in part |
| --- | --- | --- |
| `run fix --staged` | 0 steps: the root project has no change, so `fix` is left out | refused |
| `run fix` | `fix` runs | `fix` runs, stages the rest, and the commit holds it; the same with `git commit -a` |

So the first entry runs too little and the second refuses nothing. The step is left out only where the
root is a project; the steps of a root that is none run on any change.

### The shapes compared

| Shape | In a hook | By hand | Verdict |
| --- | --- | --- | --- |
| A. A switch on a suite or step | judged where the switch is set | the same, so a run by hand of that suite is refused too | no: one entry without it leaves the gap open without a word, which is why T-127 has no argument either |
| **B. Every `gate run` that a commit hook starts** | always judged | as today | **recommended** |
| C. A step that runs whatever the commit touches, used with `--staged` | judged, and the step runs | the same with `--staged` | no: a new key, and an entry without `--staged` stays open |
| D. Every `gate run`, hook or not | always judged | refused while any staged file is edited | no: `gate run unit` by hand reads the working tree on purpose |

### How B knows a commit hook

Git says so. `git commit`, and the commit that a merge, a rebase or a cherry-pick makes, sets
`GIT_INDEX_FILE` for its hooks, to the repository's own index too:

| Set | Not set |
| --- | --- |
| `pre-commit`, `pre-merge-commit`, `prepare-commit-msg`, `commit-msg`, `post-commit` | `pre-push`, `pre-rebase`, `post-merge`, `post-checkout`, `post-rewrite`, the three hooks of `git am`; a shell |
| the editor `git commit` opens for the message | the command of `git rebase --exec` (also `-i`), `git bisect run`, a shell alias (`alias.x = !...`, also with staged and unstaged edits); all three in a linked worktree too |

The other way is `gate run --hook`, as `check` has it, which the generated hooks would pass. It is
explicit, and it could be left out of `prepare-commit-msg` and `post-commit`. But a hook written by hand
without it would stay open without a word, and `gate sync` would rewrite the hooks of every consumer
that has a `run` entry. The variable needs neither, so B reads the variable.

### Behaviour

`gate run <name>` judges the index, when the root sets `whole-files`, if one of these holds:

1. `--staged` is passed (as today);
2. a step it would run has `files = "staged"` (as today);
3. `GIT_INDEX_FILE` is set and the run has no `--push` (new). A `git push` in a `post-commit` hook hands
   the variable on to `pre-push`, and a pushed range is not the commit being made.

- Which steps run does not change. `--staged` still limits the run to the projects the commit touches.
- No option, key, finding text, exit code or report field is added or changed. A refused run without
  `--staged` ends as it does today for case 2: `gate run fix (tree): refused, no step ran`.
- `gate check` does not change. `check --staged` always judges. `check` of the tree and
  `check --commit-message` read no index and stay as they are.
- Without `whole-files`, no git command is added and nothing changes.

By hand, git sets no variable, so `gate run fix` runs as today, partly staged files or not.

### What changes for a repository that sets `whole-files`

- A `run` entry without `--staged`, in a hook of a commit, now refuses what `check --staged` refuses.
  Where `check --staged` or `run ... --staged` comes first in the hook, that one has refused already.
- One new refusal after such a check: a step edits a staged file and does not stage it, and a later
  `run` follows. The commit does not hold what the later step would read, so the refusal is right.
- An entry whose only purpose is to have the index judged can go.
- `gate sync` rewrites nothing.

### What stays unseen, and what is judged too often

- `git hook run` sets no variable, and git gui starts its hooks with it. A `run` entry there is judged only
  as by hand, so the guide puts `check --staged` before it.
- `git commit --no-verify` skips `pre-commit` and `commit-msg`, as always. Git still runs
  `prepare-commit-msg`, so `git commit -a --no-verify` is refused by a `run` there. In `post-commit` the
  commit is made: a `run` there refuses only for what is left in the index. Gate cannot tell these
  hooks from `pre-commit`, since git names the hook nowhere.
- `post-index-change`, which `[hooks]` cannot name, gets the variable in `git stash`; so does
  `git filter-branch --tree-filter`. Left as it is: both are rare, and only a hand-written call to
  `gate run` meets them.
- A cherry-pick that moves a submodule leaves its checkout behind, as a merge does, so a `run` in
  `prepare-commit-msg` refuses it.
- A tool that edits staged files and calls `gate run` itself before it stages them is refused in that
  inner run. lint-staged with a `gate run` among its tasks does this. `env -u GIT_INDEX_FILE bin/gate run
  <name>` is the way out: the outer run has refused a temporary index already, so git finds the same one.
- `git am` runs its hooks without the variable, and it commits whole files only.

### Code

- `RunRequest` gets `commit_hook: bool`, read from the environment in `crates/gate/src/main.rs`, as
  `heavy_wrapper_env` is, so the library reads no environment.
- `refusals` in `crates/gate-host/src/run/mod.rs` gets the third condition. `staging.rs` does not change.
- The description of `whole-files` in the JSON Schema (`config/file.rs`) names the third case.

### The guide

"Before a Tool That Stages Files" advises, after the review:

```toml
[steps]
fix-staged = { run = "pnpm lint-staged" }

[hooks]
pre-commit = ["check --staged", "run fix-staged", "check --staged"]
```

The text then says:

- The first check refuses an index that is not whole files, whoever starts the hook; the last one checks
  what the tool changed. The cost is one more check, with the cache.
- Leave `--staged` off a step of the root that finds the staged files on its own. With it, the step is
  left out when the root is a project and the commit touches only projects nested in it.
- By hand, `gate run fix-staged` refuses nothing; add `--staged` for that.

The list of what the key covers, the `[steps]` paragraph, and "Whole files" in the architecture get the
same rule. The two cases judged too often go into the guide's list.

### Tests

In `crates/gate/tests/cli.rs`, against real repositories and a real hook, with a root project and a
nested project:

1. `run fix` in `pre-commit`, a commit that touches the nested project alone: staged in part, it is
   refused, the step does not run and the index stays as it was; staged whole, the step runs and the
   commit is made.
2. The same entry refuses each form of `git commit` that brings a temporary index: the existing test
   gets a third hook, `run all`.
3. `run fix --staged` on the same commit staged whole: 0 steps, as the guide says.
4. By hand, `run fix` on a partly staged file runs. The existing tests hold this and stay.
5. A `run` in `commit-msg`, and in `prepare-commit-msg` with `git commit -a --no-verify`, is refused; in
   `post-commit` it runs. In `pre-merge-commit`, a merge that moves a submodule is refused. That merge is
   how the hook is reached with such an index: git refuses to start a merge over an intent-to-add entry,
   and `git merge --continue` runs `pre-commit` instead.
6. With `GIT_INDEX_FILE` set, `run --push` is not judged and `run --changed --base` is.
7. Without the key, a `run` in the hook runs, and git is not asked (`GIT_TRACE`).
8. A step with `files = "staged"` and an empty command in front of a suite, the consumer's workaround:
   refused in the hook and by hand, and the suite runs when all is staged whole.
   This passes on 0.3.8 too: the test holds what must not break.
9. The hook the guide advises, started with `git hook run`: refused, the tool does not run and the index
   stays as it was. With `git commit` and all staged whole, the commit holds what the tool staged.
10. A `gate run` inside a step that edited a staged file is refused, and passes with
   `env -u GIT_INDEX_FILE`.

### The lead's answer

Yes to shape B and to the variable: a flag that someone forgets leaves the same gap. A sentence in the
guide is enough for `prepare-commit-msg` and `post-commit`. Added: the check of `git rebase --exec`,
`git bisect run` and a shell alias, none of which sets the variable; who is newly refused, in the
changelog; and the test of the consumer's workaround.

### The review and the fix round

The review of `66193c22` found no fault in the code and one that matters in the advice (M1): git gui starts
hooks with `git hook run`, without the variable, so the hook the guide first advised let a partly staged
file through, where `run fix-staged --staged` had refused it. Tried with the released 0.3.8: with
`git hook run`, the first hook left the unstaged edit in the index and exited 0, and the hook advised now
exited 1 and left the index alone. S1, N1 to N4 are taken too; `post-index-change` (N1) stays as it is.

## Done when

- One round on the farm exits 0 on the pushed tip.
- No tag is pushed. The lead releases.

## Results of the final round

Thirteen tasks went through one full round together, joined on `task/T-146-merge` at `93f3ba84`: T-136 to
T-140, T-143 to T-147, T-152, T-153 and T-157. On the farm, with git 2.54.0 (2026-12-30), every step exits 0:
`cargo fmt --all --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`,
`cargo deny --locked check`, the release build, the components of `frontend`, `git`, `ledger`, `nestjs` and
`typescript`, and `cargo test --locked` for the whole workspace: 2,027 passed, 0 failed, 7 ignored.

## Resume point

2026-12-30: merged by the lead. The release is v0.3.9 and its plugins, T-164.
