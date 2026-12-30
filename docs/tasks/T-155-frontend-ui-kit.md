# T-155: The `frontend` plugin holds an app to its UI kit

| Field | Value |
| --- | --- |
| Status | planned, after the second batch |
| Release | a later `frontend` |
| Writer | a writer session on `task/T-155-frontend-ui-kit` |
| Reviewer | an independent review session |
| Depends on | T-139 and T-145 merged (both touch `plugins/frontend`) |
| Touches | `plugins/frontend` (new rules, their pages and tests), `plugins/frontend/CHANGELOG.md`, `docs/guide/plugins.md`, `docs/plan.md`, this task file |

## Goal

An app with its own UI kit wants every screen built from it. Today each consumer writes that as its
own lint selectors and test scripts. Two consumers want the same norms with different folders, so the
norms belong in the plugin and the folders in rule options.

## The norms

"The kit" is one configured folder, such as `src/shared/ui`. "Outside" is every source file of the app
that is not in it.

1. **No control by hand.** Outside, no native `button`, `details`, `dialog`, `input`, `label`,
   `meter`, `progress`, `select`, `style`, `summary`, `table` or `textarea`: not as an element, not
   through `createElement`, and not as another element with a control's `role`.
2. **The kit's packages stay in the kit.** Outside, no import of a package the kit is built on, a late
   `import()` included. The project lists the packages and any file that may import them as well.
3. **No other look.** Outside, a part of the kit receives a place and a width, not a look. A
   `className` with a class of ground, text, line, corner, shadow, ring or type is reported, and so are
   a forced class (`!`) and a property in brackets. `style` is reported on every element.
4. **Colours in one place.** A literal colour stands in the file of values alone, in styles and in
   code. Code covers a colour's name inside a choice (`a ? "red" : b`, `a ?? "red"`) and in the
   `color`, `fill` and `stroke` attributes of an element. A raw value (a custom property with the
   configured prefix) is read by the file of meanings alone.
5. **The kit asks nobody.** In the kit, no import of the API client, the query library, the router or
   the messages. Words and data come in as properties.
6. **Every part is listed.** Each folder of the kit has a row in its catalogue, and the row names the
   part's exported stories. A story without a row and a row without a story are both reported.
7. **Every story has its pictures.** One picture for each story in each theme, at
   `<pictures>/<theme>/<part>/<story>.png`, with the story's name in kebab case (`FoundByName` is
   `found-by-name.png`). A missing picture and a picture without a story are both reported. Comparing
   the pictures with the page stays the work of the project's own tests.
8. **Every part has a story.** Each folder of the kit holds `<Part>/<Part>.stories.tsx` with at least one
   story, a named export beside `default`. `frontend/colocated-files` holds the reverse: a story has its file.
   The norm needs no catalogue, so a project can turn it on without norm 6.

| Norm | Right | Wrong |
| --- | --- | --- |
| 1 | `<Button>` | `<button>`, `createElement("button")`, `<div role="button">` |
| 2 | `import { Icon } from "@/shared/ui/icon"` | `await import("some-icon-package")` |
| 3 | `<Button className="mt-2 w-full">` | `<Button className="mt-2 bg-card">`, `<Button style={{ margin: 0 }}>` |
| 4 | `color: var(--text-main)` | `color: #ff0000`, `color: tomato`, `var(--raw-red-500)` |
| 5 | a word passed as a property | `useTranslation()` in a part |
| 6 | a row for each part with its stories | a folder without a row |
| 7 | `dark/button/rest.png` and `light/button/rest.png` for the story `Rest` | only one of the two |
| 8 | `button/button.stories.tsx` with `export const Rest` | no such file, or one with `export default` alone |

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Cover:
   - **Rules.** Which norms are rules of their own, so that a project can turn one off without the
     rest, and which options each takes: the kit's folder, the file of values, the file of meanings
     and its prefix, the kit's packages, the names of the roles, the catalogue.
   - **Default.** An app without a kit gets no finding and no configuration error on update. An app
     that names a kit folder which does not exist, or which holds no part, gets a finding: no rule
     passes because it read nothing.
   - **Overlap.** What `frontend/import-direction`, `frontend/packages` and `frontend/style-files`
     already report, so that one fault gives one finding.
   - **Class names.** How norm 3 tells a look from a place: `text-` and `border-` classes also set
     alignment and layout. Say which list decides and what a project may add to it. Say which helper
     calls (`cn`, `cva`) and which templates are read.
   - **Pictures.** The options of norm 7 (the folder and the themes), which files in that folder are
     not pictures, and that a project without the folder's option gets no finding.
2. After the lead's yes, implement it, with a passing and a failing fixture for each row above, for
   both `react-vite` and `tanstack-start`. Decide in the design whether `nextjs` and `react-library`
   take the rules too.
3. **What a rule cannot see** goes on its page in plain words: a class that comes in a variable, a
   role that is computed, a part's state that has no story.

Outside this task: contrast between colours, class names the theme does not know, browser storage,
and a project's own list of packages.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `frontend` component.
- On an export of each of the two consumers' trees, the rules report the same faults as the
  consumer's own checks, or the difference is explained. The comparison runs outside this repository.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from a consumer's written norms and their working checks. The
same day the consumer extended its checks, and norms 4 and 7 were brought up to them. Norm 8 came from the second consumer, also that day.
