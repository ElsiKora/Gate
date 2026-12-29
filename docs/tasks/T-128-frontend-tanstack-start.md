# T-128: `frontend` pack `tanstack-start`

| Field | Value |
| --- | --- |
| Status | planned |
| Release | next `frontend` (0.3.3) |
| Writer | a writer session on `task/T-128-frontend-tanstack-start` |
| Reviewer | an independent review session, and the consumer's lead on the pack's shape |
| Depends on | `main` at `3b8c83a0` or later |
| Touches | `plugins/frontend` (the pack, the rules it changes, their pages and tests), `plugins/frontend/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

`frontend` has three packs: `react-vite`, `nextjs` and `react-library`. A TanStack Start app is a
React app on Vite with TanStack Router and server functions. Under `react-vite` it has to turn
`frontend/route-config` off, and nothing checks what Start adds. The pack `tanstack-start` gives
Start its own:

- entry files;
- `tanstackStart` in place of `tanstackRouter` in `frontend/route-config`;
- an environment module;
- a boundary for server functions.

Every other part of the standard holds as it does for `react-vite`.

## Scope

1. Design first. Before any code, write the pack's shape in this file and message the lead. The
   lead asks the consumer to agree to it.
   - Read TanStack Start's public documentation for the current release, and name the version you
     read.
   - Say what the pack holds for each of the four items above, and give the paths:
     - the entry files allowed directly in `src/`, and which of them are required;
     - the Vite plugin call `route-config` requires, and its options (routes directory, generated
       tree), with Start's defaults where it has any;
     - the one module that reads the environment, client and server, as `frontend/env-access`
       does for the other packs;
     - where `createServerFn` (and Start's other server-only calls) may be defined, and what client
       code may import from there.
   - For every existing rule, say whether it runs for the new pack unchanged, runs with a
     difference, or does not run.
   - The fixtures are synthetic, written for the tests. Name no private project.
2. After the lead's yes, implement the pack. Every rule the pack touches gets fixtures that pass
   and fail under `tanstack-start`. Its page names the pack. The plugin's README pack table, and the
   error that lists the packs, name four packs.
3. `plugins/frontend/CHANGELOG.md` gets an `## Unreleased` section. It is a feature and changes no
   finding for the three existing packs.
4. No change to the core and none to the plugin interface. `react-vite`, `nextjs` and
   `react-library` give the same findings as before on the plugin's existing fixtures.

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny and the release build, and
  for the `frontend` component. Run tests with `-j 4` and `-- --test-threads=4`.
- Each exit code is read from cargo's own status.
- The agreed design, the tests and the round's exit codes are in this file.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: planned by the lead. Next: the writer writes the design and messages the lead.
