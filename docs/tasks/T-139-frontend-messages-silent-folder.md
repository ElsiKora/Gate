# T-139: `frontend/messages` no longer passes when it reads no message

| Field | Value |
| --- | --- |
| Status | planned, after the first batch (T-127 to T-135) |
| Release | a later `frontend` |
| Writer | a writer session on `task/T-139-frontend-messages-silent-folder` |
| Reviewer | an independent review session |
| Depends on | T-128 merged (both touch `plugins/frontend`; the new pack has a messages folder too) |
| Touches | `plugins/frontend` (`frontend/messages`, its page and tests), `plugins/frontend/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

`frontend/messages` reads only `<folder>/<locale>.json` files directly in the pack's messages
folder. `check()` in `plugins/frontend/src/rules/messages.rs` skips every other path, and returns
with no finding when it found no locale file. The lead confirmed this in the source.

So a project that lays its messages out another way gets no finding: one file per language and
area, `<folder>/<locale>/<area>.json`, or files in no folder at all. The rule passes without
reading a word. A consumer planned exactly that layout and would have stayed green.

Most products translate every text a user reads, so this is a gap, not a choice.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Cover:
   - **Missing base file.** When the base locale's messages are missing, the rule reports it. Say
     whether it always does, or only when the code calls a translation function or the folder
     holds any file. Explain how an app without translations turns this off, and what the
     default is.
   - **Area files.** Whether the rule also supports `<folder>/<locale>/<area>.json`, with a key
     `<area>.<path>` or a namespace, as i18next and next-intl load them. Say which layout an option
     chooses, and how each library maps a namespace to a file.
   - **Unread files.** What a file in the folder that the chosen layout does not read gives: a
     finding, so nothing is skipped without a word.
2. After the lead's yes, implement it. Write fixtures for:
   - each layout;
   - a folder with no base file;
   - a folder of area files under the flat layout;
   - an app without translations.
3. Update the rule page, and add an `## Unreleased` entry to `plugins/frontend/CHANGELOG.md` that
   says which findings can newly appear.

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny, the release build and the
  `frontend` component.
- No tag is pushed.

## Resume point

2026-12-29: planned by the lead, after confirming the gap in the source. It starts after the first
batch.
