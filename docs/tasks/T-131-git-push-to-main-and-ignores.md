# T-131: `git` judges a push to main, default ignores read the header, branch ignores by pattern

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-29, not released yet) |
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

## Design (accepted by the lead)

### 1. A push to main

`pushed()` keeps its two sets and gains one case. With `M` the commit `main_reference` names, `head`
the pushed tip and `base` the target's old tip:

| Target of the push | Main already holds `head` (`head` is `M` or an ancestor of it) | Commits judged |
| --- | --- | --- |
| a branch that is not main | either | `M..head`, and within `base..head` when there is a base: unchanged |
| main (`Settings::is_main`) | no: the hook, a pull request's run in CI | the same set: unchanged |
| main | yes: CI after the push | `base..head`, without the commits up to `activation` when it is an ancestor of `head` |
| main, no base | yes | `activation..head` when `activation` is set and is an ancestor of `head`, else every commit of `head` |

- **Why not `base..head` for every push to main.** The generated workflow gives a pull request's run
  the target `refs/heads/main`, with `pull_request.base.sha` as its base. That base can be older than
  main's tip, so `base..head` can hold commits main gained since, which the pull request's author
  cannot reword. There main does not hold the merge commit yet, so `M..head` leaves them out.
- **"Or an ancestor", not only "is".** By the time the job fetches, a later push can have moved main
  on, and a job can be run again days later. Both then judge the same commits as the first run.
- **No base.** The core gives the plugin no base both for a new branch (zeros) and for an old tip the
  clone does not hold (a force push replaced it), so the rule cannot tell them apart. A new branch
  that is not main judges `M..head`, as now. Main takes the rule main has in this plugin: its history
  since `activation`. Without `activation` nothing bounds it, so the whole history is judged rather
  than none of it.
- **The hook gains too.** With `main = ["refs/heads/main"]`, or before `origin/main` exists, `M` in
  the hook is the local main, already at the pushed head, so the hook judged nothing either. It is
  the same case, and the table covers it.
- **Ignores, options, order, keys and help** are those of any pushed commit. The help already offers
  an exception by id for a commit others have. The next push starts at this head, so it does not
  judge the commit again.

**The other rules.** `ahead()` has two callers: `pushed()` and `History::read`, which `git/no-ci-skip`
and `git/main-history` use. `History::read` takes the pushed head as main and reads
`activation..head` before it adds `ahead()`, so a push to main in CI leaves out no commit there. Its
code does not change. A test pins it for `git/no-ci-skip`, with the main reference at the head.

### 2. Default ignores

`ignored()` takes the header the rule already parses (the first line that is no comment, after
leading line breaks), not the raw message. The forms stay the same and each is matched at the start
of that header: `Merge pull request`, `Merge branch `, `Merge tag `, `Merge ... into ...`,
`Merge remote-tracking branch`, `Merged ... in ...`, `Merged PR ...: `, `Automatic merge`,
`Auto-merged ... into ...`, `Revert `, `Reapply `, `amend!`, `fixup!`, `squash!` and a version header.
Only the first four matched any line until now.

- **Judged from now on:** a message whose header is no such form and which has a line below it that
  begins `Merge branch `, `Merge pull request` or `Merge tag `, or begins `Merge ` and has ` into `
  later. For example `update things`, a blank line, then `Merge this into that`: it passed, and now
  gets `type-empty` and `subject-empty`. So does a merge whose subject is wrapped before `into`
  (`Merge a long name`, next line `into main`).
- **Ignored from now on:** a message whose ignored header stands below a comment or a blank line,
  such as a blank line and then `fixup! ...`. The forms tied to the start of the message missed it.
  Git removes a blank line at the start before it stores a commit, but keeps a `#` line given with
  `-m`, so a pushed commit can be such a message too, though rarely.
- **`ignores` does not change.** Those patterns are the consumer's own and are searched in the whole
  message; `^` anchors at its start. The page will say that the two differ, and advise `^`.
- `prohibited-trailers` and `prohibited-body-lines` still check an ignored message.
- Measured on this repository with a script over `git log --all --format=%B`: of 1,560 messages, none
  passes today only by a body line.

The page's list of differences from commitlint and the changelog both state this one.

### 3. Branch ignores

`ignore-patterns`: a list of regular expressions, empty by default.

- Read like `pattern`: the same JavaScript subset, searched anywhere in the name unless anchored with
  `^` and `$`. `ignore-patterns = ["^dependabot/"]` is the page's example.
