# T-096: `git/main-history` loses `release-all-pins`

| Field | Value |
| --- | --- |
| Status | merged 2027-01-01 |
| Release | `git` 0.4.0 |
| Writer | a writer session on `task/T-096-remove-release-all-pins` |
| Reviewer | a session that did not write it; the lead decides after one fix round |
| Depends on | T-094 |
| Touches | `plugins/git/src/main_history.rs`, `plugins/git/src/pins.rs`, `plugins/git/tests/git/main_history.rs`, `plugins/git/rules/main-history.md`, `plugins/git/CHANGELOG.md`, this task file |

## Goal

`release-all-pins = true` lets every release commit move the core's pin and the pin of every plugin. It was made for
a core release that changes the plugin interface. The upgrade branch of T-094 covers that case, and the option stays
open in every release commit after it. One way to do the thing is enough.

## Required outcome

1. The option is gone from the code, the schema, the page and the tests. There is no alias and no silent acceptance.
2. A configuration that still has it is a configuration error. The design gives the exact text that the user sees
   today for an unknown option. If that text does not say what to do, the changelog and the page's section on
   releasing a plugin do: remove the line, and move the other pins on an upgrade branch.
3. A release commit may move the pin of `release-plugin` and nothing else, as with the option's default today: the
   same findings, texts and keys.
4. The code that only served the option goes too: no parameter, branch or comment is left that speaks of it.
5. The changelog says that the option is removed, who is affected, and that a release commit already on main that
   moved other pins is then reported as `<file>#beyond-pin`, with the exception that answers it.

## Design

### What a user sees when the option is still set

The host checks the options of a rule against its schema before anything runs (`JsonSchemaValidator`, `unknown_keys`
in `crates/gate-host/src/plugins.rs`). The schema already has `additionalProperties: false`, from `deny_unknown_fields`
on `Options`, so taking the field out is enough. The text was read from the released core 0.3.13 with `git` 0.3.3 and a
misspelled key, `release-all-pinz = true`. It gave exit 2 and this line:

```text
gate: configuration error: gate.toml:17 [rules]: "git/main-history" options: unknown key release-all-pinz; the keys are dependabot-prefix, release-files, release-plugin, release-all-pins and rules-directory
```

So after the removal the line is:

```text
gate: configuration error: gate.toml:<line> [rules]: "git/main-history" options: unknown key release-all-pins; the keys are dependabot-prefix, release-files, release-plugin and rules-directory
```

- `gate check`, `gate check --commit-message` and `gate sync --check` all gave it, so the commit hook and the CI job
  stop too. It came with the value `false` and with the rule at level `off` as well. `gate lock` passed.
- It says what is wrong and which keys there are. It does not say where the other pins move now, so the changelog and
  the page say that. The host's text stays as it is: the core knows no rule.
- A past commit whose `gate.toml` has the option stays readable: its configuration is checked with the plugins that
  commit pins (`commit_plugins`, then `validate_except`), and those know the option.

A native test calls the plugin without the host, so there the same mistake is the SDK's configuration error:
`` the options of … do not match its options type: unknown field `release-all-pins`, expected one of … ``.

### `plugins/git/src/main_history.rs`

- `Options`: the field `release_all_pins`, its doc comment and its default go.
- `Policy::new`: the argument goes from the call of `Pins::new`.
- `pin_finding`: the branch on `pins.all()` goes. `#beyond-pin` always says
  `release commit <short> changes <file> beyond the pin of <plugin>`, the text of today's default.
  `beyond its pins` exists only with the option and goes with it.

### `plugins/git/src/pins.rs`

- `Pins` keeps `plugin` alone; `all`, `all()` and `movable` go. `Pins::new(plugin, release_files)` loses the error for the
  option without `release-plugin`. Its two other errors keep their texts.
- `version(&self, source)` takes the place of `split` and `owned`: the version of a source or lock key that names the
  plugin, `None` for any other. `rsplit_once('@')` stays, so a source with two `@` is still no pin of the plugin.
- `config` loses the `[gate] version` branch. An entry's pin has moved when both sides give a version and the two differ.
- `lock` loses the `[core]` branch, and `unpin` goes, as only that branch called it. `entries` returns one map, version to
  entry, in place of the map by plugin, so the type `Entries` and the loop over plugin names go. The three checks stay as
  they are: a kept key's entry is equal, as many keys added as removed, and each pair equal but for `url` and `sha256`.
- `judge`, `Problem`, `is_pin_file`, `is_plugin` and the set of moved versions stay. Two `[plugins.<name>]` entries can name
  the same plugin, so there can be more than one moved version.
- The core and the other plugins then need no code: they stay in both tables, and `before != after` reports them.

The comments that speak of the option or of other pins that may move are rewritten.

### Tests

