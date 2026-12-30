# T-145: The `frontend` packs agree on environment module names and Vite's own options

| Field | Value |
| --- | --- |
| Status | design written, waits for the lead; code after T-139 |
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
   hard part: one name for every pack, and how an existing project moves without a red gate on the day
   of its update. Say which findings are new and which end.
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

`react-vite` and `nextjs` projects have `env.ts`, and `nextjs` ones `server-env.ts`. On the update:

- The short-named file is still read as the environment module it was. Every aspect holds it to what it
  holds today, with the same texts and keys.
- `frontend/env-access` gets one new aspect, `name`: one finding for each short-named file that is
  tracked. `frontend/recommended` sets this one aspect to `warning`, so it is reported and the gate stays
  green. `frontend/adoption` has every rule at `warning` already.
- The move is a rename of one or two files and of the imports in `src/shared/config/`. The rest of
  the app imports `@/shared/config`, which `frontend/import-paths` holds it to.

| Aspect | Text | Help |
| --- | --- | --- |
| `name` | `src/shared/config/env.ts is an environment module under its old name; the name is environment.ts` | `rename it to src/shared/config/environment.ts; the next breaking release of the plugin no longer reads env.ts` |

When both files are there, both are read, and the help says to merge the old one into the new one. The
target is the path.

A finding that names a home for a key (`outside`, and `prefix` for the other module) names the file the
project has: the old name when only that one is tracked, the new name otherwise. So nobody is sent to
create a second module beside the first, and a project that has not moved keeps its texts.

**The two cases this does not keep green,** both named in the changelog:

- A project that sets a level on the whole rule, `"frontend/env-access" = "error"`. That replaces the
  preset's aspect levels, so `name` is an error too. It renames the file, or writes
  `levels = { name = "warning" }`.
- A project with a baseline entry or an exception for `env.ts`. They name the path, so they move with the
  file, in the commit that renames it.

**The end of the old names.** The next breaking release of the plugin drops them, and with them the
aspect `name`: `env.ts` is then a file like any other, and a read in it is `outside`, as under
`tanstack-start` today. This goes into a task of its own, so that the transition has an end and does not
become the compatibility branch `AGENTS.md` forbids.

The other ways were weighed:

- *Both names for good.* Two ways to do one thing, and the lint rule's conflict stays for new projects.
- *An option for the names.* The standard would have a setting whose only use is the past.
- *The new names at once.* Every read in `env.ts` becomes an `outside` error on the day of the update.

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
| `react-vite` | `env-access` `name` (a warning in the presets); `style-files` `import` and `global` for a `?url` import | `import-alias` `vite` with `tsconfigPaths: true`; `env-access` `outside` for reads in `environment.ts` |
| `nextjs` | the same | the same, and `outside` for reads in `server-environment.ts` |
| `react-library` | `style-files` `import` and `global` for a `?url` import | none |
| `tanstack-start` | none | none |

A `react-vite` or `nextjs` project may already have a file called `environment.ts` or
`server-environment.ts`. Its reads are `outside` today; they pass, or become `prefix` or `dynamic`. One case
can turn a green gate red: a `nextjs` `server-environment.ts` that reads no key and does not start with
`import "server-only"` gets `server-guard`. The changelog names it.

The `style-files` findings are errors under `frontend/recommended`, and they can turn a green gate red: a
component that imports the global stylesheet, or a second global stylesheet, which the rule missed only
because of `?url`. They are the faults the rule already reports without `?url`, so they get no
softer level.

T-155 adds rules of its own with their own options. This task adds no option and takes no name.

### Tests

1. `env-access`: the new names pass and fail as `env.ts` and `server-env.ts` do in the existing tests, for
   `react-vite` and `nextjs`; the test that keeps the long names to one pack goes away.
2. The old names: each aspect as today, and one `name` finding per file; both names together; the `name`
   finding for an old file that reads nothing; none under `tanstack-start` and `react-library`.
3. The home in the help and the text: the old name when only it is there, the new one otherwise.
4. The presets: `recommended` holds `name` at `warning`; the preset test takes a list of such aspects.
5. `import-alias`: the option passes in the three packs, `false` or the wrong place fails, one help.
6. `style-files`: the `?url` test runs for `react-vite` too, a `react-library` case, and an `?inline` import
   that is not read.
7. The layout fixtures of `paths.rs` take the new names.

The pages of the three rules, the plugin's `README.md` (its list of what `tanstack-start` does differently
loses three points) and the changelog change with the code.

### Questions for the lead

1. The transition reads the old names until the next breaking release, with a warning. `AGENTS.md` asks for
   no compatibility branch, and this task asks for no red gate. Is a transition with a set end right, and
   will you plan the task that ends it?
2. A project that sets a level on the whole rule gets `name` as an error. The rule cannot choose its
   level, so the way out is the changelog. Is that enough?
3. The `?url` findings can turn a green gate red in `react-vite`. As errors with a line in the changelog, or
   only in the breaking release of question 1? The proposal is now: they are real faults.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `frontend` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: the design is above, with three questions for the lead. The branch is cut from the tip of
`task/T-139-frontend-messages-silent-folder`. No product code is written; it starts after the lead's yes
and after the code of T-139.
