# T-167: `frontend` takes named theme files, and an app can require its messages

| Field | Value |
| --- | --- |
| Status | planned, third batch |
| Release | a later `frontend` |
| Writer | a writer session on `task/T-167-frontend-named-theme-files` |
| Reviewer | an independent review session |
| Depends on | nothing |
| Touches | `plugins/frontend` (`style-files`, `messages`, their pages and tests), `plugins/frontend/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

**Theme files.** `frontend/style-files` lets a global stylesheet stand only in the app layer's `styles`
folder. An app with several brands keeps each brand's theme beside the brand. An exception per file works
today, but each new brand needs one more.

**Messages.** An app whose locales are all `{}`, or that has no messages folder, passes `frontend/messages` as
long as no code imports the translation library. That is right for an app without messages. An app that must
have them cannot say so, and a fault at the start of the work goes unseen.

## Scope

1. `frontend/style-files` gets the option `theme-files`, a list of globs relative to the project root,
   `[]` by default: `theme-files = ["src/shared/themes/*/theme.css"]`. It takes the finding `global`
   from the place of these files alone. Reported as before:
   - another stylesheet beside a theme file (`src/shared/themes/a/extra.css`);
   - a component's global stylesheet (`src/shared/ui/button/button.css`);
   - an import of any global stylesheet from outside the app layer, a theme file included;
   - a second global stylesheet that the code imports: the app's one global stylesheet imports the themes.

   A glob that matches no stylesheet is a finding of its own, so that a moved folder does not leave a dead
   permission.
2. `frontend/messages` gets the option `required`, `false` by default. With `true`, a base locale that has no
   file or no message is reported, whether or not code imports the library.
3. Write the wording of the new findings and their targets here, and message the lead before the code.
4. Fixtures: every line above, right and wrong, and an app without either option, whose findings stay as they
   are.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `frontend` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from a consumer's request. The lead chose the keys `theme-files` and `required`.
The exception per file was tried with the released 0.3.9 and `frontend` 0.4.0: it covers the named file alone,
and is reported once the file is gone. The consumer confirmed the way in: the app layer's one global
stylesheet takes each theme with `@import`, and no code imports a theme.
