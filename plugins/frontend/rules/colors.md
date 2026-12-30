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

**In a stylesheet** the values of declarations are read, wherever they stand: in a nested rule, in `@theme`, in a custom
property, in a variable of SCSS or Less, and in `@apply`, `@include` and `@return`. Comments, selectors, strings, `url(…)` and
the conditions of `@media` and `@supports` are not. A color's name counts for nothing where the author makes the names
up: in `animation`, `container`, `counter-*`, `font`, `grid-*`, `page`, `transition`, `will-change`, `composes`, the names of
timelines, anchors and view transitions, and Tailwind's `--animate-*` and `--font-*`.

**In code** strings and templates are read, not the text between two tags. The value of `href`, `to`, `hash`, `id`, `htmlFor`
and `xlinkHref` is left out, since `#add` is a place on a page there. A color's name counts only as the value of a property
or an attribute whose name ends in `color`, `colour`, `background`, `fill` or `stroke`, also inside a choice:
`{ color: active ? "red" : main }`, `color ?? "red"`, `<stop stopColor="red" />`.

### What it does not see

- A color that is computed or put together from pieces, and a name in a variable: `const tone = "red"`.
- A color in an asset (`.svg`), in HTML and in JSON.
- `.sass`: its indented syntax has no braces to read it by.
- Whether a name fits what it is used for, and whether two colors can be told apart.

An HTML id of three, four, six or eight letters from `a` to `f`, or a number of as many digits, reads as a color in any other string:
`querySelector("#add")`, `"ticket #1234"`. Give it an exception. In a `mask` only the opacity of a color shows, and it is reported there too; `currentcolor` says the same
without a literal. An exception is also right for a color that must be written out, such as the
`theme-color` of a page's `<meta>`, which takes no variable.

Packs: all four.

Scope: project. Language: `typescript`. Reads history: no. Aspects: `literal`, `raw`, `input`.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `values` | list of globs, at least one | none, required | The files that hold the literal colors, relative to the project root. `*` does not cross `/`. An app with several themes has one for each: `["src/shared/themes/*/theme.css"]`. |
| `meanings` | list of globs | `[]` | The files that alone read a raw value, beside `values`. Only with `raw-prefix`. |
| `raw-prefix` | string | none | How the name of a raw value starts, such as `--raw-`. Only with `meanings`. |

The rule reads the plugin's `pack` ([the plugin's page](README.md)). It is in no preset, because `values` has no
default.

```toml
[rules]
"frontend/colors" = { level = "error", options = { values = ["src/app/styles/palette.css"], meanings = ["src/app/styles/meanings.css"], raw-prefix = "--raw-" } }
```

## Example finding

```text
error frontend/colors#literal src/shared/ui/card/card.module.css:2
  src/shared/ui/card/card.module.css writes the color red; literal colors stand in src/app/styles/palette.css
```

## How to fix it

Give the value a name in the file of values, or use the name it has there. For a raw value, use the meaning it has, or add
one to the file of meanings.
