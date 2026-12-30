# T-139: `frontend/messages` no longer passes when it reads no message

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, not released yet) |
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

## Design

The libraries were read in their documentation and in the source of `i18next` 27.2.16 and
`react-i18next` 18.0.4.

### 1. The base locale's messages are missing

The rule reports it when there is a reason to expect messages, which is either of:

- the messages folder holds any file, in any layout; or
- code under `src/` (in Next.js also the root `app/` and the root files), tests and stories left out,
  imports the pack's translation library by value: `react-i18next` or `i18next`; in `nextjs`,
  `next-intl` or one of its subpaths. A type-only import does not count.

The import is the sign, not a call: it also covers `<Trans>`, `i18n.t` and `createInstance`, which the
rule does not follow.

**An app without translations** has neither, so it gets no finding and sets nothing. Its literal texts
are still reported by `frontend/literal-text`. There is no option for it.

**An app that translates but keeps its messages outside the repository** (a translation service, a
library whose host app supplies them) gets the finding, since the rule can check nothing there. It
turns the rule off, `"frontend/messages" = { level = "off" }`, and that line says so to every reader.

The finding is today's, with the same aspect, target and key:

| Case | Text |
| --- | --- |
| `locale-files` | `src/shared/i18n/messages/ has no en.json, the base locale` (unchanged) |
| `area-files` | `src/shared/i18n/messages/ has no en/, the base locale` |

When no message was read at all, only the help differs: `<file> imports react-i18next: write the
messages of en in <path>, or turn the rule off when the messages are not in this repository`, `<file>`
being the first importer in path order. Help is no part of a fingerprint.

The finding is left out when the base locale is there in the other layout (`messages/en/` under
`locale-files`, `messages/en.json` under `area-files`): the `unread` finding of item 3 names that very
path, and one fault gives one finding.

### 2. Area files

A new option chooses the layout. The rule never guesses it: a guess would accept a folder that holds
both.

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `layout` | `"locale-files"` or `"area-files"` | `"locale-files"` | `<folder>/<locale>.json`, or `<folder>/<locale>/<area>.json` |
| `default-area` | string | `"translation"` | i18next's `defaultNS`: the area of a call that names none |
| `fallback-areas` | list of strings | `[]` | i18next's `fallbackNS`: the areas searched after the call's own |

`default-area` and `fallback-areas` have a meaning only for `area-files` in a pack that uses i18next.
Set anywhere else they are a configuration error, so no option is ignored without a word.

**How a library maps an area to a file.** The two differ, and the rule follows each one's documentation:

| Pack | The area is | A message is named | Loaded as |
| --- | --- | --- | --- |
| `react-vite`, `tanstack-start`, `react-library` (i18next) | the namespace, which is the file's name | `home:title`, as i18next writes it | `./locales/${language}/${namespace}.json` |
| `nextjs` (next-intl) | only a file; the namespaces are the keys inside it | `Home.title` | each file spread into one object |

**The area of an i18next call**, in the order i18next applies:

1. `t("home:title")`: `home`. The text is split at the first `:` only when i18next splits it: a key
   with a space, `,`, `?`, `!` or `;` before its first `.` (anywhere, when it has no `.`) is
   natural language, and stays whole.
2. `t("title", { ns: "home" })`: `home`.
3. `useTranslation("home")`, or the first name of `useTranslation(["home", "common"])`: `home`.
   react-i18next searches the others only with `nsMode: "fallback"`, which the rule does not assume.
4. otherwise `default-area`.

`fallback-areas` are searched after it. A `keyPrefix` goes in front of the whole text before it is
split, as i18next does, so `t("home:title")` under a `keyPrefix` is reported: it does not resolve.

**What is compared.** Each `<locale>/<area>.json` with the base locale's file of the same name, for
every pack, with today's texts for one key. An area that a locale lacks, or has alone, is one finding,
not one per key:

