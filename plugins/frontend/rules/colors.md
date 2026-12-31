# `frontend/colors`

Literal colors stand in the files of values alone.

## What it checks and why

A color that is written where it is used has no name. Nobody finds it when the palette changes, and the dark theme does not
know it. One file of values holds the literal colors, and everything else uses their names. A project with two layers
goes one step further: the raw values have names of their own (`--raw-red-500`), and only the file of meanings
reads them (`--danger: var(--raw-red-500)`), so that the rest of the app says what a color is for.

The rule reads the `.css`, `.scss` and `.less` files and the `.ts` and `.tsx` files of `src/`, tests and stories included; in
`nextjs` also those of the root `app/`, and the files Next.js looks up at the project root. The generated API client
and the folders of `[languages.typescript] skip-folders` are not read. It needs no UI kit.

- `literal`: a literal color outside the files of `values`. Target `<path>#<color as written>`.
- `raw`: a name that starts with `raw-prefix` outside the files of `values` and `meanings`, read or declared. Target
  `<path>#<name>`.
- `made`: a color made from another one outside the files of `values`, `hsl(var(--main))`. Only with the option
  [`forbid-made-colors`](#options). Target `<path>#<color as written>`, a long one cut after 60 characters.
- `input`: a glob of `values` or `meanings` matches no file the rule reads. When no file of values is left, nothing else is
  reported. Target: the glob, at the rule's options file when it has one, or else at the project's `gate.toml`.

| Right | Wrong |
| --- | --- |
| `color: var(--text-main)` | `color: #ff0000`, `color: tomato` |
| `background: hsl(var(--main) / 50%)` | `background: hsl(0 100% 50% / 50%)` |
| `<svg fill="currentColor">` | `<svg fill="red">` |
| `className="bg-danger"` | `className="bg-[#fff]"` |
| `var(--danger)` | `var(--raw-red-500)` outside the file of meanings |

**A literal color** is

- `#` with 3, 4, 6 or 8 hexadecimal digits;
- `rgb()`, `rgba()`, `hsl()`, `hsla()`, `hwb()`, `lab()`, `lch()`, `oklab()`, `oklch()` or `color()` whose first argument is a value.
  A color made from a variable, `hsl(var(--main))`, `rgb(from var(--main) r g b)` or `rgba($main, 0.5)`, has a name and
  is none;
- one of the 148 color names of CSS. `transparent`, `currentcolor` and the system colors are none.

**In a stylesheet** these are read:

- the values of declarations, wherever they stand: in a nested rule, in `@theme`, in a custom property, in a variable of SCSS
  or Less, in `@value` of CSS modules;
- `@apply`, and in SCSS the text of `@use`, `@forward`, `@include`, `@mixin`, `@function`, `@return`, `@if`, `@else`, `@each`,
  `@while` and `@debug`, as a statement and as the head of a block;
- the arguments of a mixin of Less, where it is called and where it is declared: `.tone(#fff)`.

Comments, selectors, strings, `url(…)` and the conditions of `@media`, `@supports` and `@container` are not.

A color's name counts for nothing where the author makes the names up:

- in `animation`, `container`, `counter-*`, `font`, `grid-*`, `page`, `quotes`, `src`, `transition`, `will-change`, `composes`,
  the names of timelines, anchors and view transitions, and Tailwind's `--animate-*` and `--font-*`. A property whose name
  ends in `color` always takes one, `--font-color` too;
- in an at-rule outside parentheses and brackets, since it names mixins and classes: `@include red` is none, and
  `@include tone(red)` and `@apply bg-[red]` are. `@return` and `@value` take a color anywhere;
- in the brackets of `animate-`, `font-` and `grid-` in an `@apply`: `animate-[snow_2s]`.

**In code** strings and templates are read, not the text between two tags. In `href`, `to`, `hash`, `id`, `htmlFor`, `xlinkHref`
and `xlink:href` a `#…` is no color, since `#add` is a place on a page there; `to` beside a `from` is the end of a range and
is read, unless the `from` is a path (`from="/a"`). A `#…` that ends an address is none either: `"/page#add"`, `` `${path}#add` ``, `path + "#add"`. A color's name counts only
where the name of what takes it ends in `color`, `colour`, `background`, `fill` or `stroke`, also inside a choice:

- a property, an attribute or a field of a class: `{ color: active ? "red" : main }`, `<stop stopColor="red" />`;
- the default of a destructured property: `({ color = "red" }) => …`;
- what is assigned to a member: `node.style.color = "red"`;
- with the option [`names-in-calls`](#options) also what a call gets there: `fill={pick("red")}`.

### What it does not see

- A color that is computed or put together from pieces, and a name in a variable: `const tone = "red"`.
- A color's name in a class of the code, `className="bg-[red]"`, and in an at-rule outside parentheses, `@if $c == red`.
- A color in an asset (`.svg`), in HTML and in JSON.
- `.sass`: its indented syntax has no braces to read it by.
- Whether a name fits what it is used for, and whether two colors can be told apart.

An HTML id of three, four, six or eight letters from `a` to `f`, or a number of as many digits, reads as a color in any other string:
`querySelector("#add")`, `"ticket #1234"`. Give it an exception. In a `mask` only the opacity of a color shows, and it
is reported there too; `currentcolor` says the same without a literal. An exception is also right for a color that must be written out, such as the
`theme-color` of a page's `<meta>`, which takes no variable.

These places of a stylesheet look like a color and are read as one:

- a key of a map, `map.get($colors, red)`: write it in quotes, `map.get($colors, "red")`;
- another word in the parentheses of an at-rule or a mixin, `@each $name in (gold, silver)`, `when (@mode = black)`: quotes
  help here too;
- `initial-value` of `@property`, which takes no variable: keep the `@property` in a file of `values`.

Packs: all four.

Scope: project. Language: `typescript`. Reads history: no. Aspects: `literal`, `raw`, `made`, `input`.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `values` | list of globs, at least one | none, required | The files that hold the literal colors, relative to the project root. `*` does not cross `/`. An app with several themes has one for each: `["src/shared/themes/*/theme.css"]`. |
| `meanings` | list of globs | `[]` | The files that alone read a raw value, beside `values`. Only with `raw-prefix`. |
| `raw-prefix` | string | none | How the name of a raw value starts, such as `--raw-`. Only with `meanings`. |
| `names-in-calls` | boolean | `false` | Whether a color's name counts in what a call gets that stands in the place of a color. |
| `forbid-made-colors` | boolean | `false` | Whether a color made from another one is reported. |

The rule reads the plugin's `pack` ([the plugin's page](README.md)). It is in no preset, because `values` has no
default.

