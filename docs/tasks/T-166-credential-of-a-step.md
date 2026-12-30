# T-166: A job that loses its credential in a step says so

| Field | Value |
| --- | --- |
| Status | reviewed, the fix round is written; waiting for its run on the farm |
| Release | a later core |
| Writer | a writer session on `task/T-166-credential-of-a-step` |
| Reviewer | an independent review session |
| Depends on | nothing |
| Touches | `crates/gate-host`, `crates/gate`, their tests, `CHANGELOG.md`, `docs/guide/configuration.md`, `docs/architecture.md` (it states the rule about `*`), this task file |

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

## Design

Approved by the lead at `3848e2c0`. Read from the source at `dd74d69e`.

### Part 1: the error

**How a `gate` knows that a step started it.** `gate run` sets one variable for each step, `GATE_STEP`, to
the step's name. It sets it before the step's own `env`, so a step that already uses that name keeps its
value. `GATE_GITHUB_TOKEN` and `GITHUB_TOKEN` stay removed, exactly as today.

`FetchConfig` gets a field `step`, read from `GATE_STEP`. A value that is no step name counts as none. The
field changes messages only: which credential is taken, what is fetched and every exit code stay as they
are.

| Other way | Why not |
| --- | --- |
| look at the parent processes | differs by system, and fails behind `pnpm`, `make` or a container |
| set the variable only when `gate run` held a token | a trial at home without a token would then show the old error, and the trial is where the advice is wanted |
| a key that hands the token to a step | the token then reaches every tool the step starts, which is what the removal prevents |

**When the new text applies.** All three hold: `GATE_STEP` names a step, no credential was found (neither
variable nor `gh auth token`), and the variables belong to the GitHub that refused. With a GitHub Enterprise
named, a refusal by github.com keeps today's text, because there a token in the variables would not help.

**The texts.** Today, and unchanged outside a step:

```text
<asset> at <url> was refused without a credential (HTTP 404); if acme/rules is private, set GATE_GITHUB_TOKEN (or GITHUB_TOKEN) to a token that can read its releases, or sign in with gh auth login
```

In a step, for a pinned download:

```text
<asset> at <url> was refused without a credential (HTTP 404): step history of gate run started this gate, and a step gets neither GATE_GITHUB_TOKEN nor GITHUB_TOKEN. If acme/rules is private, call gate outside gate run, from an entry of the CI job's run or of the hook, such as "check --rule git/*": an entry keeps the token. On your own machine, gh auth login works too
```

In a step, for `gate lock`, which no entry can run (the release is not found, or the rate limit is used up):

```text
release <tag> of acme/rules was not found without a credential (<api url>, HTTP 404): step pin of gate run started this gate, and a step gets neither GATE_GITHUB_TOKEN nor GITHUB_TOKEN. Check the version, and if acme/rules is private run gate lock outside gate run. On your own machine, gh auth login works too
GitHub's API rate limit without a credential is used up (<api url>, HTTP 403): step pin of gate run started this gate, and a step gets neither GATE_GITHUB_TOKEN nor GITHUB_TOKEN. Wait for it to reset, or run gate lock outside gate run with GATE_GITHUB_TOKEN set
```

The error of a plugin that an old commit pins wraps the first text, so `git/main-history` in a step says it
too. The value of a token never appears, as today.

**The launcher stays as it is.** Its own error, for a private core, has the same gap. But the core a step
starts is the one that runs the step, so it is in the cache already, and a changed launcher would make
`gate doctor` ask every repository to run `gate init`.

### Part 2: `<plugin>/*` in an entry

- In a `check` entry, the value of `--rule` or `--skip-rule` may be a plugin's whole family, in both
  spellings: `--rule git/*` and `--rule=git/*`. `gate.toml` holds it without quotes.
- `gate sync` writes the word in single quotes, in the hook and in the workflow:
  `bin/gate check --push "$GATE_RANGE" --target-ref "$GATE_TARGET_REF" --rule 'git/*' --no-overrides`. Without
  quotes, a repository with a folder `git` would hand its file names to `gate`.
- Only a word that holds `*` is quoted. Every other word is written as today, so no hook or workflow changes
  for an existing configuration, and `gate sync --check` stays clean after the update.
- Everything else stays refused as shell syntax: `git/ma*`, `*`, `*/main-history`, `git/*x`, a `*` in the
  value of any other option, a family in a `run` entry, and every other character of the list.
- A family that is already quoted in `gate.toml` (`--rule 'git/*'`) is refused with its own text, since that
  is what a reader of the guide's command lines tries first:

  ```text
  "check --rule 'git/*'": write git/* without quotes; gate sync quotes it in the hook and the workflow
  ```

- The rest works without a change: `gate check` parses the value as it does on the command line, a key that
  matches no rule still fails the run, and a job whose family holds a rule that reads history gets the whole
  history (`fetch-depth: 0`), because that test reads the entry and not the written line.

### Part 3: a trial at home

A paragraph in the guide, and no switch:

```sh
trial=$(mktemp -d)
printf '#!/bin/sh\nexit 1\n' >"$trial/gh"
chmod +x "$trial/gh"
PATH="$trial:$PATH" GATE_CACHE_DIR="$trial/cache" bin/gate run history
```

