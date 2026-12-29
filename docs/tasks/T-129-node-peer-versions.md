# T-129: `node/peer-versions`: the lockfile meets every peer range

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-29, not released yet) |
| Release | next `node` (0.3.2) |
| Writer | a writer session on `task/T-129-node-peer-versions` |
| Reviewer | an independent review session |
| Depends on | `main` at `3d306116` or later |
| Touches | `plugins/node` (the rule, its page, its tests, the README and presets if the lead agrees), `plugins/node/CHANGELOG.md`, `docs/guide/plugins.md` (the lead's yes, below), `docs/plan.md`, this task file |

## Goal

A package can declare peers: other packages, in a version range, that it expects beside it. An
install with `legacy-peer-deps` (or `--force`) passes when a peer is missing or too old, and nothing
fails afterwards. A shared lint configuration then loads plugins that bring no rules, and says
nothing. A consumer met exactly this: the configuration asked for one plugin at `^5.8.3` and the lock
held 1.53.1, and for another at `^2.0.0-rc.15` and the lock held 1.0.5.

The rule judges the tracked lockfile, whatever `.npmrc` or the install flags say:

- every locked package's required peer is locked in a version that meets its range;
- an optional peer (`peerDependenciesMeta.<name>.optional = true`) that is locked meets its range;
- an optional peer that is missing is not a finding. Whether a preset needs it is the
  configuration package's knowledge, not the lockfile's.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. It covers:
   - **Lockfiles.** The ones the `node` plugin already knows (`node/package-manager`). For each,
     say where it records a package's `peerDependencies` and `peerDependenciesMeta`, and how a peer
     is resolved from the package's place in the tree. For npm, that is the nearest
     `node_modules/<name>` going up. Use synthetic lockfiles written for the tests. A lockfile
     format that records no peers: say so on the page, and report nothing for it.
   - **Ranges.** Peer ranges are semver ranges with prereleases (`^2.0.0-rc.15`), `||`,
     hyphen ranges, `x` and `*`, and `workspace:` and `npm:` aliases. Match npm's semantics for
     prereleases. Name the crate, if one is used, and check it against `deny.toml`.
   - **Aspects and targets.** At least `missing` (a required peer that is not locked) and
     `version` (a locked peer outside its range), at the lockfile path with the package and
     peer named. Write the finding messages.
   - **Presets.** Whether the rule is in `node/recommended`. Adding it to a preset changes findings
     for every consumer, so the lead decides.
2. After the lead's yes, implement it, with fixtures that pass and fail for each aspect and each
   lockfile format, a prerelease range, and an optional peer both missing and present.
3. Write the rule page. Add an `## Unreleased` section to `plugins/node/CHANGELOG.md`.
4. No change to the core, to the plugin interface, or to any other rule of `node`.

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny, the release build and the
  `node` component. Run tests with `-j 4` and `-- --test-threads=4`.
- Each exit code is read from cargo's own status.
- The agreed design, the tests and the round's exit codes are in this file.
- No tag is pushed. The lead releases.

## Decisions of the lead on the design (2026-12-29)

1. **Presets**: neither in 0.3.2.
2. **Formats**: npm (`lockfileVersion` 2 and 3) and pnpm (6.0 and 9.0) only. A lockfile whose peers the
   rule does not read (npm 1, any `yarn.lock`, `bun.lock`, `bun.lockb`, pnpm 5.x, an unknown
   version) is one finding of a third aspect, `unread`, not an error and not silence. Text that is
   not JSON or YAML stays an error. The Yarn and bun parts of the design below are kept for a later task.
3. **`docs/guide/plugins.md`** may change.
4. **`ignore`**, a list of globs, empty by default, leaves lockfiles out (test fixtures): the plugin had
   no such option. A glob that matches no lockfile is reported; the aspect is `stale-ignore`.
5. `yaml.rs` gets a function for the last document; `parse` is unchanged.

Where the design below says otherwise, these decisions hold.

## Design (as approved, before the decisions above)

The format facts below were read from lockfiles written for this design by npm 11.20.0, pnpm
12.14.0, Yarn 3 and Yarn 4, and bun 1.4.4, from public packages and small synthetic ones, and from
npm's own source (`arborist`, `node-semver`). pnpm's 6.0 form was read from an existing lockfile.

### What is judged

- Scope: repository. Every tracked lockfile named below, outside `node_modules`, wherever it sits.
  Where a lockfile may sit is `node/package-manager`'s question.
- Every installed package in it that declares a peer. **Not** the repository's own projects (the
  root and the workspace members): their peers are what they ask of their consumers, and pnpm does
  not record them. A project as a *provider* of a peer counts, through its link.
- A name the package also has in its own `dependencies` or `optionalDependencies` is not judged as a
  peer: npm gives the dependency precedence, and pnpm leaves such a peer out of the lockfile.
- `.npmrc`, install flags, npm `overrides` and pnpm `peerDependencyRules` are not read. A pnpm
  `overrides` entry that names the peer (`a>b`) is judged as rewritten, because pnpm records the
  rewritten range in the lockfile. A mismatch a repository accepts is a Gate exception, with its reason.
