# T-156: `nestjs/migrations` keeps installed migrations unchanged

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, not released yet) |
| Release | a later `nestjs` |
| Writer | a writer session on `task/T-156-nestjs-installed-migrations` |
| Reviewer | an independent review session |
| Depends on | nothing |
| Touches | `plugins/nestjs` (`nestjs/migrations`, its page and tests, the path options), `languages/typescript` (`file_loads`), `plugins/nestjs/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

A migration that production has run must not change: the database keeps the old result, and a fresh
install gets another one. The rule checks names, classes and order, not content. So an edit inside an
installed migration passes today, and once `single-baseline` is off nothing guards the baseline.

## The wish

A list `installed` in the rule's options. Each entry names a file, its SHA-256 and the release that
installed it.

- A listed file that is missing, or whose hash differs, is reported.
- With `single-baseline` off, an empty list is reported, so that nobody forgets it.
- A migration that is not in the list is new and may still change.
- The list serves the generated `TypeORM` migrations and a second history as well: migrations of
  configuration values, kept as hand-written files in a folder of their own.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Cover:
   - **What the hash covers.** Settled on 2026-12-30: the hash covers the one file, and an installed
     migration imports no value, so that nothing outside the file can change it. Each value import in a
     listed file is reported; `import type` is allowed. The consumer writes the values into its baseline
     before it lists it. Still open for the design: a value import from a package (`Table` from
     `typeorm` is common in such files), and imports in another form (`require`, a late `import()`, an
     import for its side effects).
   - **The list itself.** One commit can edit a migration and its hash together. Say whether the plugin
     can compare the list with the base commit, so that an entry can be added but not changed or
     removed, and what that needs from the plugin interface. Build it only if it is
     cheap; else name the limit on the page, and the reviewer holds it.
   - **The empty list.** `single-baseline` is off by default, so the new finding reaches every project
     that never set it, also one that has installed nothing yet. Say how such a project states that,
     and what the changelog tells it.
   - **`single-baseline` with a list.** What the two mean together: a baseline cannot both change in
     place and be installed.
   - **The second history.** How the options name its folder, and which present aspects do not apply
     to it.
   - **Order.** Whether a new migration may sort before an installed one. A runner would skip it or
     refuse it.
2. After the lead's yes, implement it. Write fixtures for an unchanged file, a changed one, a missing
   one, an empty list with `single-baseline` on and off, a new migration beside an installed one, a
   duplicate entry, a hash in a wrong form, a value import and a type import in an installed
   migration, and the second history.
3. The finding for a changed file says to restore it and add a new migration. It does not offer the new
   hash as the fix. The page says how to compute a hash, when to add an entry, and that a formatter must
   leave installed files alone.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `nestjs` component.
- No tag is pushed. The lead releases.

## Design (2026-12-30, approved by the lead)

### The option

One new option of `nestjs/migrations`, `installed`: a list, empty by default. No other option.

```json
{
  "installed": [
    {
      "file": "src/migration/typeorm/generated/1700000000001-CreateShelf.ts",
      "sha256": "<64 lower-case hex digits>",
      "release": "v1.0.0"
    }
  ]
}
```

- `file`: relative to the project root, in normal form: a migration, or a file a migration reads.
- `sha256`: of the file's bytes, 64 lower-case hex digits.
- `release`: free text, not empty: the first release that installed the file. The messages name it.

These stop the run as a configuration error, as a wrong path option does today, because the list
cannot be used as written:

| Case | Text after `option ` |
| --- | --- |
| hash in a wrong form | `` `installed[0].sha256` is "<value>", which is not a SHA-256; write its 64 lower-case hex digits `` |
| empty release | `` `installed[0].release` is empty; name the release that installed the file `` |
| file listed twice | `` `installed` lists <file> twice; keep the entry of the release that installed it first `` |
| any entry while `single-baseline` is on | `` `installed` lists migrations while `single-baseline` is on, but an installed migration cannot change in place; turn `single-baseline` off, or empty `installed` until the first release `` |

### The findings

Four new aspects, so that each can have its own level, norm and exceptions. All are errors at the
rule's level.

| Aspect | When | Message | Help |
| --- | --- | --- | --- |
| `installed` | a listed file's bytes have another hash | `Installed migration <file> differs from what <release> installed` | `restore the file as <release> installed it, and make the change in a new migration` |
| `installed` | a listed file is not tracked | `Installed migration <file> is missing; <release> installed it` | `restore the file as <release> installed it` |
| `installed-import` | a listed file loads a module for more than types | `Installed migration <file> imports a value from "<specifier>", so a change outside the file can change it` | `write the value into the migration before you list it, or import only types` |
| `installed-list` | `single-baseline` is off, `generated-folder` holds a migration and none of its migrations is listed | ``No migration of <generated-folder> is listed in `installed`, so an edit of one that production has run passes`` | ``list each migration a release has installed; before the first release, turn on `single-baseline` or record an exception`` |
| `installed-order` | a generated migration that is not listed has no timestamp above the last listed one | ``Migration <file> is not listed in `installed` and does not sort after the installed <last file>`` | ``add it to `installed` if a release has installed it, else generate it again with a later timestamp`` |

- Neither the message nor the help of a changed file shows the hash the file has now. The page says
  how to compute one.
- Location: the file; for `installed-import` the line of the load; for `installed-list` the
  `generated-folder`, as the `baseline` finding for a missing baseline does.
- Keys: `changed:<first 12 digits of the hash the file has now>` and `missing`; the specifier; `none`;
  the class. So a baseline entry survives another wording and another last file, and accepts one change
  of a file, not every later one.
- `installed-import` gives one finding for each module, at its first load, with the target
  `<file>:<specifier>`. An `installed` finding has the target `<file>:installed`: the core matches a
  finding with a target by that alone, so an exception for the file's path never accepts a changed
  file. The other two carry no target, like the rule's present findings, but `installed-list` has the
  target `.` when `generated-folder` is the project root, whose path no exception can name.
- The listed files are checked before the present early return, so a project that deletes all its
  migrations, the barrel and the registry still gets a finding for each listed one.
- A listed file without a syntax tree still has its hash checked; `typescript/parse` reports the rest.

### The open points of the scope

**Value imports.** Every load that is not type-only is reported, from a package too. An upgrade of the
package can change what `Table` creates, and then a fresh install differs from production just as with
a local constant. SQL in `queryRunner.query` needs no import. A project that accepts one records an
exception for its target, `<file>:typeorm`, which covers that module in that file and nothing else. An
option for allowed packages would be a second way to write an exception.

The forms come from `file_loads` of `gate-typescript`, which exists: `import`, an import for its side
effects, `export … from`, `export *`, `import x = require()`, `require("x")` and a late `import("x")`.
`import type`, a clause whose every name is `type`, and `import("x")` types pass.

**The comparison with the base commit: not built.** The interface has what it needs (`git.range`,
`git.read-at`), but it is not cheap:

- The rule would declare `reads-history`. That is fixed for a rule, not for a project, so each
  generated CI job that runs it with a plain `check` and sets no `fetch-depth` would get
  `fetch-depth: 0` (a `check --push` job has it already). An update of the plugin alone would make such
  a workflow stale and its checkout larger.
- All `nestjs` rules of a project run in one call with one cached result. A call that asks for the
  range runs again whenever the range moves, so every `nestjs` rule would lose its cache on each push.
- A range exists only under `--push` and `--rev`. `check --staged` and a plain `check` have none.
- The rule gets its options merged. At the base commit it could read the list only from an options
  file. Options written in `gate.toml`, or in a profile, would need a second reader of the
  configuration inside the plugin.

The page names the limit: one commit can change a migration and its hash together, and the reviewer
holds that. A diff of the list may add entries; one that changes or removes an entry is a change of an
installed migration. With `options-file` the list is a file of its own, which a code-owners rule can
cover.

**The empty list.** A project that has installed nothing yet has two ways to say so, both present
today:

- `single-baseline = true`, when it still changes one baseline in place.
- Otherwise an exception for `nestjs/migrations#installed-list` with `generated-folder` as the target
  and the reason. Gate reports an exception that matches nothing, so the first generated migration in
  `installed` makes the exception due for removal. A second meaning of `installed = []` would have no
  such reminder: nothing would tell the project after its launch.

