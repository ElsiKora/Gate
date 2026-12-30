# Releasing a Product's Plugin

A repository can keep a Gate plugin of its own: a crate next to the code it checks, pinned in the
repository's `gate.toml`. This guide releases such a plugin together with the product, with the command
`gate-release-plugin`. How to write the plugin is in [writing-a-plugin.md](writing-a-plugin.md).

## 🧭 What It Does

The product's release job runs the command when the new version is known and the release commit is not
made yet. The command:

1. stops with nothing to do when the crate is the one the pinned version was built from, and that
   version is no pre-release;
2. builds the crate with the product's version, in the crate's own toolchain;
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

- **The crate is a Cargo workspace of its own**, with its own `Cargo.lock` and `rust-toolchain.toml`,
  and has no path dependency outside its directory. Bring it into this shape before you adopt the
  command. The command compares the crate's directory with the one at the pinned version's tag, so it
  does not see a change in a file outside. It refuses such a crate when it builds one, but a pinned
  version that was released in another way can still be taken for unchanged.
- **The crate reports the version of the release.** The command passes it to the build as
  `GATE_PLUGIN_VERSION`, and refuses a build that does not hold it:

  ```rust
  /// The version of the release, else the crate's own for a local build.
  const VERSION: &str = match option_env!("GATE_PLUGIN_VERSION") {
      Some(version) => version,
      None => env!("CARGO_PKG_VERSION"),
  };
  ```

  Pass `version: VERSION` to `gate_sdk::plugin!`.
- **The root `gate.toml` names the plugin in one `source` line**, and that source is the repository the
  job runs in.
- **The plugin has a pin already.** The command moves a pin and does not make the first one. Publish the
  first build as a pre-release, as [writing-a-plugin.md](writing-a-plugin.md#6-release) describes, and pin it.
- **The release job** runs on `ubuntu-24.04`, checks out with `fetch-depth: 0`, and has
  `contents: write`. The runner image has every tool the command needs: `git`, `gh`, `jq`, `rustup`,
  `cargo` and `sha256sum`. The only secret it uses is the job's own `GITHUB_TOKEN`.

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
    git add CHANGELOG.md gate.toml gate.lock
    git commit --message "chore(release): $VERSION"
    git push
```

`VERSION` is the product's new version, which the job sets before. When there was nothing to release, both
pin files are unchanged and the commit holds the rest alone.

## ⚙️ Options

| Option | Default | Meaning |
| --- | --- | --- |
| `--plugin <name>` | required | The plugin's name, as in its `source`. |
| `--crate <directory>` | required | The crate's directory, from the repository root. |
| `--version <version>` | required | The product's version. With a pre-release part, the plugin becomes a GitHub pre-release. |
| `--skip-rule <rule>` | none | Leaves a rule, or `<plugin>/*`, out of the `gate check`. Repeatable. For rules that judge the history of `main`, such as `git/main-history`: the release commit does not exist yet. |
| `--dry-run` | off | Builds, pins and checks, prints what it would publish and the change of both files, and puts them back. `contents: read` is enough. |

The exit code is 0 when the plugin is released or there is nothing to release, 1 when it refused or
failed, and 2 for a wrong call.

A step of its own has these outputs: `released` (`true` or `false`), and after a release `tag`, `url` and
`sha256`.

To see that a repository is ready, run the command once with `--dry-run` in a job that can only read.

If the repository uses `git/main-history`, name the plugin in its option
[`release-plugin`](../../plugins/git/rules/main-history.md#releasing-a-plugin), which lets the release
commit move this one pin.

## 🩹 When It Stops

| Message | What to do |
| --- | --- |
| `gate check failed with the new build` | Fix what the check reports. Nothing is published. |
| `already holds another <file>` | See below. |
| `is a draft` | Publish or delete the draft by hand, then run again. |
| `is published but ...` | Look at the release on GitHub, then run again. |
| `the clone is shallow` | Check out with `fetch-depth: 0`. |
| `the build does not hold the version` | Report `GATE_PLUGIN_VERSION` as the plugin's version. |

**The release commit was not pushed.** The plugin is published and nothing pins it, which is harmless.
Run the release again: with the same version and the same crate the command finds its own file, moves the
pin and publishes nothing.

**The tag already holds another file.** This happens when a release failed after the plugin was published
and the crate, or the runner image, changed before the next attempt. The version can no longer be used
for the plugin. Release the product under another version.

semantic-release computes the same version again as long as the product's own tag does not exist, so there
a commit that asks for a larger release is needed. Otherwise a person can delete the plugin's release and
its tag, but only when no commit pins that version. This must print nothing on a full clone:

```bash
git log --all --oneline -S'product@<version>' -- gate.lock
```

## ⚠️ What It Does Not Do

- **No pre-releases from a branch.** The workflow that publishes a pre-release of the plugin from a pushed
  tag stays the repository's own; [writing-a-plugin.md](writing-a-plugin.md#6-release) shows one. It
  pins nothing, so it needs no place in the product's release.
- **No isolation of the build.** The build gets a clean environment, without the job's token and other
  secrets. It still runs in the job that can write, as the same user. Check out with
  `persist-credentials: false` where your release allows it, so that the token does not stand in the
  clone's git configuration either.