- No options. Aspects `missing` and `version`.

### Lockfiles

| File | Where the peers are | How a peer is found |
| --- | --- | --- |
| `package-lock.json`, `npm-shrinkwrap.json`, `lockfileVersion` 2 and 3 | `packages.<place>.peerDependencies` and `.peerDependenciesMeta` | `<place>/node_modules/<peer>`, then the same in each directory above, to the root; a `link` entry is followed to `resolved` |
| `pnpm-lock.yaml` 9.0 | `packages.<name>@<version>` | the `snapshots` entry of each peer variant: `dependencies` or `optionalDependencies`; absent there is not locked |
| `pnpm-lock.yaml` 6.0 | `packages./<name>@<version>(<peers>)` | the same entry's `dependencies` or `optionalDependencies` |
| `yarn.lock` of Yarn 2 and later (it has `__metadata`) | `peerDependencies` and `peerDependenciesMeta` of the entry | not recorded, so derived as Yarn does: the package that depends on it provides the peer from its own dependencies, or is it, or passes the question to its own dependents when it declares the same peer; walked from each workspace |
| `bun.lock` 0 to 2 | the entry's third item: `peerDependencies` and the list `optionalPeers` | keys are places (`parent/child`): the nearest one going up |

- **Version of the peer found.** npm and Yarn: `version`. pnpm: the entry's own `version` (tarball,
  git), else the one in its reference, without the `(...)` suffix, also through an alias
  (`react-dom@17.0.2`). bun: the end of the entry's first item. A `link:` or workspace target:
  `version` in its tracked `package.json`. When none of these gives a version, the peer is locked
  and its version is not judged; the page says so.
- **Two documents.** pnpm 11 and later may write two YAML documents to `pnpm-lock.yaml`, the first
  for the package manager itself. `yaml::parse` returns the first, which would judge the wrong
  one in silence. The rule reads the last, through a new function in `yaml.rs`; `parse` is unchanged.
- **Yarn `resolutions`** change an entry's key and not the dependants' ranges. A range with no entry
  of its own resolves to the only locked version of that name; with several, the version is not judged.
- **No peers recorded, so nothing reported**, and the page says so: npm `lockfileVersion` 1, Yarn 1's
  `yarn.lock`, and `bun.lockb` (binary).
- **A version this rule does not know** (pnpm 5.x, any later format) is an error that names the file,
  the version and the ones it reads. Reporting nothing would be the silence this rule exists to end.

### Ranges

A new module, `peer_range.rs`, with no new dependency. The rule's yes must be npm's yes:

- The grammar and the loose reading npm uses for peers (`semver.satisfies(version, range, true)`):
  comparators, partial versions, `x`, `X`, `*`, `^`, `~`, `~>`, hyphen ranges, `||`, a leading `v` or
  `=`, spaces after an operator, build parts ignored.
- Prereleases as npm: a prerelease is in a range only when a comparator of the same alternative has
  a prerelease of the same `x.y.z`. `^2.0.0-rc.15` admits `2.0.0-rc.16` and `2.1.0`, not `2.1.0-rc.1`;
  `^18 || ^19` does not admit `19.0.0-rc.1`; a whole range of `*` (or empty) admits everything.
  The same reading applies to every lockfile, though other managers may be more lenient.
- `workspace:<range>` is its range; `workspace:*`, `workspace:^` and `workspace:~` admit everything.
  `npm:<name>@<range>` is its range, as npm judges an alias.
- A tag, a URL, a git or file specifier is not a range: only `missing` is judged.

Not `semver.rs`: it drops prereleases on purpose, and `node/node-version` depends on that. Not the
`semver` crate: it implements Cargo's ranges (no `||`, no hyphen). Crates that port `node-semver`
bring an error-reporting and a parser crate for about 250 lines of grammar. The module is
checked outside this repository against npm's own `node-semver`, over a generated grid of ranges and
versions; the count of pairs and of differences goes in this file. The repository keeps a table test.

### Findings

One finding per package version, peer and version found, at the first place it occurs, however many
places or variants repeat it. The location is the lockfile, at the line that declares the peer range.
The key is `<package>><peer>`, without versions, and the target `<lockfile>:<package>><peer>`, so an
exception or a baseline entry survives an upgrade that does not fix it.

```text
error node/peer-versions#version package-lock.json:41
  package-lock.json locks eslint-plugin-example 1.53.1, outside "^5.8.3", the range its peer @example/eslint-config 2.0.0 asks for
  help: install eslint-plugin-example in "^5.8.3", or a version of @example/eslint-config that accepts 1.53.1, and commit the lockfile

error node/peer-versions#missing package-lock.json:42
  package-lock.json locks @example/eslint-config 2.0.0 without its required peer eslint-plugin-other "^2.0.0-rc.15"
  help: install eslint-plugin-other in "^2.0.0-rc.15" beside it and commit the lockfile; legacy-peer-deps and --force hide a missing peer, they do not supply it
```

