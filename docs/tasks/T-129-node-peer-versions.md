# T-129: `node/peer-versions`: the lockfile meets every peer range

| Field | Value |
| --- | --- |
| Status | planned |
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

## Resume point

2026-12-29: planned by the lead. Next: the writer writes the design and messages the lead.
