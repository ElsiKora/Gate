# T-172: The rules of `nestjs` read `import()` with options or a phase

| Field | Value |
| --- | --- |
| Status | planned |
| Release | a later `nestjs` |
| Writer | a writer session on `task/T-172-nestjs-late-imports-with-options` |
| Reviewer | an independent review session |
| Depends on | T-162 and T-170 merged |
| Touches | `languages/typescript` (`modules`, the bindings of imports), `plugins/nestjs` (tests, pages), `plugins/nestjs/CHANGELOG.md`, `plugins/node` (`peer-versions`, its test and changelog), `docs/plan.md`, this task file |

## Goal

The languages library has two readers of `import()`. `loads::file_loads` reads one with options or a phase, such as
`import("x", { with: { type: "json" } })`. `modules::module_loads` skips it, and so `nestjs/adapter-boundary`,
`nestjs/import-direction`, `nestjs/import-aliases` and `nestjs/notification-egress` do not see such an import.
`ImportBindings` does not follow the names of `await import("x", { … })` either.

## Scope

1. Both read what `file_loads` reads. A test for each form, right and wrong, in each of the four rules.
2. The changelog says that each of the four can report an import that it passed before.
3. A finding about an option falls back to `gate.toml` when the host names neither an options file nor a configuration
   file, as in a project that a profile of the root describes. No such file is there. One rule of `nestjs` and
   `node/peer-versions` do so; both report without a location instead, as `typescript/forbidden-calls` does.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `nestjs` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from T-170. The same day point 3 came from the review of T-167.
