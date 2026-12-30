# T-155: The `frontend` plugin holds an app to its UI kit

| Field | Value |
| --- | --- |
| Status | in progress: step 1 released in `frontend` 0.4.2, steps 2 and 3 follow |
| Release | a later `frontend` |
| Writer | a writer session on `task/T-155-frontend-ui-kit` |
| Reviewer | an independent review session |
| Depends on | T-139 and T-145 merged (both touch `plugins/frontend`) |
| Touches | `plugins/frontend` (new rules, their pages and tests, two dependencies), `plugins/frontend/CHANGELOG.md`, `Cargo.lock`, `docs/guide/plugins.md`, `docs/plan.md`, this task file |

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

## Design (approved by the lead)

### Rules

Eight rules, one per norm, so that a project turns each on or off alone. Each has the aspect `input`: the rule
could not read what its options name ([Nothing read](#nothing-read)).

| Norm | Rule | Aspects | Its own options | Needs `kit` |
| --- | --- | --- | --- | --- |
| 1 | `frontend/native-controls` | `element`, `role`, `input` | `roles` | yes |
| 2 | `frontend/kit-packages` | `import`, `input` | `packages` (required), `importers` | yes |
| 3 | `frontend/kit-look` | `class`, `style`, `input` | `looks` | yes |
| 4 | `frontend/colors` | `literal`, `raw`, `input` | `values` (required), `meanings`, `raw-prefix` | no |
| 5 | `frontend/kit-imports` | `import`, `input` | `packages` | yes |
| 6 | `frontend/kit-catalog` | `part`, `story`, `input` | `catalog` (required) | yes |
| 7 | `frontend/story-pictures` | `missing`, `unknown`, `input` | `folder`, `themes` (both required) | yes |
| 8 | `frontend/kit-stories` | `missing`, `empty`, `place`, `loose`, `input` | none | yes |

The kit's folder is one key of the plugin's options, since seven rules read it:

```toml
[plugins.frontend]
source = "ElsiKora/Gate:frontend@<version>"
options = { pack = "react-vite", kit = "src/shared/ui" }

[rules]
"frontend/native-controls" = "error"
"frontend/kit-look" = "error"
"frontend/kit-imports" = "error"
"frontend/kit-stories" = "error"
"frontend/kit-packages" = { level = "error", options = { packages = ["@sample/*", "some-icons"], importers = ["src/shared/lib/classes/**"] } }
"frontend/colors" = { level = "error", options = { values = ["src/app/styles/palette.css"], meanings = ["src/app/styles/meanings.css"], raw-prefix = "--raw-" } }
"frontend/kit-catalog" = { level = "error", options = { catalog = "src/shared/ui/catalog.md" } }
"frontend/story-pictures" = { level = "error", options = { folder = "test/screens", themes = ["light", "dark"] } }
```

`kit` is a folder below `src/`, relative to the project root, without `..`, a glob or a slash at the end; anything
else is a configuration error. It has no default. The seven rules declare it as a need, as every rule declares
`pack`, so a rule that is on without it stops the run with exit 2 and the line to write.

### Presets and what an update changes

No preset turns the eight rules on. A preset would have to stay silent in an app without a kit, and then also in
an app that turned a rule on and forgot `kit`. So:

- an app that updates gets no finding and no configuration error, whichever preset it extends;
- a rule that is on always reads something, or says that it could not.

One update does ask for something: a project that writes the family, `"frontend/*" = "error"`, turns the new rules on
with it and stops with exit code 2 for want of `kit`. `enabled_rules` in `crates/gate-host/src/plugins.rs` gives
a family every rule of its plugin. The changelog and the plugin's page show the lines that answer it.

`LEFT_OUT` in `plugins/frontend/tests/presets.rs`, the plugin's page and `docs/guide/plugins.md` name the rules and
the reason, as for `typescript/forbidden-calls`.

### Packs

All four take all eight rules. They read configured folders, JSX and stylesheets, and no framework changes what
a control or a color is. What differs by pack:

- the default packages of `kit-imports` (below);
- in `nextjs`, the root `app/` and the files Next.js looks up at the project root are outside the kit too;
- in `react-library` the kit is mostly `src/ui`, and "outside" is the rest of `src/`.

### What is read

- **The kit**: the files below `kit`. **Outside**: every `.ts` and `.tsx` file the plugin's code rules read that is
  not in the kit, tests and stories included, and without the generated API client, except for `kit-packages`,
  which reads imports.
- **A part**: a folder directly in the kit that holds, at any depth, a `.tsx` file that is neither a test nor a
  story. So a folder of fonts or of helpers is no part, and needs no option to say so.
- **The stories of a part**: what Storybook's index finds in `<Part>/<Part>.stories.tsx`: exported variables with a plain
  name, exported functions and the names of `export { … }`, without `default` and `__namedExportsOrder`. A type, a class,
  an enum, a destructured name and `export *` are none.
- `[languages.typescript] skip-folders` holds for all of it but the pictures, which often lie in a skipped `test/`.

### Norm 1: `frontend/native-controls`

Reports, outside the kit:

- `element`: a JSX element named `button`, `details`, `dialog`, `input`, `label`, `meter`, `progress`, `select`,
  `style`, `summary`, `table` or `textarea`; a member element with such a name (`<motion.button>`); and
  `createElement("button")` on any receiver (`React.`, `document.`).
- `role`: a control's role on any element, `<div role="button">`, also in a choice (`a ? "button" : undefined`), in a
  list of roles, and in the properties of `createElement("div", { role: "button" })`.

`roles` replaces the default list: `alertdialog`, `button`, `checkbox`, `combobox`, `dialog`, `grid`, `listbox`, `menu`,
`menubar`, `menuitem`, `menuitemcheckbox`, `menuitemradio`, `meter`, `option`, `progressbar`, `radio`, `radiogroup`,
`searchbox`, `slider`, `spinbutton`, `switch`, `tab`, `table`, `tablist`, `textbox`, `tree`, `treegrid`, `treeitem`. The
elements are fixed.

### Norm 2: `frontend/kit-packages`

- `packages`: at least one. A name covers its subpaths (`@sample/parts` covers `@sample/parts/dialog`), and
  `@scope/*` every package of a scope. Another `*`, an empty or a repeated entry is a configuration error.
- `importers`: globs of files outside the kit that may import them too; `[]` by default. `*` does not cross `/`.

Every form the plugin's reader of imports knows is read: declarations, re-exports, `import()`, `import("…")` types,
`require`. A type-only import counts: a type of the package in a screen's properties ties the screen to it.

### Norm 3: `frontend/kit-look`

**Which elements.** `style` on every element outside the kit. A class only on a **part of the kit**: an element
whose name comes, through the file's imports and `const` bindings, from a module that resolves into the kit
(`<Button>`, `<Dialog.Content>`, `const Main = Button; <Main>`). A capital letter alone is not enough: a router's
`Link` or a widget of the app is not a part of the kit, and its look is its own matter. `createElement(Button, { … })`
is read as the element it makes.

**Which attributes.** `className`, and every attribute that ends in `ClassName` (`viewportClassName`), since it is the
same door under another name.

**Which texts.** In the attribute's value:

- strings, and the written pieces of a template;
- both sides of a choice, the right side of `&&`, both sides of `||` and `??`;
- the arguments of any call, whatever the helper is called (`cn`, `clsx`, `cva`, `twMerge`), and the list in
  `[…].join(" ")`;
- the elements of a list, and the keys of an object: a value there is a condition (`{ "bg-card": active }`) or the choice of
  a variant (`variants({ tone: "outline" })`), and no class;
- what a function in the attribute returns, `(state) => cn(…)`.

A comparison (`size === "text"`), a condition and a computed key are no classes. A class that a template cuts is
judged by what is written before the cut: `` `bg-${tone}` `` is a class of ground. A piece after a cut
(`` `${side}-card` ``) is not judged.

**Which classes.** A list of looks decides; everything else is a place. A class is read without its variants
(`hover:`, `data-[open]:`, a prefix), its minus and what follows `/`.

| Group | Looks |
| --- | --- |
| ground | `accent-*`, `bg-*`, `fill-*`, `from-*`, `mask-*`, `opacity-*`, `to-*`, `via-*` |
| text | `caret-*`, `decoration-*`, `line-through`, `no-underline`, `overline`, `placeholder-*`, `text-*`, `underline`, `underline-*` |
| line | `border`, `border-*`, `divide-*`, `outline`, `outline-*`, `stroke-*` |
| corner | `rounded`, `rounded-*` |
| shadow | `drop-shadow`, `drop-shadow-*`, `inset-shadow-*`, `shadow`, `shadow-*` |
| ring | `inset-ring`, `inset-ring-*`, `ring`, `ring-*` |
| type | `antialiased`, `capitalize`, `font-*`, `italic`, `leading-*`, `lowercase`, `normal-case`, `not-italic`, `subpixel-antialiased`, `tabular-nums` and the other numeric forms, `tracking-*`, `uppercase` |
| filter | `backdrop-*`, `blur`, `blur-*`, `brightness-*`, `contrast-*`, `grayscale`, `grayscale-*`, `hue-rotate-*`, `invert`, `invert-*`, `mix-blend-*`, `saturate-*`, `sepia`, `sepia-*` |

Places, though they begin like a look:

- `text-left`, `text-center`, `text-right`, `text-justify`, `text-start`, `text-end`, `text-wrap`, `text-nowrap`,
  `text-balance`, `text-pretty`, `text-ellipsis`, `text-clip`;
- `border-collapse`, `border-separate`, `border-spacing-*`.

Reported whatever the class is: one that is forced (`!mt-2`, `mt-2!`) and a property in brackets (`[color:inherit]`).
A value in brackets is judged by its class: `w-[27px]` is a place, `bg-[#fff]` a look.

`looks` adds a project's own utilities in the same two forms, `headline` and `glow-*`. It is `[]` by default and takes
nothing away from the list. Height, padding, gap, transforms, transitions and `hidden` are not on the list, and a
project that wants them reported adds them.

### Norm 4: `frontend/colors`

`values` and `meanings` are lists of globs, because an app with several themes has one file of values for each:
`["src/shared/themes/*/theme.css"]`. `meanings` and `raw-prefix` are set together or not at all; without them the
aspect `raw` has nothing to hold. `raw-prefix` starts with `--`.

**Literal, in every stylesheet and code file of the app, the kit included, but the files of values:**

- `#` with 3, 4, 6 or 8 hexadecimal digits;
- the functions `rgb`, `rgba`, `hsl`, `hsla`, `hwb`, `lab`, `lch`, `oklab`, `oklch` and `color` whose first argument is a value: a
  number, a color space of `color()`, or `from` a literal color. A color made from a variable (`hsl(var(--main))`,
  `rgba($main, 0.5)`) has a name, and "a color(s)" in a text is no color;
- the 148 color names of CSS. `transparent`, `currentcolor` and the system colors are none.

**In a stylesheet** the values of declarations are read, those of custom properties and `@theme` blocks included, also in
nested rules, in `.css`, `.scss` and `.less`; further `@apply`, `@value` of CSS modules, the at-rules of SCSS that hold values,
as a statement and as the head of a block, and the arguments of a mixin of Less. Comments, selectors, strings, `url(…)` and
the conditions of `@media` and `@supports` are not. `.sass` is not read, since its indented syntax has no braces. A color name
does not count in a property whose words the author makes up: `animation*`, `container*`, `counter-*`, `font*`, `grid*`,
`transition*`, `will-change`, names of timelines, anchors and view transitions. In an at-rule it counts inside parentheses and
brackets.

**In code** the first two forms are read in every string and template. In `href`, `to`, `hash` and `id`, where `#add` is a place on
a page, at the end of an address and in `url(#…)` a `#…` is none. A name counts only where it is a color:

- as the value of a property, an attribute or a field whose name ends in `color`, `colour`, `background`, `fill` or `stroke`
  (`stopColor`), as the default of such a destructured property, and as what is assigned to such a member;
- in each also inside a choice (`a ? "red" : b`, `a ?? "red"`).

**Raw:** a name with the prefix anywhere in a stylesheet or in a text of the code (`bg-(--raw-red-500)`), but in the
files of values and of meanings. It counts where it is declared as well as where it is read.

### Norm 5: `frontend/kit-imports`

In every file of the kit, tests and stories included, no import, type-only ones too, of:

- the pack's translation library, router and query library, subpaths included:

  | Pack | Packages |
  | --- | --- |
  | `react-vite`, `tanstack-start` | `@tanstack/react-query`, `@tanstack/react-router`, `@tanstack/react-start`, `@tanstack/router-core`, `i18next`, `react-i18next` |
  | `nextjs` | `@tanstack/react-query`, `next-intl`, `next/headers`, `next/link`, `next/navigation`, `next/router` |
  | `react-library` | `@tanstack/react-query`, `@tanstack/react-router`, `@tanstack/router-core`, `i18next`, `react-i18next` |

- a file of the app's own messages module, `src/shared/i18n/` (a library's `src/i18n/`), by any path.

`packages` adds further ones, `[]` by default, in the forms of norm 2. It takes nothing away. The API client is left to
`api-boundary` ([Overlap](#overlap)).

### Norm 6: `frontend/kit-catalog`

The catalog is a tracked Markdown file. A row is a table row whose first cell is one name in backquotes, the
part's folder as written. Its last cell names the stories, each in backquotes, in any order; the cells between are free.
Reported: a part without a row, a row without a part, a second row of one part, a story its row does not name, and a
name in the row that is no story. A part without a row gives one finding, not one more for each story.

```markdown
| Part | What it is for | Stories |
| --- | --- | --- |
| `button` | An act. | `Rest`, `FoundByName` |
```

### Norm 7: `frontend/story-pictures`

A story has a picture in each of `themes`, at `<folder>/<theme>/<part>/<story>.png`. `<part>` is the part's folder as written.
`<story>` is the name as Storybook writes it into the story's address, which is what a picture test has at hand:
`FoundByName` is `found-by-name`, `OpenURL` is `open-url`, `Size2` is `size-2`.

- `missing`: a story without its picture, one finding for each theme.
- `unknown`: a tracked `.png` below `folder` that is no picture of a story: the story or the part is gone, the theme is
  not listed, or it lies at another depth.

Every other file of the folder (a script, a list of settings, a `README.md`) is no picture and is not read.

**The folder in another project.** `test/` is often a project of its own, nested in the app's. The host drops a finding
at a file that a nested project owns, so an unknown picture reported at itself would vanish without a word. Both
aspects are therefore reported in the kit, at the part's stories file or the kit's folder, with the picture as target. The page
also tells such an app to grant the folder, `reads = ["apps/web/test/screens"]`, written from the repository root: then a
change of a picture alone selects the app's project. The catalog, which may lie in a `docs/` with a project of its own, is
treated the same way.

### Norm 8: `frontend/kit-stories`

- `missing`: a part without `<Part>/<Part>.stories.tsx`.
- `empty`: that file exports no story.
- `place`: another `*.stories.tsx` in the kit. Norms 6 and 7 name a story by its part and its name, so a second file
  could hide a story from both. A part that has only such a file gives `missing` alone, whose help names the file.
- `loose`: a `.tsx` component directly in the kit. It is in no folder, so norms 6, 7 and 8 would never ask about it.

### Nothing read

The aspect `input`, at the file the options came from (`options-file`, or the project's `gate.toml`), as
`typescript/forbidden-calls#unused-path`:

| When | Rules | What else the rule reports then |
| --- | --- | --- |
| `kit` holds no tracked file, or no part | the seven with `kit` | nothing: with a wrong folder everything would be "outside" |
| a glob of `importers`, `values` or `meanings` matches no file | `kit-packages`, `colors` | the rest as usual; with no file of values at all, nothing |
| none of `packages` is in `package.json` | `kit-packages` | the rest as usual |
| `catalog` is not tracked, or has no row | `kit-catalog` | nothing |
| `folder` holds no `.png` | `story-pictures` | nothing |

Each rule reports for itself, as the ledger's rules do for a missing file: they have levels of their own, and one of
them may be the only one that is on. A single package that `package.json` does not have is no finding, because a
project may close a package to its screens before the kit takes it.

### Findings

Every target is `<path>#<name>` unless the table says otherwise. `<kit>` is the configured folder.

| Finding | Message | Target |
| --- | --- | --- |
| `native-controls#element` | `<path> draws a native button outside the kit <kit>/` | `<path>#button` |
| `native-controls#role` | `<path> gives an element the role button outside the kit <kit>/` | `<path>#role:button` |
| `kit-packages#import` | `<path> imports some-icons, a package of the kit <kit>/` | `<path>#<specifier>` |
| `kit-look#class` | `<path> gives the part Button the class bg-card, a look (ground)`; `…, which is forced`; `…, a property in brackets` | `<path>#Button:bg-card` |
| `kit-look#style` | `<path> gives the element div a style of its own` | `<path>#div:style` |
| `colors#literal` | `<path> writes the color #ff0000; literal colors stand in <values>` | `<path>#<color as written>` |
| `colors#raw` | `<path> names the raw value --raw-red-500, which only <meanings> reads` | `<path>#--raw-red-500` |
| `kit-imports#import` | `<path> imports react-i18next, and a part of the kit asks nobody` | `<path>#<specifier>` |
| `kit-catalog#part` | `<kit>/button has no row in <catalog>` | the folder |
| | `<catalog> has a row for carousel, which is no part of <kit>/: line 4`; `<catalog> has more than one row for button: lines 3, 5` | `<catalog>#carousel` |
| `kit-catalog#story` | `<stories file> exports the story Rest, which the row of button in <catalog> does not name` | `<stories file>#Rest` |
| | `<catalog>:3 names the story Old of button, which <stories file> does not export` | `<catalog>#button:Old` |
| | `<catalog>:3 names stories of button, which has no button.stories.tsx` | `<catalog>#button` |
| `story-pictures#missing` | `the story Rest of button has no picture <picture>` | the picture |
| `story-pictures#unknown` | `<picture> shows no story: button has no story old`; `… <kit>/ has no part carousel`; `… sepia is no theme of the option themes`; `… a picture is <folder>/<theme>/<part>/<story>.png` | the picture |
| `kit-stories#missing` | `<kit>/button has no button.stories.tsx` | the folder |
| `kit-stories#empty` | `<path> exports no story` | the file |
| `kit-stories#place` | `<path> is a second stories file of the part button`; `<path> is a stories file outside a part of the kit` | the file |
| `kit-stories#loose` | `<path> is a component directly in the kit, so no rule asks for its stories` | the file |
| `#input` | `kit names <kit>, which holds no file`; `kit names <kit>, which holds no part: a folder with a .tsx component`; `values names <glob>, which matches no file`; the others alike | the folder, the glob, or the option's name |

Help lines, which the project reads as what to do:

- norm 1: `use the part of the kit that draws it, or add one to <kit>/`
- norm 2: `use the part of the kit that stands on it, or add one to <kit>/`
- norm 3: `give a part a place and a width from outside; another look is a property of the part, such as a variant`; for
  `style`: `write the place and the width as classes, and a value known only at run time inside a part of the kit`
- norm 4: `give the value a name in <values> and use the name`; for `raw`: `use the meaning of the value from <meanings>, or add one there`
- norm 5: `take the words, the data and the links as properties; the screen that uses the part gives them`
- norms 6 to 8: the row, the picture or the file to add, or the one to delete, by its path.

### Overlap

| Fault | Reported by | So the new rule |
| --- | --- | --- |
| a part imports the API client | `api-boundary#client-import`, type-only imports too | `kit-imports` leaves it out, and its page says that `api-boundary` has to be on |
| a part imports an HTTP package or calls `fetch` | `api-boundary#raw-call` | the same |
| a part imports a feature, a page, another layer | `import-direction#layer` | `kit-imports` leaves it out |
| a part imports the messages module by a wrong path form | `import-paths` reports the form | `kit-imports` reports the import: two faults |
| two router or translation packages in `package.json` | `packages` | reads no import, no overlap |
| a stylesheet in a wrong place | `style-files` | `colors` reads what a sheet holds, not where it is |
| a stories file without the file it is about | `colocated-files` | `kit-stories` holds the reverse. A part with stories needs both, `<Part>.tsx` and `<Part>.stories.tsx`, and the help of `missing` names the first when it is not there |
| `<Button className="bg-[#fff]">` outside the kit | `kit-look#class` and `colors#literal` | both: another look, and a color without a name. In the kit only the second is a fault |

### What the rules cannot see

This goes on the pages in plain words:

- a tag in a variable or a property (`const Tag = "button"`, `as="button"`), `styled.button`, HTML in a string;
- a class that stands as a value in an object inside the attribute;
- a role, a class or a color that is computed or comes in a variable; a class of a CSS module on a part; properties
  that are spread (`{...given}`);
- a part that comes through a module outside the kit which exports it again, or through `lazy(() => import(…))`;
- a kit that is a package of the workspace instead of a folder of the app;
- a part that asks through a helper: `src/shared/lib/use-profile` that imports the query library;
- an HTML id of three, four, six or eight letters from `a` to `f` in a text, `querySelector("#add")`, which reads as a color
  and needs an exception; a color in an asset, in HTML or JSON; `.sass`, whose indented syntax is not read;
- a state of a part that has no story, and whether a picture still shows what the page draws;
- a story's `includeStories` and `excludeStories`: a helper that a stories file exports counts as a story.

### Delivery in three steps

Each step is reviewed, green on the farm and merged on its own, and each is useful without the next.

1. The option `kit`, the shared reader of drawn elements, and norms 1, 2, 3 and 5: what stands in the code.
2. Norms 8, 6 and 7: parts, stories, the catalog, the pictures. New dependency `pulldown-cmark`, which five plugins
   already link.
3. Norm 4: the reader of stylesheets, the largest single piece, and the one that no other norm waits for.

`globset` came to the plugin with T-167. T-167 merges first, and main is merged into the branch
before step 1 is reviewed.

### Tests

Synthetic trees, each row of the table above right and wrong, for `react-vite` and `tanstack-start`; what differs by
pack also for `nextjs` and `react-library`.

- **Setting.** Each rule without `kit` is a configuration error that names the key; a `kit` outside `src/`, with `..` or a slash
  at the end; every row of [Nothing read](#nothing-read); both presets on an app without a kit give what they gave.
- **Norm 1.** Each element; `createElement` on `React`, on `document` and alone; `<motion.button>`; a role in a choice and in a
  list; the same code in the kit passes; `roles` replaces the list.
- **Norm 2.** A subpath, a scope, `import()`, a re-export, a type; `some-icons-extra` is not `some-icons`; an importer passes.
- **Norm 3.** Each group once, each place that begins like a look, a Vite app whose alias stands in `tsconfig.app.json`; force before and after; brackets; variants; a cut
  template; `cn` with a condition and an object; a function; a comparison passes; a router's `Link` passes; a part under
  another name and a member part are found; `style` on a native element and on a part; `looks`.
- **Norm 4.** Each form in a sheet, in a custom property, in `@theme`, nested, in a comment and in a selector; an animation named
  `snow`; `hsl(var(--main))`; a name in a choice and in an attribute; `href="#add"`; raw values in a class; two theme files.
- **Norm 5.** Each pack's packages, a type, a story, the messages module by both path forms; the API client gives no finding here
  and one in `api-boundary`.
- **Norms 6 to 8.** Each finding of the table; a folder of fonts is no part; a part's name in capitals; a table in a code
  fence is no row; a picture of an unlisted theme; other files beside the pictures; `skip-folders = ["/test"]`; the location of an
  unknown picture is in the kit.

**The comparison** runs outside this repository, on an export of each consumer's tree with the farm's component: first the
tree as it is, then with each fault the consumer plants in its own tests. Differences expected from the design, all of
them to be shown there: a class on a component that is not of the kit; `text-center`; `color: "inherit"`, which is no
color; `hsl(var(…))`; more roles and `…ClassName`; components without a folder.

### The lead's answers

The design at `9a714f5b` was approved on 2026-12-30, all six as recommended. Added by the lead: the case of the family
above; the page of `kit-imports` says in its first lines that `api-boundary` has to be on; the comparison names a
consumer's wider check of capital letters, as counts. Each step is a branch and a merge of its own.

### The questions

1. **No preset**, eight lines in `[rules]` instead. Recommended: a rule that is on and reads nothing would pass in silence.
2. **`kit-stories#loose` and `#place`** go past the text of norm 8. Recommended: without them a component avoids norms 6
   to 8 by having no folder. A project can set either aspect to `off`.
3. **A part is told by its import**, not by its capital letter. Recommended: it is what norm 3 says, and it spares
   the components of other packages. One consumer's own check is wider here.
4. **The API client stays with `api-boundary` alone.** Recommended, for one finding per fault. The cost: a project that turned
   `api-boundary` off gets no word from `kit-imports` either.
5. **`hsl(var(--main))` is not literal.** Recommended. One consumer's own check reports it, and the other one uses it.
6. **Three steps**, each with its own round and review. If rounds are scarce, steps 1 and 2 can be one.

## Step 1: the comparison

Run on 2026-12-30 with the released core 0.3.9 and the component of `9f680ff1`, `bin/gate check --plugin frontend=<path>
--format json`, on exports of the two consumers' trees outside this repository. The component of `2992f91f`, before
the fix round, gives the same findings on them, each with the same target, message and line.

**The consumer that has checks of its own.**

- Its tree as it is: no finding, as its own checks have none.
- With each fault of norms 1, 2, 3 and 5 that it plants in its own tests, one to a file: 19 planted, 17 found, each by the rule
  of its norm. The two that are not found are an element with a capital letter that the file does not import; the
  same two with the import are found. The place it lets pass passes.

- With the same faults and the alias moved to a `tsconfig.app.json` that the root file references, as a stock Vite app has
  it: again 17. The component of `2992f91f` finds 11 there and none of the 6 classes, which was the review's major finding.

**The consumer without checks for these norms.** 96 findings:

| Rule | Findings |
| --- | --- |
| `native-controls#element` | 3 |
| `kit-packages#import` | 27 |
| `kit-look#class` | 52 |
| `kit-look#style` | 2 |
| `kit-imports#import` | 12 |

The first consumer's patterns were applied to the same tree by a small separate reader. For controls, roles, `style` and
packages both give the same places, 3, 0, 2 and 27. For classes the pattern matches 77 texts, and the rule reports a class in 32
of them. The other 45 are the differences the design expects:

- 39 stand on a component that is not of the kit, which the wider check takes by its capital letter: the router's links,
  icons from files, parts of a package;
- 6 stand on a part of the kit and only align or wrap its text (`text-center`, `text-left`, `text-nowrap`).

The rule reports no class that the pattern does not match. 10 of the 52 classes set a custom property of the part in
brackets (`[--columns:3]`), which norm 3 reports like any other property.

**The family.** On the first tree, `"frontend/*" = "error"` without `kit` exits 2 and names the line to write. With the four
rules off by name it runs the 21 other rules, and so does `frontend/recommended` without `kit`.

## Step 2: the comparison

Run on 2026-12-30 with the component of `eaf2a1f1`, in the same way. The first consumer's pictures lie in `test/`, which is a
project of its own there, nested in the app's; so it is here.

- **The consumer that has checks of its own**, with a catalog and the pictures of two themes: no finding on its tree as it
  is, as its own checks have none. With six faults planted together, 10 findings, each the expected one: a part without
  stories and without a row (2), a row without a part (1), a row that names a gone story in place of one that is there (2), a
  new story without its name in the row and without its two pictures (3), a story with a picture in one theme only (1), a
  picture without a story (1). The last lies in the nested project and is still reported, since the finding stands in the kit.
- **The consumer that asked for norm 8**, `kit-stories` alone: 29 findings. 23 of its 27 parts have no stories file (`missing`),
  which are all folders of the kit but the 4 that hold one, and 6 components stand directly in the kit (`loose`).

The rules differ from the first consumer's own check in two places, neither of which its tree meets: its check also holds the
order of the stories in a row to that of the file, and it writes a number in a story's name without a hyphen (`size2`), where
Storybook writes `size-2`.

## Step 3: the comparison

Run on 2026-12-30 with the component of `7ddc6689`, after the review's fix round, in the same way. The component of `17bacabf`
gives the same findings, each with the same target, message and line.

- **The consumer that has checks of its own**, with its file of values, its file of meanings and its prefix: no finding on its
  tree as it is, as its own checks have none. Of the 13 faults for colors and raw values that it plants in its own tests, one
  to a file, all 13 are found, 10 as `literal` and 3 as `raw`.
- **The other consumer**, with its theme files and one file of constants as `values`: 21 findings on 20 lines. The first
  consumer's patterns, applied by a small separate reader, match the same 20 lines and one more, a color made from a variable
  (`rgba(var(--…), 0.8)`), which the design leaves out. 4 of the 21 stand in a `mask`, and the page says what to write there.

With the component of `17bacabf` the tree of step 2 with its catalog moved to a nested project gives all 10 findings. The component of
`eaf2a1f1` lost 2 of them.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `frontend` component.
- On an export of each of the two consumers' trees, the rules report the same faults as the
  consumer's own checks, or the difference is explained. The comparison runs outside this repository.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from a consumer's written norms and their working checks. The
same day the consumer extended its checks, and norms 4 and 7 were brought up to them. Norm 8 came from the second consumer, also that day.

2026-12-30: the design is approved. Step 1 (norms 1, 2, 3 and 5) is written on this branch with its tests and pages, on
main with T-167 (`frontend` 0.4.1). The run of `2992f91f`: clippy and the `frontend` tests of `gate` exit 0; of the plugin's
tests one old one failed, which ran the new rules without a kit and has one now. The comparison is above. The
review of `2992f91f` had one major finding, five minor ones and six nits, all taken in one fix round. Next: the full round.

2026-12-30: step 2 (norms 8, 6 and 7) is written on `task/T-155-frontend-ui-kit-step-2`, cut from the tip of step 1, with the
fix round of step 1 merged in, and ran on the farm at `eaf2a1f1`: every test passes, and clippy stopped at one path in
an old test, which is mended. The comparison is above. The review of `eaf2a1f1` had two major findings, five minor ones and
three nits, all taken in one fix round. A second look at the change left five small points, taken
too. Main with step 1, released as `frontend` 0.4.2, is merged in. Next: the full round.

2026-12-30: step 3 (norm 4) is written on `task/T-155-frontend-ui-kit-step-3`, cut from the tip of step 2, with its fix rounds
and main merged in. The run of `17bacabf`: every test of the rule passes, and clippy stopped at one line of the stylesheet
reader, which is mended. The comparison is above. The lead accepted three choices beyond the design: the first argument of a
color function decides, `raw` covers a declaration too, and `.sass` is named as unread. The review of `fd81e525` had one major
finding, seven minor ones and seven nits, all taken in one fix round. The run of `7ddc6689`: clippy stopped at one name, and
one test did not expect the head of `@function`; both are mended. `kit-look` names the right line of a text with a line break
that is written out. A second look at the change left four points, taken too. Next: a clean run, and the comparison once
more with its component.
