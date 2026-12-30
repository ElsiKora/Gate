# T-137: One shared way to release a product's own plugin

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, not released yet) |
| Release | the Gate repository's release, with no core or plugin version |
| Writer | a writer session on `task/T-137-product-plugin-release` |
| Reviewer | an independent review session |
| Depends on | nothing in the first batch |
| Touches | `actions/release-plugin/` (new), `scripts/build-component.sh`, `.github/workflows/release-plugin-dry-run.yml` (new), `docs/guide/releasing-a-product-plugin.md` (new), `README.md`, `docs/guide/README.md`, `docs/guide/writing-a-plugin.md`, `CHANGELOG.md`, `docs/architecture.md`, this task file |

## Goal

A product can keep its own Gate plugin, a crate in its repository that is pinned in its `gate.toml`.
Two consumers release such a plugin with a script of about 230 lines, inside their own
semantic-release run, and a third is about to copy it. The core does not take this over, because
it would have to name cargo and the GitHub CLI. Gate should instead offer one shared release
procedure that each product calls.

What the procedure must keep, from the consumer's description:

1. **Unchanged crate.** It releases nothing when the crate at HEAD has the same tree as at the tag
   of the pinned version, and that pin is no pre-release.
2. **Version and build.** The plugin's version is the product's release version, passed to the
   build. The build runs in the crate's own toolchain.
3. **Pin.** It rewrites the single source line of the plugin in `gate.toml`, and runs `gate lock`.
   More or fewer than one such line is an error.
4. **Check first.** It runs `gate check` with the new build before anything is published.
5. **Publishing.** The release stands on the source commit with `latest=false`.
   - A published file is never replaced.
   - If the tag holds a different file, the procedure stops before the pin moves.
   - If a file is missing there, it adds only that file.
6. **One commit.** `gate.toml` and `gate.lock` go into the product's own release commit, so main
   never pins a file that does not exist.

Point 6 is the hard one. It holds today only because the script runs inside the product's release.
A standalone workflow that runs after the release would break it.

## Scope

1. Design first. Write the shape in this file and message the lead before any code.
   - **Form.** Choose the form that keeps point 6, and say why the others do not:
     - a reusable GitHub workflow;
     - a composite action that the product's release job calls before its release commit;
     - a documented `gate` step.
   - **Inputs and outputs.** Name each one, and say how a product without semantic-release uses
     the procedure.
   - **Secrets.** Which token it needs and where that token comes from: the caller's own
     `GITHUB_TOKEN` only. It creates no new token or account.
   - **Testing.** How the procedure is tested without publishing: a dry-run mode, run on a synthetic
     plugin crate in this repository's CI.
2. After the lead's yes, implement it. Write the guide page, and test the unchanged-crate case, the
   different-file case and the missing-file case.

## Done when

- The procedure's dry run passes in this repository's CI on a synthetic crate, and the run is linked
  here.
- A guide page explains how a product adopts the procedure.
- No tag is pushed. Adoption in a product is that product's own work.

## Design

### Form

A composite action, `actions/release-plugin`, that does one thing: it puts the command
`gate-release-plugin` on the `PATH` of the job. The product's release job names the action once, and
runs the command at the point where its version is known and its release commit is not made yet.
The caller makes the commit.

The action only installs, because of semantic-release: the version exists only inside its run, and
so does the moment between the version and the commit. No workflow step can stand there, a command
can. A product without semantic-release runs the same command in a step of its own.

| Form | Point 6 | Verdict |
| --- | --- | --- |
| Reusable workflow | It is called as a job, never as a step, so it cannot share the release job's checkout or stand inside its run. After the release it needs a second commit. Before the release it must guess the version, and hand both files over as an artifact. | no |
| Composite action that does the whole release in its own step | Holds only where the version is known before the step. With semantic-release it needs a dry run first to learn the version, so the version is computed twice. | no |
| Composite action that installs the command | Holds: the command runs in the release job, on its checkout, before its commit. | **chosen** |
| Documented `gate` step | `gate run` removes the token from a step's environment, and the text of the step would be a copy in every product, which is what this task ends. A subcommand of the core would make the core name cargo and the GitHub CLI. | no |

