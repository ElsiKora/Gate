# T-156: `nestjs/migrations` keeps installed migrations unchanged

| Field | Value |
| --- | --- |
| Status | planned, second batch; must be released before the first production deploy of its consumers (date not fixed) |
| Release | a later `nestjs` |
| Writer | a writer session on `task/T-156-nestjs-installed-migrations` |
| Reviewer | an independent review session |
| Depends on | nothing |
| Touches | `plugins/nestjs` (`nestjs/migrations`, its page and tests), `plugins/nestjs/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

A migration that production has run must not change: the database keeps the old result, and a fresh
install gets another one. The rule checks names, classes and order, not content. So an edit inside an
installed migration passes today, and once `single-baseline` is off nothing guards the baseline.

## The wish

A list `installed` in the rule's options. Each entry names a file, its SHA-256 and the release that
installed it.

- A listed file that is missing, or whose hash differs, is reported.
- With `single-baseline` off, an empty list is reported, so that nobody forgets it.
- A migration that is not in the list is new and may still change.
- The list serves the generated `TypeORM` migrations and a second history as well: migrations of
  configuration values, kept as hand-written files in a folder of their own.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Cover:
   - **What the hash covers.** Settled on 2026-12-30: the hash covers the one file, and an installed
     migration imports no value, so that nothing outside the file can change it. Each value import in a
     listed file is reported; `import type` is allowed. The consumer writes the values into its baseline
     before it lists it. Still open for the design: a value import from a package (`Table` from
     `typeorm` is common in such files), and imports in another form (`require`, a late `import()`, an
     import for its side effects).
   - **The list itself.** One commit can edit a migration and its hash together. Say whether the plugin
     can compare the list with the base commit, so that an entry can be added but not changed or
     removed, and what that needs from the plugin interface. Build it only if it is
     cheap; else name the limit on the page, and the reviewer holds it.
   - **The empty list.** `single-baseline` is off by default, so the new finding reaches every project
     that never set it, also one that has installed nothing yet. Say how such a project states that,
     and what the changelog tells it.
   - **`single-baseline` with a list.** What the two mean together: a baseline cannot both change in
     place and be installed.
   - **The second history.** How the options name its folder, and which present aspects do not apply
     to it.
   - **Order.** Whether a new migration may sort before an installed one. A runner would skip it or
     refuse it.
2. After the lead's yes, implement it. Write fixtures for an unchanged file, a changed one, a missing
   one, an empty list with `single-baseline` on and off, a new migration beside an installed one, a
   duplicate entry, a hash in a wrong form, a value import and a type import in an installed
   migration, and the second history.
3. The finding for a changed file says to restore it and add a new migration. It does not offer the new
   hash as the fix. The page says how to compute a hash, when to add an entry, and that a formatter must
   leave installed files alone.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `nestjs` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from a consumer's wish. The gap was confirmed in the source: the rule
compares no content. The same day the consumer accepted the shape without value imports.
