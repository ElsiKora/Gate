# T-127: The staged check refuses a commit whose index is not whole files

| Field | Value |
| --- | --- |
| Status | in progress |
| Release | next core (0.3.8) |
| Writer | a writer session on `task/T-127-whole-file-staging` |
| Reviewer | an independent review session |
| Depends on | `main` at `3b8c83a0` or later |
| Touches | `crates/gate-host` (change selection from git, the staged check and `gate run --staged`), the configuration schema and its guide, `CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

`check --staged` reads the index, and `gate run <step> --staged` gives external tools the staged
paths. An external tool reads the working tree. So a commit can pass on content it does not hold,
and the content it does hold can go unchecked, when:

- a file is partly staged: the index and the working tree differ for a staged path;
- a path is an intent-to-add entry (`git add -N`): the index names it with no content;
- the commit does not use the repository's own index: `git commit <path>`, `-a`, `-i`, `-o` and
  `-p` give the hook a temporary index in `GIT_INDEX_FILE`.

Consumers keep a script in their pre-commit hook that refuses these three cases. The core should
refuse them itself, once a repository names the refusal in `gate.toml`, so the script can go.

## Scope

1. Design first. Before any code, write the shape in this file and message the lead:
   - **How `gate.toml` turns it on.** For example a key under `[hooks]`, or a `check` and `run`
     argument that a hook entry names. It is off by default; a repository without it behaves
     byte for byte as before.
   - **What a refusal is.** A refusal names each path, or the temporary index, and says what to do:
     stage whole files with `git add <file>`, then commit with plain `git commit`. Choose its exit
     code and its place in the text and JSON reports so it fits Gate's existing classes of error,
     and justify the choice in this file.
   - **Where it applies.** At least `check --staged` and `run ... --staged`, in a hook and by hand.
     Say what happens outside a commit hook, where git sets no `GIT_INDEX_FILE`.
   - **How each case is detected.** `GIT_INDEX_FILE` against the repository's own index, resolved as
     git resolves it. A path staged (`diff --cached`) that also differs in the working tree
     (`diff`, no renames). Intent-to-add entries (`--ita-visible-in-index` against
     `--ita-invisible-in-index`). Name edge cases: renames, deletions, submodules, sparse checkout,
     a linked worktree's index, `core.autocrlf`.
2. After the lead's yes, implement it in the core. The core names no language and no tool; this is
   git change selection, which is the core's own.
3. Tests, each against a real temporary repository:
   - each of the three cases is refused, with the message;
   - whole-file staging passes;
   - each form of `git commit` that brings a temporary index is refused in a real pre-commit hook;
   - the refusal is off by default;
   - a rename, a deletion, and a file staged whole and then edited again.
4. The configuration guide gets a section, with the commands that pass and the ones that are
   refused. `CHANGELOG.md` gets an `## Unreleased` entry.
5. No other change. No plugin, and no change to the plugin interface.

## Design

Approved by the lead at `27820fa8`, with the additions below. The git answers below were read with git 2.54.0 in
throwaway repositories.

### How it is turned on

```toml
[staged]
whole-files = true
```

A new root-only table, `[staged]`, with one key, `false` by default. Without it, or with `false`, no
extra git command runs and every output and exit code stays as it is.

- Not under `[hooks]`: with `[hooks]`, `gate sync` takes over `core.hooksPath`, so a repository whose
  hooks run through another manager, which leaves `[hooks]` out, could not use it.
- Not an argument: `check` and `run` would each need it in every hook entry and hand-written hook,
  and one forgotten entry would leave the gap open without a word.
- Not a level in `[rules]`: the core's own rules take only `norm` and `norms` there.

`check --staged` reads the key from the index, as it reads the whole configuration; `gate run` reads
it from the working tree, as it does today.

### What a refusal is

A finding of a new core rule, `gate/whole-files`, always an error, one per path or index:

| Aspect | Location | Message | Help |
| --- | --- | --- | --- |
| `partly-staged` | the path | the staged content differs from the working tree, so a tool that reads the file checks content the commit does not hold | stage the whole file with `git add -- <file>`, then commit with plain `git commit`; a submodule has its own message and help |
| `intent-to-add` | the path | `git add -N` names the file in the index without its content, so the commit leaves it out | the same |
| `temporary-index` | none | the commit uses a temporary index, `<file>`, not the repository's own; `git commit <path>`, `-a`, `-i`, `-o` and `-p` make one | stage whole files with `git add <file>`, then commit with plain `git commit` |

**Exit code 1**, not 2. Exit 2 is a wrong configuration or a failed environment, and it ends a run with
one line on stderr and no report. Here both are fine: the change is what is wrong, several paths can be
wrong at once, and the developer fixes them as any finding. So:

- `check --staged` adds the findings to its report. Text, JSON, SARIF and GitHub output print them as
  they print any finding, and no format gains a field. The other rules still run: they read the index
  that is being committed, so what they say is true, and one run says everything.
- As with `gate/budget`, no exception, baseline entry, `--rule` or `--skip-rule` removes them. The
  root's `[rules]` can give the rule `norm` and `norms`.
- `gate run` has no findings today. It prints the same finding lines on stdout, runs no step, installs
  no tool, ends with `gate run <name> (<mode>): refused, no step ran` and exits 1, as when a step
  fails.
- A failure with exit 2 (a `gate.toml` that does not load, a lock that does not match) still comes
  first: without a configuration there is no switch to read.

### Where it applies

- `gate check --staged`, also with `--changed --base`: every run whose source is the index. Not
  `--list-changed-projects`, which runs no rule and only answers which projects a change selects.
- `gate run <name> --staged`, and `gate run <name>` when a step it is about to run has
  `files = "staged"`: a hook entry `run format` hands out staged paths without `--staged`.