An npm package was left out as well: it needs an account and a token to publish, and serves only
products with Node.

### Files

```
actions/release-plugin/action.yml                 the composite action: sets the PATH
actions/release-plugin/bin/gate-release-plugin    the command, POSIX sh
actions/release-plugin/tests/run.sh               the scenario tests
actions/release-plugin/tests/bin/                 stand-ins for gh, cargo, rustup, sleep and bin/gate
actions/release-plugin/tests/crate/               the synthetic plugin crate
actions/release-plugin/tests/product.sh           makes the synthetic product's repository
actions/release-plugin/tests/whole.sh             the whole run with a real build
.github/workflows/release-plugin-dry-run.yml      the tests and the dry run
```

The action uses no other action, so the commit id in the caller's `uses:` covers all that runs.
GitHub fetches the whole repository at that commit, so the command calls the
`scripts/build-component.sh` of the same commit. That script gets an optional third argument, the
crate's directory; without it nothing changes. A product then needs no copy of it for its release.

### The command

```text
gate-release-plugin --plugin <name> --crate <directory> --version <version>
                    [--skip-rule <rule>]... [--dry-run]
```

| Option | Default | Meaning |
| --- | --- | --- |
| `--plugin` | required | The plugin's name, as in its `source`. The file is `<name>.wasm`, the tag `plugin-<name>-v<version>`. |
| `--crate` | required | The crate's directory, from the repository root. |
| `--version` | required | The product's release version, `<major>.<minor>.<patch>[-<pre-release>]`. |
| `--skip-rule` | none | Passed on to `gate check`, for rules that judge the history of `main` and not the tree. |
| `--dry-run` | off | Publishes nothing and leaves no change in the working tree. |

Environment:

- `GITHUB_TOKEN`, or `GH_TOKEN`, is the token of the caller's own job. It needs `contents: write`, and
  `contents: read` for a dry run. The action takes no input and sees no token. No other secret,
  token or account is used.
- `GITHUB_REPOSITORY`, set by GitHub, must be the repository in the plugin's `source`. That token can
  write nowhere else.
- `GATE_PLUGIN_VERSION` is set by the command for the build. The crate reports it with
  `option_env!("GATE_PLUGIN_VERSION")`. It is one name for every product.

Results go to the standard output, and to `$GITHUB_OUTPUT` when that is set: `released` (`true` or
`false`), and when it is `true` also `tag`, `url` and `sha256`. A dry run always writes
`released=false`. Exit code 0 means released or nothing to release, 1 refused or failed, 2 a wrong
call.

### Order of work

1. **Refuse a wrong start**: a tool, the token or the crate is missing, or its `Cargo.lock` or
   `rust-toolchain.toml`; the clone is shallow; the crate has uncommitted changes; the root
   `gate.toml` does not have exactly one source of the plugin; that source names another repository.
2. **Unchanged crate.** The tree of the crate at HEAD is compared with its tree at the tag of the
   pinned version. If they are equal and the pin is no pre-release, the command ends with
   `released=false`.
