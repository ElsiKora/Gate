# T-128: `frontend` pack `tanstack-start`

| Field | Value |
| --- | --- |
| Status | in progress: written and reviewed; not yet compiled or tested |
| Release | next `frontend` (0.3.3) |
| Writer | a writer session on `task/T-128-frontend-tanstack-start` |
| Reviewer | an independent review session, and the consumer's lead on the pack's shape |
| Depends on | `main` at `3b8c83a0` or later |
| Touches | `plugins/frontend` (the pack, the rules it changes, their pages and tests), `plugins/frontend/CHANGELOG.md`, `crates/gate/tests/plugins.rs` (the error that lists the packs, the pack's example tree), `docs/guide/plugins.md` (the fourth pack and the new rule), `README.md` and `docs/architecture.md` (the list of packs), `docs/plan.md`, this task file |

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

## Design

Written on 2026-12-29. The lead and the consumer agreed to it the same day, with one change: the
environment modules have long names (item 3). The answers are under "Agreed" below.

### What was read

TanStack Start for React, the releases npm marked `latest` on 2026-12-29: `@tanstack/react-start`
1.170.3, with `@tanstack/start-plugin-core` 1.173.3 and `@tanstack/react-router` 1.172.1; Start needs
Vite 8 or later. The documentation (`docs/start/framework/react` in `TanStack/router`) and the plugin's
source were read at commit `dd07ea8f`, whose package versions are the same. The option schema, the
entry lookup and the import-protection defaults there are byte for byte those of the npm package
(`cmp` exits 0 for the three files).

The pack is for Start on Vite. Start also builds with Rsbuild; an Rsbuild app has another configuration
file and another public prefix (`PUBLIC_`), and is outside the pack.

### 1. Entry files

Start looks its four entries up in its source directory, `src/` by default, by the names `router`,
`start`, `client` and `server`. The pack keeps those places and the names the documentation gives:

| File in `src/` | Required | What it is |
| --- | --- | --- |
| `router.tsx` | yes | exports `getRouter`; Start does not build without it |
| `start.ts` | no | `createStart`: the global middleware |
| `client.tsx` | no | a client entry in place of Start's own |
| `server.ts` | no | a server entry in place of Start's own |
| `vite-env.d.ts` | no | the environment's types, as in `react-vite` |

Any other file directly in `src/` is reported, `main.tsx` too: a Start app has none. A missing
`src/router.tsx` is reported under the existing aspect `root-file`, target `src#router.tsx`. The
generated route tree stays at `src/app/route-tree.gen.ts` and the routes in `src/app/routes/`, as in
`react-vite`, so a project that moves between the two packs moves no route.

`src/router.tsx` imports the generated tree as `@/app/route-tree.gen` or as `./app/route-tree.gen`;
`import-paths` and `import-direction` accept both forms, since some projects' linters refuse the
relative one there.

An app in SPA mode, which sets Start's `spa` option and publishes only the client build, is the same
app without `server.ts`. The pack needs no option for it: a fixture with `srcDirectory: "src"` written
out holds it to every rule of the plugin.

### 2. `frontend/route-config`

The rule requires `tanstackStart` of `@tanstack/react-start/plugin/vite`:

```ts
tanstackStart({
  router: {
    routesDirectory: "app/routes",
    generatedRouteTree: "app/route-tree.gen.ts",
  },
})
```

Both options sit under `router`, and Start resolves them **from its source directory**, not from the
project root as `tanstackRouter` does. `./src/app/routes`, the right value under `react-vite`, means
`src/src/app/routes` here; the finding says so. Start's defaults are `routes` and `routeTree.gen.ts`
(`src/routes/`, `src/routeTree.gen.ts`), so a missing option is a finding, as today. A `tsr.config.json`
cannot set either: Start always passes its own value over that file's.

| Aspect | Under `tanstack-start` |
| --- | --- |
| `plugin` | no Vite configuration, or no call of `tanstackStart`; also a call of `tanstackRouter` beside it, since Start runs the route generator itself |
| `routes-directory` | `router.routesDirectory` is not `app/routes` (a leading `./` is optional) |
| `route-tree` | `router.generatedRouteTree` is not `app/route-tree.gen.ts` |
| `entry` (new) | `srcDirectory` is set to anything but `src`, or `router.entry`, `start.entry`, `client.entry` or `server.entry` names a file other than the one in the table above; the other rules find the entries by those paths |

### 3. The environment

Two modules, both optional: an app that reads no environment has neither, and no aspect reports a
missing one.

| Module | Reads | Loaded by |
| --- | --- | --- |
| `src/shared/config/environment.ts` | `import.meta.env.VITE_<KEY>`, and Vite's `MODE`, `DEV`, `PROD`, `SSR`, `BASE_URL` | browser and server |
| `src/shared/config/server-environment.ts` | `process.env.<KEY>`, any key | server only |

The names are a deliberate difference between the packs. `react-vite` and `nextjs` keep `env.ts` and
`server-env.ts`; a common ESLint rule, `unicorn/name-replacements`, refuses `env` in a file name, so
with the short names one of the two tools would always fail. T-145 aligns the other packs.

`server-environment.ts` starts with `import "@tanstack/react-start/server-only"`, Start's file marker, which
makes a client build that reaches the module fail. `frontend/env-access` holds this with its four
existing aspects: `outside`, `dynamic`, `prefix` (also the other module's syntax: `process.env` in
`environment.ts`, `import.meta.env` in `server-environment.ts`) and `server-guard`. Other code reaches the server module
through `src/shared/config/index.server.ts`, and `index.ts` never re-exports it (item 4).

Start's documentation asks edge runtimes to read `process.env` per request, not when the module loads.
The rule does not require that, since on Node.js both work; the page says to export functions
(`export const databaseUrl = () => process.env.DATABASE_URL`) when the app runs on an edge runtime.

### 4. The server boundary: a new rule, `frontend/server-boundary`

It runs for `tanstack-start` only. `frontend/client-boundary` is about Next.js's `"use client"`, which
Start does not have, so extending it would give one rule two unrelated meanings.

**A server module** is what Start itself keeps out of the browser: a file with the dotted part
`.server` (`find-user.server.ts`, `index.server.ts`), a file that imports the marker
`@tanstack/react-start/server-only`, and the package entry `@tanstack/react-start/server`
(`getRequest`, `setResponseStatus` and the like). `src/server.ts` counts as one too.

**`placement`: where Start's calls are written.** Resolved through the file's imports of
`@tanstack/react-start`, so a renamed import is found.

| Call | Allowed in |
| --- | --- |
| `createServerFn` | an `api` segment, of a slice or of `shared`, and not in a server module: the browser could not import it |
| `createMiddleware` | an `api` segment, or `src/start.ts` |
| `createServerOnlyFn` | an `api` segment, a server module, or `src/start.ts` |
| `createStart` | `src/start.ts` |
| `createIsomorphicFn`, `createClientOnlyFn` | anywhere; not read |

A server function is thus an endpoint of its slice, beside the slice's other API code, and never
inline in a route file or component. A route file still defines server routes
(`createFileRoute(...)({ server: { handlers } })`); that is the router's syntax.

**`server-import`: who may import a server module by value.** Another server module; a file of an `api`
segment; a route file of `src/app/routes/`, for its server handlers; `src/start.ts`; a test. Everything
else is client code and is reported, a slice's `index.ts` included. A re-export of a server module is
reported in every file that is not one itself. Type-only imports are not read, as in Start.

**What client code may import.** The slice's public API, `@/entities/user`, which exports the server
functions; Start replaces their bodies with a request in the browser build. The server side of a slice
is `@/entities/user/index.server`, for the importers named above.

```
src/entities/user/
  index.ts                  export { getUser } from "./api/get-user"
  index.server.ts           export { findUser } from "./api/find-user.server"
  api/get-user.ts           createServerFn().handler(({ data }) => findUser(data.id))
  api/find-user.server.ts   the query, with the server client and the server's environment
```

**`protection`: Start's own check stays on.** The rule does not follow whether an `api` file uses a
server import only inside a handler; Start decides that at build time, after its compiler has removed
the handlers, and its documentation calls that result definitive. So the rule reports a Vite
configuration that turns the check off, as far as it is written out: `importProtection` with
`enabled: false`, with `behavior` (or its `build`) `"mock"`, or with a `client.files` list that lacks
`**/*.server.*`, since that list replaces the default.

Not found by the rule, and said on its page: a leak inside an `api` file, a route file or `src/start.ts`
(Start's build reports it), a server function built by a factory and called outside an `api` segment, a
server-only npm package imported by client code, the options of `importProtection` that only narrow
it, and configuration values held in variables.

A `createIsomorphicFn` whose server half needs a server module belongs in an `api` segment: elsewhere
the import is reported, and the help says so.

### Every existing rule

| Rule | Under `tanstack-start` |
| --- | --- |
| `layout` | differs: the root files above, `src/router.tsx` required, `index.server.ts` allowed beside a slice's `index.ts` as in Next.js; app segments and the route tree as `react-vite` |
| `file-names` | differs: TanStack route names as `react-vite`; the dotted parts `server` and `client`, Start's own names for server-only and browser-only files; in `src/app/routes/` an escaped dot, `sitemap[.]xml.ts` for the server route `/sitemap.xml` |
| `typescript-sources` | unchanged |
| `import-direction` | unchanged; files directly in `src/` are above the layers and not read, so `src/router.tsx` may import the route tree |
| `import-paths` | differs: `/index.server` is a public API, as in Next.js; `src/app/route-tree.gen.ts` may import `../router` and `../start`, which Start's generator writes into it |
| `component-names` | unchanged |
| `hook-names` | unchanged |
| `state-placement` | unchanged |
| `api-boundary` | differs: `src/start.ts` and `src/server.ts` may import `src/shared/api/`, as the app layer may; a raw `fetch` in a server function is still reported |
| `env-access` | differs: item 3 |
| `literal-text` | unchanged |
| `messages` | unchanged: `react-i18next`, as `react-vite` |
| `asset-placement` | unchanged |
| `style-files` | differs: a stylesheet import is read with its `?url` too, the form Start's root route uses for the global stylesheet |
| `route-files` | as `react-vite`, plus the escaped dot; a server route exports `Route` like any other |
| `client-boundary` | does not run |
| `colocated-files` | unchanged |
| `import-alias` | differs: `resolve.tsconfigPaths: true`, Vite's own option and the one Start's documentation uses, also passes |
| `route-config` | differs: item 2 |
| `packages` | as `react-vite`: `tanstack-router` and `react-i18next` |

`react-vite`, `nextjs` and `react-library` keep every finding and message, with one exception: the
configuration error for a missing or unknown `pack` lists four packs. `server-boundary` joins both
presets, `error` in `recommended` and `warning` in `adoption`, and reports nothing for the other packs.

### Files outside `plugins/frontend`

`crates/gate/tests/plugins.rs` expects the error that lists the packs, and `docs/guide/plugins.md` names
them; both change with the fourth name. No code of the core changes.

### Agreed

By the consumer, through the lead, on 2026-12-29:

1. The entries stay in `src/` under Start's names: `src/router.tsx` required, `start.ts`, `client.tsx`
   and `server.ts` optional (item 1). `src/router.tsx` must be able to import the generated tree as
   `@/app/route-tree.gen`; the relative form stays allowed.
2. `createServerFn` is written only in `api` segments, never inline in a route file (item 4).
3. Server keys are read in a module of their own, and server-only files carry `.server` in their name
   (items 3 and 4). The two environment modules have the long names, in this pack only, and neither is
   required.

By the lead:

4. The boundary is a new rule, the plugin's twenty-first, in both presets, for 0.3.3.
5. `resolve.tsconfigPaths: true` and `?url` stylesheets are just as valid in a `react-vite` app, where
   today the first is reported and the second is not read. This task leaves `react-vite` as it is, and
   T-145 aligns the packs.

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny and the release build, and
  for the `frontend` component. Run tests with `-j 4` and `-- --test-threads=4`.
- Each exit code is read from cargo's own status.
- The agreed design, the tests and the round's exit codes are in this file.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29T21:46:16+00:00: every part of the design is written, with its tests and pages. The independent
review of `2183e4ea` (by reading: 0 must-fix, 4 should-fix, 7 nits) is worked in: a likely compile error in
`file_names.rs`, options of `tanstackStart` that are not written out, the help for a
`createIsomorphicFn` with server code, the limits on the pages, the dotted part `client`, and all seven
nits. `origin/main` at `2a698ed0` is merged in.

Nothing here has been compiled or tested: builds and tests do not run on the writer's machine, and the
lead sends them to the farm. Only `rustfmt --check` and the repository's own Gate check have run.

Next: the first run (clippy and the tests of `gate-plugin-frontend`), fixes, then the full round on the
final tip. The exit codes go here.
