# T-146: The core checks a generator's options against its schema

| Field | Value |
| --- | --- |
| Status | in review: one fix round made, not run yet |
| Release | a later core; the pages with their plugins |
| Writer | a writer session on `task/T-146-generator-options-checked` |
| Reviewer | an independent review session |
| Depends on | T-133 merged |
| Touches | `crates/gate-host`, its tests and those of `crates/gate`, the probe plugin, `docs/architecture.md`, `docs/guide/configuration.md`, `CHANGELOG.md`; the generator pages and changelogs of `agents` and `ledger`; this task file; `docs/plan.md` by the lead |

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

## The gap

Read in the source at `5213b133`. `Declaration::of` parses the schema of the plugin's options and of each
rule. The schema of a generator is declared, sent through the interface and stored with the rest, and no
code of the core reads it. `check_generators` only checks that the generator exists.

The test `generator_options_failing_the_generators_schema_fail_every_command_before_anything_runs` shows
it: the probe's generator gets an option `copies` with the range 1 to 3 in its schema alone, and
`gate.toml` sets 4. The lead ran it on the farm at `cd967eaa`, before the change: `cargo test --locked -p
gate --test plugins generator_options_failing` exits 101, because `gate check` exits 0.

## The change

1. `Declaration` keeps each generator's schema, parsed and checked as a rule's is. A plugin whose
   generator declares a text that is not a JSON Schema is a broken plugin, as for a rule. Every plugin
   built with `gate-sdk` declares a valid one.
2. `check_generators` checks the options of each `[generate]` entry, `{}` when it has none, with the
   validator the rules use. The error is a configuration error, exit code 2, and names the options file
   when there is one, as the error for `[plugins.<name>] options` does:

   ```text
   gate.toml:8 [generate]: "probe/write" options: /copies: 4 is greater than the maximum of 3
   gate.toml:8 [generate]: "probe/write" options (from gate/write.json): /copies: 4 is greater than ...
   ```

3. It runs where a rule's options are checked, before any plugin runs: `gate check` as well as
   `gate sync` and `gate sync --check`.
4. The finding ids on the pages, four places in three files: `agents/adapters` (two),
   `ledger/decision-counts` and `ledger/review-progress`. They become `gate/sync#agents/adapters`,
   `gate/sync#ledger/decision-counts` and `gate/sync#ledger/review-progress`. The pages of `agents-block`
   and `advisory-lock-registry` are right already, and the two `layout` pages name no such id.
5. `docs/guide/configuration.md` and `docs/architecture.md` say that a generator's options are checked.

## What an existing user meets

- **Every table of options `gate sync` takes from Gate's own generators is still taken.** The seven generators are
  `agents/adapters`, `agents/agents-block`, `docs/layout`, `ledger/decision-counts`, `ledger/layout`,
  `ledger/review-progress` and `nestjs/advisory-lock-registry`. Only the last declares limits (`print-width`
  80 to 1000, `tab-width` 1 to 8), and it checks them itself. Its check stays: the plugin also runs in
  older cores.
- **`gate check` newly exits 2** when the options of a generator are wrong: an unknown key, a wrong type,
  a missing required option, a value outside a limit. Until now only `gate sync` and `gate sync --check`
  said so, because only they run the generator.
- **The words change** for those errors: they come from the core and name the file and the line.
- **A generator of another author** whose schema has a limit that its code does not check refuses values
  it took before.
- **A commit in history** whose generator options are wrong is now answered as one with wrong rule
  options: its configuration is not valid, so the run's own configuration answers for the whole commit,
  and no drift is reported there. Until now only the paths of the failing generator were answered from
  the run's configuration. `git/main-history` can therefore report a file at such a commit that it did
  not report before (a generated file whose generator the configuration no longer names), and no longer
  reports a generated file that differed there; an exception for such a finding is then unused. `SYNC_STATE_VERSION` goes up by one, so no stored answer of before is used.

What stays unseen: whatever the schema cannot say and the generator checks itself, such as a path that
leaves the project. That still fails only when the generator runs. So does a whole number written with a
fraction, such as `tab-width = 2.0`: JSON Schema counts it as an integer, and the generator does not.
Refusing it at the check would take a rule of its own for every number.

## Tests

- `crates/gate`:
  - the test above, for `gate check`, `gate sync` and `gate sync --check`;
  - options from a file, which the error names; options from a `[[profiles]]` entry of the root; both ends
    of the range pass and reach the generator;
  - an entry without options whose generator requires some (`ledger/review-progress`), and one with an
    unknown option (`ledger/decision-counts`);
  - every `[generate]` example in `docs/architecture.md`, the guides and the plugins' pages loads;
  - a run with `--rule`, and a `--staged` run, that do not run the plugin;
  - a past commit with wrong generator options is answered by the run's configuration, without drift.
- `crates/gate-host`, a unit test: a generator schema that is not a JSON Schema breaks the plugin for good.

No test covers that an answer stored under the old `SYNC_STATE_VERSION` is not used: the number is part of
the key of the answer.

## Done when

- One round on the farm exits 0 on the pushed tip, with the components of the plugins it touches.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: the lead said yes to the design, and the test failed on the old code as expected. The
review of `fbd24a30` found nothing that must be fixed, three points that should be and eight small ones;
all are taken in, except the comment below and a check for `2.0`. The change is not compiled or run yet.
Next: the merge of T-148 through `main`, the short run, then the full round.

- T-148 renames `LoadFailure.lasting` to `next_run`. Whichever branch merges second changes the one
  assertion of the new unit test here, to `assert_eq!(failure.next_run, NextRun::Same)`.
- `SYNC_STATE_VERSION` is 9 here; T-157 may raise it too, and the lead settles the number at the merge.
- To be corrected here once T-156 is on `main`, else planned by the lead: a comment in
  `plugins/nestjs/src/generators/advisory_lock_registry.rs` says that the core reads no generator's schema. The check it explains stays, for older cores.
- `wit/gate.wit` still says `gate/sync#<generator>`; the file is left alone because its bytes may matter
  for released plugins.