3. **Build** from an export: `git read-tree HEAD:<crate>` into an index of its own, and `git
   checkout-index` from it into a temporary directory outside the checkout. `git archive` would leave out
   what `export-ignore` names. There run `rustup toolchain install`, `cargo metadata`, which gives the package and the
   file, and `build-component.sh`.
   - Nothing outside the crate's tree is there: an `include_str!` or a link out of the crate and a file
     git ignores make the build fail, and a cargo configuration above the crate does not count. So an
     unchanged tree is an unchanged build, but for the toolchain's and the registry's own content. That
     holds for a pinned version this command released. One released in another way may have been
     built with more than its tree, and a change there is still taken for no change.
   - Refused before the build, since the export would hold something else than the checkout or read this
     machine: a submodule, a file with a git filter such as git-lfs, a link to an absolute path.
   - The build's bytes do not depend on the temporary directory: `build-component.sh` remaps the path. It
     cannot remap the value of `env!("CARGO_MANIFEST_DIR")`, so a module that holds the directory's path
     is refused. The whole run builds the same commit in two directories of different depth and compares.
   - All of it runs under `env -i` with `PATH`, `HOME`, `TMPDIR`, `CARGO_HOME` and `RUSTUP_HOME`, as far as
     they are set, and the build with `CARGO_TARGET_DIR` and `GATE_PLUGIN_VERSION` too. So no secret of the
     job stands in its environment, whatever its name.
   - `git status` and the difference to HEAD must be the same before and after the build.
   - rustc notes a variable that `env!` or `option_env!` reads as `# env-dep:<name>=<value>` in the
     dep-info file. The crate's own file must hold the line for the exact version.
4. **Compare with what is published** under the tag, for `<name>.wasm` and `<name>.wasm.sha256` alike:
   - a published file that differs stops the command;
   - a draft release of the tag stops it;
   - a tag on GitHub that the clone lacks, or that names something else there, stops it: GitHub does not
     use the commit a new release names when the tag exists;
   - a tag without `<name>.wasm` must stand on HEAD, or the file would hang on a source it was not
     built from. With the same file already there, the tag may stand on an older commit: that is the
     run after a push that failed.
5. **Pin**: rewrite the source line, then `bin/gate lock --set <key>=<url> --file <the build>`. The key is
   the one of the `[plugins.<key>]` that holds the line. Every other pin stays as it is.
6. **Check**: `bin/gate check` with the `--skip-rule` options. It runs the new build from the cache.
7. **Publish**: create the release on HEAD with `latest=false`, or add only the missing files. A
   version with a pre-release part becomes a GitHub pre-release. `--clobber` is never used.
8. **Read back**: the release must be no draft, its tag must stand on HEAD or name what it named
   before, and both files there must have the sha256 of the build. A file that differs ends the run. A release that is not there yet is asked for five times,
   three seconds apart.

A failure in steps 3 to 8 puts `gate.toml` and `gate.lock` back, so a caller that commits after a
failed command still pins nothing that is not published. A dry run does steps 1 to 6 with the real
build and the real read of the release, prints what step 7 would do and the difference of both
files, and puts them back.

What changes against the scripts of today: the refusals of steps 1 and 3, the clean environment, the
comparison of the checksum file, the drafts, the tag of another source, the read back, and putting
the files back. The rest is the same
behaviour.

### Texts

Each starts with `gate-release-plugin: ` and goes to the standard error, except the first.

| Case | Text |
| --- | --- |
| Unchanged | `<name> <pinned> is built from this crate; nothing to release` |
| Source lines | `gate.toml must name <name> in exactly one source line and has <n>; keep one source, in double quotes, and name no other in a comment on that line` |
| Other repository | `gate.toml takes <name> from <source>, and this job runs in <repository>; a job releases only its own repository's plugin` |
| Shallow clone | `the clone is shallow, so the tag of the pinned version cannot be read; check out with fetch-depth: 0` |
| Uncommitted crate | `<crate> has uncommitted changes; the release must stand on a commit` |
| No key | `line <n> of gate.toml names <name> outside of a [plugins.<key>] table; write that table with source on a line below it` |
| Not a workspace | `cargo cannot read <crate> on its own; make it a Cargo workspace of its own, with its own Cargo.lock and no path dependency outside it` |
| Build failed | `the build of <crate> failed; it is built from its directory at HEAD alone, so a file outside it or one git ignores is not there` |
| Checkout changed | `the build of <crate> changed the checkout; a build may write only below its own OUT_DIR` |
| Submodule | `<crate> holds the submodule <path>, whose files are not in the commit; keep the files themselves in the crate` |
| Git filter | `a git filter such as git-lfs changes a file of <crate> (<what>), so the commit does not hold what is built; keep the file itself in the crate` |
| Absolute link | `<crate> holds <path>, a link to an absolute path; a build may read only what the crate holds` |
| Path in the module | `the module holds the path of its build directory, so no other run gives the same file; the usual cause is env!("CARGO_MANIFEST_DIR") in <crate> or in a macro it uses` |
| No dep-info | `the build of <crate> left no dep-info below its target directory; remove build-dir from the crate's cargo configuration` |
| Version not read | `<crate> does not read GATE_PLUGIN_VERSION, so it cannot report the version <version>; report option_env!("GATE_PLUGIN_VERSION") as the plugin's version` |
| Tag not in the clone | `<repository> has the tag <tag> and this clone does not have the same one; run git fetch --tags --force, then run again` |
| Different file | `the release <tag> already holds another <file>; a published file is never replaced, so the pin stays` |
| Draft | `the release <tag> is a draft; publish or delete it by hand, then run again` |
| Damaged file | `the release <tag> holds <file> with another sha256 than the build; the pin stays, release under another version` |
| Not complete | `the release <tag> is published but <problem>; the pin stays, look at the release and run again` |
| Tag of another source | `the tag <tag> exists without <file> and stands on <commit>, not on <HEAD>; release under another version` |

