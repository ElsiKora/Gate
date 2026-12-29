# `frontend/server-boundary`

Server-only code stays out of the browser build.

## What it checks and why

A TanStack Start app builds one source tree for the browser and for the server. Start replaces the
body of a server function with a request in the browser build, and fails a build whose browser code
still imports a server-only module. The rule keeps server functions where a reader looks for a slice's
endpoints, keeps server-only modules behind them, and keeps Start's check on.

A server-only module is what Start itself keeps out of the browser: a file with the dotted part
`server` (`find-user.server.ts`, `index.server.ts`), a file that imports the marker
`@tanstack/react-start/server-only`, and the package entry `@tanstack/react-start/server` (`getRequest`,
`setResponseStatus`). The server entry `src/server.ts` counts as one.

- `placement`: a call of `@tanstack/react-start` outside its place, whatever name the file imports it
  by. `createIsomorphicFn` and `createClientOnlyFn` are allowed anywhere, but a `createIsomorphicFn` whose
  server half needs a server-only module belongs in an `api` segment, where that import is allowed.
  Target `<path>#<call>`.

  | Call | Its place |
  | --- | --- |
  | `createServerFn` | an `api` segment, of a slice or of `shared`, in a file that is not server-only |
  | `createMiddleware` | an `api` segment, or `src/start.ts` |
  | `createServerOnlyFn` | an `api` segment, a server-only module, or `src/start.ts` |
  | `createStart` | `src/start.ts` |

- `server-import`: an import of a server-only module by a file that is none itself, except by a file of
  an `api` segment, a route file of `src/app/routes/` (for its server handlers), `src/start.ts` or a
  test. A re-export of a server-only module (`export … from`) is reported in every file that is not
  server-only, a slice's `index.ts` included. Type-only imports are not read. Target `<path>#<specifier>`.
- `protection`: the options of `tanstackStart` in the Vite configuration (the first of
  `vite.config.js`, `.mjs`, `.ts`, `.cjs`, `.mts`, `.cts`, in Vite's order) turn it off:
  `importProtection` with `enabled: false`; with `behavior: "mock"` or `behavior: { build: "mock" }`,
  under which a build that leaks passes (`dev: "mock"` is Start's default and passes); or with a
  `client.files` list without `**/*.server.*`, since the list replaces the default. Target
  `<config>#importProtection.<option>`.

A value that is not written out (a variable, a spread, a regular expression in `client.files`) gives
no finding. A project without Start's plugin is `frontend/route-config`'s finding.

What the rule does not find:

- A leak inside an `api` file, a route file or `src/start.ts`, where a server-only import is used outside
  a handler, or imported and then exported in two steps. Start decides that after its compiler has
  removed the handlers, and its build reports it.
- A server function built by a factory. `createAuthedFn().handler(...)`, where `createAuthedFn` is a
  `createServerFn().middleware([...])` of another file, is not a call of `createServerFn`, so it gives no
  finding outside an `api` segment. Keep such calls in `api` segments too.
- A server-only npm package that browser code imports; name such packages in
  `importProtection.client.specifiers`.
- The other options that narrow Start's check: `include`, `exclude`, `ignoreImporters`,
  `client.excludeFiles` and an `onViolation` that returns `false`. Only the three forms above are read, and
  only in the first call of `tanstackStart`.

Packs: `tanstack-start`; the other packs report nothing.

Scope: project. Language: `typescript`. Reads history: no. Aspects: `placement`, `server-import`, `protection`. Findings
name their path as the target unless the text above names another.

## Options

None. The rule reads the plugin's `pack` ([the plugin's page](README.md)).

## Example finding

```text
error frontend/server-boundary src/app/routes/users.tsx:4
  src/app/routes/users.tsx calls createServerFn outside an api segment
```

## How to fix it

Define the server function in the `api` segment of its slice and export it from the slice's
`index.ts`; browser code calls it from there. Keep the server code itself in `.server` files, and offer
it to other server code through `index.server.ts`:

```
src/entities/user/
  index.ts                  export { getUser } from "./api/get-user"
  index.server.ts           export { findUser } from "./api/find-user.server"
  api/get-user.ts           createServerFn().handler(({ data }) => findUser(data.id))
  api/find-user.server.ts   the query
```

Move a `createIsomorphicFn` whose server half needs server code into the `api` segment as well, and
import the function from there.

For `protection`, remove the option. When a build then fails, its message names the chain of imports
from the browser code to the server-only module: call the server code through a server function, or
move what the browser needs into a module without server imports.
