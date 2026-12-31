# `frontend/env-access`

One module reads the environment, each key by a literal member with the public prefix.

## What it checks and why

Bundlers replace only literal reads of public keys, and one module makes the list of every key the
app needs. The environment modules, which an inventory of the app's environment keys reads:

| Pack | The module the browser loads | Keys only the server may see |
| --- | --- | --- |
| `react-vite` | `src/shared/config/environment.ts`, `import.meta.env` | none |
| `tanstack-start` | `src/shared/config/environment.ts`, `import.meta.env` | `src/shared/config/server-environment.ts`, `process.env` |
| `nextjs` | `src/shared/config/environment.ts`, `process.env` | `src/shared/config/server-environment.ts`, `process.env` |

The names are written out because a common ESLint rule, `unicorn/name-replacements`, refuses the
abbreviation `env` in a file name. Any other name, `env.ts` too, is a file like any other, and a read in it
is `outside`. No module is required: an app that reads no environment has none, and a missing one is not
reported.

The files of `src/`, of Next.js's root `app/` and Next.js's root files
(`middleware.ts`, `proxy.ts`, `instrumentation.ts`, `instrumentation-client.ts`) are read. A read is
`import.meta.env` or `process.env` (when the file declares no `process`):

- `outside`: a read in any other file; in a library, any read at all. One read is no finding:
  [`process.env.NEXT_RUNTIME` in Next.js's `instrumentation.ts`](#the-runtime-in-nextjss-instrumentation).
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

### The runtime in Next.js's instrumentation

Next.js runs `instrumentation.ts` in each of its runtimes and sets `NEXT_RUNTIME` to the name of the one that runs. Its
[guide](https://nextjs.org/docs/app/guides/instrumentation#importing-runtime-specific-code) compares the key in that
file, to import what only one runtime supports. So in the pack `nextjs` the literal `process.env.NEXT_RUNTIME` is no
finding anywhere in the `instrumentation.ts` at the project root, and neither is `process.env?.NEXT_RUNTIME`:

```ts
export async function register() {
  if (process.env.NEXT_RUNTIME === "nodejs") {
    await import("./instrumentation-node");
  }
}
```

Any other key there is `outside`, and so is this key in another form, such as `const { NEXT_RUNTIME } = process.env`, or in any
other file that is no environment module. That includes `src/instrumentation.ts`: Next.js looks for the file beside the
`app/` it uses, which in this pack is the one at the root, so it never loads one in `src/`. Move the file to the project root.

## Options

None. The rule reads the plugin's `pack` ([the plugin's page](README.md)).

## Example finding

```text
error frontend/env-access src/shared/config/environment.ts:2
  src/shared/config/environment.ts reads DATABASE_URL, which has no NEXT_PUBLIC_ prefix
```

## How to fix it

Read each key once, as `import.meta.env.VITE_<KEY>` or `process.env.NEXT_PUBLIC_<KEY>`, in the pack's
module, export it typed, and import the value elsewhere. In Next.js, read server keys in
`server-environment.ts`, which starts with `import "server-only"`; in `instrumentation.ts`, read the runtime as
`process.env.NEXT_RUNTIME`. A library takes its values from its caller.

In Next.js and TanStack Start, re-export the server's values from `src/shared/config/index.server.ts` and import
them in server code as `@/shared/config/index.server`; browser code that imports them does not build. A key that
browser code needs has the public prefix, and is read in `environment.ts`. The prefix publishes the value: give it
only to a key whose value every visitor may see.

Where the server of a TanStack Start app runs on an edge runtime, `process.env` is filled per request, so export functions:

```ts
import "@tanstack/react-start/server-only";

export const databaseUrl = () => process.env.DATABASE_URL;
```
