# T-143: `git/commit-message` reads a stored message as it is

| Field | Value |
| --- | --- |
| Status | planned, after the first batch (T-127 to T-135) |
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

## Resume point

2026-12-29: planned by the lead, from T-131.
