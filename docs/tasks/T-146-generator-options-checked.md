# T-146: The core checks a generator's options against its schema

| Field | Value |
| --- | --- |
| Status | planned, after the first batch (T-127 to T-135) |
| Release | a later core; the pages with their plugins |
| Writer | a writer session on `task/T-146-generator-options-checked` |
| Reviewer | an independent review session |
| Depends on | T-133 merged |
| Touches | `crates/gate-host`, its tests, `CHANGELOG.md`; the generator pages of `agents` and `ledger`; `docs/plan.md`, this task file |

## Goal

A plugin declares a schema for the options of each generator. By the review of T-133, the core does
not check the options in `gate.toml` against it, so a value outside a declared range reaches the
generator without a word. An unknown key is refused, but only when the generator reads its options.

Separately, some generator pages name their finding without the plugin, such as
`gate/sync#adapters`, while the core prints `gate/sync#agents/adapters`.

## Scope

1. Read how the core checks a rule's options, and confirm the gap for generators with a test.
2. Check a generator's options at load the way a rule's are checked, with the same kind of error. Say
   in the changelog which configurations are newly refused.
3. Correct the finding ids on the generator pages of every plugin.

## Done when

- One round on the farm exits 0 on the pushed tip, with the components of the plugins it touches.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: planned by the lead, from T-133.
