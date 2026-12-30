# `frontend/kit-packages`

Only the UI kit imports the packages it is built on.

## What it checks and why

A kit stands on packages: unstyled controls, icons, a helper for variants. A screen that imports one of them
goes past the kit, and the kit can no longer change what it stands on. The project lists the packages, and the rule
reports each import of one outside the kit.

- `import`: a `.ts` or `.tsx` file [outside the kit](README.md#the-ui-kit), the generated API client included, imports a listed package: a declaration, a re-export, a late
  `import()`, an `import("…")` type, `require`; or a file of [`importers`](#options) imports one that its entry does not give
  it, or late where the entry allows no late import. A type-only import counts, since a package's type in the properties of a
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
| `importers` | list of globs and tables | `[]` | The files outside the kit that may import them too. A glob, relative to the project root, allows its files every package; `*` does not cross `/`. A table says more, below. |

The rule reads the plugin's `pack` and needs its `kit` ([the plugin's page](README.md#the-ui-kit)). It is in no
preset. A path, another `*`, and an entry that is empty or written twice are configuration errors.

```toml
[rules]
"frontend/kit-packages" = { level = "error", options = { packages = ["@sample/*", "some-icons"], importers = ["src/shared/lib/classes/**"] } }
```

**An entry of `importers` as a table** gives its files only what it names:

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `files` | list of globs, at least one | none, required | The files the entry is for. |
| `packages` | list of packages, at least one | every one of the rule's `packages` | What they may import, in the same forms. |
| `late` | boolean | `true` | Whether they may import it late too, by `import()` or `require()`. |

```toml
[rules."frontend/kit-packages"]
level = "error"
options.packages = ["@sample/*", "some-icons"]
options.importers = [
  "src/shared/lib/classes/**",
  { files = ["src/app/routes/__root.tsx"], packages = ["@sample/parts"], late = false },
]
```

**One entry that allows an import is enough.** A table therefore takes nothing away from a glob that covers the same file: with
`importers = ["src/app/**", { files = ["src/app/routes/__root.tsx"], late = false }]` the root may still import late, because
the glob allows it. Take the file out of the glob, or write the glob as a table too.

An import that no entry allows is one finding: about the package when no entry gives it, else about the late import. A table that
names a package which is none of the rule's `packages` is a configuration error, since it permits nothing.

## Example finding

```text
error frontend/kit-packages#import src/pages/home/ui/home-page.tsx:1
  src/pages/home/ui/home-page.tsx imports some-icons, a package of the kit src/shared/ui/
```

## How to fix it

Use the part of the kit that stands on the package, or add one to the kit. A provider that has to stand at the root of the
app, or a helper the kit shares with it, goes into `importers`.