### How a product calls it

With semantic-release, the job gets one step before the release:

```yaml
- name: Install gate-release-plugin
  uses: ElsiKora/Gate/actions/release-plugin@<40-character commit id> # v<version>
```

The configuration gets one entry between the changelog and `@semantic-release/git`, whose `assets`
name `gate.toml` and `gate.lock`:

```js
["@semantic-release/exec", {
  prepareCmd: "gate-release-plugin --plugin product --crate gate/plugins/product --version ${nextRelease.version}",
}],
```

semantic-release runs the plugins of a step in the order of the configuration, and makes the tag
after `prepare`. A non-zero exit code of `prepareCmd` stops it, so nothing is committed or tagged.
Every other plugin that can fail in `prepare` belongs before this one.

Without semantic-release, the job runs three steps after it knows the version: the action, the
command, then its own commit of the version files with `gate.toml` and `gate.lock`, and the push. When
nothing was released, both files are unchanged and `git add` takes nothing.

If the push or a later step fails, the plugin is published and nothing pins it, which is harmless.
A run again with the same version finds the same file and only moves the pin. If the crate or the
runner image changed in between, the file differs and the command stops: the product then
releases under another version. The guide page says so.

### Pinning the procedure

`uses:` with the full commit id of a Gate release tag and the release in a comment, which
`ci/actions-pinned` already demands and a dependency bot keeps current. A tag or a branch is not
offered. The id covers the action, the command and the build script. The procedure has no version
of its own: the first core release after the merge is the first one a product can name.

### Testing without publishing

No test can publish: the workflow has `contents: read` and no environment or secret.

1. **Scenarios**, `tests/run.sh`. Each builds a git repository in a temporary directory from the
   synthetic crate and puts stand-ins first on the `PATH`. It writes the product's `gate.toml` and
   `gate.lock` there, since a tracked `gate.toml` below the root would be a project of this
   repository. The stand-in for `gh` keeps releases in a directory and records each write. No network
   and no compiler, so it also runs on a developer's machine. The list:
   - unchanged crate, with a release pin: no build, no write, both files as before;
   - changed crate; pin without a tag; pre-release pin of the same crate: released;
   - new release: the calls stand in the order build, lock, check, create; the target is HEAD, `latest`
     is false, and the lock holds the sha256 of the uploaded file;
   - same file published: the pin moves, no write;
   - different module, and different checksum file: exit 1 before the pin moves, no write;
   - module missing, checksum missing, both missing: only the missing files are uploaded;
   - module missing on a tag of another crate state; draft release: exit 1, no write;
   - failed lock, check and publication: exit 1, both files put back;
   - a module or a checksum file that arrives damaged, a release that stays a draft: exit 1, both
     files put back; a release that GitHub shows late is waited for;
   - no source line, two, one in a comment; the inline form `{ source = "..." }`; other repository;
   - shallow clone, uncommitted crate, path dependency outside it;
   - a build that reads a file outside the crate, a link out of it or an ignored file; one that rewrites its
     own sources; one that changes the checkout;
   - a tag that GitHub has and the clone lacks, one made during the release, a release without its tag;
   - each form of the plugin's key; HUP, INT and TERM while `gate check` runs;
   - the toolchain and the build get none of the planted secrets, one of them under an unknown name,
     and no name beyond the list;
   - dry run: no write, both files put back, `released=false`.
