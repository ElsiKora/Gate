# T-127: The staged check refuses a commit whose index is not whole files

| Field | Value |
| --- | --- |
| Status | planned |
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

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny and the release build.
  Run tests with `-j 4` and `-- --test-threads=4`.
- Each exit code is read from cargo's own status, on the line right after the cargo call.
- The design, the tests added and the round's exit codes are in this file.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: planned by the lead. Next: the writer writes the design and messages the lead.