| Test | What happens to it |
| --- | --- |
| `a_release_may_move_its_plugin_s_pin_and_nothing_else_in_each_pin_file` | stays as it is |
| `another_plugin_s_pin_or_the_core_moves_only_with_release_all_pins` | becomes `another_plugin_s_pin_or_the_core_never_moves_in_a_release`: both narrow assertions stay, both wide ones go, and the removed plugin is reported with the text of `release-plugin` |
| `a_pin_moved_outside_a_release_is_judged_as_its_form_judges_it` | stays, with `release-plugin` alone |
| `release_pins_that_cannot_work_are_configuration_errors` | loses the case of the option alone; the other two stay |
| new: `release_all_pins_is_an_unknown_option` | the schema has no such property, and the check is a configuration error naming the field, for `true` and for `false` |
| unit tests of `pins.rs` | the helper `judge` loses `all`. The three assertions that the wide form passes go: the same change is asserted as `Beyond` beside each. Those that a change is `Beyond` even in the wide form stay, once each: a plugin removed or added, a second version, a `url` or `sha256` swapped under an unchanged key, the core's included |

### The page, `plugins/git/rules/main-history.md`

- The option's row goes, and so does the paragraph on what it admits, its clause in the paragraph on errors and the
  end of the last example.
- The paragraph on an interface change starts with the general rule: a release commit never moves the core's pin or
  another plugin's; those move on a branch, and the merge is judged by its form. The link to the guide stays.

`docs/guide/writing-a-plugin.md` does not name the option and already describes the upgrade branch: no change.

### The changelog, `plugins/git/CHANGELOG.md`

```markdown
## Unreleased

No rule id, aspect or finding key changes. One option of `git/main-history` is removed; without it in your `gate.toml`
nothing changes for you.

### Breaking Changes

- `git/main-history` no longer takes `release-all-pins`. A release commit may move the pin of `release-plugin` and no
  other, as it did without the option. The option was made for a core release that changes the plugin interface, and it
  stayed open in every release commit after that one.

  You are affected only if a `gate.toml` sets it, to `false` too. Every check then stops with a configuration error,
  `unknown key release-all-pins`, the commit hook's included:

  - Remove `release-all-pins` from the options of `git/main-history` in the change that moves this plugin's version.
  - From then on, move the core's pin and the other plugins' on a branch and merge it, as the guide describes in
    [Adopting a Core Release That Changes the Plugin Interface](../../docs/guide/writing-a-plugin.md#adopting-a-core-release-that-changes-the-plugin-interface).
    If your release job moves them, change it before the next release.

  A release commit already on main that moved other pins is now reported for each file it did so in, as
  `gate.toml#beyond-pin` and `gate.lock#beyond-pin`: `release commit <id> changes gate.toml beyond the pin of <plugin>`.
  History is not rewritten, so give the commit an exception in `gate.exceptions.toml`, in the same change that moves
  this plugin's version: before that the entry matches nothing and is itself reported. One entry covers both files:

  ```toml
  [[exception]]
  rule = "git/main-history#release"
  target = "<the full id of the commit>"
  reason = "moved every pin for a plugin interface change, when release-all-pins allowed it"
  ```

  The entry is wide: it also accepts any other `release` finding of that commit, such as a file outside
  `release-files`. Read what the commit is reported for before you write it.

  A `#beyond-pin` finding that a repository with the option already had ended in `beyond its pins`. It now ends in
  `beyond the pin of <plugin>`, under the same key.
```

One entry is enough because both findings have the aspect `release` and the commit's id as their target (`matches` in
`crates/gate-host/src/findings.rs`). It also accepts any other `release` finding of that commit.

### The lead's answer

2027-01-01: yes to the design.

1. The version is 0.4.0. The heading stays `## Unreleased`; the lead sets the number, the date and the crate's version at
   the release.
2. The page says where the other pins move and does not name the removed option.
3. The changelog says that the exception also accepts any other `release` finding of that commit.

## Proof

- A test that the option is refused. The tests of the narrow form stay as they are; those of the wide form go or
  become tests that the wide move is reported.
- The full round is green.

## Resume point

2027-01-01T07:42:13+00:00: the design is written on `task/T-096-remove-release-all-pins`, cut from `main` at `ad9ec6b6`.

2027-01-01T07:44:48+00:00: the lead said yes; code, tests, page and changelog are written. Not compiled: no build
runs on the writer's machine. Next: the farm run (clippy and the tests of the git plugin) and the review, then one fix round.

2027-01-01T07:47:31+00:00: done. The farm run of `a3b73cf5` is green: clippy 0, the git plugin's 23 unit and 112 integration tests, and the
`gate` tests with the git filter 0. The review says merge, with no fault in the code; its two points on the text (the page's
sentence holds with `release-plugin`, and when to add the exception) are mended. Next: the lead merges.

2027-01-01: merged; the release is T-190.