- It stands where `ignore` stands in the order: `prohibited`, then `ignore` or `ignore-patterns`, then
  the lengths, then the name. So a name it matches passes the lengths, and a hook still refuses it
  when it is in `prohibited`.
- A pattern that does not compile is a configuration error naming the option and the text. So is an
  empty pattern, which would ignore every branch.
- `ignore` keeps exact names and its default (`dev`): a name with `.` in it stays a name.

### Tests

- `git/commit-message`, a push to main: a bad message with main at the head (CI), with main past the
  head (a late job), and with main at the base (the hook); no base, with and without `activation`; a
  pull request's run with a stale base, which judges none of main's commits; a branch push whose head
  main already holds, which still judges nothing.
- `git/no-ci-skip`: a push to main with main at the head reports the directive.
- Default ignores: a body line in each of the four merge forms no longer ignores the message; every
  form in the header still does; a header below a comment does.
- `git/branch-name`: a Dependabot branch passes by pattern; an unanchored pattern is searched; a name
  both ignored by pattern and prohibited fails in a hook and passes outside one; a bad pattern and
  an empty one are refused.

Added by the lead: a first push of main without a base in the hook, where the only main reference is
the local branch; a branch name that `ignore-patterns` matches and that is longer than `max-length`.

### What can newly fail for a consumer

For the changelog:

- the CI job after a push to main reports commits it passed in silence, web edits and squash merges
  included;
- the `pre-push` hook does too when `main` resolves to the local branch, the first push of an
  existing repository included;
- a push to main without a base judges main since `activation`, and the whole history without it. The
  remedy is to set `activation`; the page says so, and so does the help of those findings;
- a message ignored only for a line of its body is judged, in the hook and in a push.

Nothing else gets stricter. A push that changes no file runs no rule until T-132.

### Decisions of the lead (2026-12-29)

- Main without a base and without `activation`: the whole history is judged. The page names the two
  moments it happens: the first push of main to a new remote, and a force push whose old tip the
  clone does not hold.
- `ignores` does not change; the page states the difference and advises `^`.

### Found while writing the code

An ignored header can stand below a comment and then a blank line. The parser reads no header there,
so in the message being written the default ignores read the first line that is neither a comment nor
blank. A pushed commit is read otherwise: see M1 below.

### The review's findings and what became of them

The independent review of `fbf272c6` found 1 M, 3 S and 6 N. This is the one fix round.

- **M1, fixed.** A pushed commit with the subject `#12 Fix it` could turn its checks off through a body
  line such as `Revert the cache change, it was slow.` For a stored message the default ignores read
  the first line that is not blank as it is; the step over comments is only for the message being
  written.
- **S1, the lead's decision.** Main pushed to a second remote that is behind is judged. The rule could
  tell that push from CI by asking whether a hook runs it, but that would give the check a second
  meaning. The commits were judged once already, so a clean history passes again, and exceptions
  apply as before. The page and the changelog say so. One change to the design: `activation` bounds
  every push to main that main already holds, also one whose base is older. The usual hook, where
  main does not hold the head yet, is not bounded by it: main normally holds everything up to it.
- **S2, fixed.** When `activation` is set and the pushed history does not hold it, the help says to
  fetch the full history or to correct the id.
- **S3, fixed.** The `activation` row of `git/main-history`'s page and the option's description name
  `git/commit-message`.
- **N1, N2, N4, N5, N6, fixed:** the changelog says what is ignored from now on; the help for a commit
  without a parent says `git rebase -i --root`; the `main` row says full references; the page says
  that git's own `Merge commit` is no default ignore; the resume point is current.
- **N3, left:** a CI run that a newer push cancels leaves its commits unjudged. The generated
  workflow's `concurrency` group does that, which is the core's, and this task changes nothing there.

- **S4, from the check of the fixes, fixed.** The page, the changelog and this file gave a wrong reason
  for S1, that the rule cannot tell the two pushes apart.

## Results of the final round

On `6b86db64`, on the farm with git 2.54.0: fmt 0, clippy 0, the release build 0, the `git` component 0,
`cargo test --locked -p gate` 0 and `cargo test --locked --workspace --exclude gate` 0; 1,773 passed,
0 failed, 7 ignored. `cargo deny` exits 1 only for RUSTSEC-2026-0691, -0692 and -0693, which T-141
fixes. The reviewer confirmed the fixes of the review at `3fb83112`; after that only wording changed,
and one long function was split.

Left for later: a pushed commit whose whole message is one `#` line (T-143), and a push to main whose
waiting CI run GitHub drops (T-144).

## Resume point

2026-12-29: merged by the lead. The release is `git` 0.3.2.
