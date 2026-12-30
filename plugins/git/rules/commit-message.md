# `git/commit-message`

The messages of the commit being made and of the commits a push sends have the conventional form,
`<type>(<scope>): <subject>`, as [commitlint](https://commitlint.js.org) checks it with
`@commitlint/config-conventional` and the rule levels of
[`@elsikora/git-branch-lint`](https://github.com/ElsiKora/git-branch-lint)'s `commitlint.config.js`.

## What it checks and why

A history whose headers say what kind of change each commit is, and where, can be read, searched and
turned into release notes. The message is checked in the `commit-msg` hook, before the commit
exists, when rewording it costs nothing:

```toml
[hooks]
commit-msg = ["check --commit-message"]
```

The hook passes the message file to `gate check --commit-message <file>`. A blank message, or one
with only comment lines, is not checked. A pushed commit has no comment lines: see "A `#` line" below.

A commit made without that hook (`git commit -n`, a cherry-pick, a rebase, an edit in a web
interface) is checked when it is pushed: a `gate check --push` run, which the `pre-push` hook and
the CI job start, also checks the message of each commit the push adds to the branch, oldest first,
with every check and option below. Those are the commits reachable from the pushed head and neither
from the remote ref's old tip nor from main, the first reference of `[plugins.git] options main`
that names a commit:

- A push to an existing branch checks its new commits only. After a merge of main into the branch,
  or a rebase onto main and a force push, the commits main already holds (a web edit, a bot commit)
  are not checked: the developer cannot reword them.
- A new branch checks every commit it adds to main (`main..head`), the commits `git/no-ci-skip`
  reads for it.
- A push to main that main already holds checks `<base>..<head>`, the pushed range, without the
  commits up to `activation` (below). See "A push to main that main already holds".
- A pull request's run in CI, whose target is main too, checks `main..head` like any branch: main
  does not hold its merge commit yet, and a commit main gained since is not the author's to reword.
- A push whose target is not a branch (`refs/heads/…`), such as a tag, checks nothing.

A finding of a pushed commit is on that commit, starts with its short id, and names the commit as
its target. Its help says to reword the commit with `git rebase -i <id>^` (`--root` for the first
commit) and push the branch again, or, when others already have it, to add an exception for its id;
where the whole history was checked for want of an `activation`, it says to set one. A `--rev` run,
and a run with neither `--commit-message` nor `--push`, check nothing.

### A push to main that main already holds

Main, the first reference of `main` that names a commit, already holds the pushed head in:

- the CI job after the push, where main is the pushed head or a later one;
- the `pre-push` hook of a repository whose `main` resolves to the local branch;
- the `pre-push` hook when main is pushed to a second remote, such as a mirror or a fork, whose main
  is behind. It checks every commit the second remote lacks, although the first remote has them: a
  history that passed there passes again, and the exceptions apply as in any push.

`activation` of `[plugins.git] options` is the commit the policy starts after: no commit up to it is
checked in such a push, even with an older base. When the pushed history does not hold that commit,
as in a shallow clone, it bounds nothing, and the help of the findings says to fetch the full history
or to correct `activation`.

Such a push has no base when it is the first push of main to a new remote, and when it is a force
push whose old tip the clone does not hold. It then checks main's history after `activation`, and
without `activation` the whole history. In a repository older than the policy, set it:

```toml
[plugins.git.options]
main = ["refs/remotes/origin/main", "refs/heads/main"]
activation = "<the output of git rev-parse HEAD>"
```

The usual `pre-push` hook, where main does not hold the pushed head yet, is not bounded by
`activation`: main normally holds everything up to that commit, so the hook does not see it.

### How a message is read

The message being written is read as `commitlint --edit` reads it, and the message of a pushed commit
as `commitlint --from` reads it:

- In the message being written, lines starting with `#` are comments, and the line
  `# ------------------------ >8 ------------------------` (which `git commit --verbose` writes) ends
  the message. In a pushed commit both are text: see "A `#` line" below.
- Lines starting with `gpg:` are dropped in both, as the parser drops them. So a message whose whole
  text is `gpg: rotate the key` is not checked.
- Merges (`Merge branch …`, `Merge pull request …`, `Merge <a> into <b>`, `Merge tag …`,
  `Merge remote-tracking branch …`, `Merged … in …`, `Merged PR …: …`, `Automatic merge…`,
  `Auto-merged … into …`), reverts (`Revert …`, `Reapply …`), `amend!`, `fixup!` and `squash!`
  commits, and a release whose header is a version (`chore(release): 1.2.0 [skip ci]`, `v1.2.3`) are
  not checked: commitlint's default ignores, read in the header only. A body line such as
  `Merge this into that` turns nothing off. The header is the first line that is not blank; in the
  message being written, comment lines above it are skipped too. In a pushed commit git has stored
  the message, so a first line such as `#12 Fix it` is not skipped: a `Revert …` below it is body and
  turns nothing off.
  `default-ignores = false` checks the ignored forms too, and a message one of `ignores` matches is
  not checked either.
- Git's own `Merge commit '<id>'` and `Merge branches 'a' and 'b'` are not default ignores, as in
  commitlint: `ignores = ["^Merge "]` skips every merge.
- The first line is the header: `type(scope): subject`, with a `!` before the colon for a breaking
  change. A custom `header-pattern` alone decides the header, so the `!` is the pattern's to allow;
  without one, a breaking header is read with the conventional breaking pattern first, as the
  reference reads it. The lines after it are the body, until a line with an issue reference
  (`Closes #12`, `see #12`) or a `BREAKING CHANGE:` note, which starts the footer. See "Issue
  references in the body" below.

### A `#` line

By default git removes the lines that start with `#` from a message it opened in an editor. It keeps
them in one given with `-m` or `-F`, or finished with `--no-edit`, and then they are part of the
commit. The rule follows git:

- In the message being written, such a line is a comment and is not read.
- In a pushed commit it is text. As the first line it is the header, so `#12 Fix it` fails `type-empty`.
  Below the header it counts for every body and footer check and for `prohibited-body-lines`. A line
  such as `#12 had the same cause` is an issue reference and starts the footer; a Markdown heading
  (`## Why`) is not one.

The hook cannot tell whether git will remove a `#` line, since the message file looks the same. So
`git commit -m '#12 Fix it'` passes the hook, and the push refuses the commit. Start the header with the
type, and name the issue in the footer: `Refs: #12`.

In both messages, git's own lines are left out and trailers are found:

- **Git's own conflict block.** A merge, rebase or cherry-pick that stopped on a conflict and was
  finished with `--no-edit` stores the line `# Conflicts:` and a `#<tab><path>` line for each file at the
  end of the message, once more for each further conflict. With `commit.cleanup = scissors` git writes
  the scissors line and three `#` lines above it. Git wrote all of this, so it is not judged. In a pushed
  commit with other text below the block, the block is text.
- **The trailer block.** Git skips `#` lines when it looks for trailers, in a stored commit too, so a
  `#` line inside or after the block does not hide a trailer from `prohibited-trailers`.

### Issue references in the body

As in the conventional-commits parser, a line counts as an issue reference when it holds a `#`
followed by an id and then whitespace, `,`, `;`, `)`, `]` or the end of the line. The id is word
characters or `-`, and the `#` may come after a word (`repo#12`), as in `see repo#12`,
`(repo#12)` and `git/commit-message#body-full-stop` at the end of a line. A line with a URL is
not a reference.

Such a line starts the footer wherever it is. If a body line comes before it, with no blank line
between, `footer-leading-blank` fails, and the lines after it are footer lines. To mention one in
the body, write it so that it is not a reference:

- in backquotes: `` `repo#12` ``, `` `git/commit-message#body-full-stop` ``;
- followed by another character, such as `.` or `:`: `repo#12.`;
- in words: "issue 12 of repo", "the `body-full-stop` aspect".

A reference that belongs in the footer goes there, after a blank line: `Refs: #12`. The exact rule
is `has_issue`, with `has_references` and `has_url`, in
[`src/commit_message.rs`](../src/commit_message.rs).

Each check is an aspect named after the commitlint rule it ports, and is reported on its own:

| Aspect | Fails when |
| --- | --- |
| `header-trim` | The header starts or ends with whitespace. |
| `header-max-length` | The header is longer than `header-max-length`, or there is no header line. |
| `header-min-length` | The header is shorter than `header-min-length`, or there is no header line. |
| `header-case` | The header starts with a letter and is not lower case. |
| `header-full-stop` | The header ends with `.`. |
| `type-empty` | The header names no type, or does not have the form `<type>(<scope>): <subject>` at all. |
| `type-case` | The type is not lower case. |
| `type-enum` | The type is not one of `types`. |
| `scope-empty` | The header has the form and names no scope. |
| `scope-case` | A scope is not lower case; `a/b`, `a\b` and `a, b` are several scopes. |
| `scope-max-length` | The scope is longer than `scope-max-length`. |
| `subject-empty` | The header has the form and no subject. |
| `subject-case` | The subject starts with a letter that has a case and is not lower case. |
| `subject-full-stop` | The header ends with `.`, but not with `...`. |
| `subject-min-length` | The subject is shorter than `subject-min-length`. |
| `subject-max-length` | The subject is longer than `subject-max-length`. |
| `body-leading-blank` | There is a body, and the message's second line is not blank. |
| `body-max-line-length` | A body line without a URL is longer than `body-max-line-length`. |
| `body-full-stop` | The body, above its trailer block, does not end with `.`; a body that is only a trailer block passes. |
| `footer-leading-blank` | There is a footer, and the line before it is not blank. |
| `footer-max-line-length` | A footer line without a URL is longer than `footer-max-line-length`. |
| `prohibited-body-lines` | A body line matches one of `prohibited-body-lines`; one finding per line. |
| `prohibited-trailers` | A trailer of the message's trailer block matches one of `prohibited-trailers`; one finding per trailer. |

A case check skips text in backquotes or quotes (`` add the `README` `` is lower case), and passes
text that starts with a digit.

The reference reports `header-min-length` and `scope-max-length` as warnings and the others as
errors. The plugin's preset `git/recommended` gives the two aspects that level (and turns on
[`git/branch-name`](branch-name.md) with the reference's default template). The project's own
configuration wins: a level it gives the whole rule (`"git/commit-message" = "note"`) applies to
these two aspects too, and a level it gives an aspect wins over both:

```toml
[project]
extends = ["git/recommended"]
```

A repository whose root is not a project extends it in `[workspace]`:

```toml
[workspace]
projects = ["apps/*"]
extends = ["git/recommended"]
```

Scope: repository. Reads history: yes (the message, through the host's git interface). Aspects: the
23 above.

## Options

Every option defaults to the reference's value. A length is counted as the reference counts it, in
UTF-16 code units: a character outside the Basic Multilingual Plane, such as an emoji, counts twice.
0 turns a longest-length check off.

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `types` | list of strings | `["feat", "fix", "docs", "style", "refactor", "perf", "test", "build", "ci", "chore", "revert", "wip"]` | The types a header may name. |
| `header-max-length` | integer | `100` | The longest header. |
| `header-min-length` | integer | `10` | The shortest header. |
| `scope-max-length` | integer | `30` | The longest scope. |
| `subject-max-length` | integer | `80` | The longest subject. |
| `subject-min-length` | integer | `3` | The shortest subject. |
| `body-max-line-length` | integer | `100` | The longest body line. |
| `footer-max-line-length` | integer | `100` | The longest footer line. |
| `header-pattern` | string | the conventional header | The header's regular expression, commitlint's `headerPattern`, with the named groups `type`, `scope` and `subject`. |
| `ignores` | list of strings | `[]` | Regular expressions of messages that are not checked, besides the default ignores; each is searched in the whole message. |
| `default-ignores` | boolean | `true` | Whether commitlint's default ignores apply, to the header only. |
| `prohibited-trailers` | list of strings | `[]` | Regular expressions of the trailers the message being written may not carry. |
| `prohibited-body-lines` | list of strings | `[]` | Regular expressions of the body lines the message being written and the pushed commits' messages may not carry. |

### Regular expressions

`header-pattern`, `ignores`, `prohibited-trailers` and `prohibited-body-lines` are read as
JavaScript reads a regular expression without flags, which is how the reference reads the first
two. Every pattern option of the git plugin is read the same way:
`template`, `pattern`, `ignore-patterns` and `subject` of [`git/branch-name`](branch-name.md), `directive-pattern` and
`trailer-pattern` of [`git/no-ci-skip`](no-ci-skip.md), and `release-subject`, `branch-pattern` and
a form's `subject` in `[plugins.git] options` (see [`git/main-history`](main-history.md)). The
plugin reads this subset of that syntax:

- Characters, `.`, `^`, `$`, `|`, the quantifiers `*`, `+`, `?`, `{n}`, `{n,}` and `{n,m}`, each
  with a lazy `?`, the groups `(...)`, `(?:...)` and `(?<name>...)`, and classes `[...]` and
  `[^...]` with ranges.
- The escapes `\d`, `\D`, `\w`, `\W`, `\s`, `\S`, `\b`, `\B`, `\n`, `\r`, `\t`, `\v`, `\f`, `\0`,
  `\xHH`, `\uHHHH` (a surrogate pair included) and `\cA` to `\cZ`. `\w`, `\d` and `\b` are ASCII,
  `\s` is JavaScript's white space, and `.` matches no line terminator.
- Any other escaped character is that character: `\.`, `\<`, `\A`, `\z` and `\pL` match `.`, `<`,
  `A`, `z` and `pL`. Inside a class every character is literal, so `[[:alpha:]]`, `&&`, `--` and
  `~~` are characters there, as in JavaScript, and a `{` that does not make a quantifier is a `{`.
- Not read, and an error that names the construct and the option: lookaround (`(?=`, `(?!`,
  `(?<=`, `(?<!`), backreferences (`\1`, `\k<name>`), octal escapes, other `(?` groups such as
  inline flags, the empty classes `[]` and `[^]`, and a lone surrogate.
- A character outside the Basic Multilingual Plane, such as an emoji, is one character to `.` and
  to a class, where JavaScript without the `u` flag sees two.

commitlint's `headerPattern` names its groups by position, through `headerCorrespondence`; here
the groups are named. The conventional preset's pattern and the form this option takes:

```text
commitlint:     ^(\w*)(?:\((.*)\))?!?: (.*)$   with headerCorrespondence type, scope, subject
header-pattern: ^(?<type>\w*)(?:\((?<scope>.*)\))?!?: (?<subject>.*)$
```

A header the pattern does not match, such as `wip`, is one finding: `type-empty` says the header
does not have the form. commitlint reports `type-empty`, `scope-empty` and `subject-empty` for it,
three findings with the same advice; here `scope-empty` and `subject-empty` judge only a header the
pattern matches. With `#type-empty` set to `off`, a `wip` header passes completely. A pattern with
no `subject` group names no subject, so `subject-empty` fails on every message, as in commitlint. A
`header-pattern` that does not compile, or has no `type` group, is an error that names the option
and fails the run.

commitlint's `ignores` are functions of the message. Here each one is a regular expression, which
is this rule's mapping of them: it is searched in the whole message as the hook gives it, body and
comment lines included, so `WIP` skips `feat: x` with `WIP` in its body. `^` anchors at the start
of the message only, not at each line: `^WIP` skips `WIP: x` but not a body line `WIP`. The default
ignores differ: they read the header only. Start a pattern of `ignores` with `^` unless a line of the
body is meant to turn the checks off.

A policy written as one header expression, with its own messages to skip:

```toml
[rules]
"git/commit-message" = { level = "error", options = { types = ["feat", "fix", "docs", "chore"], header-pattern = '^(?<type>\w*)(?:\((?<scope>[a-z0-9-]+(?:,[a-z0-9-]+)*)\))?!?: (?<subject>.+)$', ignores = ["^Merge ", '^Revert "'], default-ignores = false, subject-min-length = 0 }, levels = { scope-empty = "off", subject-case = "off" } }
```

With it, `feat(api,web): add x` passes and `feat(api_web): add x` fails `type-empty`; `Merge commit
'abc'` is skipped, and `fixup! feat: x` is checked and fails.

### Prohibited trailers

`prohibited-trailers` refuses trailers, the `Token: value` lines at the end of a message, such as a
co-author a repository does not accept; commitlint can require a trailer (`trailer-exists`) but
not refuse one. Like every check of this rule it reads the message of the commit being made and
the messages of the commits a push sends; a commit already on the remote ref is not checked. The
trailers are found as `git interpret-trailers` finds them:

- They are the message's last paragraph, never its first (the title), with comment lines, a
  trailing old-style `Conflicts:` block (`Conflicts:` and the tab-indented paths after it) and the
  scissors section left out.
- That paragraph is a trailer block when each of its lines is a trailer or continues the one above
  it (starts with white space), or when it holds a line git writes itself (`Signed-off-by: `,
  `(cherry picked from commit `) and at least a quarter of its lines are trailers. A trailer's
  token is ASCII letters, digits and `-`, and may have spaces before its colon.
- Each trailer is matched unfolded, as `Token: value`: the token, a colon and a space, and the
  value with its continuation lines joined by a space.

Each pattern is searched in each trailer, and every trailer one matches is a finding that names it.
The same text elsewhere in the message, in the body or a paragraph above the last, is not a
trailer and passes. An ignored message (a merge, a `fixup!`) is checked too, since a trailer stays
in history whatever the header says. A pattern has no flags, so a token is spelled
in both cases where both are expected:

```toml
[rules]
"git/commit-message" = { level = "error", options = { prohibited-trailers = ['^[Cc]o-[Aa]uthored-[Bb]y: .*\b[Aa]gent\b'] } }
```

With it, a message ending in `Co-Authored-By: Example Agent` fails, one ending in
`Co-authored-by: A Person` passes, and so does a body line `Co-authored-by: Example Agent` with
prose after it. A pattern that does not compile, and an empty one, which would refuse every
trailer, are errors that name the option and fail the run.

The trailer block is also where `body-full-stop` stops reading: the body is judged above it, so a
body that ends with a full stop and then a `Co-authored-by: A Person` block passes, and a body
that is only a trailer block has no prose to end. A block with an issue reference in it, such as
`Refs: #12`, starts the footer at that line, and the body is still judged above the block.
`body-max-line-length` still reads every line.

### Prohibited body lines

`prohibited-body-lines` refuses lines of the body, such as a note that a tool or an assistant wrote
the message, which is no trailer and which `prohibited-trailers` therefore does not see. The body
lines are the lines after the header that are not blank, and the second line counts even when no
blank line comes before it. A trailing `Conflicts:` or `# Conflicts:` block is not read. Comment lines
and the scissors section are not part of the message being written; in a pushed commit they are body
lines. The trailers of the trailer block and the indented
lines that continue them are not body lines; a trailer is `prohibited-trailers`' to refuse, its
continuation lines included. A block that git accepts under its quarter rule may also hold lines
that are neither, such as prose above a `Signed-off-by`; those are body lines. Each pattern is
searched in each body line as written, and every line one matches is a finding that names it. An
ignored message is checked too:

```toml
[rules]
"git/commit-message" = { level = "error", options = { prohibited-body-lines = ['^[Gg]enerated (with|by) '], prohibited-trailers = ['^[Gg]enerated-([Ww]ith|[Bb]y): '] } }
```

With it, a body line `Generated with an assistant.` fails `prohibited-body-lines`, a trailer
`Generated-with: an assistant` fails `prohibited-trailers`, and a line `A generator writes it.`
passes. A `^` anchors at the start of the line, so a line that starts with something else, such as
an emoji or a space, escapes `'^[Gg]enerated (with|by) '`; without the `^`, the pattern is searched
anywhere in the line. A pattern that does not compile, and an empty one, which would refuse every
body line, are errors that name the option and fail the run.

## Example finding

Committing with the message `feature(auth): add the login form`:

```text
error git/commit-message#type-enum
  type feature is not a commit type; the commit types: feat, fix, docs, style, refactor, perf, test,
  build, ci, chore, revert, wip
  help: write the header as <type>(<scope>): <subject>, in lower case, with a type of feat, fix,
  docs, style, refactor, perf, test, build, ci, chore, revert, wip
```

The finding has no location, since the commit does not exist yet; its target is the header.

Pushing a commit `a1b2c3d4e5f6…` made with `git commit -n` and the same message:

```text
error git/commit-message#type-enum commit a1b2c3d4e5f60718293a4b5c6d7e8f9012345678
  a1b2c3d4e5f6: type feature is not a commit type; the commit types: feat, fix, docs, style,
  refactor, perf, test, build, ci, chore, revert, wip
  help: write the header as <type>(<scope>): <subject>, in lower case, with a type of feat, fix,
  docs, style, refactor, perf, test, build, ci, chore, revert, wip
```

Its target, and its key, is the commit id.

## How it differs from the reference

The rule gives the verdicts of `@commitlint/cli` 20.5.3 with that configuration, except:

- Git's own `# Conflicts:` block at the end of a pushed commit's message is not judged. The reference
  reads it as body, so its last path fails `body-full-stop` there.
- The comment character is always `#`; the reference reads git's `core.commentChar`.
- The default ignores read the header only. The reference matches `Merge pull request …`,
  `Merge branch …`, `Merge tag …` and `Merge … into …` at the start of any line, so one line of prose
  in a body, such as `Merge this into that`, turns every check of that message off there.
- A push checks the commits of `<base>..<head>` that main does not hold, where
  `commitlint --from <base> --to <head>` checks them all; for a new branch, with no base, it checks
  `main..head`, where the reference needs a `--from`. A push main already holds is described above.
- `body-full-stop` judges the body above its trailer block; the reference reads trailers as body,
  so a message whose last paragraph is `Co-authored-by: A Person` fails it there.
- `prohibited-body-lines` has no counterpart in the reference.
- `prohibited-trailers` has no counterpart in the reference. It finds the trailer block as git does
  without configuration: the tokens of `trailer.<token>.key` do not count as lines git writes, and
  the separator is always `:`.

## How to fix it

Reword the message and commit again; a commit that already exists is reworded with
`git commit --amend` (the last one) or `git rebase -i` (an older one) before it is pushed. A commit
already shared, which cannot be reworded, gets an exception by its commit id. A message with a type
the project uses beyond the reference's twelve gets it in `types`.

```toml
[[exception]]
rule = "git/commit-message"
target = "<the commit's full id>"
reason = "pushed before the hooks were on"
```

## What a run judges

The exceptions of the rule are due (reported as `gate/exceptions` when they match no finding) only
for what a run judged:

- the message being written, in the `commit-msg` hook: its header, each body line and each trailer,
  the targets of its findings;
- the commits a push adds, by id;
- in every run, each commit id an exception names, re-judged for its exceptions only. One the
  head's history holds is read alone, one ancestry question and one single-commit `git log` per id,
  never a walk of the history, and checked with the current options; one it no longer holds
  (reworded, dropped, or squashed into main) has no finding. A re-judged commit's findings stay only
  where an exception accepts them. A failure the exceptions do not cover, such as a trailer that a
  pattern added later refuses, is reported by the push that brings the commit, not by every hook
  on every branch that holds it.

A pushed commit's body line and trailer are judged by the key a finding on them carries, the
commit's id and the line (`<id> <line>`), so a baseline entry of one is due where the commit is
judged in full.

An exception names the commit's full lower-case id, 40 or 64 hex digits, as the findings do. A
full-length id with an upper-case digit, or a short hex target that git resolves to a commit whose
id begins with it, is a configuration error that gives the full id. A hex target that names no
commit is text, and so is one that names a tag or branch, or is shared by two commits: an
exception for a body line `20261121` under `prohibited-body-lines = ["^\\d+$"]` passes, even
where a release tag is named `20261121`. The verdict depends on the clone: a short id of a commit
a shallow clone lacks is text there, and a later commit can make a text target an error.

So an exception for a shared commit holds in the `pre-commit` and `commit-msg` hooks and in later
pushes, and it is reported once it accepts nothing: after a rewrite, or when new options pass the
commit. A run with N excepted ids asks N ancestry questions and reads at most N commits. A history
cut short by a shallow clone hides an older commit, so its exception is reported there: the CI job
fetches the whole history for a rule that reads it unless `fetch-depth` says otherwise.
