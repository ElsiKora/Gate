# `frontend/route-config`

A Vite app runs TanStack Router's plugin on src/app/routes and src/app/route-tree.gen.ts.

## What it checks and why

`frontend/route-files` and `frontend/layout` hold the route folder of a Vite app at `src/app/routes/`
and its generated tree at `src/app/route-tree.gen.ts`; the router must read and write the same
places. In the Vite configuration (the first of `vite.config.js`, `.mjs`, `.ts`, `.cjs`, `.mts`, `.cts`,
in Vite's order):

- `plugin`: no Vite configuration, or one that does not call `tanstackRouter` (or
  `TanStackRouterVite`) of `@tanstack/router-plugin/vite`.
- `routes-directory`: the plugin's `routesDirectory` is missing or is not `./src/app/routes`.
- `route-tree`: the plugin's `generatedRouteTree` is missing or is not `./src/app/route-tree.gen.ts`.

A leading `./` is optional. A missing option is a finding, since the plugin's defaults are other
folders. Target `<config>#<option>`.

In a TanStack Start app (`tanstack-start`), Start's plugin runs the router's, and takes both places
under `router`. It resolves them from its source directory, `src/`, so they are written without
`src/`:

- `plugin`: no Vite configuration, or one that does not call `tanstackStart` of
  `@tanstack/react-start/plugin/vite`; and a call of `tanstackRouter` beside it (target
  `<config>#tanstackRouter`), since Start runs the route generator itself.
- `routes-directory`: `router.routesDirectory` is missing or is not `app/routes`.
- `route-tree`: `router.generatedRouteTree` is missing or is not `app/route-tree.gen.ts`.
- `entry`: `srcDirectory` is not `src`, or `router.entry`, `start.entry`, `client.entry` or
  `server.entry` names another file than `router.tsx`, `start.ts`, `client.tsx` or `server.ts` in
  `src/`, where Start looks for each by default. An entry held in a variable is not read.

The rule reads the options written out as literals in the call, also through `as` and `satisfies`. Where
the options, `router` or one of the two places is a variable, a shorthand or comes from a spread, the
finding says that the rule cannot read it, whatever its value is: write the two places out in the call.
Only the first call of `tanstackStart` is read, so a configuration that chooses between two calls has
the second unchecked.

A `tsr.config.json` sets neither place in a Start app: Start passes its own value over that file's.

Packs: `react-vite` and `tanstack-start`, `entry` for `tanstack-start`; the other packs report nothing.

Scope: project. Language: `typescript`. Reads history: no. Aspects: `plugin`, `routes-directory`, `route-tree`, `entry`. Findings
name their path as the target unless the text above names another.

## Options

None. The rule reads the plugin's `pack` ([the plugin's page](README.md)).

## Example finding

```text
error frontend/route-config vite.config.ts
  vite.config.ts sets routesDirectory to ./src/routes, not ./src/app/routes
```

## How to fix it

Add `tanstackRouter({ target: "react", routesDirectory: "./src/app/routes", generatedRouteTree:
"./src/app/route-tree.gen.ts" })` of `@tanstack/router-plugin/vite` to the plugins of the Vite
configuration. In a TanStack Start app, add this instead, and remove any option that moves the source
directory or an entry:

```ts
tanstackStart({
  router: {
    routesDirectory: "app/routes",
    generatedRouteTree: "app/route-tree.gen.ts",
  },
})
```
