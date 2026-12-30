# T-177: The UI-kit rules of `frontend` can be stricter

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, not released yet) |
| Release | a later `frontend` |
| Writer | a writer session on `task/T-177-frontend-stricter-kit-rules` |
| Reviewer | an independent review session |
| Depends on | T-155; T-173 (both touch how an import is resolved) |
| Touches | `plugins/frontend` (`kit-look`, `kit-packages`, `colors`, `kit-stories`, the readers they share, their pages and tests), `plugins/frontend/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

A consumer planted 202 faults and ran its own lint and the rules of 0.4.3 on the same commit. 164 were red on both sides. For
the rest it keeps selectors of its own and would drop them if the rules took the cases. Each is a stricter reading, so it is
an option that is off until a project sets it, or a form that a rule plainly missed.

## The cases

| Rule | Case | What the lead expects |
| --- | --- | --- |
| `kit-look` | an element with a capital letter that is no part of the kit (`<Link className="text-main">`), a part that the file does not import, `const Part = b ? Button : Input`, `memo(Button)` | one option that judges every component by its class, whatever it is imported from. The consumer needs this most |
| `kit-look` | a tagged template, `` className={tw`bg-card`} `` | read, if it brings no false finding |
| `kit-look` | a variant that reaches into a part, `[&>svg]:mt-2` | the design says whether it is a look of its own kind, and whether an option turns it on |
| `kit-look` | the value of an object, `pick({ wide: "bg-card" })`; a text right after a cut, `` `${b}bg-card` `` | probably stay unseen: a value is often the name of a variant, and a cut word is not a class |
| `kit-packages` | a file of `importers` may take every package, and by a late `import()` too | an entry can name the files and the packages it is for, and whether a late import is allowed |
| `colors` | a color's name inside a call, `fill={pick("red")}` | the design weighs it: in the place of a color a word such as `red` is hardly anything else |
| `colors` | a color made from another, `hsl(var(--accent))`, `rgb(from var(--accent) r g b)` | an option: such a color is a new shade that stands in no file of values |
| `kit-stories` | a folder directly in the kit without a component, such as one `index.ts` | the design says how a project names the folders that are no part, such as fonts, so that any other is reported |

## Scope

1. Design first. Write the shape in this file and message the lead before any code: options, defaults, texts, and what stays
   unseen. Without the new options no finding changes, but for forms that a rule plainly missed, which the changelog names first.
2. After the lead's yes, implement it, with a right and a wrong fixture for each case.
3. Measure on exports of the two consumers of T-155, outside this repository, and record counts only.

## Design (approved by the lead)

### What each case gets

Each case was planted in a file of its own beside a clean tree: the released 0.4.3 is silent on all of them.

| # | Rule | Case | Answer | Default |
| --- | --- | --- | --- | --- |
| 1 | `kit-look` | `<Link className="text-main">`, no part of the kit | option `every-component` | `false` |
| 2 | `kit-look` | `<Button className="bg-card">` in a file that does not import `Button` | `every-component` | |
| 3 | `kit-look` | `const Part = b ? Button : Input` | `every-component` | |
| 4 | `kit-look` | `const Part = memo(Button)` | `every-component` | |
| 5 | `kit-look` | `` className={tw`bg-card`} `` | read, without an option | |
| 6 | `kit-look` | `[&>svg]:mt-2` | option `reach-inside` | `false` |
| 7 | `kit-look` | `pick({ wide: "bg-card" })` | stays unseen | |
| 8 | `kit-look` | `` `${b}bg-card` `` | stays unseen | |
| 9 | `kit-packages` | a file of `importers` takes every package | an entry of `importers` may be a table: `packages` | all, as today |
| 10 | `kit-packages` | and by a late `import()` | the same table: `late` | `true`, as today |
| 11 | `colors` | `fill={pick("red")}` | option `names-in-calls` | `false` |
| 12 | `colors` | `hsl(var(--accent))`, `rgb(from var(--accent) r g b)` | option `forbid-made-colors` | `false` |
| 13 | `kit-stories` | a folder of the kit without a component | option `other-folders` | not set |

```toml
[rules]
"frontend/kit-look" = { level = "error", options = { every-component = true, reach-inside = true } }
"frontend/kit-packages" = { level = "error", options = { packages = ["@sample/*", "some-icons"], importers = [
  "src/shared/lib/classes/**",
  { files = ["src/app/routes/__root.tsx"], packages = ["@sample/parts"], late = false },
] } }
"frontend/colors" = { level = "error", options = { values = ["src/app/styles/palette.css"], names-in-calls = true, forbid-made-colors = true } }
"frontend/kit-stories" = { level = "error", options = { other-folders = ["fonts"] } }
```

Every option adds findings and takes none away. No aspect, text, target or key of a finding that exists changes.

### `kit-look`: `every-component`

With `true` the rule judges the classes of every component outside the kit, wherever it comes from: imported from anywhere, made
in the file, or not imported at all. A component is what the rule reads as one today: `<Link>`, `<Card.Title>`,
`createElement(Link, …)`. A member whose last name is lowercase, `<motion.div>`, is an element of the browser that a library
draws, and is judged only when it comes from the kit, as today.

The classes, the attributes (`className`, `…ClassName`) and the lists of looks and places stay those of the rule. So a link with
`text-center` passes, and one with `text-main` does not.

This reads cases 1 to 4 at once, because it no longer asks where a name comes from. The rule therefore also stops depending on
how an import resolves: an alias it cannot follow (T-173) hides no component any more.

### `kit-look`: tagged templates

The text of a tagged template in a class attribute is read as it is written, whatever the tag is called, unless it holds a
`;`, a `{` or a `:` before white space. Then it is CSS (`` css`text-transform: uppercase` ``), whose words are no classes:
`uppercase` would read as a look. This is the one finding an update can bring without an option, on a part of the kit alone; the changelog names it first.
Neither of the two trees has such a template.

### `kit-look`: `reach-inside`

It is a fault of its own kind, and no look: the class may set a place, but for something inside the part, and what stands
inside is the kit's. With `true` a class is reported when one of its variants selects something below or beside the part:

- `*:` and `**:`;
- a variant in brackets where a selector follows the `&`: `[&>svg]:mt-2`, `[&_path]:mt-2`, `[&:hover_svg]:mt-2`, `[&+p]:mt-2`;
- a part of the element that the browser draws, also written as `[&::before]:`: `before:`, `after:`, `first-letter:`, `first-line:`, `marker:`, `selection:`,
  `file:`, `placeholder:`, `backdrop:`, `details-content:`.

A variant that only says when the part itself is meant is none: `hover:`, `tablet:`, `group-hover:`, `data-[open]:`, `has-[svg]:`,
`[&:hover]:`, `[.dark_&]:`, `[@media(width>40rem)]:`.

A class that is reported today keeps its fault and its text: `[&>svg]:fill-current` stays a look, `[&>svg]:!mt-2` stays forced.

### `kit-look`: what stays unseen

- **The value of an object**, `pick({ wide: "bg-card" })`. In a call beside a class, a value names a variant as often as it is a
  class: `variants({ tone: "outline" })`. Text alone cannot tell them apart, and each wrong guess is a false finding on correct
  code. Neither tree has a string as such a value, so there is no measurement that speaks for it either.
- **A text right after a cut**, `` `${b}bg-card` ``. The word is `bg-card` only when `b` ends in a space or a variant. In
  `` `${name}-border` `` it is the end of another word. Written with a space, `` `${b} bg-card` ``, it is found today.

### `kit-packages`: an entry of `importers` as a table

An entry stays a glob, or becomes a table:

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `files` | list of globs, at least one | required | The files the entry is for. |
| `packages` | list of packages, at least one | every one of the rule's `packages` | What they may import. The forms are those of the rule's `packages`. |
| `late` | boolean | `true` | Whether they may import it late, by `import()` or `require()`. |

An import passes when one entry that covers the file allows it, so a glob beside a table keeps its whole permission. A type
(`import("…")` in a type) is not late.

A package of a table that no entry of the rule's `packages` covers permits nothing, and is a configuration error, as both stand
in one table of `gate.toml`. A glob of `files` that matches no file is an `input` finding, as for a plain glob today.

### `colors`: `names-in-calls`

In the place of a color a word such as `red` is seldom anything else, but a theme may call a color of its own `gold` and hand it
out by a function: `fill={token("gold")}`. That is right code, and a test of 0.4.3 holds that a call passes. So it is an
option. With `true` a color's name also counts in the arguments of a call that stands in the place of a color, at any depth, in
the elements of a list and the values of an object there: `fill={pick("red")}`, `{ color: pick({ on: "red" }) }`. A key, a
condition and a comparison are none.

### `colors`: `forbid-made-colors`

A color made from another is a new shade that no file of values holds. With `true` the new aspect `made` reports, outside the
files of `values`:

- a color function whose first argument is another color or a variable: `hsl(var(--accent))`, `rgb(from var(--accent) r g b)`,
  `rgba($main, 0.5)`, `color(from var(--accent) srgb r g b)`. One that holds a value of its own, `rgb(from red r g b)`, is
  `literal` today and stays that alone. One that
  gets a color made in this way is made too, `rgba(hsl($h, 50%, 50%), 0.5)`;
- `color-mix(…)`;
- in code also a function that a template cuts, `` `hsl(${hue} 50% 50%)` ``.

It holds in stylesheets and in code, and in the files of `meanings` too, as `literal` does. `light-dark(…)` only chooses and is
none. Of a color made from a color that is made itself, the outermost is reported.

It cannot be the default. Many themes keep the bare numbers of a color in a variable, `--main: 0 100% 50%`, and `hsl(var(--main))`
is then the color itself and no new shade. The page says that such a project leaves the option off.

Unseen: the functions of SCSS and Less that change a color (`darken($main, 10%)`, `fade(@main, 50%)`), and the opacity of a
class, `bg-accent/50`.

### `kit-stories`: `other-folders`

The names of the folders directly in the kit that are no part, such as fonts or helpers. Once the option is set, the new aspect
`folder` reports every other folder there that holds no component; `[]` says that there is none. Without the option the rule
asks nothing, as today.

- A folder that holds a stories file but no component has the finding `place` already, and gets no second one.
- A name in the list that is no folder of the kit, or that is a part, is an `input` finding. So the list cannot take a part out
  of the rule, and leaves no dead permission.
- A name with a slash, an empty one and one that is written twice are configuration errors.

### Findings

| Finding | Message | Target, and key |
| --- | --- | --- |
| `kit-look#class`, a component that is no part | `<path> gives the component Link the class text-main, a look (text)`; `…, which is forced`; `…, a property in brackets` | `<path>#Link:text-main`, `Link:text-main` |
| `kit-look#class`, `reach-inside` | `<path> gives the part Button the class [&>svg]:mt-2, which reaches inside it` | `<path>#Button:[&>svg]:mt-2`, `Button:[&>svg]:mt-2` |
| `kit-packages#import`, a package | `<path> imports some-icons, a package of the kit <kit>/ that importers does not give it` | `<path>#<specifier>`, the specifier |
| `kit-packages#import`, late | `<path> imports some-icons late, and importers gives it no late import` | the same |
| `colors#literal`, in a call | the message of today | `<path>#red`, `red` |
| `colors#made` | `<path> makes the color hsl(var(--accent)) from another one; colors stand in <values>` | `<path>#hsl(var(--accent))`, `hsl(var(--accent))` |
| `kit-stories#folder` | `<kit>/legacy holds no component, so no rule asks for its stories` | the folder, `legacy` |
| `kit-stories#input` | `other-folders names fonts, which is no folder of <kit>/`; `other-folders names button, which is a part of the kit` | the name |

Help lines:

- a component that is no part: `give a component a place and a width from outside; for another look use a part of the kit, or give the component a property for it`
- `reach-inside`: `let the part place what is inside it, by a property when the screen has to choose`
- a package: `use a part of the kit, or add the package to the file's entry of importers`; late: `import it at the top of the file, or inside a part of the kit`
- `made`: `give the shade a name in <values> and use the name`
- `folder`: `add its component, delete the folder, or name it in the option other-folders`

### Keys where one element could be read twice

- **A part and a component.** One element gives one finding for a class. It is called a part when its import leads into the kit, and
  a component otherwise; aspect, target and key are the same. So a better resolver, T-173, may turn the one word into the other,
  and no baseline entry and no exception is lost. For this reason `every-component` has no aspect of its own.
- **A look and a reach inside.** The first fault in this order counts: forced, a property in brackets, a look, a reach inside. The
  key is the class as written, so it stays the same whichever fault it is.
- **A literal color inside a made one**, `color-mix(in srgb, #fff 10%, var(--a))`. Two findings: `literal` for `#fff`, which is there
  today and must stay, and `made` for the whole. Aspect, target and key differ, and each has its own way out.
- **A name in a call that is also in a choice**, `fill={b ? pick("red") : "red"}`. Two strings, one target, as two strings on two lines
  have today.
- **A package that is neither given nor allowed late.** One finding, the one about the package.
- **A folder without a component that holds a stories file.** `place` alone.

### Counts on the two consumers' trees

Taken on 2026-12-30 on fresh exports, outside this repository, with the released core 0.3.10 and `frontend` 0.4.3 as the base.

| Option | First consumer | Second consumer |
| --- | --- | --- |
| none: `kit-look` as released | 0 | 61 (59 classes, 2 styles) |
| tagged templates | 0 more | 0 more |
| `every-component` | 0 more | 43 more classes, on 30 elements in 15 files |
| `reach-inside` alone | 0 more | 0 more |
| `reach-inside` with `every-component` | 0 more | 2 more |
| `importers` as tables with their one package each, `late = false` | 0 | has no `importers` |
| `names-in-calls` | 0 | 0 |
| `forbid-made-colors` | 0 | 1, a shadow |
| `other-folders = []` | 1, its fonts | 0 |
| `other-folders = ["fonts"]` | 0 | 1 `input`, the folder is not there |

- `every-component` was measured with the released rule itself: in a copy of each tree every imported component was made one of the
  kit. The files make 5 more components with classes themselves; all of them set places alone. 18 of the 43 stand on the
  router's link, 25 on icons.
- The others were counted by a small separate reader, since the options do not exist yet. They are repeated with the built
  component after the code.

### The counts with the built component

Run on 2026-12-30 with the component of `2488b0bc`, after the fix round, and the core 0.3.10, on the same exports. Every count of
the design holds. The component of `5946a70f` gives the same findings, each with the same text, target, line and fingerprint.

| Setting | First consumer | Second consumer |
| --- | --- | --- |
| no option | 0 | 127, the same as 0.4.3: rule, aspect, text, target, line and fingerprint |
| `every-component` alone | | 43 more |
| `reach-inside` alone | | 0 more |
| all options, `other-folders` as the tree needs it | 0 | 46 more: 45 classes and 1 made color |
| `other-folders = []` on the first tree, `["fonts"]` on the second | 1 `folder` | 1 `input` beside the 46 |

No option takes a finding away: each of the 127 is there with every setting.

Of the 16 probes, one or more for each case, 14 are found with the options, each by the rule and with the target the design names,
and 1 of them, the tagged template, without. The other 2 are the cases that stay unseen.

### Tests

For each case a wrong and a right line, for `react-vite` and `tanstack-start`:

- **`kit-look`**: cases 1 to 4, a component the file makes, `createElement(Link, …)`, a member; right: a place on each,
  `<motion.div>`, a native element, everything inside the kit. Without the option none of them. The word for a part and for a
  component, with one key. A tagged template of one and of several pieces; right: CSS with `;` or `{`. Each form that reaches
  inside and each that does not, nested brackets and `\_` in a selector included; a look behind such a variant keeps its text.
- **`kit-packages`**: a glob beside a table on one file, two tables, a package not given, a late import given and not given,
  `require`, a type; a dead glob in a table; every configuration error.
- **`colors`**: names in nested calls, lists and objects; right: a key, a comparison, a call outside the place of a color. Each
  form of a made color in a stylesheet, in a class, in a template, in a file of meanings; right: a file of values, `light-dark`,
  the word "color(s)" in a text; a literal inside a made color gives both.
- **`kit-stories`**: the option not set, `[]`, a list; a folder with a stories file; a name that is a part and one that is gone.
- Every test of 0.4.3 stays as it is.

### The lead's answers

The design at `d5fbba6e` was approved on 2026-12-30, all five questions as recommended. Added by the lead: the page says that a class
such as `bg-[#fff]` on a link is two findings with `frontend/colors`; it says with an example that `late = false` has no effect beside
a glob that covers the same file; and an option that is off costs no second walk over the tree.

### The questions

1. **`every-component` has no list of exceptions**, such as the router's link. Recommended: each such list would be a look that nobody
   asks about again, and an exception in `gate.exceptions.toml` names its reason. The second consumer would need some, or leave the
   option off.
2. **`reach-inside` is wider than the case**: it also takes `*:` and what the browser draws (`before:`). It is narrower in one point:
   `[&:hover]:mt-2` passes, since it means the part itself. Recommended.
3. **`names-in-calls` is an option and not simply read**, although it finds nothing on either tree. Recommended, for `token("gold")`.
4. **`made` holds in the files of `meanings` too.** Recommended: a shade that only the meanings know is what the option is about.
5. **One branch, one review, one merge** for all of it: seven small changes in four rules that do not meet each other.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `frontend` component.
- No tag is pushed. The lead releases.

## Results of the final round

- **The short run on `2488b0bc`**: clippy exits 0, and every test of the plugin and the `frontend` tests of `gate` pass.
- **The independent review of `5946a70f`**: fix first, one major point (CSS in a tagged template was read as classes), six minor and two small
  ones. All are taken in, and so are two of the three small points of the second look; the third is named on the page.
- **The full round on `0b0b38bd`**, joined with the other tasks of the batch (2026-12-30, on the farm): fmt, clippy, `cargo deny`, the release
  build, the components of all 13 plugins and every test of the workspace exit 0; tests passed 2291 failed 0 ignored 7.

## Resume point

2026-12-30: merged by the lead. The release is `frontend` 0.4.4 (T-178).
