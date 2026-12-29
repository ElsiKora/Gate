# T-129: `node/peer-versions`: the lockfile meets every peer range

| Field | Value |
| --- | --- |
| Status | in progress: design, waits for the lead's yes |
| Release | next `node` (0.3.2) |
| Writer | a writer session on `task/T-129-node-peer-versions` |
| Reviewer | an independent review session |
| Depends on | `main` at `3d306116` or later |
| Touches | `plugins/node` (the rule, its page, its tests, the README and presets if the lead agrees), `plugins/node/CHANGELOG.md`, `docs/plan.md`, this task file |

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

## Design (proposed, no code yet)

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

### Questions for the lead

1. **Presets**: neither in 0.3.2, as proposed?
2. **Formats**: all five in 0.3.2, as proposed? npm and pnpm alone would be smaller; Yarn is the
   largest part, because its peers must be derived. The page would then have to say that the rule
   reports nothing for Yarn and bun, though their lockfiles do record peers.
3. **Files outside Touches**: `docs/guide/plugins.md` lists each rule of `node` and counts them
   ("all nine rules"), so it needs a row and a new sentence. May this task change it?

## Resume point

2026-12-29T19:30:57+00:00: the design is above, on `task/T-129-node-peer-versions`; no code is written. Next: the lead's
answers to the three questions, then the implementation in this order: `peer_range.rs`, npm, pnpm,
bun, Yarn, the page, the changelog, one lane round.
