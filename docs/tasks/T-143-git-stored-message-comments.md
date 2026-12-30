# T-143: `git/commit-message` reads a stored message as it is

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, not released yet) |
| Release | a later `git` |
| Writer | a writer session on `task/T-143-git-stored-message-comments` |
| Reviewer | an independent review session |
| Depends on | T-131 merged |
| Touches | `plugins/git` (`git/commit-message`, its page and tests), `plugins/git/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

While a message is being written, a line that starts with `#` is a comment that git removes. In a
stored commit such a line is part of the message. The rule treats both the same way, so a pushed
commit whose whole message is `#12 Fix it` counts as a message with only comments and is not checked.
T-131 closed this for the default ignores only.

## Scope

1. Design first. Write the shape in this file and message the lead before any code: how a stored
   message is parsed; which findings change, such as line lengths and trailers of messages with `#`
   lines in the body; and what a consumer's old commits meet, measured read-only and recorded as
   counts only.
2. After the lead's yes, implement it, with tests for the message being written and for a pushed
   commit side by side. Update the page and the changelog.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `git` component.
- No tag is pushed. The lead releases.

## Design (accepted by the lead)

### What differs between the two messages

The message being written is a file that git still cleans up. A stored message is what is left after
that: `git commit -m`, `-F` and `--no-edit` keep `#` lines, and then they are text. The reference does
the same. In `@commitlint/cli` 20.5.3 only `--edit` sets a comment character (`lib/cli.js`), and the
parser strips `#` lines and cuts at the scissors line only when one is set. So for a push the rule moves
towards `commitlint --from --to`, not away from it.

### How a stored message is read

| Part of the message | Being written (unchanged) | Stored |
| --- | --- | --- |
| a line that starts with `#` | a comment, dropped | text: header, body or footer |
| the scissors line and what follows | dropped | text |
| the header | the first line that is no comment | the first line |
| git's own conflict block at the end | dropped, its lines are comments | left out (below) |
| a `gpg:` line | dropped, as the parser does | the same: the parser drops it with or without a comment character |
| the trailer block (`prohibited-trailers`) | as git finds it | the same: git skips `#` lines there in a stored commit too |
| `ignores` | searched in the whole message | the same |

- **The conflict block.** When a merge, rebase or cherry-pick stops on a conflict and is finished with
  `--no-edit`, git stores the list it wrote: `# Conflicts:` and one `#<tab><path>` line per file. Nobody
  wrote that text, and no path ends with a full stop, so reading it as body would fail
  `body-full-stop` on every such commit. The rule leaves it out of a stored message: a line
  `# Conflicts:` below some text, followed only by `#<tab>` lines and blank lines to the end. A commit
  that conflicted twice has two such blocks, and all at the end are left out. With `commit.cleanup =
  scissors` git writes the scissors line and three `#` lines above the block, which go with it.
  `prohibited-body-lines` already leaves out the old form, `Conflicts:` without the `#`; that does not
  change. commitlint judges the block, so the page lists this difference.
- **Trailers.** Checked with git 2.54.0: `git log --format='%(trailers)'` of a stored commit finds a block
  with a `# a note` line inside it, and leaves out a `# tail` paragraph after it. If the rule counted
  `#` lines as prose there, one such line would hide a prohibited trailer. So the block is found as
  now, for both messages.
- **`body-full-stop`** judges the body above the trailer block. In a stored message everything from
  the block's first line on is cut, `#` lines included.
- **`prohibited-body-lines`** reads the `#` lines of a stored message, wherever they are.

In the code, `stored`, which `verdicts` has already, is also given to `message_lines`, `Parsed::read`,
`body_lines` and `above_trailers`. The default ignores of a stored message still read its first line that
is not blank, a `gpg:` line included, so a merge form below one turns nothing off. No option, aspect,
finding text or key changes.

### What changes for an existing user

Only pushed commits, and commits an exception names, are read differently. The hook gives the verdicts
it gave.

- A message with only `#` lines was not checked. Its header is judged now: `#12 Fix it` gets `type-empty`.
- A message whose first line starts with `#` is judged by that line, not by the first line below it.
- A `#` line in the body counts for `body-leading-blank`, `body-max-line-length`, `body-full-stop` and
  `prohibited-body-lines`. The line number in a `body-max-line-length` message counts it too.
