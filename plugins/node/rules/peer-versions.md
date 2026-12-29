# `node/peer-versions`

Every package a lockfile installs has its peers beside it, in the versions it asks for.

## What it checks and why

A package can declare peers: other packages, each in a version range, that it expects beside it. An
install with `legacy-peer-deps` or `--force` passes when a peer is missing or too old, and nothing
says so afterwards. A shared lint configuration then loads plugins that bring no rules, and the
lint step stays green. The rule reads what is locked, so the way the install was run does not
matter: `.npmrc`, install flags, npm's `overrides` and pnpm's `peerDependencyRules` are not read.

The rule judges every tracked lockfile outside `node_modules`, wherever it sits, and in it every
installed package that declares a peer:

- **`#missing`**: a required peer is not locked where the package loads it. A version locked
  elsewhere in the tree does not count.
- **`#version`**: a peer is locked, in a version outside the range. This holds for an optional peer
  too (`peerDependenciesMeta.<name>.optional`). An optional peer that is absent is no finding.
- **`#unread`**: a lockfile whose peers the rule does not read, so that nobody takes its silence for
  a pass. A lockfile of a version it reads is one too when it has no installed packages (npm's
  `packages`, pnpm's `packages` or `snapshots`) and its project has dependencies, as after a bad
  merge.
- **`#stale-ignore`**: a glob of the option `ignore` that matches no lockfile.

| Lockfile | Read | How a peer is found |
| --- | --- | --- |
| `package-lock.json`, `npm-shrinkwrap.json` | `lockfileVersion` 2 and 3 (npm 7 and later) | the nearest `node_modules/<peer>`, from the package's own place up to the root |
| `pnpm-lock.yaml` | `lockfileVersion` 6 and 9 (pnpm 8 and later) | what the lockfile says the package got, for each set of peers it is installed with |
| `package-lock.json` 1, `pnpm-lock.yaml` 5, any other version | no: `#unread` | |
| `yarn.lock`, `bun.lock`, `bun.lockb` | no: `#unread` | |

What is not judged:

- the peers of the repository's own projects (the root and the workspace members, also one that pnpm
  installs as a copy, `injected`): they are what a project asks of its users. A package from a
  directory outside the workspace (`file:<directory>`) is no such project, and pnpm's lockfile lists
  its peers, so they are judged;
- a peer that the package also lists in its own dependencies: npm and pnpm install the dependency;
- the version of a peer that has none, and a peer asked for by a tag, a URL or a git or file
  specifier: only `#missing` applies to them.

A project or a directory can itself be the peer of an installed package. It is judged by the `version`
of its lockfile entry or, when the entry has none, of the tracked `package.json` in its directory.
Without either, its version is not judged.

Ranges are read as npm reads them, for both lockfiles: comparators, `^`, `~`, partial versions, `x`,
`*`, hyphen ranges and `||`. A prerelease is in a range only when a comparator beside it has a
prerelease of the same `x.y.z`: `^2.0.0-rc.15` takes `2.0.0-rc.16` and `2.1.0`, but not
`2.1.0-rc.1`, and `^18 || ^19` does not take `19.0.0-rc.1`. A bare `*` takes everything. pnpm is
more lenient with prereleases, so this rule can report one that `pnpm install` accepts.
`workspace:<range>` and `npm:<name>@<range>` are read as their range.

A file that is not JSON or not YAML stops the run with an error that names it.

Scope: repository. Language: none. Reads history: no. Aspects: `missing`, `version`, `unread`,
`stale-ignore`. No preset turns the rule on.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `ignore` | list of globs | `[]` | Lockfiles the rule leaves out, such as a test's fixtures, relative to the repository root; `*` does not cross `/`. |

`kind` is required in `[plugins.node] options`, but this rule's checks do not depend on it.

```toml
[plugins.node.options]
kind = "monorepo-root"

[rules]
"node/peer-versions" = { level = "error", options = { ignore = ["tests/fixtures/**"] } }
```

## Example finding

`package-lock.json`:

```json
{
  "lockfileVersion": 3,
  "packages": {
    "node_modules/@example/eslint-config": {
      "version": "2.0.0",
      "peerDependencies": {
        "eslint-plugin-first": "^5.8.3",
        "eslint-plugin-second": "^2.0.0-rc.15"
      }
    },
    "node_modules/eslint-plugin-first": {
      "version": "1.53.1"
    }
  }
}
```

```text
error node/peer-versions#version package-lock.json:7
  package-lock.json locks eslint-plugin-first 1.53.1, but its peer range in @example/eslint-config 2.0.0 is "^5.8.3"
  help: install eslint-plugin-first in "^5.8.3", or a version of @example/eslint-config that accepts eslint-plugin-first 1.53.1, and commit the lockfile
```

```text
error node/peer-versions#missing package-lock.json:8
  package-lock.json locks @example/eslint-config 2.0.0 without its peer eslint-plugin-second, which it asks for in "^2.0.0-rc.15"
  help: install eslint-plugin-second in "^2.0.0-rc.15" beside @example/eslint-config and commit the lockfile; legacy-peer-deps and --force hide a missing peer, they do not install it
```

The same package version with the same peer version is one finding, however many places of the tree
repeat it. The finding's target is `<lockfile>:<package>><peer>`, without versions:
`package-lock.json:@example/eslint-config>eslint-plugin-first`. An `#unread` finding's target is
`<lockfile>:<file name>`, and a `#stale-ignore` finding's is `<configuration file>:<glob>`.

## How to fix it

Install the peer in the range the package asks for, or a version of the package that accepts the
peer you have, and commit the lockfile. Remove `legacy-peer-deps` from `.npmrc`, so that the next
install fails instead of passing in silence.

A mismatch you have tested and accept is an exception with its reason, in `gate.exceptions.toml`:

```toml
[[exception]]
rule = "node/peer-versions"
target = "package-lock.json:@example/eslint-config>eslint-plugin-first"
reason = "<why the two work together, and what would end this>"
```

For `#unread`, install with a package manager version the table lists as read, or name the file in
`ignore`. When the finding says that the lockfile has nothing under a section, install again and commit
the whole lockfile.
