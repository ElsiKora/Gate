# `frontend/style-files`

Global styles live in one place; every other stylesheet is a module beside its component.

## What it checks and why

Global styles stay in one place, and component styles move with their component. A stylesheet is a
`.css`, `.scss`, `.sass` or `.less` file under `src/` (and Next.js's root `app/`); a CSS module carries
the dotted part `module`.

- `global`: a stylesheet that is not a CSS module, outside `src/app/styles/` (a library's `src/ui/`);
  and an import of a second global stylesheet from the code, beside the first one imported (files in
  path order). A file of [`theme-files`](#options) counts as the first one only when the code imports no other.
- `orphan`: a CSS module `<name>.module.<ext>` without `<name>.tsx` in its folder.
- `import`: an import of a stylesheet that is not a CSS module from outside the app layer, the files
  directly in `src/` and Next.js's root `app/`. Target `<path>#<specifier>`.
- `unused-theme`: a glob of [`theme-files`](#options) that permits nothing, reported at the file the options
  are written in, and without a place in a project that has no such file. Target: the glob.

An import that ends in exactly `?url`, Vite's form for the URL of a file, is read as one of the stylesheet: a TanStack Start
app links its global stylesheet from the root route that way,
`import globals from "@/app/styles/globals.css?url"`. `?inline` and `?raw` give the text of a stylesheet, and
such an import is not read; nor is one with a further query, `?url&no-inline`.

A stylesheet whose address a plugin of the build gives, and that the page links by that address, is not seen as an
import: no code names the file. So the rule says nothing about how many themes such a page links, and a test of the
project has to hold that it links one.

Which styling tool a project uses is `frontend/packages`'s concern, not this rule's.

Packs: all four.

Scope: project. Language: `typescript`. Reads history: no. Aspects: `global`, `orphan`, `import`,
`unused-theme`. Findings name their path as the target unless the text above names another.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `theme-files` | list of globs | `[]` | Global stylesheets that may stand outside `src/app/styles/` (a library's `src/ui/`), relative to the project root; `*` does not cross `/`. |

An app with several brands keeps each brand's theme beside the brand:

```toml
[rules]
"frontend/style-files" = { level = "error", options = { theme-files = ["src/shared/themes/*/theme.css"] } }
```

The option takes away the finding about the place of these files and nothing else:

- The app's one global stylesheet imports the themes with `@import`. A theme that the code imports outside the app
  layer is reported as `import`, and one beside the global stylesheet as `global`.
- Another stylesheet beside a theme, `src/shared/themes/acme/extra.css`, is reported as before.
- A glob that matches no global stylesheet outside `src/app/styles/` is reported as `unused-theme`, so that a
  folder that moves leaves no dead permission. A CSS module and a file in `src/app/styles/` need none.

Name the file in the glob: `src/**/*.css` permits every global stylesheet, and the rule does not judge that. Nor
does it read `@import`, so it does not say that a theme is never used. `frontend/layout` still judges the folder:
`src/shared/themes/` is no segment of the shared layer and needs one exception there, while a folder below a
segment, such as `src/shared/config/themes/`, needs none.

An empty glob, one that is listed twice and one that is not valid are configuration errors. The rule also reads
the plugin's `pack` ([the plugin's page](README.md)).

## Example finding

```text
error frontend/style-files src/shared/ui/card/card.tsx:2
  src/shared/ui/card/card.tsx imports the global stylesheet ./card.css outside the app layer
```

## How to fix it

Rename a component's stylesheet to `<component>.module.css` beside `<component>.tsx`, keep global styles in `src/app/styles/` and import them once from the app; import further global sheets from the first.
Name the themes of several brands in `theme-files`. For `unused-theme`, correct the glob to where the themes are, or remove it.
