# T-145: The `frontend` packs agree on environment module names and Vite's own options

| Field | Value |
| --- | --- |
| Status | written, waits for its first run on the farm |
| Release | a later `frontend` |
| Writer | a writer session on `task/T-145-frontend-packs-aligned` |
| Reviewer | an independent review session |
| Depends on | T-128 and T-139 merged |
| Touches | `plugins/frontend`, its pages, tests and changelog, `docs/guide/plugins.md`, `docs/plan.md`, this task file |

## Goal

T-128 gives the `tanstack-start` pack three things that hold for the other packs as well, but it leaves
those packs unchanged so that a patch release brings them no new findings:

- **Environment modules.** `environment.ts` and `server-environment.ts` in place of `env.ts` and
  `server-env.ts`. A common ESLint rule refuses `env` in a file name, so with the short names a
  project cannot satisfy both tools.
- **`resolve.tsconfigPaths: true`**, Vite's own option, passes `import-alias`. Under `react-vite` it is
  still reported.
- **A stylesheet imported with `?url`** is read by `style-files`. Under `react-vite` it is not read.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. The names are the
   hard part: one name for every pack. Say which findings are new and which end.

   The scope also asked how an existing project moves without a red gate on the day of its update. The lead
   took that out on 2026-12-30. The one user of the plugin known to the lead has the `tanstack-start` pack,
   where nothing changes, so there is nobody to move, and `AGENTS.md` allows no reader of an old form. The
   changelog names the files to rename.
2. After the lead's yes, implement it for every pack it applies to, with fixtures for each.

## Design

Read in the source at `5213b133`, and in Vite 8's announcement and types: `resolve.tsconfigPaths` is new in
Vite 8 and off by default.

### 1. One set of names

| Pack | The module the browser loads | Keys only the server may see |
| --- | --- | --- |
| `react-vite` | `src/shared/config/environment.ts` | none |
| `tanstack-start` | `src/shared/config/environment.ts` | `src/shared/config/server-environment.ts` |
| `nextjs` | `src/shared/config/environment.ts` | `src/shared/config/server-environment.ts` |
| `react-library` | none | none |

`tanstack-start` already has them and does not change. No option sets the names: they are the standard's.

### 2. How an existing project moves

It renames one file, `env.ts`, and in Next.js a second one, `server-env.ts`, and corrects their imports. There
is no transition: the old names are files like any other, and a read in them is `outside`. The text and the
help of that finding name the pack's modules. The changelog starts with "Breaking" and the exact names.

In `nextjs` both modules read `process.env`, and the help named the browser's for every key. It now names the
server's for a key without the public prefix, so that a read in `server-env.ts` is sent to the right file.

### 3. `resolve.tsconfigPaths: true`

`frontend/import-alias` takes it as the alias for every pack it reads (`react-vite`, `tanstack-start`,
and a `nextjs` project that has a Vite configuration, for its tests). The condition on the pack goes away.

The finding keeps its text; the help is one for all packs: `set resolve.tsconfigPaths to true (Vite 8 or
later), or add resolve.alias { "@": <the path of src> }`. The `vite-tsconfig-paths` plugin still passes,
and the page says that Vite 8 no longer needs it. The rule does not read Vite's version: an older Vite
does not know the option, and there the build fails on the first `@/` import.

### 4. A stylesheet imported with `?url`

`frontend/style-files` reads `<path>?url` as an import of `<path>` for every pack. The condition on the pack
goes away. `?url` is Vite's form; a Next.js app that writes none sees no change. `?inline` and `?raw`
give the text of the file, not a stylesheet on the page, and stay unread; the page says so.

### What changes for an existing user

| Pack | New findings | Findings that end |
| --- | --- | --- |
| `react-vite` | `env-access` `outside` for reads in `env.ts`; `style-files` `import` and `global` for a `?url` import | `import-alias` `vite` with `tsconfigPaths: true`; `env-access` `outside` for reads in `environment.ts` |
| `nextjs` | the same, and `outside` for reads in `server-env.ts`; `server-guard` for a `server-environment.ts` that does not start with `import "server-only"` | the same, and `outside` for reads in `server-environment.ts` |
| `react-library` | `style-files` `import` and `global` for a `?url` import | none |
| `tanstack-start` | none | none |

All have the level of their rule. The `?url` ones are faults the rule already reports without `?url`.

T-155 adds rules of its own with their own options. This task adds no option and takes no name.

### Tests

1. `env-access`: the new names pass and fail in `react-vite` and `nextjs` as the old ones did; a library has no
   environment module.
2. `env.ts` and `server-env.ts` with a read give `outside`, with the text and the help.
3. `import-alias`: the option passes in the three app packs, `false` or the wrong place fails, with the help.
4. `style-files`: `?url` in `tanstack-start`, `react-vite` and `react-library`; `?inline` and `?raw` are not read.
5. The layout fixtures of `paths.rs` take the new names.

### Agreed

By the lead, on 2026-12-30: sections 1, 3 and 4 as designed. The first form of section 2, a transition in which
the old names were read and reported by an aspect `name`, was turned down for the reason in the scope. The
`?url` and `server-guard` findings ship at the level of their rules, named in the changelog. The version number
is the lead's.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `frontend` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: the code, tests, pages and changelog entry are written and pushed, on top of T-139's branch, which
is merged in. Nothing has been compiled yet. Next: a short run on the farm (clippy and the tests of
`gate-plugin-frontend`), after the one of T-139.