A project without a generated migration gets no `installed-list` finding.

**`single-baseline` with a list.** The two contradict each other, so the run stops, as in the table
above. This holds for an entry of the second history too: one release installs both.

**The second history.** No option names its folder, because an entry names its file by path. The
`installed` and `installed-import` aspects apply to each listed file, wherever it is. All other
aspects, `installed-order` included, apply only to `generated-folder`: a hand-written history has no
timestamp, barrel or registry the rule knows. Two limits follow, and the page names them: nothing
reminds a project to list the second history, and its order is not checked.

**Order.** A new migration may not sort before an installed one. Production would run it after what it
has run already, a fresh install before that, and a runner that compares the order refuses it. The
same finding shows a forgotten entry in the middle of the list. A forgotten entry at its end cannot be
told from a new migration; the page says to add the entries in the change that makes the release.

### What changes for an existing user

- No present aspect, message, key or option changes.
- A project with `single-baseline` off and at least one generated migration gets one new finding,
  `installed-list`: an error with `nestjs/recommended`, a warning with `nestjs/adoption`, else at the
  rule's level. The changelog says this first, with the three answers: list what is installed, turn on
  `single-baseline`, or record the exception.
- A project with `single-baseline` on sees nothing until it turns it off.

### What stays unseen

The page lists it: an entry changed together with its file; a migration nobody listed at the end of
the history, or in the second one; a load whose specifier is not a plain string; and what a migration
reads when it runs, such as the environment, the clock or the data in the database.

### What the page adds

- How to compute a hash: `shasum -a 256 <file>`, or `sha256sum <file>`, on the committed file.
- When to add an entry: in the change that makes the release, for each migration it installs first.
  Before that, write imported values into the file.