```toml
[rules]
"frontend/colors" = { level = "error", options = { values = ["src/app/styles/palette.css"], meanings = ["src/app/styles/meanings.css"], raw-prefix = "--raw-" } }
```

**`names-in-calls`** reads the arguments of a call in the place of a color, those of a call inside it, the elements of a list and
the values of an object there: `{ color: pick({ on: "red" }) }`. A key, a condition and a comparison are none. Leave it off
when the theme hands out its own colors by such names: `fill={token("gold")}`.

**`forbid-made-colors`** reports a new shade that stands in no file of values:

- a color function whose first argument is a variable, `from` another color, or a color made in this way itself, of which the outermost
  is reported: `hsl(var(--accent))`, `rgb(from var(--accent) r g b)`, `rgba($main, 0.5)`, `rgba(theme.$main, 0.5)`,
  `rgba(hsl($h, 50%, 50%), 0.5)`. A sign may stand before the variable: `hsl(-$turn, 50%, 50%)`;
- `color-mix(…)`;
- in code one that is computed, also after a sign or a dot: `` `hsl(${hue} 50% 50%)` ``, `"hsl(" + hue`,
  `` `hsl(-${turn}deg 50% 50%)` ``. A sentence that is written so, `` `Open lab(${id})` ``,
  reads the same and needs an exception.

It holds in the files of `meanings` too, as `literal` does. `light-dark(…)` only chooses and is none. A literal color inside
keeps its own finding: `color-mix(in srgb, #fff 10%, var(--a))` is one `literal` and one `made`. Not seen are the functions of SCSS and
Less that change or fetch a color, `darken($main, 10%)`, `rgba(map.get($colors, main), 0.5)`, and the opacity of a class, `bg-accent/50`.

Leave it off when the variables of the theme hold bare numbers, `--main: 0 100% 50%`: `hsl(var(--main))` is then the color
itself and no new shade.

## Example finding

```text
error frontend/colors#literal src/shared/ui/card/card.module.css:2
  src/shared/ui/card/card.module.css writes the color red; literal colors stand in src/app/styles/palette.css
```

## How to fix it

Give the value a name in the file of values, or use the name it has there. For a raw value, use the meaning it has, or add
one to the file of meanings.
