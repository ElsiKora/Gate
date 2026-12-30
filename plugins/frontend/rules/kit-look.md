# `frontend/kit-look`

From outside, a part of the UI kit gets a place and no look.

## What it checks and why

A screen decides where a part stands and how wide it is. How the part looks is the kit's to decide, or a
button is green on one page and round on the next. The rule reads every `.ts` and `.tsx` file [outside the kit](README.md#the-ui-kit): in
`src/`, and in `nextjs` also in the root `app/` and in the files Next.js looks up at the project root. Tests and stories
are included; the generated API client is not read.

- `class`: a part of the kit gets a class that is a look, one that is forced (`!mt-2`, `mt-2!`), or a property in brackets
  (`[color:inherit]`), also a custom one (`[--columns:3]`): what a part can vary is a property of its own. Target
  `<path>#<part>:<class>`. The same class twice on one element is one finding.
- `style`: any element has the property `style`, a native one too. Target `<path>#<element>:style`.
- `input`: `kit` names a folder that holds no file, or no part of a kit. Nothing else is reported then. Target:
  the folder, at the project's `gate.toml`.

| Right | Wrong |
| --- | --- |
| `<Button className="mt-2 w-full">` | `<Button className="mt-2 bg-card">` |
| `<Button className="text-center">` | `<Button className="text-main">` |
| `<Dialog.Content className="w-[27px]">` | `<Dialog.Content className="[color:inherit]">` |
| `<p className="text-main">` | `<p style={{ margin: 0 }}>` |

**A part of the kit** is an element whose name comes from a module of the kit: imported from it, or bound to such an
import with `const` (`const Main = Button`). `<Dialog.Content>` is one when `Dialog` is. A router's `Link` and a
widget of the app are none, and their classes are not read. `createElement(Button, { … })` is read as the element
it makes.

**The classes** are those of `className` and of every attribute that ends in `ClassName` (`labelClassName`):

- strings and templates; both sides of a choice, `a ? "…" : "…"`, `a ?? "…"`, and what follows `&&`;
- the arguments of any call, whatever the helper is called (`cn`, `clsx`, `cva`), the elements of a list and the list in
  `[…].join(" ")`;
- the keys of an object, `{ "bg-card": active }`; a value there is a condition, or a choice such as
  `variants({ tone: "outline" })`, and no class. A key of a variant that has the name of a look,
  `variants({ outline: true })`, cannot be told from a class and is reported: write the variant as a property of the
  part, or give the finding an exception;
- what a function in the attribute returns, `(state) => cn(…)`.

A class that a template cuts is judged by what stands before the cut: `` `bg-${tone}` `` is a look, and
`` `text-${side}` `` is taken for one. What stands right after a cut is not judged, also
when a call or a sum of texts makes the cut.

**A look** is on this list. A class is compared without its variants (`hover:`), its minus and what follows a slash.
What the list does not have is a place, also a class the project made itself, which `looks` adds.

| Group | Classes |
| --- | --- |
| ground | `accent-*`, `bg-*`, `fill-*`, `from-*`, `mask-*`, `opacity-*`, `to-*`, `via-*` |
| text | `caret-*`, `decoration-*`, `line-through`, `no-underline`, `overline`, `placeholder-*`, `text-*`, `underline`, `underline-*` |
| line | `border`, `border-*`, `divide-*`, `outline`, `outline-*`, `stroke-*` |
| corner | `rounded`, `rounded-*` |
| shadow | `drop-shadow`, `drop-shadow-*`, `inset-shadow-*`, `shadow`, `shadow-*` |
| ring | `inset-ring`, `inset-ring-*`, `ring`, `ring-*` |
| type | `antialiased`, `capitalize`, `font-*`, `italic`, `leading-*`, `lowercase`, `normal-case`, `not-italic`, `subpixel-antialiased`, `tracking-*`, `uppercase`; `diagonal-fractions`, `lining-nums`, `normal-nums`, `oldstyle-nums`, `ordinal`, `proportional-nums`, `slashed-zero`, `stacked-fractions`, `tabular-nums` |
| filter | `backdrop-*`, `blur`, `blur-*`, `brightness-*`, `contrast-*`, `grayscale`, `grayscale-*`, `hue-rotate-*`, `invert`, `invert-*`, `mix-blend-*`, `saturate-*`, `sepia`, `sepia-*` |

These start like a look and are a place: `border-collapse`, `border-separate`, `border-spacing-*`, `text-balance`,
`text-center`, `text-clip`, `text-ellipsis`, `text-end`, `text-justify`, `text-left`, `text-nowrap`, `text-pretty`, `text-right`,
`text-start`, `text-wrap`.

### What it does not see

- A class that comes in a variable, and one in properties that are spread (`{...given}`).
- A class that stands as a value in an object inside the attribute: `className={{ root: "bg-card" }}`,
  `pick({ wide: "bg-card" })`. Only the keys are read there.
- A class of a CSS module: `<Button className={styles.wide}>`.
- A part that comes through a module outside the kit which exports it again, through a call such as `memo(Button)` or
  `lazy(() => import("…"))`, or as one side of a choice: `createElement(open ? Button : Card, { style: {} })` gives no
  finding at all, not even for the `style`.
- A class in a tagged template, `` tw`bg-card` ``.
- A kit that is a package of the workspace: `kit` is a folder of the app.
- Height, padding and gaps, which change how a part looks and are no class of the list. A project that wants them
  reported names each of them, such as `looks = ["h-*", "min-h-*", "p-*", "px-*", "pt-*", "gap-*"]`.

Packs: all four.

Scope: project. Language: `typescript`. Reads history: no. Aspects: `class`, `style`, `input`.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `looks` | list of classes | `[]` | The project's own classes that are a look too: `headline`, or `glow-*` for every class that starts with `glow-`. It adds to the list and takes nothing away. |

The rule reads the plugin's `pack` and needs its `kit` ([the plugin's page](README.md#the-ui-kit)). It is in no
preset.

```toml
[rules]
"frontend/kit-look" = "error"
```

## Example finding

```text
error frontend/kit-look#class src/pages/home/ui/home-page.tsx:12
  src/pages/home/ui/home-page.tsx gives the part Button the class bg-card, a look (ground)
```

## How to fix it

Leave the place and the width at the screen. Another look that several screens need is a property of the part, such as a
variant, and the kit draws it.
