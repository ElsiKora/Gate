# Releasing a Product's Plugin

A repository can keep a Gate plugin of its own: a crate next to the code it checks, pinned in the
repository's `gate.toml`. This guide releases such a plugin together with the product, with the command
`gate-release-plugin`. How to write the plugin is in [writing-a-plugin.md](writing-a-plugin.md).

## 🧭 What It Does

The product's release job runs the command when the new version is known and the release commit is not
made yet. The command:

1. stops with nothing to do when the crate is the one the pinned version was built from, and that
   version is no pre-release;
2. builds the crate with the product's version, in the crate's own toolchain, from an export of its
   directory at the current commit;
3. compares the build with what the tag `plugin-<name>-v<version>` already holds;
4. moves the plugin's `source` in `gate.toml` and its entry in `gate.lock`;
5. runs `gate check` with the new build;
6. publishes `<name>.wasm` and `<name>.wasm.sha256` on the current commit, never as the latest release,
   and reads both back.

The product then commits `gate.toml` and `gate.lock` in its own release commit. So the file exists before
anything pins it, and `main` never pins a file that does not exist. When a step fails, the command puts
both files back and exits with an error.

A published file is never replaced.

## 📋 Before You Adopt It

- **The crate stands alone.** It is a Cargo workspace of its own, with its own `Cargo.lock` and
  `rust-toolchain.toml`, and its build reads no file outside its directory: no path dependency, no
  `include_str!`, no symbolic link out of it, and no file that git ignores. The command builds from an
  export of the crate's directory alone, so such a build fails, and a `.cargo/config.toml` above the
  crate does not count. It also refuses a submodule in the crate, a file that git-lfs or another git
  filter changes, and a link to an absolute path. Bring the crate into this shape before you adopt the command: a pinned version
  that was released in another way may have been built with a file outside, and a change in that file
  is then still taken for no change.
- **The module does not hold the path it was built in.** Each run builds in a directory with a new name, so
  such a module could never be built again. The usual cause is `env!("CARGO_MANIFEST_DIR")` outside of
  tests. The command refuses it before anything is published.
- **The build changes nothing in the checkout.** The command refuses a build that does. A build script
  writes to its `OUT_DIR`.
- **The crate reports the version of the release.** The command passes it to the build as
  `GATE_PLUGIN_VERSION`, and refuses a crate that does not read it with `env!` or `option_env!`:

  ```rust
  /// The version of the release, else the crate's own for a local build.
  const VERSION: &str = match option_env!("GATE_PLUGIN_VERSION") {
      Some(version) => version,
      None => env!("CARGO_PKG_VERSION"),
  };
  ```

  Pass `version: VERSION` to `gate_sdk::plugin!`.
- **The root `gate.toml` names the plugin in one `source` line**, in double quotes, and that source is the
  repository the job runs in. A project's own `gate.toml` below the root must not declare the plugin
  too: `gate lock` then finds two sources and refuses, which happens only after the build. Nothing is
  published by then.