| Aspect | Text | Target |
| --- | --- | --- |
| `locale-keys` | `<folder>/de/ has no home.json, an area of <folder>/en/` | `<folder>/de#home.json` |
| `locale-keys` | `<folder>/de/home.json is an area that <folder>/en/ lacks` | the path |
| `unknown-key` | `<file> shows the message home:title, which <folder>/en/ lacks` | `<file>#home:title` |
| `duplicate` (new, `nextjs` only) | `<folder>/en/home.json has the key Home, which <folder>/en/common.json has too` | `<path>#Home` |

`duplicate` is about a top-level key in two files of one locale. next-intl's documented spread keeps
the later file's value alone, so messages the rule counts would be missing in the app.

### 3. Files the layout does not read

A new aspect, `unread`. Every tracked file below the messages folder is read or reported; only names
that start with `.` are left out, as in `frontend/file-names`. A sub-folder is one finding, not one per
file.

| Layout | What | Text |
| --- | --- | --- |
| `locale-files` | a folder in the messages folder | `<folder>/en/ is not read: messages are <folder>/<locale>.json` |
| `locale-files` | a file that is not `.json` | `<folder>/en.ts is not read: messages are <folder>/<locale>.json` |
| `area-files` | a file directly in the messages folder | `<folder>/en.json is not read: messages are <folder>/<locale>/<area>.json` |
| `area-files` | a folder in a locale's folder, or a file there that is not `.json` | the same form |
| both | a file at a place that is read, whose JSON is no object | `<path> holds no messages: its JSON is not an object` |

The help of the first and the third row names the other layout and the option that chooses it; the help
of the others says to write the messages as JSON at the path the layout reads, or to move the file out
of the folder. The target is the path, without the slash. A `README.md` or an `index.ts` in the folder
is reported too: code belongs one level up, in the `i18n` segment, and a folder of messages alone is
what makes "everything was read" true.

Areas are one level deep. A namespace with a slash in its name is not documented by i18next, and its
folder is reported.

### 4. A namespace or prefix that is not a literal

Before, `useTranslations(name)` and `keyPrefix: name` with a variable counted as "none", and each key was then
looked up at the wrong place and reported as unknown. A call is now unread when what decides the place is not
written out:

- in both layouts: next-intl's namespace, a hook's `keyPrefix`, and the options of an i18next hook in a variable
  or with a spread;
- with `area-files` alone: a hook's i18next namespace. Under `locale-files` one file is one namespace, so the
  key is still checked.

`undefined` and `null` still mean none.

The options of a single i18next call are different: `t("title", values)` is common, and a mistyped key in it is
what the rule is there for. When they, their `keyPrefix` or, with areas, their `ns` are not written out, the key
is reported only if no message of the base locale has it in any area: neither as written, nor at the end of a
longer key, nor with a plural form, a context or a key below it, which `returnObjects` gives.

### What changes for an existing user

With the default options:

- **New.** `locale-keys`, the missing base locale, in a project whose folder holds no locale file while
  the code imports the library; `unread`, for whatever else lies in the messages folder.
- **New.** The same finding for a base file without a message, while the code imports the library.
- **Ended.** `unknown-key` for the calls of item 4, for `t("title", values)` when a message may fit, and for each
  message a base file without messages lacks.
- **Unchanged.** A project whose folder holds only `<locale>.json` files, each an object and the base with a
  message. Every existing text, target and key. Under `locale-files` the namespace of an i18next call is still not
  read: one file is one namespace.

The changelog names the new findings and the way out of each.

### What stays unseen

This goes on the rule's page:

- messages in a place the standard does not know (`public/locales/`, a `.ts` object) are not read; the
  app gets the finding of item 1 through its import;
- an app that translates with something other than its pack's library, which `frontend/packages` reports
  when it knows the package;
- keys in variables, `<Trans i18nKey>`, `i18n.t`, `t` passed to another function, the selector form
  `t(($) => $.home.title)`, a list of keys;
- the library's own settings: other separators, `nsMode`, how the app's loader joins the files. The
  options repeat `defaultNS` and `fallbackNS`; the rule does not compare them with the code.

Locale and area names stay under `frontend/file-names`: `pt-br`, for a folder as for a file today.

### Tests

In `plugins/frontend/tests/messages.rs`, synthetic trees:

