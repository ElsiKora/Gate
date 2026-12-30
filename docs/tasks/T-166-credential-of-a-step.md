# T-166: A job that loses its credential in a step says so

| Field | Value |
| --- | --- |
| Status | planned, third batch |
| Release | a later core |
| Writer | a writer session on `task/T-166-credential-of-a-step` |
| Reviewer | an independent review session |
| Depends on | nothing |
| Touches | `crates/gate-host`, `crates/gate`, their tests, `CHANGELOG.md`, `docs/guide/configuration.md`, `docs/plan.md`, this task file |

## Goal

`gate run` takes `GATE_GITHUB_TOKEN` and `GITHUB_TOKEN` out of the environment of every step, on purpose. A
step that starts `bin/gate check` therefore cannot fetch a plugin of a private repository. A warm cache hides
it: a consumer's job passed for weeks, and failed on the first run after an upgrade, when the cache was empty
and `git/main-history` needed the plugins that old commits pin. The error said "refused without a credential
(HTTP 404)" and not why there was none.

The way that works is a `check` entry in the job's `run`, which gets the credential. Such an entry takes no
`<plugin>/*`, because `*` counts as shell syntax, so the job has to name each rule, and a rule that a later
plugin adds is left out without a word.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Cover:
   - **The error.** A `gate` that a step started, without a credential, says that a step gets none and names
     the `check` entry. Say how it knows that a step started it.
   - **`<plugin>/*` in an entry.** `--rule` and `--skip-rule` of a hook or job entry take a plugin's whole
     family, quoted in the generated file. Every other shell character stays refused.
   - **A trial at home.** On a Mac `gh auth token` answers from the keychain even with an empty
     `GH_CONFIG_DIR`, so a local trial passes where the job fails. Weigh a switch that takes no login of `gh`
     against a paragraph in the guide that puts a refusing `gh` first in the `PATH`.
2. After the lead's yes, implement it, with a test for each.
3. The guide's section on jobs warns of a step that starts `bin/gate`.

## Done when

- One round on the farm exits 0 on the pushed tip.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from a failure in a consumer's CI.
