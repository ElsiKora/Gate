# `frontend/env-access`

One module reads the environment, each key by a literal member with the public prefix.

## What it checks and why

Bundlers replace only literal reads of public keys, and one module makes the list of every key the
app needs. The environment modules, which an inventory of the app's environment keys reads:

| Pack | The module the browser loads | Keys only the server may see |
| --- | --- | --- |
| `react-vite` | `src/shared/config/env.ts`, `import.meta.env` | none |
| `tanstack-start` | `src/shared/config/environment.ts`, `import.meta.env` | `src/shared/config/server-environment.ts`, `process.env` |
| `nextjs` | `src/shared/config/env.ts`, `process.env` | `src/shared/config/server-env.ts`, `process.env` |

The long names of `tanstack-start` are a deliberate difference: a common ESLint rule,
`unicorn/name-replacements`, refuses the abbreviation `env` in a file name, and an app that runs it could
pass only one of the two tools. No module is required: an app that reads no environment has none, and
a missing one is not reported.

The files of `src/`, of Next.js's root `app/` and Next.js's root files
(`middleware.ts`, `proxy.ts`, `instrumentation.ts`, `instrumentation-client.ts`) are read. A read is
`import.meta.env` or `process.env` (when the file declares no `process`):

- `outside`: a read in any other file; in a library, any read at all.
- `dynamic`: in an environment module, a read other than a literal member: `env[key]`, destructuring,
  spreading, passing `env` along.
- `prefix`: in the module the browser loads, a key without the pack's public prefix: `VITE_` (or
  Vite's own `MODE`, `DEV`, `PROD`, `SSR`, `BASE_URL`) for `react-vite` and `tanstack-start`,
  `NEXT_PUBLIC_` (or `NODE_ENV`) for `nextjs`; and in either module a read in a syntax that is not the
  module's (`process.env` in a Vite app, `import.meta.env` in Next.js or in `server-environment.ts`).
- `server-guard`: a module of server keys whose first statement is not the import that keeps it out
  of a browser build: `import "server-only"` in Next.js, `import "@tanstack/react-start/server-only"` in
  TanStack Start.

Target `<path>#<key>` for a key without its prefix, `<path>#import.meta.env` or `<path>#process.env`
for the other reads.

Packs: all four; `server-guard` and the module of server keys for `tanstack-start` and `nextjs`.

Scope: project. Language: `typescript`. Reads history: no. Aspects: `outside`, `dynamic`, `prefix`, `server-guard`. Findings
name their path as the target unless the text above names another.

## Options

None. The rule reads the plugin's `pack` ([the plugin's page](README.md)).

## Example finding

```text
error frontend/env-access src/shared/config/env.ts:2
  src/shared/config/env.ts reads DATABASE_URL, which has no NEXT_PUBLIC_ prefix
```

## How to fix it

Read each key once, as `import.meta.env.VITE_<KEY>` or `process.env.NEXT_PUBLIC_<KEY>`, in the pack's
module, export it typed, and import the value elsewhere. In Next.js, read server keys in
`server-env.ts`, which starts with `import "server-only"`. A library takes its values from its caller.

In TanStack Start, read server keys in `server-environment.ts`, re-export them from
`src/shared/config/index.server.ts`, and import them in server code as `@/shared/config/index.server`.
Where the server runs on an edge runtime, `process.env` is filled per request, so export functions:

```ts
import "@tanstack/react-start/server-only";

export const databaseUrl = () => process.env.DATABASE_URL;
```