- **The plugin has a pin already.** The command moves a pin and does not make the first one; see
  [The First Pin](#-the-first-pin).
- **The release job** runs on `ubuntu-24.04`, checks out with `fetch-depth: 0`, and has
  `contents: write`. The runner image has every tool the command needs: `git`, `gh`, `jq`, `rustup`,
  `cargo` and `sha256sum`.
- **The token** is the job's own `GITHUB_TOKEN`; no other secret is needed. `gh` prefers `GH_TOKEN` when
  both are set. A tag made with a personal or an app token starts the workflows that listen to it, such
  as one for `plugin-*` tags; a tag made with the job's own token starts none.

## 🌱 The First Pin

The first build is a pre-release that a workflow of your repository publishes from a tag. It starts from the
one in [writing-a-plugin.md](writing-a-plugin.md#6-release), which is for a repository that holds only the
plugin. For a crate at `gate/plugins/product` with the package `gate-plugin-product`, these parts differ:

```yaml
on:
  push:
    tags: ["plugin-product-v*-*"]
```

```yaml
      - name: Install the crate's toolchain
        working-directory: gate/plugins/product
        run: rustup toolchain install
      - name: Test
        working-directory: gate/plugins/product
        run: cargo test --locked
      - name: Build the module
        run: |
          export GATE_PLUGIN_VERSION="${GITHUB_REF_NAME#plugin-product-v}"
          sh gate/plugins/product/scripts/build-component.sh gate-plugin-product wasm32-wasip2
      - name: Write its checksum
        run: |
          cp gate/plugins/product/target/wasm32-wasip2/release/gate_plugin_product.wasm product.wasm
          sha256sum product.wasm > product.wasm.sha256
```

The last step takes `product` in the place of `todo`, and notes of its own in the place of
`--notes-file CHANGELOG.md`, which would be the product's changelog here:

```bash
gh release create "$GITHUB_REF_NAME" product.wasm product.wasm.sha256 --title "$GITHUB_REF_NAME" --notes "The product plugin, built from $GITHUB_SHA." --prerelease
```

`build-component.sh` is copied into the crate's `scripts/`, as that guide describes; it builds the workspace
it stands in. The tag pattern asks for a pre-release part, so the tag of a plain release does not start this
workflow. The tag of a pre-release of the product matches it, but a tag that `gate-release-plugin` makes
with the job's own token starts no workflow.

1. Push the crate on a branch, tag its commit `plugin-product-v0.1.0-rc.1` and push the tag.
2. When the pre-release is published, add the plugin on the branch and run `bin/gate lock`:

   ```toml
   [plugins.product]
   source = "acme/rules:product@0.1.0-rc.1"
   ```

3. Commit `gate.toml` and `gate.lock` and merge the branch. The product's next release moves the pin
   from the pre-release to its own version.

## 📌 Install the Command

One step of the release job, before the release:

```yaml
- name: Install gate-release-plugin
  uses: ElsiKora/Gate/actions/release-plugin@<commit id> # v<version>
```

Pin the full commit id of a Gate release and name the release in the comment;
[`ci/actions-pinned`](../../plugins/ci/rules/actions-pinned.md) asks for both. The id covers all that
runs: the action, the command and the build script. This prints it:

```bash
gh api repos/ElsiKora/Gate/commits/v<version> --jq .sha
```

The action is part of Gate from the first release whose changelog names it.

## 🚀 With semantic-release

Add [`@semantic-release/exec`](https://github.com/semantic-release/exec) as a development dependency. In
the configuration it stands right before `@semantic-release/git`, after every other plugin that prepares
files, so that nothing else can fail between the publication and the commit:

```js
[
  "@semantic-release/exec",
  {
    prepareCmd:
      "gate-release-plugin --plugin product --crate gate/plugins/product --version ${nextRelease.version}",
  },
],
[
  "@semantic-release/git",
  {
    assets: ["package.json", "CHANGELOG.md", "gate.toml", "gate.lock"],
  },
],
```

Both pin files must be in `assets`: the command does not check that you commit them.

The step that runs semantic-release gets the token as before:

```yaml
- name: Release
  env:
    GITHUB_TOKEN: ${{ github.token }}
  run: npx semantic-release
```

semantic-release runs the `prepare` steps in the order of the configuration and makes the product's tag
after them. When the command fails, it stops: nothing is committed or tagged.

**Read the log of the first release after adoption.** The documentation of `@semantic-release/exec` does
not say which environment it hands to a command. `gate-release-plugin` must be found on the `PATH`, and it
says so when it gets no token.

## 🛠 Without semantic-release

Run the command in a step of its own, then make the release commit:

```yaml
- name: Release the plugin
  env:
    GITHUB_TOKEN: ${{ github.token }}
  run: gate-release-plugin --plugin product --crate gate/plugins/product --version "$VERSION"

- name: Commit the release
  run: |
    git config user.name "<name>"
    git config user.email "<e-mail address>"
    git add CHANGELOG.md gate.toml gate.lock
    git commit --message "chore(release): $VERSION"
    git push
```

A runner has no git identity, so the step sets one: without it the commit fails when the plugin is already
published. `git push` uses the credentials that `actions/checkout` leaves in the clone. A checkout with
`persist-credentials: false` leaves none, and the step must then give git its own.

`VERSION` is the product's new version, which the job sets before. When there was nothing to release, both
pin files are unchanged and the commit holds the rest alone.

## ⚙️ Options

| Option | Default | Meaning |
| --- | --- | --- |
| `--plugin <name>` | required | The plugin's name, as in its `source`. |
| `--crate <directory>` | required | The crate's directory, from the repository root. |
| `--version <version>` | required | The product's version. With a pre-release part, the plugin becomes a GitHub pre-release. |
| `--skip-rule <rule>` | none | Leaves a rule, or `<plugin>/*`, out of the `gate check`. Repeatable. For rules that judge the history of `main`, such as `git/main-history`: the release commit does not exist yet. Name only a rule that is on: `gate check` refuses any other. |
| `--dry-run` | off | Builds, pins and checks, prints what it would publish and the change of both files, and puts them back. `contents: read` is enough. |

The exit code is 0 when the plugin is released or there is nothing to release, 1 when it refused or
failed, and 2 for a wrong call.

A step of its own has these outputs: `released` (`true` or `false`), and after a release `tag`, `url` and
`sha256`.

To see that a repository is ready, run the command once with `--dry-run` in a job that can only read, while
the pin is a pre-release or the crate has changed; otherwise it ends before the build. With a token
that can only read, GitHub does not show a draft release, so there the dry run says "would create" where
the release stops.

If the repository uses `git/main-history`, name the plugin in its option
[`release-plugin`](../../plugins/git/rules/main-history.md#releasing-a-plugin), which lets the release
commit move this one pin.

## 🩹 When It Stops

| Message | What to do |
| --- | --- |
| `gate check failed with the new build` | Fix what the check reports. Nothing is published. |
| `already holds another <file>` | See below. |
| `outside of a [plugins.<key>] table` | Write the plugin as a table `[plugins.<key>]` with `source` on a line below it. |
| `has uncommitted changes` | An earlier step changed the crate or left a file in it. Commit it, or keep the step out of the crate. |
| `holds the submodule`, `a git filter`, `a link to an absolute path` | Keep the file itself in the crate. |
| `holds the path of its build directory` | Take `env!("CARGO_MANIFEST_DIR")` out of the plugin, or keep it to the tests. |
| `exists without its tag` | Somebody deleted the tag. Look at the release on GitHub; release under another version. |
| `made by someone else during the release` | The plugin may be published on another commit. Release under another version. |
| `is a draft` | Publish or delete the draft by hand, then run again. |
| `cannot create the release` | Read the line of `gh` above it. The job needs `contents: write`. GitHub also refuses the job's token when `main` got a change of a workflow file in the meantime; start a new run. |
| `with another sha256 than the build` | The published file is damaged. Look at it, then release under another version. |
| `is published but ...` | Look at the release on GitHub, then start a new run. |
| `does not have the same one` | The tag was made after the checkout. Start a new run, or fetch the tags. |
| `exists without <file> and stands on` | The tag was made for another commit. Release under another version. |
| `the build ... failed` | Read cargo's error. A file it does not find is outside the crate, or ignored by git. |
| `changed the checkout` | Let the build script write to its `OUT_DIR`. |
| `the clone is shallow` | Check out with `fetch-depth: 0`. |
| `does not read GATE_PLUGIN_VERSION` | Report it as the plugin's version, as shown above. |

**The release commit was not pushed.** The plugin is published and nothing pins it, which is harmless.
Start a new run on the current `main`. With the same version and the same crate the command finds its own
file, moves the pin and publishes nothing. Do not re-run the failed job: it stands on the old commit, so
semantic-release releases nothing there, and a push is refused again.

**The tag already holds another file.** This happens when a release failed after the plugin was published
and the crate, or the runner image, changed before the next attempt. The version can no longer be used
for the plugin. Release the product under another version.

semantic-release computes the same version again as long as the product's own tag does not exist, so there
a commit that asks for a larger release is needed. Otherwise a person can delete the plugin's release and
its tag, but only when no commit pins that version. This must print nothing on a full clone:

```bash
git log --all --oneline -S'product@<version>' -- gate.lock
```

In a repository with immutable releases a deleted release's tag cannot be used again, so there only another
version helps.

## ⚠️ What It Does Not Do

- **No pre-releases from a branch.** The workflow that publishes a pre-release of the plugin from a pushed
  tag stays the repository's own; [writing-a-plugin.md](writing-a-plugin.md#6-release) shows one. It
  pins nothing, so it needs no place in the product's release.
- **No tests of the crate.** The command builds the crate and runs `gate check` with it. Run `cargo test` in
  the job that checks each change.
- **No isolation of the build.** The build gets a clean environment, without the job's token and other
  secrets. It still runs in the job that can write, as the same user, so a hostile dependency can read
  the token from the clone's `.git/config` or from the environment of the process that started the
  build, and can write to the runner's files that change later steps. Lock the crate's dependencies and
  review them, and check out with `persist-credentials: false` where your release allows it.
- **No check of what the plugin reports.** The command sees that the crate reads the version, not that it
  hands it to `gate_sdk::plugin!`.
