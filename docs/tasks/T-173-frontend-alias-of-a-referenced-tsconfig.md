# T-173: `frontend` follows an alias that stands in a referenced tsconfig

| Field | Value |
| --- | --- |
| Status | planned |
| Release | a later `frontend` |
| Writer | a writer session on `task/T-173-frontend-alias-of-a-referenced-tsconfig` |
| Reviewer | an independent review session |
| Depends on | T-155 |
| Touches | `plugins/frontend` (`import-direction`, `api-boundary`, their pages and tests), the shared resolver if the design says so, `plugins/frontend/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

The root `tsconfig.json` of a stock Vite app holds `references` alone, and `@/*` stands in `tsconfig.app.json`. The shared
resolver does not follow references, so it finds no file for `@/shared/api`. `frontend/import-direction` and
`frontend/api-boundary#client-import` then report nothing for such an import, and nothing says so.
`frontend/import-alias` accepts this very tree. A project that sets `[languages.typescript] tsconfig` is not affected.

## Scope

1. Confirm the fault in both rules with a failing test on the two files, and look for it in the plugin's other rules.
2. Design first. Write the shape in this file and message the lead before any code: the resolver follows references, or the
   rules fall back to the path as written, as `frontend/kit-look` does. Say what each choice changes for `nestjs`, `typescript`
   and `node`, which share the resolver, and which findings an update can bring.
3. After the lead's yes, implement it. The changelog names the new findings first.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `frontend` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from the review of T-155.
