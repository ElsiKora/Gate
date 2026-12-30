# `frontend/kit-imports`

A part of the UI kit gets its words, data and links as properties and asks nobody.

**Keep [`frontend/api-boundary`](api-boundary.md) on beside this rule.** It reports a part that imports the API client, an HTTP
package, or calls the network itself. This rule leaves those out, so that one fault is one finding; with
`frontend/api-boundary` off, nobody reports them. A kit below `src/app/` is not covered either way: that rule lets the app
layer use the client.

## What it checks and why

A part that fetches its own data or translates its own words works on one screen and in one app. One that gets them as
properties works everywhere, and a story shows it without a server. The rule reads every `.ts` and `.tsx` file of the
kit, tests and stories included.

- `import`: a file of the kit imports, also late or as a type only, one of these. Target `<path>#<specifier>`.
  - A package of the pack that asks: the query library, the router, the translation library. Subpaths count.

    | Pack | Packages |
    | --- | --- |
    | `react-vite`, `tanstack-start` | `@tanstack/react-query`, `@tanstack/react-router`, `@tanstack/react-start`, `@tanstack/router-core`, `i18next`, `react-i18next` |
    | `nextjs` | `@tanstack/react-query`, `next-intl`, `next/headers`, `next/link`, `next/navigation`, `next/router` |
    | `react-library` | `@tanstack/react-query`, `@tanstack/react-router`, `@tanstack/router-core`, `i18next`, `react-i18next` |

  - A file of the app's own messages module, `src/shared/i18n/` (a library's `src/i18n/`), by any path.
- `input`: `kit` names a folder that holds no file, or no part of a kit. Nothing else is reported then. Target:
  the folder, at the project's `gate.toml`.

| Right | Wrong |
| --- | --- |
| a word passed as a property | `useTranslation()` in a part |
| `<Button render={<Link to="/" />}>` on a screen | `import { Link } from "@tanstack/react-router"` in a part |

A part that imports a page, a feature or another higher layer is [`frontend/import-direction`](import-direction.md)'s to
report.

### What it does not see

- A part that asks through a helper: `src/shared/lib/use-profile` that imports the query library.
- An import whose path is computed.

Packs: all four.

Scope: project. Language: `typescript`. Reads history: no. Aspects: `import`, `input`.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `packages` | list of packages | `[]` | Further packages no part may import, beside those of the pack. A name stands for its subpaths too, and `@scope/*` for every package of a scope. It takes nothing away from the pack's list. |

The rule reads the plugin's `pack` and needs its `kit` ([the plugin's page](README.md#the-ui-kit)). It is in no
preset.

```toml
[rules]
"frontend/kit-imports" = "error"
```

## Example finding

```text
error frontend/kit-imports#import src/shared/ui/field/field.tsx:2
  src/shared/ui/field/field.tsx imports react-i18next, and a part of the kit asks nobody
```

## How to fix it

Take the words, the data and the links as properties. The screen that uses the part asks for them and hands them over.
