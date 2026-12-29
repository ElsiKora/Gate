# T-145: The `frontend` packs agree on environment module names and Vite's own options

| Field | Value |
| --- | --- |
| Status | planned, after the first batch (T-127 to T-135) |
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

## Done when

- One round on the farm exits 0 on the pushed tip, with the `frontend` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: planned by the lead, from T-128.
