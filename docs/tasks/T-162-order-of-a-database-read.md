# T-162: The order of a database read does not hang on the order of object keys

| Field | Value |
| --- | --- |
| Status | planned, after the second batch |
| Release | a later `nestjs` |
| Writer | a writer session on `task/T-162-order-of-a-database-read` |
| Reviewer | an independent review session |
| Depends on | T-156 merged (both touch `plugins/nestjs`) |
| Touches | `plugins/nestjs` (a new rule, its page and tests, the README), `plugins/nestjs/CHANGELOG.md`, `docs/guide/plugins.md`, `docs/plan.md`, this task file |

## Goal

`TypeORM` sorts by the first key of `order` first. A common lint rule sorts the keys of every object by the
alphabet, and its automatic fix changes the read without a word: `order: { stepPosition: "ASC", accountId:
"ASC" }` becomes account first. A consumer read wrong rows for that reason, and another showed a list in the
wrong order. No test had seen either.

The rule goes by structure and not by names: in a read, an `order` that is an object literal with two keys or
more is reported. An order of several keys is written as a list of steps with one key each, and one function
of the project turns the list into the object.

What no rule can tell is whether the written order is the right one.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Cover:
   - **Which calls.** The reads of a `TypeORM` repository and entity manager, and those of the services that
     `@elsikora/nestjs-crud-automator` builds. How the rule knows such a call without types, and what an
     `order` of something else looks like, so that it is not reported.
   - **Which forms.** An object literal in place, one behind a constant of the file, a spread, nested
     objects for the order of a relation, a computed key, and `orderBy({ ... })` of a query builder.
   - **The way out.** The form the finding asks for, and how the function that builds the object is not
     reported itself. Say whether the project names that function in an option.
   - **The other half.** Whether the lint rule can leave `order` objects alone through its own options. That
     belongs in a lint configuration and not in this plugin, but the page should say what it does and does
     not solve.
   - Measured read-only on real services, with counts only recorded here.
2. After the lead's yes, implement it. Fixtures: each form above, a pass with one key, a pass with the list,
   and an `order` that is no read.
3. Say in the design whether a preset turns the rule on. Existing services have such literals.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `nestjs` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from a consumer's proposal.