1. `locale-files` with base and one more locale: no finding (the existing tests stay as they are).
2. No folder, code imports `react-i18next`: one finding, text and help. The same for `i18next` alone, for
   `next-intl/server` in `nextjs`, and for a library's `src/i18n/messages/`.
3. An app without translations: no finding in each pack; nor with a type-only import, nor with an
   import in a test file.
4. Only `de.json`: the missing base, as today.
5. Area files under `locale-files`: one `unread` finding per locale folder, no missing base beside it.
6. A lone `README.md` and an importing app: `unread` and the missing base; a lone `.gitkeep`: the
   missing base only.
7. `area-files`, i18next: passes with each of the four ways to name an area, `fallback-areas` and
   `default-area`; fails for an unknown key, an unknown area, `home:title` under a `keyPrefix`.
8. `area-files`, natural-language keys with a colon stay whole.
9. `area-files`, a missing area, an extra area, a missing key, an empty message, plural forms.
10. `area-files`, next-intl: keys of all files count together; `duplicate`.
11. `area-files` with `en.json` in the folder, a nested folder, a `.ts` file: `unread`.
12. `area-files` without the base locale: the missing base.
13. A JSON array as a messages file: `unread`, in both layouts.
14. A next-intl namespace and a hook's `keyPrefix` in a variable: no finding, in both layouts; call options in a
    variable: a finding only for a key no message has; an
    i18next namespace in a variable: no finding with `area-files`, checked with `locale-files`; `undefined`: read.
15. `default-area` under `locale-files`, and in `nextjs`: a configuration error; an unknown `layout` too.

### Agreed

By the lead, on 2026-12-30: yes to the design and to the proposal in each question below. Added to the
tests: the help names the first importer in path order, whatever order the files are read in, and a run on a
change that touches neither the messages nor an importer gives the result of a run on the whole tree. Added to
the page: what a next-intl project does that names its namespaces like its files, and that a call with a
variable namespace is passed without a check.

### After the review

The review of `d52d2c4f` found six points to fix and nine small ones. By the lead's decision a base locale whose
files are objects without a message counts as missing when the code imports the library:
`<folder>/en.json holds no message of the base locale`, with the target and key of the missing base. The rule
stops there, so the locale gives one finding and not one per message. With `area-files` one area that holds a
message is enough.

Also changed: a call's own `keyPrefix`, a list in its `ns` and options after a default text are read, each
confirmed in i18next's `getFixedT`, `resolve` and `overloadTranslationOptionHandler`; an unread file below the
base locale's folder no longer hides that the locale is missing; a base file that is no object gives its own
finding alone; an empty area name is a configuration error. The page names more of what stays unseen.

Left as it is: the test of a run on a change guards the rule alone, since which projects a change selects is
the host's work and is tested there.

The questions to the lead were:

1. The sign that an app translates is the import of the pack's library, and there is no "required"
   option. Agreed?
2. For next-intl the rule takes the documented form, files spread into one object, not one namespace per
   file name. A project that keys its messages by file name would get `unknown-key` findings. Agreed?
3. `default-area` and `fallback-areas`: both now, or `default-area` alone? Without the second, a text
   that `fallbackNS: "common"` finds is a false finding, so the proposal is both.
4. `unread` covers a `README.md` and an `index.ts` in the messages folder. Strict as written, or only
   files that could hold messages?
5. Item 4 ends false findings that exist today under the flat layout as well. In this task?

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny, the release build and the
  `frontend` component.
- No tag is pushed.

## Results of the final round

Thirteen tasks went through one full round together, joined on `task/T-146-merge` at `93f3ba84`: T-136 to
T-140, T-143 to T-147, T-152, T-153 and T-157. On the farm, with git 2.54.0 (2026-12-30), every step exits 0:
`cargo fmt --all --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`,
`cargo deny --locked check`, the release build, the components of `frontend`, `git`, `ledger`, `nestjs` and
`typescript`, and `cargo test --locked` for the whole workspace: 2,027 passed, 0 failed, 7 ignored.

## Resume point

2026-12-30: merged by the lead. The release is v0.3.9 and its plugins, T-164.