2. **Whole run with a real build.** The same synthetic product, with the real cargo and the pinned
   released core. Only `gh` is the stand-in. The run publishes into its directory, commits, tags, and
   runs the command again: that run must release nothing. Before the commit it also runs once more for
   the same version, as after a push that failed: a second build must give the same file. A second
   part checks that a file the plugin reports stops the release.
3. **Dry run as a caller.** The workflow uses the action as `./actions/release-plugin` and runs the
   command with `--dry-run`, the real `gh` and the job's read-only token. This is the run that gets
   linked here.

The synthetic crate takes `gate-sdk` by git at a release tag, as a product does, and is its own
workspace, so `cargo test` and `cargo deny` of this repository do not see it.

The workflow runs on pushes to `main` and `task/**` that touch the action, the build script or the
workflow itself. `shellcheck` checks the scripts in it; the runner image has it.

### What stays unseen

- The build runs in the job that can write. Its environment is clean, but it is not isolated: it can read
  the token from `.git/config` and from the environment of its parent process, and it can write to the
  runner's command files, whose place is known. Gate's own releases build in a separate read-only job;
  here the version is known too late for that. The guide says so.
- A build that reads an absolute path of the machine, or the network, and does not say so.
- The command sees that the crate reads the version, not that the plugin reports it. The core does not
  compare the two either.
- A dry run with a read-only token does not see a draft: GitHub shows one only to a token that can push.
- `gate check` judges the tree before the release commit. The history rules see that commit only at the
  next push.
- The command does not check that the caller commits both files.
- The first version of a plugin needs a pin to move. It comes from a pre-release, as the guide on
  writing a plugin describes.

### Documents

The new page `docs/guide/releasing-a-product-plugin.md` holds adoption with and without
semantic-release, the options, the texts above and the recovery. The section "A Plugin Kept in the
Repository It Checks" of `writing-a-plugin.md` gives way to a link to it, so one way is described.
`architecture.md` describes the procedure in its paragraph on releasing a product's plugin.

### Decisions of the lead, 2026-12-30

1. The command uses the build script of its own commit. Without the third argument the script's output
   stays the same byte for byte; the lead checks that on the farm.
2. Every product reports `GATE_PLUGIN_VERSION`.
3. The products' second workflow, which publishes a pre-release from a tag, stays out of this task.
   The guide page says so.
4. A product adds `@semantic-release/exec`. The page says to read the first run after adoption for the
   `PATH` and the token.
5. The core's `CHANGELOG.md` gets an `## Unreleased` entry.
6. Added to the design: the build's clean environment and the read back after publishing.
7. The workflow may run on `task/**`, with `contents: read` and nothing else.

## The review and its fix round, 2026-12-30

The review: the command M1 S5 N7, the workflow and the page M0 S5 N7. The M and every S are fixed, each
with a scenario where it touches the command. The first pin is described on the page and not made by the
command: `main` would have to name a version before it is published, which point 6 forbids.

Left as they are:

- Command N4, "release not found" that hides a server error: `gh release create` asks again and refuses an
  existing release, and the read back follows.
- Command N6 in `scripts/build-component.sh`: the farm has compared that file, and the command unsets
  `CDPATH` before it calls the script.
- A plugin that a project's own `gate.toml` declares too: `gate lock` refuses it and nothing is
  published. A search before the build would also find the `gate.toml` files of test fixtures.