| | A switch, such as `GATE_NO_GH=1` | The paragraph |
| --- | --- | --- |
| No login of `gh` | yes | yes, for the core and the launcher |
| An empty cache, without which the trial passes too | still needs `GATE_CACHE_DIR`, so still a paragraph | in the same line |
| Cost | a public variable for good, in the core and in the launcher, so every repository runs `gate init` | four lines of the guide |

The tokens need not be unset: `gate run` removes them from the step, as it does in the job.

### The guide

- "Jobs" gets a warning: a `[steps]` command that starts `bin/gate` gets no credential, a warm cache hides
  it, and the way that works is a `check` entry in the job's `run`, with an example that uses `git/*`.
- The trial above follows it.
- "Leaving Rules Out of a Hook" and the architecture's sentence say that an entry takes a family.
- `[steps]` names `GATE_STEP`.

### What changes for an existing user

- One more variable in the environment of a step.
- The text of an error in a step: the check there ends with exit code 2, and `gate run` with 1. It is no
  finding, so no baseline or exception matches on it.
- Entries that were refused are accepted. None that was accepted is refused or written differently.

### What stays unseen

- With a warm cache, or a login of `gh`, the step passes as today and nothing warns.
- A step that clears its environment (`env -i`, a container) loses `GATE_STEP` and gets today's text.
- A shell step of `[ci.github.jobs.<id>] steps`, `after` or `setup` that calls `bin/gate` is not started by
  `gate run`. It gets today's text, and there the advice is right: its `env` can hold the secret.

### Tests

1. `gate-host`, messages, with a local server and invented values: a pinned download, a missing release and
   the rate limit, each with and without `step`; a credential that is present keeps today's text; github.com
   beside an Enterprise keeps it too.
2. `gate`, end to end: a step that starts the built `gate check` against a server that answers 404. The run
   holds an invented token; the error names the step and the entry, and the token's value appears nowhere.
   The same `check` started directly with that token fetches the file.
3. A step sees `GATE_STEP` with its name and neither token; its own `env` wins.
4. Entries: a table of accepted and refused ones, for hooks and jobs, both flags and both spellings.
5. The written hook and workflow, letter for letter, with a family; an entry with `HEAD^` is still written
   without quotes. The hook then runs in a repository that has files under `git/`, and its `gate` receives
   `git/*`.
6. A job with a family that holds a history rule gets `fetch-depth: 0`, and one without gets none.
7. A `GATE_STEP` that is no step's name counts as none, through the command itself: a test cannot set a
   variable of its own process without unsafe code.
8. The commands of a step, read and unread, each with the checkout its job gets.

### The lead's answer

- No hint from `gate doctor` or `gate sync`: with public plugins such a step is right, and the core cannot tell
  a private repository without the network. The guide's warning is enough.
- `GATE_STEP` is the name. `GATE_STEP_ID` in the source is the end of a constant's name and no variable.
- A `gate run` that a step starts sets the variable for its own steps, so the inner name wins.
- The trial in the guide says that it downloads everything again, and removes its folder.

### Added with the lead's yes: a quoted rule in a step's command

For a `run` entry, `gate sync` reads the step's command to choose the fetch depth, and it skipped a `--rule`
value in quotes. A step with `--rule layers/imports --rule 'git/*'` got a shallow checkout, where a history
rule fails. It was so before this task.

- A command that calls `gate check` or `gate run` anywhere, in a quoted text too, and that holds a `#`, a `$`, a
  backquote, a backslash, a `<` or a `>`, is not read further: the job gets the whole history. A checkout
  that is too deep costs time, and one that is too shallow fails a rule for a reason nobody sees.
- Any other command is split into words and commands: at spaces, `;`, `&`, `|`, parentheses and line ends,
  without the quotes. `gate check` is then found anywhere: after `cd apps &&`, inside `sh -c '...'`, and
  under a path with a space.
- A `gate run` in a step counts as a check of every rule, and its `--push`, `--changed` and `--base` need the
  history as those of a check do.
- A step whose only rules are quoted and read no history now gets the shallow checkout. Until now the quoted
  rule was ignored, which counted as every rule.
- The one common form that turns deep without need is a redirection, such as `bin/gate check --rule
  layers/imports > report.txt`. The guide names it, and `fetch-depth` on the job still wins.
- A script or a package manager's task that starts `gate` out of sight stays unseen: the whole history there
  would deepen nearly every job that runs a step. The guide says to set `fetch-depth` for it.

## Done when

- One round on the farm exits 0 on the pushed tip.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from a failure in a consumer's CI.
2026-12-30: the design is written; no code. Next: the lead's yes, then parts 1 to 3 in that order.
2026-12-30: approved and written: code, tests, guide, architecture, changelog. Not compiled yet: the lead
sends the run. T-158 merges first; then main comes into this branch and the new hook test takes its helper.
2026-12-30: the reading of a step's command is a commit of its own. Both wait for one run on the farm.
2026-12-30: the short run of `c19ff11a` found one line for clippy and one fault in a new test, both mended.
Main at `92126332` is merged, with T-158's helper in the new hook test. Next: the short run of the merge.
2026-12-30: the short run of `6e085314` is green, as the lead reports it: 634 tests passed. The review asked for
ten small fixes; they are written. Next: the short run, then the full round together with T-159.
