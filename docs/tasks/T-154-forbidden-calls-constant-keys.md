# T-154: `typescript/forbidden-calls` sees a call through a constant key

| Field | Value |
| --- | --- |
| Status | planned, second batch |
| Release | a later `typescript` |
| Writer | a writer session on `task/T-154-forbidden-calls-constant-keys` |
| Reviewer | an independent review session |
| Depends on | nothing; T-136 touches the same plugin |
| Touches | `plugins/typescript` (`typescript/forbidden-calls`, its page and tests), `plugins/typescript/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

The rule reads a member's name from a literal. A consumer that replaced a type-aware check with it found
two calls that the old check saw and this one passes:

- `db[KEY]()`, where `KEY` is a constant with the value `"query"`;
- a call of a parameter whose type is the member's, such as `run: DataSource["query"]`.

## Scope

1. Resolve a key that is a `const` of the same file with a literal value, for `#call` and `#reference`.
   A key that is imported, reassigned or computed stays unseen, and the page says so.
2. The second case needs types, which the plugin does not read. Say in the design whether an indexed
   access type with a forbidden member name, `X["query"]`, can be reported as `#reference` without
   false reports; if not, name the limit on the page.
3. Write the shape in this file and message the lead before any code. Then tests for each case, and for
   a shadowed name.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `typescript` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from a consumer's trial of 0.3.8.
