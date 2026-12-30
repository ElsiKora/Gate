# T-170: `typescript/barrel-imports` reads late imports

| Field | Value |
| --- | --- |
| Status | planned, third batch |
| Release | a later `typescript` |
| Writer | a writer session on `task/T-170-barrel-imports-late-imports` |
| Reviewer | an independent review session |
| Depends on | nothing |
| Touches | `plugins/typescript` (`barrel-imports`, its page and tests), the shared reader of imports, `plugins/typescript/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

`typescript/barrel-imports` reads static imports alone. A late `import("@/shared/brand/brands/a/logo")` and
Vite's `import.meta.glob("../brands/*/brand.ts")` reach past a folder's barrel, and nothing says so. A folder
that is loaded late is mostly reached in just these ways.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Cover:
   - `import("…")` with a fixed path, and with options or a phase. The shared reader skips the last two today,
     which other rules feel as well: name them and what changes for each.
   - `import.meta.glob`, with one pattern, a list, patterns with `!` and with options. A pattern is judged by
     the tracked files that it matches.
   - A path that is computed cannot be judged. The page says so.
   - Whether this is on by default. An update must not surprise: measure on real trees, read-only, and record
     counts only.
   - Whether `#not-exported` can say anything about a late import whose names are taken from the result.
2. After the lead's yes, implement it, with a fixture for each form, right and wrong.

That a folder must have a barrel at all belongs to T-169.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `typescript` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from a consumer's request.
