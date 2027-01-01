# T-096: `git/main-history` loses `release-all-pins`

| Field | Value |
| --- | --- |
| Status | open |
| Release | the next release of the `git` plugin |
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

## Proof

- A test that the option is refused. The tests of the narrow form stay as they are; those of the wide form go or
  become tests that the wide move is reported.
- The full round is green.

## Resume point

Not started.
