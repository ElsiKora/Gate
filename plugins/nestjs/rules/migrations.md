# `nestjs/migrations`

The generated `TypeORM` migrations are fresh-only classes named by timestamp, and the generated barrel
and the registry constant register them in timestamp order. A migration that a release has installed
stays as it was installed.

## What it checks and why

A migration that can be rolled back invites a schema nobody tested, and a migration list out of order
runs changes against a schema they were not written for. The rule keeps the generated migrations
forward-only and makes their order the order of their timestamps everywhere they are listed.

A migration that production has run must not change either: the database keeps the old result, and a
fresh install gets another one. The option [`installed`](#installed-migrations) lists those files with
their hashes.

A migration is a tracked `.ts` file directly in `generated-folder`, other than `barrel` and
`index.ts`; the walk skips none of `[languages.typescript] skip-folders`. When the tree has no
migration, no `registry` and no `barrel`, the rule reports only listed files that are missing or
changed, or that import a value.

- `filename`: the file is named `<timestamp>-<SemanticName>.ts`, where the timestamp has exactly
  `timestamp-digits` digits and the semantic name starts with an ASCII capital letter followed by
  ASCII letters and digits. The expected class is `<SemanticName><timestamp>`.
- `timestamp`: no two migrations share a timestamp; the later file is reported, or the one that is not
  in `installed` when the other is, and both stay in the order.
- `class`: the file exports its expected class at the top level as a plain class (no `extends`,
  `implements`, `abstract` or `declare`, so nothing can supply a downgrade), with no member keyed
  `down` and with an instance property `name: string = "<class>"`. A file without that class is
  reported once, at the file.
- `baseline` (with `single-baseline` only): exactly one generated migration, the baseline, exists.
  Every later migration is reported at its file; no migration at all is reported at
  `generated-folder`.
- `installed`: each file of `installed` is tracked and has the listed hash.
- `installed-import`: a JavaScript or TypeScript file of `installed` loads no value from another
  module, a package included: by `import`, an import for its side effects, `export … from`,
  `export *`, `import x = require("x")`, `require("x")` or `import("x")`, with options or a phase
  too. A type-only import passes. Each module is reported once, at its first load.
- `installed-list` (without `single-baseline`): when `generated-folder` holds a migration, whatever
  its name, at least one of its migrations is listed in `installed`. Reported at `generated-folder`.
- `installed-order`: every migration of `generated-folder` that is not listed has a timestamp above the
  last listed one. Production would run an earlier one after what it has run already, a fresh install
  before that. A file whose name has no timestamp is left out.
- `barrel`: `barrel` equals, byte for byte, one line `export { <Class> } from "./<file stem>";` per
  migration in timestamp order. A missing barrel is reported.
- `registry`: `registry` imports every migration, by value, from `registry-import`, and declares
  `registry-constant` as an array literal listing them in timestamp order. A missing registry is
  reported.

A migration or registry without a syntax tree is skipped; `typescript/parse` reports it. A listed one
still has its hash checked.

Scope: project. Language: `typescript`. Reads history: no. Aspects: `barrel`, `baseline`, `class`,
`filename`, `installed`, `installed-import`, `installed-list`, `installed-order`, `registry`,
`timestamp`. The target of an `installed` finding is `<file>:installed`, that of an `installed-import`
finding `<file>:<specifier>`, and that of an `installed-list` finding is `.` when `generated-folder` is
the project root. The other findings carry no target, so an exception names their path.

## Options

Path options are relative to the project root and in normal form (`src/book`, not `./src/book/`); any
other form is an options error that shows the normal form. A folder that holds no file passes.

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `generated-folder` | string | `"src/migration/typeorm/generated"` | The folder of the generated migrations. |
| `barrel` | string | `"src/migration/typeorm/generated/index.ts"` | The barrel that re-exports every migration. |
| `registry` | string | `"src/migration/typeorm/migrations.ts"` | The module that lists the migrations. |
| `registry-constant` | string | `"TYPEORM_MIGRATIONS_CONSTANT"` | The registry's array of migrations. |
| `registry-import` | string | `"./generated"` | The specifier the registry imports the migrations from. |
| `timestamp-digits` | integer, at least 1 | `13` | The digits of a migration timestamp. |
| `single-baseline` | boolean | `false` | Keep exactly one generated migration, changed in place, as before a first release. |
| `installed` | list | `[]` | The files a release has installed, of every history: see below. |

```toml
[rules]
"nestjs/migrations" = { level = "error", options = { single-baseline = true } }
```

## Installed migrations

Each entry of `installed` has three keys, all required:

| Key | Meaning |
| --- | --- |
| `file` | The migration, or a file a migration reads, such as an `.sql` file, relative to the project root. |
| `sha256` | The SHA-256 of the file, 64 lower-case hex digits. |
| `release` | The first release that installed it, as free text; the findings name it. |

The list is easier to review in a file of its own, which `options-file` names:

```json
{
  "installed": [
    {
      "file": "src/migration/typeorm/generated/1700000000001-CreateShelf.ts",
      "sha256": "26ba170402501925cd99f36434d81610a7168af355b7227f79f5b4d722a58751",
      "release": "v1.0.0"
    }
  ]
}
```

A hash in another form, an empty release, a file listed twice, and any entry while `single-baseline`
is on are options errors.

### When to add an entry

- Add the entries in the change that makes the release, one for each migration the release installs
  first. List the files of every history it installs, the hand-written ones too, such as migrations of
  configuration values. An entry names its file by path, so another history needs no option.
- At the first release, turn `single-baseline` off and write the first entries in one commit: neither
  works without the other.
- Before you list a file, write the values it imports into it. The hash covers that one file, so an
  imported constant, or a new version of a package, would change the migration unseen.
- When a migration reads a file, such as an `.sql` file, list that file beside it. Its import of
  `node:fs` is reported all the same and needs an exception; the text inside the migration needs
  neither.
- Compute the hash of the file as you commit it, with `shasum -a 256 <file>` or `sha256sum <file>`.

After that the file does not change. Exclude the listed files from formatters and from lint fixes (in
`.prettierignore`, for example). When checkouts convert line endings, give the folders the attribute
`-text` in `.gitattributes`: Gate reads a file from the checkout, the index or a commit, and the hash
must hold for each.

### Before the first release

A project that has installed nothing yet turns on `single-baseline` when it changes one baseline in
place. When it already adds migrations, it records an exception, which Gate reports as unused as soon
as a generated migration is listed:

```toml
# gate.exceptions.toml
[[exception]]
rule = "nestjs/migrations#installed-list"
target = "src/migration/typeorm/generated"
reason = "no release has installed a migration yet"
```

The target is `generated-folder`, or `.` when that is the project root.

### What the rule does not see

- A commit that changes a migration and its entry together passes. The review holds this: a diff of
  the list may add entries, and one that changes or removes an entry changes an installed migration.
- A migration that a release installed and nobody listed, when it is the last one: it looks like a new
  one.
- A hand-written history of which nothing is listed, and the order within it. Of the aspects above,
  only `installed` and `installed-import` apply to it.
- A load whose specifier is not a plain string, and a load through another function than `require`,
  such as `module.require("x")` or `load("x")` after `let load = require`.
- What a migration reads when it runs: a file that is not listed, the environment, the clock, the data
  in the database.

## Example finding

```text
error nestjs/migrations#registry src/migration/typeorm/migrations.ts:10
  TYPEORM_MIGRATIONS_CONSTANT does not match the timestamp-ordered generated migrations
```

## How to fix it

Regenerate the migration with the migration tool instead of editing its name or class by hand, then
regenerate the barrel and list the class in the registry in timestamp order. Remove any `down` member,
base class or interface. With `single-baseline`, fold the change into the baseline migration instead
of adding a new one.

- `installed`: restore the file as the release installed it (`git show <tag>:./<file>`, run in the
  project's folder), and make the change in a new migration. A new hash in the list is not a fix:
  production does not run the file again. An exception or a baseline entry is none either.
- `installed-import`: write the value into the file before you list it. When a listed migration has to
  keep an import, such as `Table` from `typeorm`, record an exception for its target,
  `<file>:typeorm`; it covers that module in that file only.
- `installed-order`: add the migration to `installed` when a release has installed it, else generate it
  again with a later timestamp.
- A listed migration that breaks another aspect gets an exception, not an edit. Name the aspect in it,
  `nestjs/migrations#class` for example: one for `nestjs/migrations` alone accepts every finding at the
  file's path.