The second look at `be41aff9`: M0 S4 N7. Every S is fixed with a scenario, and N1 and N3 to N7 are taken. Left:

- N2, a nested array on lines of its own and an inline table over several lines: both stay a safe refusal,
  and the text now says which form to write.

## Not proven yet

- A write with the real `gh`: the release, the upload to an existing one and the read back.
- semantic-release calling the command: that `@semantic-release/exec` hands on the `PATH` and the token.

Nothing in this repository can show them without publishing. The first product's release is their proof;
the page asks to read its log.

## Checks

2026-12-30, on the writer's machine:

- `actions/release-plugin/tests/run.sh`: exit 0, 76 passed, 0 failed; the same with `TEST_SHELL=dash`.
- 47 copies of the command with one guard each taken out, run under `dash`: the scenario for that guard
  failed in every one.
- `shellcheck` on the command, the tests and the stand-ins, and `actionlint` on the workflow: exit 0.

On the farm, by the lead: `docs` built with this `scripts/build-component.sh` without the third argument and
with main's has the same sha256,
`78d0093803e7cf65d8291ca012f1f06aca0303c5712fd430a6c72bf9377dd49c`.

In CI, the workflow's first run,
[52704071611](https://github.com/ElsiKora/Gate/actions/runs/52704071611) at `f7529456`:

- the dry run passed: the action called as a caller does, the real `gh`, a read-only token;
- the whole run passed: a real build with the released core 0.3.8, a second build with the same sha256,
  and nothing to do after the release commit;
- two jobs failed. `whole.sh refuse` expected another form of the finding's line; the command itself
  refused as it must. `shellcheck` on the runner reports SC2015, an advice on style, on line 75 of the
  command, which the newer version on the writer's machine does not. The first is fixed; the second
  waits for the review, since the command does not change before it.

The second run, [52704636160](https://github.com/ElsiKora/Gate/actions/runs/52704636160) at `31da1f93`:
the dry run and both parts of the whole run passed, and so did the step with the scenarios. The run is
red only for the `shellcheck` advice.

The run after the fix round,
[52707895153](https://github.com/ElsiKora/Gate/actions/runs/52707895153) at `059f046e`: every job passed.

- **The dry run on the synthetic crate**, which "Done when" asks for: the action called as a product
  calls it, the real `gh`, a read-only token.
- The whole run: the same commit built in two directories of different depth, the second below a
  `.cargo/config.toml` of the checkout, gave the same sha256. It is also the one of the first run, which
  still built in the checkout.
- A real crate with an `include_str!` of a file outside did not build, and nothing was published.
- The real build passed the check of the dep-info line, so rustc notes a read by `option_env!`.
- The scenarios, 68 passed, and `shellcheck`.

The run after the second look and the merge of `main`,
[52710959132](https://github.com/ElsiKora/Gate/actions/runs/52710959132) at `eebad0e4`: every job passed, the
dry run and 76 scenarios among them. A real crate that keeps `env!("CARGO_MANIFEST_DIR")` in its module was
refused, and the synthetic crate's sha256 is the one of the runs before.

## Found while writing the page

After a release that failed behind the publication, semantic-release computes the same version again. If
the crate changed in between, the command refuses, as it must, and the product cannot simply take
another version: that needs a commit which asks for a larger release, or a person who deletes the
unpinned release. The page describes both, with the command that shows that nothing pins it.

## Results of the final round

Thirteen tasks went through one full round together, joined on `task/T-146-merge` at `93f3ba84`: T-136 to
T-140, T-143 to T-147, T-152, T-153 and T-157. On the farm, with git 2.54.0 (2026-12-30), every step exits 0:
`cargo fmt --all --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`,
`cargo deny --locked check`, the release build, the components of `frontend`, `git`, `ledger`, `nestjs` and
`typescript`, and `cargo test --locked` for the whole workspace: 2,027 passed, 0 failed, 7 ignored.

## Resume point

2026-12-30: merged by the lead. The release is v0.3.9 and its plugins, T-164.