- Nothing else: `check` of the tree, `--rev`, `--push`, `--commit-message`, `sync` and `baseline` do
  not read the index as a commit.

It makes no difference who starts the run, a hook or a person; `--hook` is not read. By hand, git sets
no `GIT_INDEX_FILE`, so the run uses the repository's own index: the first two cases are refused and
the third cannot occur. A `GIT_INDEX_FILE` that a person sets to another file is refused as in a hook.

### How each case is detected

Paths come from three listings, each run with `diff.autoRefreshIndex=true` and
`--name-only -z --no-renames --ignore-submodules=dirty`:

- S: `git diff --cached --ita-invisible-in-index`, what the commit changes;
- V: `git diff --cached --ita-visible-in-index`, the same and the intent-to-add entries;
- W: `git diff`, where the working tree differs from the index.

**Partly staged** is S and W. **Intent to add** is V without S. `git status --porcelain=v2` would answer
in one call, but it shows an intent-to-add entry whose file was deleted as a plain deletion.

**Temporary index**: `git rev-parse --absolute-git-dir --git-path index` gives the git directory and the
index git uses, `GIT_INDEX_FILE` included. The repository's own is `index` in that directory. Both
are compared with links resolved, a relative answer from the repository top. In a hook, plain
`git commit` and `--amend` set `.git/index`; `-a`, `-i` and `-p` set `.git/index.lock`; `<path>` and
`-o` set `.git/next-index-<pid>.lock`. The variable being set is therefore no sign by itself.

| Case | Result |
| --- | --- |
| staged whole; or only its timestamp changed since | passes |
| staged whole, then edited, deleted, or `chmod`ed | refused, partly staged |
| staged, then put back to the committed content in the working tree | refused, partly staged |
| another file edited and not staged; an untracked file | passes: the commit does not touch it |
| rename staged with `git mv` | passes, as a deletion and an addition; edited afterwards, the new path is refused |
| deletion (`git rm`), and `git rm --cached` that keeps the file | passes: the index holds no content to differ |
| intent to add over a path `HEAD` has | refused, partly staged (its removal is staged and the file differs) |
| unmerged path | `check --staged` stops with exit 2 as today; `gate run --staged` refuses it as partly staged |
| submodule | compared by commit: refused when its checked-out commit is not the staged one, because it moved after it was staged or because a merge staged the other branch's commit; its help names both ways out, `git submodule update --checkout` and `git add`; changes inside it, which `git add` cannot stage, pass; an `ignore` setting does not hide it |
| sparse checkout, a staged path outside it | passes: git reports no difference, and no step gets the path, since there is no file |
| `git update-index --assume-unchanged` or `--skip-worktree` | passes: git was told not to look |
| linked worktree | its own index, `.git/worktrees/<name>/index`, is the repository's own index there |
| `core.autocrlf`, `.gitattributes`, a clean filter | git compares what `git add` would store, so line endings alone are no difference |

**Limit**, for the guide: a tool that reads more than the staged paths, such as a type checker, still
sees unstaged edits of other files.

### Tests

Against real temporary repositories, in the command-line tests, since the third case needs the
process environment and a real `pre-commit` hook: each case with its message, `check` and `run`; each
form of `git commit` in the hook, plain and `--amend` passing; off by default, with the same report as
without the table; a rename, a deletion, whole then edited; a linked worktree; a step with
`files = "staged"` and no `--staged`; no step run after a refusal; JSON output; `--skip-rule` and an
exception that do not remove it; the key outside the root file.

### The lead's answer

Yes to the name `[staged] whole-files`, to exit 1 as findings with the check's other rules still
running, and to covering `gate run <name>` without `--staged` when a step has `files = "staged"`.
Refusing `git commit -a` is intended. Added:

1. The guide says the refusal must come before a tool that stages files itself: after its `git add` a
   partly staged file looks whole. The hook's first gate command runs before the tool, as
   `gate run <name> --staged` with the tool as its step, or as `gate check --staged` ahead of it.
2. The guide says a step that finds the staged files on its own has no `files = "staged"`, so it needs
   `--staged` on the command line.
3. A test: `gate run <name> --staged` whose step stages files itself, with a partly staged file: the
   step does not run and the index stays as it was.

Merge order in `crates/gate-host`: T-135 first, then T-132 and this task, whichever is green earlier;
the other rebases.

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny and the release build.
  Run tests with `-j 4` and `-- --test-threads=4`.
- Each exit code is read from cargo's own status, on the line right after the cargo call.
- The design, the tests added and the round's exit codes are in this file.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: the design is approved, and the code, the tests, the guide, the architecture note and the
changelog entry are pushed. The build farm at `d215250c`: `cargo test --locked -p gate-host` exit 0, 247
passed; `cargo test --locked -p gate` with the filters `stag whole index hook` exit 0, 24 passed; clippy
exit 101 on one unnecessary qualification, removed in `43152e94`.

The independent review of `43152e94` found 1 M, 1 S and 7 N. The one fix round is written:

- M1: a submodule has its own message and help, which name the way to each commit; a test makes a real
  merge that moves one, under `update = none`, which only `--checkout` overrides.
- S1: the listings run with `diff.autoRefreshIndex=true`, tested with a new timestamp.
- N1 to N5 and N7: the help names one path to git, whatever its name; the guide names the cases that
  pass; the core's rules "cannot be chosen or skipped"; a failing `git rev-parse` says what git said; the
  four promises have tests.
- N6 is left: the lead keeps the table in `docs/plan.md`.

The fix round is not compiled or tested yet. `origin/main` with T-135 is merged in, at the lead's word
without a rebase, so the reviewed commits keep their ids. Next: one full round on that tip, started by
the lead.
