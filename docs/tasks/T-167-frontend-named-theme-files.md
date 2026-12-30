# T-167: `frontend` takes named theme files, and an app can require its messages

| Field | Value |
| --- | --- |
| Status | reviewed, waits for the full round |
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

## Design

### `frontend/style-files`: `theme-files`

A list of globs relative to the project root, `[]` by default; `*` does not cross `/`. The rule takes away one
finding: `global` for the place of a stylesheet that a glob matches. Everything else is judged as today, a
theme file included: `import` outside the app layer, and `global` for a second global stylesheet in the code.

One choice changes when a theme is configured. Today the first global stylesheet imported, in path order,
counts as the one global stylesheet, and the others are told to go into it. A theme must not take that part, so
the first one that is no theme takes it, and only without such a one the first theme does. Without the option
the choice is the one of today. A theme is a stylesheet that a glob matches and that the rule would report by its
place: neither one in the global styles' own folder nor one outside `src/` is a theme, however wide the glob.

A glob is used when it matches a stylesheet that the rule would report by its place: under `src/` (in `nextjs`
also the root `app/`), no CSS module, outside `src/app/styles/` (a library's `src/ui/`). Any other glob permits
nothing and is reported, also when all it matches is a CSS module or a file in `src/app/styles/`. The rule always
reads the project's whole list of tracked files, never the changed files alone, so a run on a change gives the
same answer; a test holds that.

| | |
| --- | --- |
| Aspect | `unused-theme` (new) |
| Place | the file that holds the options: the options file, else the configuration file; no place when the host names neither |
| Target and key | the glob, as written |
| Message | `theme-files names <glob>, which matches no global stylesheet outside src/app/styles/` |
| Help | `correct the glob to where the theme files are, relative to the project root, or remove it` |

In a library the message names `src/ui/`. Configuration errors, which stop the run:

- `theme-files holds an empty glob; write a glob relative to the project root, such as "src/shared/themes/*/theme.css", or remove it`
- `theme-files holds the glob "<glob>" twice; list it once`
- `theme-files glob "<glob>" is not valid: <error>; write a glob relative to the project root, such as "src/shared/themes/*/theme.css"`

### `frontend/messages`: `required`

`false` by default. With `true` the rule does not ask whether code imports the library. The aspect
`locale-keys`, the target (the messages folder), the key and both messages stay the ones that exist, so that an
exception or a baseline entry outlives the option:

- no file of any locale: `<folder>/ has no en.json, the base locale`;
- only files without a message: `<folder>/en.json holds no message of the base locale`.

The help of these two is new with `required = true`:

`option required is true: write the messages of en in <folder>/en.json, set base-locale when the app is written in another language, or remove the option when the app needs no messages`

With `area-files` the path is `<folder>/en/<area>.json` and the messages name `en/`, as today. Three cases are
reported today without an importer and keep their one finding, with `required` too: other locales without the
base locale, a base file whose JSON is not an object (`unread`), and a base locale in the other layout
(`unread`).

### For an existing user

Nothing changes without the options. No finding text, target or key changes. New are the two options and the
aspect `unused-theme`. The plugin takes `globset`, which six other plugins use.

### What stays unseen

- A glob as wide as `src/**/*.css` permits every global stylesheet. The rule does not judge the width of a
  glob; the page advises to name the file (`*/theme.css`).
- Whether the app's global stylesheet imports each theme: the rule reads no `@import`.
- `frontend/layout` reports `src/shared/themes/` itself, once, since `themes` is no segment of the shared layer.
  One exception on the folder covers every brand. Folders below a segment, such as `src/shared/config/themes/`, need none.

### Tests

`theme-files`, in `react-vite`, `tanstack-start` and `nextjs`:

1. two themes that the glob matches, imported by nobody: no finding;
2. `extra.css` beside a theme, and `src/shared/ui/button/button.css`: `global` each, the themes none;
3. a theme imported from a component, by `@/`, by a relative path and with `?url`: `import`;
4. a theme and the global stylesheet imported in the app layer, in both orders: `global` at the theme's import; only
   themes imported: the first one passes; a wide glob: the global stylesheet stays the one;
5. a glob without a match, one that matches a CSS module alone, one that matches a file in `src/app/styles/`
   alone: `unused-theme`, with its message, target and help; beside it a used glob is not reported;
6. `*` does not cross `/`;
7. an empty, a repeated and an invalid glob: the configuration errors;
8. the place of `unused-theme`: the options file, the configuration file, neither;
9. a theme outside `src/`, a theme in a library, a theme and the global stylesheet in two files and with `?url`;
10. the trees of the tests that exist, without the option: the same findings.

`required`, in both layouts, with next-intl and in a library:

1. no folder, only `.gitkeep`, `{}`, `{ "home": {} }`, and an empty area in each file: one finding with the help
   above, with and without an importer;
2. a base locale with a message: no finding;
3. `en.json` that is an array, and the base locale in the other layout: `unread` alone;
4. another locale without the base: the finding and the help of today;
5. `false` and no option: the findings of today.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `frontend` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from a consumer's request. The lead chose the keys `theme-files` and `required`.
The exception per file was tried with the released 0.3.9 and `frontend` 0.4.0: it covers the named file alone,
and is reported once the file is gone. The consumer confirmed the way in: the app layer's one global
stylesheet takes each theme with `@import`, and no code imports a theme.

2026-12-30: the lead agreed to the design. The code, the tests (`theme_files.rs` and two in `messages.rs`), both pages
and the changelog are on `task/T-167-frontend-named-theme-files`, not compiled yet.

2026-12-30: the review found three minors and four nits, all fixed: the place of `unused-theme` in a project without a
configuration file, one definition of what the rule judges by its place, the pages, and the missing tests. Next: the
full round on the farm.
