# `frontend/kit-packages`

Only the UI kit imports the packages it is built on.

## What it checks and why

A kit stands on packages: unstyled controls, icons, a helper for variants. A screen that imports one of them
goes past the kit, and the kit can no longer change what it stands on. The project lists the packages, and the rule
reports each import of one outside the kit.

- `import`: a `.ts` or `.tsx` file [outside the kit](README.md#the-ui-kit), the generated API client included, imports a listed package: a declaration, a re-export, a late
  `import()`, an `import("…")` type, `require`. A type-only import counts, since a package's type in the properties of a
  screen ties the screen to the package. Target `<path>#<specifier>`.
- `input`: the options name something that is not there. Target: the folder, at the project's `gate.toml`; the
  glob, or `packages`, at the rule's options file when it has one.
  - `kit` holds no file, or no part of a kit. Nothing else is reported then.
  - A glob of `importers` matches no source file outside the kit, so that a file that moved leaves no dead permission.
  - `package.json` has none of the `packages`. One that it does not have is no finding: a project may close a package to
    its screens before the kit takes it.

| Right | Wrong |
| --- | --- |
| `import { Icon } from "@/shared/ui/icon"` | `import { Star } from "some-icons"` |
| the kit imports `some-icons` | `await import("some-icons/star")` in a page |

Whether `package.json` names two tools for one job is [`frontend/packages`](packages.md)'s to report.

### What it does not see

- An import whose path is computed.
- A package that comes through a module outside the kit which `importers` allows: `src/shared/lib/icons.ts` that
  exports the icons again.

Packs: all four.

Scope: project. Language: `typescript`. Reads history: no. Aspects: `import`, `input`.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `packages` | list of packages, at least one | none, required | The packages the kit is built on. A name stands for its subpaths too: `@sample/parts` covers `@sample/parts/dialog`. `@scope/*` stands for every package of a scope. |
| `importers` | list of globs | `[]` | The files outside the kit that may import them too, relative to the project root. `*` does not cross `/`. |

The rule reads the plugin's `pack` and needs its `kit` ([the plugin's page](README.md#the-ui-kit)). It is in no
preset. A path, another `*`, and an entry that is empty or written twice are configuration errors.

```toml
[rules]
"frontend/kit-packages" = { level = "error", options = { packages = ["@sample/*", "some-icons"], importers = ["src/shared/lib/classes/**"] } }
```

## Example finding

```text
error frontend/kit-packages#import src/pages/home/ui/home-page.tsx:1
  src/pages/home/ui/home-page.tsx imports some-icons, a package of the kit src/shared/ui/
```

## How to fix it

Use the part of the kit that stands on the package, or add one to the kit. A provider that has to stand at the root of the
app, or a helper the kit shares with it, goes into `importers`.