`missing` means that no version is locked where the package can load it; one locked elsewhere in the
tree does not count. An optional peer gives `version` when it is found and wrong, and nothing when
it is absent.

### Presets

Proposed: in neither preset in 0.3.2. A preset change reports new findings in every consumer that
extends it, and a patch release should not. The page and the guide say how to turn it on; the next
minor can add it to both.

### Tests

`tests/node/peer_versions.rs`, with synthetic inline lockfiles:

- for each format (npm 2 and 3, pnpm 6.0 and 9.0, Yarn, bun): a clean tree, `missing`, `version`, an
  optional peer absent, and an optional peer present and wrong;
- npm: the nearest place wins over the root, a link, an alias, a peer that is also a dependency,
  `legacy-peer-deps=true` in `.npmrc` changes nothing; pnpm: two variants of one package, a `link:`
  peer, two documents; Yarn: a peer passed up, `resolutions`; bun: a nested place;
- the formats without peers report nothing; an unknown version and broken text are errors;
- `peer_range.rs`: the table of ranges, prereleases included.

The fuel and time of the component on a synthetic lockfile of about 1.5 MB are measured and recorded.

## What was measured

- **Ranges.** `peer_range.rs` was compared, outside this repository, with npm 11.20.0's own code:
  `npm-package-arg` says whether a specifier is a range, `node-semver` in loose mode whether a version
  is in it. Four runs over 36,985 ranges (generated, and every peer range of the npm lockfiles on
  the machine) and 408 versions, 15,089,880 pairs: 11 ranges differ, all generated, all of two spellings
  (`==` apart from its version, and `>=v0.0.0` beside another alternative or comparator). They are left so.
- **How common a finding is.** A rough script with npm's rules over the 147 `package-lock.json` files
  of the machine, copies of one project included: 86 have no finding, 61 at least one. This is why
  no preset turns the rule on.
- **Fuel and time.** The release component of `004e782d` in the released core 0.3.7, only this rule on,
  one run each on a loaded machine (load average about 22), so the times are rough. The lockfiles are
  generated, each with 1,334 packages that declare peers:

  | Lockfile | Size | Fuel | Time of the call |
  | --- | --- | --- | --- |
  | `package-lock.json` | 1,578,442 bytes | 417,331,632 | 54 ms |
  | `pnpm-lock.yaml` | 1,642,146 bytes | 954,014,021 | 118 ms |

  The larger one is 0.1 % of the default limit (10^12). Real trees with one to four lockfiles took 58 to
  248 million. On two of them the nine rules of `node/recommended` together took 121 and 16 million,
  where this rule took 248 and 199: it reads whole lockfiles, which none of the nine does.
- **Real lockfiles.** On the consumers' trees (19 lockfiles, 3,307 peer edges) the rule reports what a
  separate script with npm's own `semver` reports, with no difference either way.

## Review and the fix round

The independent review of `92d6231a` found nothing that must be fixed, one thing that should be and six
nits. All seven are fixed in this one round:

- **pnpm directories.** pnpm writes no version for an injected project or a `file:<directory>` package.
  Such a peer is now judged by the `package.json` in its directory. An injected project (its directory
  is one of `importers`) is a project, so its own peers are not judged; a directory outside the
  workspace is a package.
- **A lockfile without its packages** is `unread` when its project has dependencies.
- **Two range spellings** now read as npm does: a range of blanks only admits no prerelease, and an
  operator at the end of a word joins the version after it (`>=1.0.0,< 2.0.0`, which is no range).
- The line of `stale-ignore`, the error for a repeated glob, and tests for a package nested in a workspace
  member and for pnpm 6 aliases, tarballs and links.

## Round

The whole round on `004e782d` exits 0 in every step: `cargo fmt --all --check`,
`cargo clippy --locked --workspace --all-targets --keep-going -- -D warnings`,
`cargo test --locked -p gate --no-fail-fast -- --test-threads=8`,
`cargo test --locked --workspace --exclude gate --no-fail-fast -- --test-threads=4`,
`cargo deny --locked check`, `cargo build --release --locked` and
`scripts/build-component.sh gate-plugin-node wasm32-wasip2`. 1,801 tests passed, 0 failed, 7 ignored.
The reviewer confirmed the fix round. After it only this file and the text of one test changed: the
set of peers in its pnpm 6 lockfile, which the rule drops.

## Results of the final round

On `004e782d`, on the farm with git 2.54.0: fmt 0, clippy 0, `cargo deny` 0, the release build 0, the
`node` component 0, `cargo test --locked -p gate` 0 and `cargo test --locked --workspace --exclude gate`
0; 1,801 passed, 0 failed, 7 ignored. The reviewer confirmed the fix round.

On `0c22a430`, which changes one test's text and this file: clippy 0 and the plugin's tests 0.

## Resume point

2026-12-29: merged by the lead. The release is `node` 0.3.2.
