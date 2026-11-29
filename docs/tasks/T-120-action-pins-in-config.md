# T-120: every action pin of the generated workflow comes from `gate.toml`

| Field | Value |
| --- | --- |
| Status | open (asked by the first consumer for two products; no date asked) |
| Release | the next core release, with T-119 |
| Writer | not assigned |
| Reviewer | a session that did not write it; the lead decides after one fix round |
| Depends on | T-119 merged (both change `crates/gate-host/src/sync/github.rs`) |
| Touches | `crates/gate-host/src/sync/` and the configuration of `[ci.github]`, the `gate sync` command, their tests, `docs/guide/configuration.md`, `CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

`gate sync` writes the CI workflow, and `gate/sync` refuses a committed workflow that differs from
the generated text. The action pins of that workflow live in two places:

- `gate.toml` holds the pins of the actions it names (checkout and the steps of each job);
- the core itself writes the pins of `actions/cache/restore` and `actions/cache/save`, so those
  move only with a Gate release.

Dependabot updates action pins in `.github/workflows/*.yml`, the generated file included. A
Dependabot pull request on that file therefore always fails `gate/sync`. Today it has no recorded
way through: someone ports the pin into `gate.toml` by hand, or waits for a Gate release.

## Required outcome

1. Every action pin in the generated workflow comes from `gate.toml`. The cache actions get options
   of their own under `[ci.github]`, defaulting to the pins the core ships today.
2. **A recorded way for a pin update made in the generated file.** When the committed workflow
   differs from the generated text only in the pins of actions that `gate.toml` names or defaults,
   `gate sync` names each moved pin and says how to take it. A `gate sync` option writes those
   pins into `gate.toml`, keeping its comments and layout, and regenerates the workflow. The result
   is the commit that makes such a pull request pass.
3. A pin taken this way is checked like any other pin: `ci/actions-pinned`, a 40-hex commit and its
   release comment.
4. Any other difference is refused as today.
5. Nothing changes for a configuration whose workflow already matches.

## First step: the design, to the lead

Before writing code, send the lead a short design covering:

- the option names;
- how a pin difference is told apart from any other difference;
- how `gate.toml` is edited in place;
- what the guide tells a product to do with a Dependabot pull request on the generated file.

## Proof

- A test commits a generated workflow, moves one checkout pin and one cache pin in it as Dependabot
  would, and shows three things:
  - `gate sync` names both;
  - the option writes both into `gate.toml` and the workflow matches again;
  - `gate/sync` then passes.
- A test that any other edit of the generated file is still refused.
- A test that a configuration without the new options generates exactly what it does today.
- All cargo runs go through the lane, and each exit code is read from cargo's own status.

## Resume point

Not started.
