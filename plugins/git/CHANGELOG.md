# Changelog of the git plugin

The plugin is versioned on its own; its source is `ElsiKora/Gate:git@<version>`.

# [0.4.0](https://github.com/ElsiKora/Gate/compare/plugin-git-v0.3.3...plugin-git-v0.4.0) (2027-01-01)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.13.

No rule id, aspect or finding key changes. One option of `git/main-history` is removed; without it in your `gate.toml`
nothing changes for you.

### Breaking Changes

- `git/main-history` no longer takes `release-all-pins`. A release commit may move the pin of `release-plugin` and no
  other, as it did without the option. The option was made for a core release that changes the plugin interface, and it
  stayed open in every release commit after that one. ([f3f683b](https://github.com/ElsiKora/Gate/commit/f3f683bfef12c4a3149774efd4de2ceca32f6d65))

  You are affected only if a `gate.toml` sets it, to `false` too. Every check then stops with a configuration error,
  `unknown key release-all-pins`, the commit hook's included:

  - Remove `release-all-pins` from the options of `git/main-history` in the change that moves this plugin's version.
  - From then on, move the core's pin and the other plugins' on a branch and merge it, as the guide describes in
    [Adopting a Core Release That Changes the Plugin Interface](../../docs/guide/writing-a-plugin.md#adopting-a-core-release-that-changes-the-plugin-interface).
    If your release job moves them, change it before the next release.

  A release commit already on main that moved other pins is now reported for each file it did so in, as
  `gate.toml#beyond-pin` and `gate.lock#beyond-pin`: `release commit <id> changes gate.toml beyond the pin of <plugin>`.
  History is not rewritten, so give the commit an exception in `gate.exceptions.toml`, in the same change that moves
  this plugin's version: before that the entry matches nothing and is itself reported. One entry covers both files:

  ```toml
  [[exception]]
  rule = "git/main-history#release"
  target = "<the full id of the commit>"
  reason = "moved every pin for a plugin interface change, when release-all-pins allowed it"
  ```

  The entry is wide: it also accepts any other `release` finding of that commit, such as a file outside
  `release-files`. Read what the commit is reported for before you write it.

  A `#beyond-pin` finding that a repository with the option already had ended in `beyond its pins`. It now ends in
  `beyond the pin of <plugin>`, under the same key.

## [0.3.3](https://github.com/ElsiKora/Gate/compare/plugin-git-v0.3.2...plugin-git-v0.3.3) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.9.

No rule id, aspect, option or finding text changes. `git/commit-message` can report pushed commits it
passed before; the message being written is judged as before.

### Bug Fixes

- `git/commit-message` reads the message of a pushed commit as git stored it. It took a line that
  starts with `#` for a comment there too, and stopped at a scissors line. So a commit whose whole
  message is `#12 Fix it` was not checked. Now such lines are text, as in `commitlint --from`. ([50857b1](https://github.com/ElsiKora/Gate/commit/50857b11eab3ca75cbefd2775feb1bc73391082e))

  For a consumer, a push that passed can now fail when one of its commits has a `#` line:

  - above all an issue reference directly below a body line, such as `#12 had the same cause`: it
    starts the footer, so `footer-leading-blank` fails. Put a blank line above it, or do not start the
    line with it;
  - a message whose first line starts with `#`: that line is the header, and fails `type-empty`;
  - a `#` line in the body that is too long, is the last line without a full stop, stands directly
    below the header, or matches `prohibited-body-lines`, and a `#` line in the footer that is too long;
  - text below a stored scissors line, which every body and footer check but `prohibited-trailers` now reads.

  Commits that main already holds are not judged again, but for a push of main without a base and a
  commit an exception names. **The commits of an open pull request are judged again in its next CI
  run**, and so are those of an unmerged branch when a new branch made from it is pushed first.

  The line number in a `body-max-line-length` finding of a pushed commit counts `#` lines too. Two
  bodies now pass `body-full-stop`: one whose last line is a `#` line with a full stop, and one with an
  old-style `Conflicts:` block below its trailers.

  The `# Conflicts:` blocks that git stores after a conflict are not judged, unlike in commitlint.
  `git commit -m '#12 Fix it'` still passes the hook, which cannot tell whether git will remove the line.

### Documentation

- The page of `git/main-history` says what a cold run costs, and to give the rule a CI job of its own
  rather than a job or hook with a tight `fail-after`. ([93f3ba8](https://github.com/ElsiKora/Gate/commit/93f3ba84d6a94a7d44faa1cf678620e9c6904714))

## [0.3.2](https://github.com/ElsiKora/Gate/compare/plugin-git-v0.3.1...plugin-git-v0.3.2) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.8.

No rule id, aspect or finding message changes. `git/commit-message` can report commits and messages
it passed before; both cases are under Bug Fixes.

### Features

- `git/branch-name` takes `ignore-patterns`, regular expressions of the names that pass every check
  but `prohibited`, empty by default. They are read like `pattern`: searched anywhere in the name
  unless anchored. `ignore-patterns = ["^dependabot/"]` lets Dependabot's branches pass, so `pattern`
  no longer has to admit them. A pattern that does not compile, or an empty one, is a configuration
  error. `ignore` still takes exact names. ([2e7b802](https://github.com/ElsiKora/Gate/commit/2e7b8021e4eed6eed9953f9511a27eba78d1420d))

### Bug Fixes

- `git/commit-message` judges a push to main that main already holds. It took the commits the pushed
  head adds to main, and after the push main is that head, so the CI job judged none. It now judges
  the pushed range, `<base>..<head>`, without the commits up to `activation` of `[plugins.git]
  options`, the commit the policy starts after. A push to any other branch, a pull request's run, and
  a push to main that main does not hold yet judge the same commits as before.

  For a consumer, a run that passed can now fail:

  - the CI job after a push to main reports a commit of that push whose message breaks the rule, a
    web edit or a squash merge included;
  - the `pre-push` hook reports the same where `main` of `[plugins.git] options` resolves to the
    local branch, as in the first push of an existing repository;
  - the `pre-push` hook also reports commits the first remote already has, when main is pushed to a
    second remote (a mirror, a fork) that is behind. A history that passed on the first remote passes
    again, and exceptions apply as in any push;
  - a push to main with no base (the first push of main to a new remote, or a force push whose old
    tip the clone does not hold) judges main's history after `activation`, and the whole history
    when there is no `activation` or the clone does not hold it.

  Set `activation` to bound all of these; the help of a finding says so where nothing bounds the
  push. When `activation` is set and the pushed history does not hold it, the help says to fetch the
  full history or to correct the id. Reword a commit nobody else has, or give it an exception by its
  commit id. The next push starts at the pushed head, so it does not judge the commit again. ([2e7b802](https://github.com/ElsiKora/Gate/commit/2e7b8021e4eed6eed9953f9511a27eba78d1420d))
- The help for a pushed commit without a parent says `git rebase -i --root`; `<id>^` names no commit
  there. ([2e7b802](https://github.com/ElsiKora/Gate/commit/2e7b8021e4eed6eed9953f9511a27eba78d1420d))
- The default ignores of `git/commit-message` read the header only. As in commitlint, `Merge branch
  ...`, `Merge pull request ...`, `Merge tag ...` and `Merge ... into ...` matched any line, so one
  body line such as `Merge this into that` turned every check of the message off. This is now a
  deliberate difference from commitlint. For a consumer, a message that was skipped only for a line
  of its body is judged, in the `commit-msg` hook and in a push. So is a merge whose subject is
  wrapped before `into`. A message whose header is one of these forms is still ignored, and the
  patterns of `ignores` are still searched in the whole message.

  A default ignore below a blank line, and in the message being written below a comment too, is now
  read as the header, so such a message is ignored where it was judged. In a pushed commit a `#` line
  is the header itself: `#12 Fix it` with a body line `Merge this into that` is judged. ([2e7b802](https://github.com/ElsiKora/Gate/commit/2e7b8021e4eed6eed9953f9511a27eba78d1420d))

## [0.3.1](https://github.com/ElsiKora/Gate/compare/plugin-git-v0.3.0...plugin-git-v0.3.1) (2026-12-15)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.7.
No rule id, aspect, option or finding message changes, and no rule changes behaviour.

### Security

- **deps:** `serde_json` moves from 1.0.154 to 1.0.157, out of RUSTSEC-2026-0649 (deserializing
  `RawValue` from a `Map` skips JSON validation), RUSTSEC-2026-0650 (parsing a `Value` from
  untrusted input can overflow the stack) and RUSTSEC-2026-0659 (deserializing a `bool` map key can
  produce a non-UTF-8 error message). None of the three reaches a rule: RUSTSEC-2026-0649 and
  RUSTSEC-2026-0650 need `serde_json`'s `raw_value` feature, which no crate of Gate enables, and
  RUSTSEC-2026-0659 needs a map with `bool` keys, which no rule reads. ([66ca3fc](https://github.com/ElsiKora/Gate/commit/66ca3fc0ea9ec37a63398f8699704ee7e479afb1))

# [0.3.0](https://github.com/ElsiKora/Gate/compare/plugin-git-v0.2.1...plugin-git-v0.3.0) (2026-11-21)

Built for the plugin interface `gate:plugin@0.3.0`; it loads only in a 0.3.0 core.

### Breaking Changes

- `git/commit-message` also checks the message of each commit a `gate check --push` run sends (the
  `pre-push` hook and the CI job) adds to a branch, oldest first, with every aspect and option, the
  ignores included: the commits reachable from the pushed head and neither from the remote ref's
  old tip nor from main (`[plugins.git] options main`), so a merge of main or a rebase onto it
  judges the branch's own commits only, and a new branch judges `main..head`, as `git/no-ci-skip`
  does. A finding is on the commit, starts with its short id, its target and key are the commit id,
  and its help names `git rebase -i <id>^` or an exception by id. A pushed tag and a `--rev` run
  check nothing more than before.

  For a consumer, a push that passed can now fail: a pushed commit whose message breaks the rule
  (made with `git commit -n`, cherry-picked, rebased or edited on the web) is reported by the
  `pre-push` hook and by the CI job, under the same aspects as in the `commit-msg` hook. Reword such
  a commit before the push (`git rebase -i`), or, when it is already shared, give it an exception by
  its commit id. Commits already on the remote ref or on main are not checked.
- `git/commit-message` and `git/no-ci-skip` declare `READS_MESSAGE`, so a
  `gate check --commit-message` run runs them; `git/branch-name` and `git/main-history` do not,
  and run only in the other hooks and CI.

### Added

- `git/commit-message` takes `prohibited-body-lines`, regular expressions of the body lines the
  message being written and the pushed commits' messages may not carry, empty by default: each is
  searched in every line after the header that is neither blank nor in the trailer block, and each
  line one matches is a finding of the new aspect `prohibited-body-lines`, an ignored message
  included. Prose that git's quarter rule lets a trailer block hold, above a `Signed-off-by`, is
  read as body lines too. A note such as `Generated with ...`, which is no trailer, can now be refused. A pattern
  that does not compile, or an empty one, is a configuration error.

### Bug Fixes

- An exception of `git/commit-message`, `git/branch-name` or `git/no-ci-skip` is due only in a run
  that judged its target, so an exception keyed by a pushed commit's id no longer fails every
  pre-commit, commit-msg and later push run, and one for a branch name no longer fails every run
  on another branch. Each rule re-judges the targets of its exceptions in every run, keeping only
  the findings an exception accepts, so a failure the exceptions do not cover (a trailer a later
  pattern refuses, say) is reported by the push that brings the commit, not by every hook:
  - `git/commit-message` reads each excepted commit id the head's history holds, that commit alone
    (one ancestry question and one single-commit `git log` per id, no walk of the history), and
    checks its message with the current options; an id the history no longer holds (reworded,
    dropped, squashed) has no finding. An exception a commit no longer needs, under new options
    or after a rewrite, is reported in every run.
  - `git/branch-name` judges each excepted name as a hook judges it, `prohibited` included, so an
    exception for `main` holds in CI too, and one for a name the policy now allows is reported.
  - `git/no-ci-skip` judges its history and each excepted commit id; an id outside the history has
    no finding.
  - An exception keyed by a commit id written in a form no finding names is a configuration error
    that gives the full lower-case id: a full-length id with an upper-case digit, or a short hex
    target that git resolves to a commit whose id begins with it. A hex target that names no
    commit, a tag or a branch, such as a body line of digits, is text and passes.
  - `git/commit-message` judges a pushed commit's body lines and trailers by their keys
    (`<id> <line>`), so a baseline entry of one is due where the commit is judged in full.
- `git/commit-message`'s `body-full-stop` judges the body above its trailer block, the block
  `git interpret-trailers` and `prohibited-trailers` find. A body that ends with a full stop and
  then a `Co-authored-by` block no longer fails it, also when the block holds an issue reference
  such as `Refs: #12` that starts the footer, and a body that is only a trailer block passes; a
  body without a full stop above the block still fails.
- `git/commit-message` reports a header without the form `<type>(<scope>): <subject>`, such as
  `wip`, once, as `type-empty`, whose message says the header does not have the form. It used to
  report `type-empty`, `scope-empty` and `subject-empty` with the same help, and `names no type`
  for a header that was a type alone. `scope-empty` and `subject-empty` judge a header that has
  the form, as before.

### Features

- The preset `git/adoption`: `git/branch-name` with the template `:type/:ticket-:name` and
  `git/commit-message`, both at `warning`. `git/recommended` now names each rule's level, `error`;
  its rules, template and aspect levels are unchanged.

## [0.2.1](https://github.com/ElsiKora/Gate/compare/plugin-git-v0.2.0...plugin-git-v0.2.1) (2026-11-20)

Built for the plugin interface `gate:plugin@0.2.0`; it loads in a 0.2.0 or 0.2.1 core.

### Added

- `git/commit-message` takes `prohibited-trailers`, regular expressions of the trailers the
  message being written (the `commit-msg` hook's) may not carry, such as a co-author the
  repository does not accept. The trailers are found as `git interpret-trailers` finds them, in
  the message's last paragraph, and each is matched as `Token: value`; every trailer a pattern
  matches is a finding of the new aspect `prohibited-trailers` that names it, an ignored message
  included. The same text in the body passes. A pattern that does not compile, or an empty one, is
  a configuration error (exit 2). Empty by default. ([2dc41a1](https://github.com/ElsiKora/Gate/commit/2dc41a170c96bdd5477dd116cb2d93a2dd8771ae))
- `git/main-history` takes `release-plugin`, the source of a plugin the repository releases,
  without its version: a release commit may then move that plugin's pin, the version in its
  `source` in each `gate.toml` and its entry in `gate.lock`, to the release's version, and nothing
  else in those files. `release-all-pins = true` also lets it move the core's pin and every other
  plugin's, as a plugin interface change needs. A lock entry's `url` and `sha256` change only with
  its version, and each old lock key gives way to exactly one new key. Anything else, the pin file
  added or deleted included, is a `release` finding (`#beyond-pin`, `#version`, `#unreadable`); the
  files are compared as parsed TOML. ([cb25331](https://github.com/ElsiKora/Gate/commit/cb2533134f222346d45a34eeced04f36d830bff0))

# [0.2.0](https://github.com/ElsiKora/Gate/compare/plugin-git-v0.1.0...plugin-git-v0.2.0) (2026-11-19)

### Added

- `git/branch-name` takes a placeholder `template` (`:type`, `:ticket`, free placeholders taking
  `subject`, optional ones written `:name-`) as an alternative to `pattern`, exactly one of them,
  and checks as `@elsikora/git-branch-lint` checks: `types`, `subject`, `prohibited` (refused in
  hook runs only), `ignore`, `min-length` and `max-length`, each defaulting to the reference's
  value. ([ee616b5](https://github.com/ElsiKora/Gate/commit/ee616b5b65ea4778584cd1fcd0754b8a700da43f))
- `git/commit-message`: the message of the commit being made (`gate check --commit-message`) has the
  conventional form, checked as commitlint checks it with `@commitlint/config-conventional` and the
  rule levels of git-branch-lint's `commitlint.config.js`; one aspect per commitlint rule, every
  limit and the type list an option. ([8cb8230](https://github.com/ElsiKora/Gate/commit/8cb8230d314774b49512092f4d364e91b0118d17))
- The rules read the commit message and whether a git hook runs the check through the plugin
  interface (`message()`, `hook()`, interface 0.2.0); the generated hooks pass `--hook`. ([ccad7cd](https://github.com/ElsiKora/Gate/commit/ccad7cd14c8a3bf624c600c889ae0f4ab6b4c086))
- The preset `git/recommended`: `git/branch-name` with the template `:type/:ticket-:name`, and
  `git/commit-message` with `header-min-length` and `scope-max-length` as warnings, as in the
  reference. ([a2905b4](https://github.com/ElsiKora/Gate/commit/a2905b456554a86f5c19bc33fb9b525efbc6d36f))
- `git/commit-message` takes `header-pattern`, the header's regular expression with the named groups
  `type`, `scope` and `subject` (commitlint's `headerPattern`), `ignores`, regular expressions of
  messages that are not checked, and `default-ignores = false`, which drops commitlint's default
  ignores, so a policy written as one header expression and its own skip list needs no shell step.
  Both read a pattern as JavaScript reads it without flags; the rule page lists the subset, and a
  construct outside it is an error that names it. ([7f89a9c](https://github.com/ElsiKora/Gate/commit/7f89a9cc5a0f5058591d844965ab1ec0b514dd5c))
- The rules declare the `[plugins.git] options` keys they read (`Rule::NEEDS`), and under which
  forms, so a key an enabled rule reads is a configuration error (exit 2) when the configuration
  loads, naming the rule, not an error when the rule runs. ([58800b7](https://github.com/ElsiKora/Gate/commit/58800b73ed09b06aebb3fc147aaa0d81e9d0befb))

### Changed

What passed under 0.1.0 and now fails, with no change to `gate.toml`:

- `git/branch-name` with only `pattern` (and perhaps `min-length` or `max-length`) gets the
  reference's defaults: ([ee616b5](https://github.com/ElsiKora/Gate/commit/ee616b5b65ea4778584cd1fcd0754b8a700da43f))
  - a name shorter than 5 or longer than 50 characters fails (0.1.0 had no limit unless one was
    set); set `min-length = 0` or `max-length = 0` to turn a limit off;
  - in a hook run (`--hook`, which the generated hooks pass), `main`, `master` and `release` are
    prohibited: committing on, or pushing to, one of them from a working copy fails; set
    `prohibited = []` to allow them;
  - in a hook run, main is checked like any branch (0.1.0 passed main always); outside a hook run
    main still passes;
  - `dev` passes every check but `prohibited` (`ignore`); set `ignore = []` to check it.
- Every pattern option of the plugin is read as JavaScript reads a regular expression without
  flags, in the subset the `git/commit-message` page lists: `git/branch-name`'s `pattern`,
  `template` and `subject`, `git/no-ci-skip`'s `directive-pattern` and `trailer-pattern`, and
  `release-subject`, `branch-pattern` and a form's `subject` in `[plugins.git] options`. `\w`, `\d`
  and `\b` are ASCII, so `^feature/\w+$` now refuses `feature/café`; syntax of Rust's `regex`
  crate such as `\A`, `\pL` or `[[:alpha:]]` means what JavaScript means by it; and an inline
  flag such as `(?i)` is refused as a configuration error. `git/no-ci-skip`'s defaults spell each
  letter in both cases instead of `(?i)` and match the trailer on a line of its own instead of
  `(?m)`, so they find what they found before. ([ac27d2d](https://github.com/ElsiKora/Gate/commit/ac27d2d3d3a2208b0a365b0e428287f05a50b714))
- A wrong option or `[plugins.git] options` key ends the run as a configuration error (exit 2,
  `configuration error`), not as an environment error. A main reference that is missing, or an
  activation commit that is not an ancestor of main, stays an environment error: fetching the
  history may fix it. ([883012d](https://github.com/ElsiKora/Gate/commit/883012d3811891eb9f818213dfe52814bd9d8ee6))
- `git/no-ci-skip` also checks the message being written (`gate check --commit-message`, the
  `commit-msg` hook), `#` lines included, so a CI-skip directive fails the hook instead of the next
  check. ([b01fbf7](https://github.com/ElsiKora/Gate/commit/b01fbf794489f5cad05ca696c8739838f2f8dcea))
- The plugin is built for plugin interface 0.2.0 and loads only in a core of 0.2.0. ([9358a89](https://github.com/ElsiKora/Gate/commit/9358a892d01e4613a0e4c19d0224e5ccaea9e03e))
- `git/branch-name`, `commit-message` and `main-history` give each finding whose message names a
  line, a path or an option value a stable key (what it is about, never a line or column), so an
  edit above a finding or a reworded message keeps its fingerprint. These findings' fingerprints
  change once, with this release; `gate baseline prune` re-keys their baseline entries when the
  repository upgrades. ([c688b5d](https://github.com/ElsiKora/Gate/commit/c688b5df1c1e379e4189f0b65accef02a1d3e883))

# 0.1.0

- `git/main-history`: every first-parent commit of main since activation matches one of the forms of
  `[plugins.git] options forms` and passes the checks that form runs; a commit that matches none is
  reported. The default forms are a clean `--no-ff` merge of a well-named branch, a release commit,
  and a documentation-only direct commit.
- `git/no-ci-skip`: no commit since activation carries a CI-skip directive, except the commits of a
  release form.
- `git/branch-name`: the branch a push updates, or else the checked-out branch, matches `pattern`,
  within the optional `min-length` and `max-length`; main and a detached HEAD pass.
- `[plugins.git] options forms`: the forms of the commits on main, shared by `git/main-history` and
  `git/no-ci-skip`. Per form a kind, an optional parent count, an optional subject pattern, and the
  checks of `git/main-history` it runs, each optional.
- `[plugins.git] options` require only `main`; `activation`, `release-subject` and the other keys
  are required by the rule, form or check that reads them, and the error names it. The plugin
  declares their schema, so the core checks them when the plugin loads.