- A line such as `#12 had the same cause` is an issue reference and starts the footer. Directly
  below a body line it fails `footer-leading-blank`, and the lines after it are footer lines. A Markdown
  heading (`# Why`, `## Why`) is no reference.
- Text below a stored scissors line is judged.
- Some findings go away: a body whose last line is a `#` line that ends with a full stop now passes
  `body-full-stop`.

`git commit -m '#12 Fix it'` still passes the hook and is then refused by the push. In the hook the
message file looks the same whether git will strip the line or keep it, so the rule cannot tell. The page
says so, and says to start the header with the type.

### Measured on existing commits

Read-only, with a script over `git log --all --format=%B` of five repositories, as counts, taken again
with the rule as it is after the review:

| Messages | Count |
| --- | --- |
| all | 52,982 |
| with a line that starts with `#` | 1,008 |
| of these, with git's conflict block | 995 |
| of these, with two or more blocks | 3 |
| with a block, and a header that no default ignore skips | 67 |
| with another `#` line | 13 |
| of these, with a line the parser reads as an issue reference | 12 |
| only `#` lines, or a header that starts with `#` | 0 |
| with a scissors line, or a `gpg:` line | 0 |

So without the exception for the conflict block, 67 old messages could newly fail `body-full-stop`. (The
design first said 161: that script did not know the ignored form `Merge ... into ...`.) With it, 13
messages are read differently, and 12 of them would get `footer-leading-blank`: their reference stands
directly below a body line. An old commit is met by a push of main without a base, through an exception
for it, in the next CI run of the pull request that holds it, and by the first push of a new branch made
from an unmerged one.

### Tests

Each case runs the same text twice, as the message being written and as a pushed commit:

- `#12 Fix it` alone, and `#12 Fix it` above a well-formed header;
- a `#` line second, longer than the limit, last with and without a full stop, and a Markdown heading;
- `#12 had the same cause` below a body line, and after a blank line;
- a scissors line with text below it;
- a conflict block after a good body, after a merge header that is not ignored, with prose after it
  (then it is text), and as the whole message;
- `prohibited-body-lines` on a `#` line in the body, inside a trailer block and after it;
- `prohibited-trailers` with a `#` line inside the block and after it: found in both messages;
- `body-full-stop` with a `#` line inside and after the trailer block;
- a `gpg:` line, the same in both;
- a commit an exception names, re-judged as a stored message.

The existing test for `#12 Fix it` with a merge form in its body stays as it is.

Added by the lead: a `#` in the middle of a line (`word#id`) reads the same in both messages.

### Decisions of the lead (2026-12-30)

1. Git's own conflict block is left out of a stored message, unlike in commitlint; the page says so.
2. `gpg:` lines stay dropped in both messages, as in the parser; the page says that a message such as
   `gpg: rotate the key` is not checked. Closing that is a separate change.

### The review's findings and what became of them

The independent review of `d0082f0b` found 0 M, 4 S and 7 N. This is the one fix round.

- **S1, S2, fixed.** Every conflict block at the end is left out, and with it the scissors line and the
  `#` lines git writes above it. Those lines alone, without a block, stay text.
- **S3, fixed.** The changelog and this file name the open pull request and the branch made from an
  unmerged one.
- **S4, fixed.** Tests for the old form of the block, for prohibited lines below a stored scissors line,
  for a block below a merge header that is not ignored, and for prose below a block.
- **N1, left:** a path with a line feed makes the block text. Taking any `#` line for part of the block
  would hide a note below it, and such a path is very rare.
- **N2 to N7, fixed:** a block needs text above it; the page and the changelog say what they left out or
  said wrongly; two comments in the code are exact again; the length of a `#` footer line has a test.

## Results of the final round

Thirteen tasks went through one full round together, joined on `task/T-146-merge` at `93f3ba84`: T-136 to
T-140, T-143 to T-147, T-152, T-153 and T-157. On the farm, with git 2.54.0 (2026-12-30), every step exits 0:
`cargo fmt --all --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`,
`cargo deny --locked check`, the release build, the components of `frontend`, `git`, `ledger`, `nestjs` and
`typescript`, and `cargo test --locked` for the whole workspace: 2,027 passed, 0 failed, 7 ignored.

## Resume point

2026-12-30: merged by the lead. The release is v0.3.9 and its plugins, T-164.
