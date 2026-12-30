# T-143: `git/commit-message` reads a stored message as it is

| Field | Value |
| --- | --- |
| Status | code written, waiting for a run on the farm |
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
  `# Conflicts:` below the first line, followed only by `#<tab>` lines and blank lines to the end.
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
is not blank, a `gpg:` line included, so a merge form below one turns nothing off. No option, aspect, finding text or key changes.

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

Read-only, with a script over `git log --all --format=%B` of five repositories, as counts:

| Messages | Count |
| --- | --- |
| all | 52,915 |
| with a line that starts with `#` | 1,008 |
| of these, with git's conflict block | 995 |
| of these, whose header no default ignore skips | 161 |
| with another `#` line | 13 |
| of these, with a line the parser reads as an issue reference | 12 |
| only `#` lines, or a header that starts with `#` | 0 |
| with a scissors line, or a `gpg:` line | 0 |

So without the exception for the conflict block, 161 old messages could newly fail `body-full-stop`.
With it, 13 messages are read differently, and 12 of them would get `footer-leading-blank`: their
reference stands directly below a body line. A push judges only the commits it adds, so an old commit is
met only by a push of main without a base, or through an exception for it.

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

## Resume point

2026-12-30: the code, tests, page and changelog are written on `task/T-143-git-stored-message-comments`
and not compiled yet. Next: a short run on the farm of clippy and the tests of `git`, then the review.