- That a formatter and a lint fix must leave listed files alone (`.prettierignore`, for example), and
  that a repository whose checkouts convert line endings marks the folders `-text` in
  `.gitattributes`, since the hash covers the bytes as they are in the checkout.
- That a listed migration which breaks another aspect gets an exception, not an edit.

### Size

The code is `migrations.rs` and a module beside it, `migrations/installed.rs`. The hash uses
`sha2`, which the workspace pins already and `plugins/repository` uses: one line in the plugin's
`Cargo.toml` and one in `Cargo.lock`. No change of the core, the SDK or the interface.

### Tests

1. A listed, unchanged file passes, beside a new migration that is not listed and may change.
2. A changed file: message and help, neither of which holds the new hash.
3. A missing file, also when no migration, barrel or registry is left.
4. An empty list: reported with `single-baseline` off, silent with it on, silent without a migration.
   A list with only an entry of the second history: reported once.
5. Any entry with `single-baseline` on is a configuration error.
6. A file listed twice, a hash too short, with an upper-case digit or with another character, an empty
   release, a path not in normal form, a file that is not a source file: each a configuration error.
7. Value imports in a listed file, one for each form, from a package and from a local module, with
   their lines and targets; two loads of one module give one finding; a file that is not listed gives
   none.
8. `import type`, `import { type X }` and an `import("x")` type pass.
9. A migration not listed before a listed one is reported; after the last listed one it passes.
    The same timestamp as a listed one gives `timestamp` and `installed-order`, both at the new file.
10. The second history: a listed file outside `generated-folder` is checked for its hash, its presence
    and its imports, and gets no filename, class, barrel, registry or order finding.
11. The present tests leave the new `installed-list` finding out through one helper, or expect it; no
    other expectation in them changes.
12. A listed file of about 2 MB with 32,000 statements: unchanged it passes, with one digit changed it
    is reported.

### The lead's answers (2026-12-30)

The design is approved with one change: `installed-list` is reported when none of the generated
migrations is listed, not only when the whole list is empty. Otherwise one entry of the second history
would silence it. The exception for a project that has installed nothing, the reported package imports,
the configuration error with `single-baseline`, the second history without an option and no comparison
with the base commit are agreed. A test holds a listed file of about 2 MB, and the lead measures the
time and the fuel of the component on the farm before the merge. The release is a patch, `nestjs`
0.3.7.

### The review and the fix round (2026-12-30)

An independent review read `6f168f42` and found one fault that had to be fixed, three that should be and
seven small ones. The lead decided where it left a choice. The sections above hold the result:

- `file_loads` of `gate-typescript` reads `export import x = require()`, and a late import with options
  or a phase. `nestjs/kind-imports` sees these loads too, and so does `static_loads`, with which
  `typescript/barrel-imports` reads the first form.
- `installed-list` looks at every migration file of the folder, whatever its name.
- `installed` findings have a target of their own and a key for each change.
- `installed` takes any tracked file; the import check applies to source files alone.
- A repeated timestamp is reported at the file that is not listed.
- A path option with a backslash is a configuration error in every rule of the plugin.

### The full round and the measurement (2026-12-30)

The full round on the farm ran on `51e0dfc2`: fmt, deny, the release build and the components of
`nestjs` and `typescript` exited 0, and 1,907 tests passed. Clippy refused four comparisons in
`plugins/nestjs/tests/migrations.rs`, and one test there expected an error text without the SDK's prefix
`rule migrations: `. The plugin's code had no fault. The next commit corrects the tests.

The lead measured the built component with the released core, on macOS at a load of 33. A listed
migration of 2.4 MB and 26,008 lines takes 53 to 56 ms and 504 million fuel in the call, against 24 to
25 ms and 192 million when nothing is listed. The default limit is 10^12 fuel. A change of one digit in
the file is reported.

## Results of the final round

On the farm, with git 2.54.0 (2026-12-30):

- the full round at `51e0dfc2`: fmt, `cargo deny`, the release build and the components of `nestjs` and
  `typescript` exit 0; 1,907 tests passed and 1 failed; clippy reported four lines. All five faults were in
  `tests/migrations.rs`;
- at `560e25ea`, which changes only that file and this one: `cargo clippy --locked --workspace --all-targets --
  -D warnings` exits 0, and `cargo test --locked -p gate-plugin-nestjs -p gate-typescript` exits 0 with 521 passed.

With the built component and the released core 0.3.8, a listed migration of 2.4 MB and 26,008 lines takes 53 to 56 ms
and 504 million fuel in the call, against 24 to 25 ms and 192 million with nothing listed; the limit is 10^12. One
changed digit in it is reported, and the restored file passes.

An independent review at `6f168f42` found two forms of import that passed unseen; they and its other points were
taken in at `51e0dfc2`.

## Resume point

2026-12-30: merged by the lead. The release is the next `nestjs`, before the consumers' first production deploy.
