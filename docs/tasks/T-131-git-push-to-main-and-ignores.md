# T-131: `git` judges a push to main, default ignores read the header, branch ignores by pattern

| Field | Value |
| --- | --- |
| Status | planned |
| Release | next `git` (0.3.2) |
| Writer | a writer session on `task/T-131-git-push-to-main-and-ignores` |
| Reviewer | an independent review session |
| Depends on | `main` at `651f7623` or later |
| Touches | `plugins/git` (`git/commit-message`, `git/branch-name`, the shared history helpers, their pages and tests), `plugins/git/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

A consumer ran `git/commit-message` over 14,008 commits. It never refused a message the
consumer's own tools passed. It also found three gaps, which the lead confirmed in the source:

1. **A push to main in CI judges no message.** `pushed()` in `plugins/git/src/commit_message.rs`
   takes the commits the head adds to main (`ahead(main, head)`). In the hook, main is the remote's
   old tip. In CI after the push, `refs/remotes/origin/main` already is the pushed head, so the set
   is empty. Reproduced by the consumer: a bad message pushed to main gives 0 errors in CI and 2 in
   the hook. Check every other rule that uses `ahead()` on a push the same way.
2. **The default ignores pass too much.** As in commitlint, the default ignores
   (`Merge ... into ...`, `Merge branch ...` and the others) match any line of the message. So one
   body line such as `Merge this into that` turns every check of that message off. A gate should
   ignore a message only by its header. This is a deliberate difference from commitlint: the rule
   page and the changelog say so.
3. **`git/branch-name` `ignore` takes exact names only.** So for `dependabot/...` the consumer's
   whole `pattern` has to admit Dependabot's names, and the clear message for a wrong name is lost.
   Add ignoring by regular expression.

## Scope

1. Design first. Write the shape in this file and message the lead before any code.
   - **Push to main.** Which commits a push to main judges: the pushed range `base..head`, with the
     ignores. What happens when the base is unknown or zero: a new branch takes main's own rule.
     How this keeps a branch push unchanged: still `main..head` within the range.
   - **Default ignores.** The forms, matched against the header only. Say which consumer message
     that passed before would now be judged.
   - **Branch ignores.** The option name, for example `ignore-patterns`. It is anchored like
     `pattern`. A name it ignores still meets `prohibited`.
2. After the lead's yes, implement it. Write tests for each:
   - a bad message pushed to main, with the main reference already at the head, as in CI;
   - the same push in the hook;
   - a body line in a merge form, no longer ignored;
   - a real merge header, still ignored;
   - a Dependabot branch ignored by pattern, and one name that is both ignored and prohibited.
3. Update the rule pages, and add an `## Unreleased` section to `plugins/git/CHANGELOG.md`. The
   section says which findings can newly appear.
4. Change nothing in the core or the interface. A push with no changed file is T-132.

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny, the release build and the
  `git` component. Run tests with `-j 4` and `-- --test-threads=4`.
- Each exit code is read from cargo's own status.
- The agreed design, the tests and the round's exit codes are in this file.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: planned by the lead. Next: the writer writes the design and messages the lead.
