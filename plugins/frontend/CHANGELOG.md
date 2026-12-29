# Changelog

All notable changes to the `frontend` plugin are recorded here. The plugin follows semantic
versioning; a rule id, aspect, option or finding message that changes is a breaking change.

## [0.3.3](https://github.com/ElsiKora/Gate/compare/plugin-frontend-v0.3.2...plugin-frontend-v0.3.3) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.8.

No finding or message changes for `react-vite`, `nextjs` and `react-library`, except the
configuration error for a missing or unknown `pack`, which lists four packs.

### Features

- The pack `tanstack-start`, for a TanStack Start app built with Vite.
  - `frontend/layout` allows Start's entries in `src/` and requires `src/router.tsx`.
  - `frontend/env-access` reads the environment in `src/shared/config/environment.ts` and
    `src/shared/config/server-environment.ts`, both optional. The other packs keep `env.ts` and
    `server-env.ts`.
  - `index.server.ts` is a public API of a slice and a shared segment, as in Next.js
    (`frontend/layout`, `frontend/import-paths`, `frontend/file-names`).
  - `frontend/file-names` allows the dotted part `client`, Start's name for a browser-only file.
  - `frontend/import-paths` passes what Start's generator writes into the route tree, and
    `frontend/api-boundary` lets `src/start.ts` and `src/server.ts` import the API client.
  - `frontend/route-config` requires `tanstackStart` with the standard's route folder and route
    tree, reports `tanstackRouter` beside it, and with the new aspect `entry` an option that moves the
    source directory or one of Start's entries.
  - `frontend/import-alias` also passes Vite's own `resolve.tsconfigPaths: true`, `frontend/style-files`
    reads a stylesheet imported with `?url`, and `frontend/file-names` and `frontend/route-files` take
    an escaped dot in a route's name (`sitemap[.]xml.ts`). ([40fa4d1](https://github.com/ElsiKora/Gate/commit/40fa4d1d4a0e63e47393cc5bf5847eef5a498478))
- `frontend/server-boundary`, in both presets: in a TanStack Start app, `createServerFn` and Start's
  other server calls sit in `api` segments, `src/start.ts` or server-only modules (`placement`), browser
  code imports no server-only module (`server-import`), and Start's import protection stays on
  (`protection`). It reports nothing for the other packs. ([40fa4d1](https://github.com/ElsiKora/Gate/commit/40fa4d1d4a0e63e47393cc5bf5847eef5a498478))

## [0.3.2](https://github.com/ElsiKora/Gate/compare/plugin-frontend-v0.3.1...plugin-frontend-v0.3.2) (2026-12-15)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.7.
No rule id, aspect, option or finding message changes, and no rule changes behaviour.

It is also the first release built on the TypeScript language library as T-114 reshaped it
([f1540f5](https://github.com/ElsiKora/Gate/commit/f1540f597acd508322e43c8aba9aa66ada38299d)):
the plugin's code and tests are as in 0.3.1, and its tests pass.

### Security

- **deps:** `serde_json` moves from 1.0.154 to 1.0.157, out of RUSTSEC-2026-0649 (deserializing
  `RawValue` from a `Map` skips JSON validation), RUSTSEC-2026-0650 (parsing a `Value` from
  untrusted input can overflow the stack) and RUSTSEC-2026-0659 (deserializing a `bool` map key can
  produce a non-UTF-8 error message). None of the three reaches a rule: RUSTSEC-2026-0649 and
  RUSTSEC-2026-0650 need `serde_json`'s `raw_value` feature, which no crate of Gate enables, and
  RUSTSEC-2026-0659 needs a map with `bool` keys, which no rule reads. ([66ca3fc](https://github.com/ElsiKora/Gate/commit/66ca3fc0ea9ec37a63398f8699704ee7e479afb1))

## [0.3.1](https://github.com/ElsiKora/Gate/compare/plugin-frontend-v0.3.0...plugin-frontend-v0.3.1) (2026-11-23)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in a 0.3.0, 0.3.1 or 0.3.2 core. The
findings are the same as 0.3.0's; only the time changes.

### Performance

- Its regular expressions run on `regex-automata` built with its faster engines (the lazy DFA,
  the bounded backtracker, the one-pass DFA and literal prefilters), which report the same matches.
  ([45eda36](https://github.com/ElsiKora/Gate/commit/45eda36e3e5c54bb11ab6885169898c87b76df34))
- A parsed file builds its line index when a line is first asked for, so a file that reports
  nothing and has no syntax error never builds it. ([80518fe](https://github.com/ElsiKora/Gate/commit/80518fe35472aa6a90cbdf8da5a190b5de16cfa2))

# 0.3.0 (2026-11-21)

Built for the plugin interface `gate:plugin@0.3.0`; it loads only in a 0.3.0 core.

### Added

- The `frontend` plugin: one standard for React apps and libraries. The option `pack` names the
  framework (`react-vite`, `nextjs`, `react-library`); every rule needs it, and a missing pack is a
  configuration error that lists the three. Twenty rules: `frontend/layout`,
  `frontend/file-names`, `frontend/typescript-sources`, `frontend/import-direction`,
  `frontend/import-paths`, `frontend/component-names`, `frontend/hook-names`,
  `frontend/state-placement`, `frontend/api-boundary`, `frontend/env-access`,
  `frontend/literal-text`, `frontend/messages`, `frontend/asset-placement`, `frontend/style-files`,
  `frontend/route-files`, `frontend/client-boundary`, `frontend/colocated-files`,
  `frontend/import-alias`, `frontend/route-config` and `frontend/packages`. Two presets:
  `frontend/recommended` (every rule at `error`) and `frontend/adoption` (every rule at `warning`).
  Nuxt and Vue are not covered.
