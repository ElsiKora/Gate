# `frontend/server-boundary`

Server-only code stays out of the browser build.

## What it checks and why

A TanStack Start app builds one source tree for the browser and for the server. Start's import
protection fails a build whose browser code still imports a server-only module: a file with `.server`
in its name, one that imports the marker `@tanstack/react-start/server-only`, or
`@tanstack/react-start/server`. It is on by default, and it is the check that a secret or a database
client does not reach the browser.

- `protection`: the options of `tanstackStart` in the Vite configuration (the first of
  `vite.config.js`, `.mjs`, `.ts`, `.cjs`, `.mts`, `.cts`, in Vite's order) turn it off:
  `importProtection` with `enabled: false`; with `behavior: "mock"` or `behavior: { build: "mock" }`,
  under which a build that leaks passes (`dev: "mock"` is Start's default and passes); or with a
  `client.files` list without `**/*.server.*`, since the list replaces the default. Target
  `<config>#importProtection.<option>`.

A value that is not written out (a variable, a spread, a regular expression in `client.files`) gives
no finding. A project without Start's plugin is `frontend/route-config`'s finding.

Packs: `tanstack-start`; the other packs report nothing.

Scope: project. Language: `typescript`. Reads history: no. Aspects: `protection`. Findings
name their path as the target unless the text above names another.

## Options

None. The rule reads the plugin's `pack` ([the plugin's page](README.md)).

## Example finding

```text
error frontend/server-boundary vite.config.ts
  vite.config.ts turns importProtection of tanstackStart off, so server-only code can reach the browser
```

## How to fix it

Remove the option. When a build then fails, its message names the chain of imports from the browser
code to the server-only module: call the server code through a server function, or move what the
browser needs into a module without server imports.
