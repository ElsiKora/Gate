# T-136: `typescript/tsconfig-parts`: a type check split into parts covers each file once

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, not released yet) |
| Release | a later `typescript` |
| Writer | a writer session on `task/T-136-typescript-tsconfig-parts` |
| Reviewer | an independent review session |
| Depends on | T-134 merged (both touch `plugins/typescript`) |
| Touches | `plugins/typescript` (a new rule, its page and tests, the README), `plugins/typescript/CHANGELOG.md`, `crates/gate/tests/plugins.rs` (the page's example end to end), `docs/guide/plugins.md`, `Cargo.lock`, `docs/plan.md`, this task file |

## Goal

A large TypeScript project can be type-checked in parts: one tsconfig per part, each run in its
own process so that none runs out of memory. If a file is in no part, it is never checked. If it is
in two parts, it is checked twice. A consumer's script checks the split before running the parts.
This rule replaces the checking half of that script. Running the parts stays a step that Gate
calls, because a rule cannot run a tool.

The consumer's shape, which the rule generalises:

- **Project.** One tsconfig names the whole: its file list, as TypeScript reads `include`,
  `exclude`, `files` and `extends`.
- **Parts.** The parts are every `*.json` in one folder.
  - Each part holds only the keys `extends`, `include` and `exclude`, and it extends the project.
- **Coverage.** Every file of the project lies in exactly one part, except the files below a shared
  path, such as `src/`, which lie in every part.
  - No part holds a file that the project lacks.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Cover:
   - **Options.** The project's tsconfig, the parts' folder, the shared paths and the allowed keys,
     each with its default.
   - **File lists.** How the rule computes a file list from tracked files:
     - TypeScript's include and exclude glob semantics (`**`, `*`, `?`, directory entries, the
       default extensions, the default excludes);
     - an `extends` chain, and its path resolution;
     - `files`;
     - JSON with comments and trailing commas.
     Name what it does not support and what it reports for that. Compare with TypeScript's own
     documented behaviour; synthetic fixtures only.
   - **Aspects.** For example `part-keys`, `part-extends`, `uncovered`, `covered-twice`,
     `outside-project` and `shared-missing`. Give each one's target and message.
   - **Tests.** Which tests show that the rule's file list equals `tsc --listFilesOnly` on the
     fixtures. The comparison runs outside this repository; the task file names its command.
2. After the lead's yes, implement it. Write pass and fail fixtures for each aspect.
3. Write the rule page, add the rule to the README, and add an `## Unreleased` entry to the
   changelog. The rule goes in no preset.

## Design (approved by the lead)

### Options

```toml
[rules."typescript/tsconfig-parts"]
level = "error"
options = { project = "test/tsconfig.json", parts = "test/tsconfig", shared = ["src"] }
```

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `project` | path | `"tsconfig.json"` | The tsconfig that names the whole, relative to the Gate project's root. |
| `parts` | folder path | none, required | The folder whose own `*.json` files are the parts, not those of its subfolders. |
| `shared` | list of folder paths | `[]` | A project file below one of these is in every part, instead of in exactly one. |
| `allowed-keys` | list of names | `["include", "exclude"]` | The top-level keys a part may hold beside `extends`, which it always holds. |

Configuration errors: `parts` missing; a path that is empty, absolute, starts with `./`, ends with `/` or
holds `..`; an entry listed twice; `extends` in `allowed-keys`; `project` in the folder `parts`, because
the whole would then be one of its own parts.

One rule entry checks one split. A list of splits is not offered, because no consumer has two.

### Aspects

| Aspect | Location | Target | Message |
| --- | --- | --- | --- |
| `config` | the tsconfig, or the one that extends it when it lies outside the Gate project; for a missing one or an empty folder, the options file or `gate.toml` | the tsconfig, or the option's path | `<path> ...`, the reason; see the list below |
| `part-keys` | the part | `<part>:<key>` | `<part> holds the key compilerOptions; a part holds only extends, include and exclude` |
| `part-extends` | the part | the part | `<part> extends "../base.json", not the project test/tsconfig.json`, or `<part> extends nothing; a part extends the project test/tsconfig.json` |
| `uncovered` | the file | the file | `<file> is in test/tsconfig.json and in no part of test/tsconfig, so no part checks it` |
| `covered-twice` | the file | the file | `<file> is in 2 parts of test/tsconfig: rest.json, unit.json` |
| `outside-project` | the part | the part | `<part> holds 7 files that test/tsconfig.json does not: <first five> and 2 more` |
| `shared-missing` | the part | `<part>:<shared>` | `<part> lacks 7 files of test/tsconfig.json below src: <first five> and 2 more` |

- `uncovered` and `covered-twice` are about a file, so each file is one finding, and an exception or a
  baseline accepts one file. `outside-project` and `shared-missing` are a part's own fault, and one wrong
  glob gives as many files as the folder holds, so each is one finding of the part (question 1).
- Keys: the target's own last piece, that is the key's name, the file or the shared path. The two
  counts are not in a key, so a baseline line stays while the count moves.
- `part-extends` wants `extends` to be one entry that resolves to `project`, written with or without
  `.json`, or a list of just that entry. A chain through another file is reported, because that file can
  change the settings of one part only.
- While a `config` finding stands for the project or for any part, the four coverage aspects are not
  judged: a list that is not known would make every file of it look uncovered. `part-keys` and
  `part-extends` are still judged for each part that can be read.

### How the file list is computed

The list is what TypeScript calls the root file names. What follows was read in the published
documentation and in the compiler's own code, 6.0.3, and seven synthetic tsconfigs were run through
`tsc --listFilesOnly` 6.0.3 and 7.0.2 on 2026-12-30: both versions gave the same lists. The rule's matcher is
its own code; it works on path components and needs no regular expressions.

**The files.** The tracked files of the Gate project. A file outside it that `reads` grants belongs to
another project and is in no list. `[languages.typescript] skip-folders` is not applied, because `tsc` does
not know it.

**The file format.** JSON with comments, trailing commas and a byte order mark, read with the
`json-strip-comments` crate that the language library already uses.

**`extends`.**

- A string, or a list whose later entries win over the earlier ones; the file itself wins over all.
- `include`, `exclude` and `files` each replace the inherited one whole, also when the new one is empty,
  and are read from the folder of the file that wrote them.
- `./` and `../` name a file as written, else with `.json` added. TypeScript does not try a folder's
  `tsconfig.json` here.
- A base outside the Gate project is read when `reads` grants it.
- A package, `@tsconfig/node24/tsconfig.json`, is not in the tree. It is taken to give no `include`,
  `exclude`, `files` or output folder. Whether it sets `allowJs` stays unknown; see "Options that change the
  list".

**`include`, or `**/*` when neither `include` nor `files` is given.**

- A last component without `.`, `*` and `?` is a folder: `src` means `src/**/*`.
- `*` and `?` stay inside one component. A component that starts with one of them does not match a name that
  starts with `.`, and a component with one of them does not match `node_modules`, `bower_components` or
  `jspm_packages`. A name written out, such as `.storybook`, does.
- `**` is any number of folders, none of which starts with `.` or is one of those three.
- `*` does not match the `.min.js` at the end of a name.

**`exclude`.** It removes only what `include` found, never an entry of `files`. A pattern that matches a
folder excludes everything below it, and there `*`, `?` and `**` match every name. Without an `exclude` in the
whole chain, `outDir` and `declarationDir` are excluded; with one, they are not.

**`files`.** Each entry is in the list as written.

**Extensions.** `.ts`, `.tsx`, `.d.ts`, `.cts`, `.d.cts`, `.mts`, `.d.mts`, compared with regard to case;
with `allowJs`, or with `checkJs` when `allowJs` is not set, also `.js`, `.jsx`, `.cjs`, `.mjs`. A `jsconfig.json`
has `allowJs` on. A `.json` file is in the list only by an `include` that ends in `.json`, with
`resolveJsonModule`, or by `files`.

**Two files with one name.** `a.ts` wins over `a.tsx`, `a.d.ts`, `a.js` and `a.jsx` found by `include`, and so on
down that order; the same for the `.cts` and the `.mts` group. `a.d.ts` and `a.js` can both stay, and
which patterns found them in which order decides it. The rule repeats that order.

**`${configDir}`** at the start of a path is the folder of the tsconfig that is run, not of the base.

**Options that change the list.** When the chain does not settle `allowJs` (a package base) or
`resolveJsonModule` (its default depends on the version and on `module`), the rule computes the list both ways.
If they differ, it reports `config` and asks for the option to be written in the project's tsconfig. If
they do not, nothing is said.

### What is reported as `config`

- a `project` that is not tracked, and a `parts` folder without a `*.json`;
- a file that is no JSON object, or whose `extends`, `include`, `exclude` or `files` has a wrong type;
- an `extends` that names no file the plugin can read (with the `reads` line that grants it, when it lies in
  the repository), an absolute path, a `#` entry of `package.json`, a chain that comes back to itself;
- a pattern that `tsc` refuses: an `include` that ends in `**`, or `..` after `**`;
- a `files` entry that is not tracked;
- a list without a file: `tsc` refuses it, or a solution-style tsconfig, which names only `references`;
- an unsettled option that changes the list, as above.

### What the rule does not see, and the page says so

- files that are not tracked, such as generated sources: `tsc` on a machine that has them lists them;
- what a file imports: `tsc` checks an imported file too, whichever list holds it, so a file can still
  be checked in two parts, and an uncovered file that a covered one imports is checked after all;
- a file of a nested Gate project: the core gives a finding on it to nobody
  ([which project owns a path](../guide/monorepo.md#-which-project-owns-a-path));
- a file system without regard to case, where `tsc` matches `SRC` to `src`; symbolic links;
- whether the parts are run. That stays a step.

### Code

`plugins/typescript/src/tsconfig_parts/`: `mod.rs` (options, aspects), `config.rs` (a tsconfig and its
chain), `list.rs` (the list), `pattern.rs` (one `include` or `exclude` pattern). It stays in the plugin, since no
other plugin needs a file list; the language library does not change. New for the plugin's
`Cargo.toml`: `json-strip-comments`, a crate the workspace already pins. `presets.rs` gets the rule under
`LEFT_OUT`, "`parts` has no default", and `docs/guide/plugins.md` the same sentence and the rule's row.

### Tests

1. **The list equals `tsc`'s.** `plugins/typescript/tests/tsconfig_parts/cases.json` holds synthetic cases:
   the paths of a tree, its tsconfig files, and for each tsconfig the expected list or `"refused"`. A unit test
   computes each list and compares it with the expected one. Outside this repository a script writes the
   same cases to disk, runs `tsc --listFilesOnly -p <tsconfig>` with 6.0.3 and with 7.0.2, and compares
   with the same expected lists. `cases.json` is thus the one table both sides are held to. The files
   import nothing and the bases set `noLib` and `types: []`, because `--listFilesOnly` also prints
   imports and libraries. Its command and result are recorded here.
   The cases cover each sentence of "How the file list is computed" but the package base, which has a test
   of its own.
2. **The rule.** `plugins/typescript/tests/tsconfig_parts.rs`: a clean split; a pass and a fail for each aspect
   with its message, target and key; each `config` reason; coverage not judged beside a `config` finding; a
   file below `shared` in one part only, in all, and in none; a run on a change judges the whole tree; each
   option error.
3. **End to end**: the page's example in `crates/gate/tests/plugins.rs`, as for `forbidden-calls`.

### The lead's answers

The design at `7da6a0b1` was approved on 2026-12-30.

1. `outside-project` and `shared-missing` are one finding for a part, with the count and the first five files.
   The page says that a baseline line for one accepts later files of the same part too.
2. An unsettled `allowJs` or `resolveJsonModule` is reported only when it changes the list.
3. `crates/gate/tests/plugins.rs`, `docs/guide/plugins.md` and `Cargo.lock` may change.

Added by the lead: a comparison of the rule's lists with `tsc --listFilesOnly` on a real tree, before the
review.

Settled while writing:

- `null` for `include`, `exclude` or `files` is a `config` finding. TypeScript 6.0.3 then takes the list of the
  base, and 7.0.2 does not. `null` for `extends` is one too: both versions refuse it.
- An absolute path in one of the three lists is a `config` finding, since it means nothing in another clone.
- `part-extends` says that a part extends something, `not the project <project> alone`, which also fits a list.
- The unit test of the table runs each case twice, with the project at the repository's root and in a folder
  of it, because a base above the project names paths back into it.

### The comparison with `tsc`

Three scripts outside this repository, all run on 2026-12-30:

- **The table.** `node compare.mjs plugins/typescript/tests/tsconfig_parts/cases.json <typescript 6.0.3>
  <typescript 7.0.2>` writes each case to disk and runs `tsc --listFilesOnly --noLib --noEmit -p <tsconfig>`. It
  printed `90 the same, 0 different` for each version and exited 0. The rule's side is the unit test
  `the_list_is_the_one_tsc_gives`.
- **The matcher.** `node fuzz.cjs <typescript 6.0.3>` holds a port of `pattern.rs` against the regular
  expressions of the compiler, on random patterns and paths, as `include` and as `exclude`. It printed `600000
  pairs, 84473 matches, 0 differences`.
- **Names with a first dot and with `.min.js`**, where the versions differ. `node minified.mjs <typescript
  6.0.3> <typescript 7.0.2>` runs 150 patterns, 21 written and the rest random, over files and folders with such
  names, and holds a port of the rule's two readings against each version. It printed `150 patterns on 6, 150 on 7, 0
  against the readings`.

A real tree, an export of a consumer whose test project is split into four parts:
`tsc --listFilesOnly --noLib --noResolve -p <tsconfig>` gave 6,329 files for the project and 4,974, 4,715, 4,710 and
4,875 for the parts, the same lists with 6.0.3 and 7.0.2 (`cmp`). The rule's side comes from the component
the farm built at `a5215834`, run by the released core 0.3.8 on a copy of the export: `rule-lists.sh
<typescript.wasm>`, a script outside this repository, sets each tsconfig as the project of a probe part that
names one other file, so that every file of the tsconfig is an `uncovered` finding.

| tsconfig | `tsc` 6.0.3 | `tsc` 7.0.2 | the rule | only `tsc` | only the rule |
| --- | --- | --- | --- | --- | --- |
| the project | 6,329 | 6,329 | 6,329 | 0 | 0 |
| part 1 | 4,974 | 4,974 | 4,974 | 0 | 0 |
| part 2 | 4,715 | 4,715 | 4,715 | 0 | 0 |
| part 3 | 4,710 | 4,710 | 4,710 | 0 | 0 |
| part 4 | 4,875 | 4,875 | 4,875 | 0 | 0 |

The split as it is gives no finding and exit 0. Broken on purpose, in the copy:

- without one `exclude` of the part that takes the rest: 142 `covered-twice`, and 142 is the number of files
  of that folder in the other part's `tsc` list;
- without one part: 659 `uncovered`, and 659 is the number of files outside the shared folder in that part's
  `tsc` list.

### The review of `1ef97e7d`

Three M, three S and six N; the one fix round answers them. The trees of M2, M3, S1, N1 and N2 are in the
table, and `tsc` 6.0.3 and 7.0.2 were held against them before the rule changed; both do what the review read
in the sources.

- M1: the matcher no longer calls itself, so the two names are gone. The new one agrees with the regular
  expressions of TypeScript 6.0.3 on 600,000 random pairs of a pattern and a path (a port of it, run outside
  this repository). It also answers N4 for patterns.
- M2: an entry of `include`, `exclude` or `files` that leads above the repository is `config`, and so is an
  output folder that may hold the repository. An output folder beside it, `../dist`, is allowed.
- M3: an empty `files` is refused only in the tsconfig that is run.
- S1: two `compilerOptions` are merged, as both versions do.
- S2, decided by the lead: neither `include` nor `files` after a package base is `config`.
- S3: a project that is not there is one finding.
- N1: an empty `outDir` is the folder of its tsconfig. N2: an empty entry and `${configDir}` in other letters
  are `config`; for an empty `include` of the tsconfig that is run, the two versions differ. N3: the page says it.
  N5: a shared folder below another one is a configuration error. N6: the two tests look for the whole error.
- Left of N4: a base that one `extends` names twice is read twice. A chain is a few files deep.

### The second look at `9d7143be`

One M and two N. The review of the code ends with it, by the lead's word.

- M1: a package after another base in `extends` may replace the `include` or `files` of that base, or leave it. Until
  a later file sets the list again, that is `config` too; both directions are tested, and the page says it.
- N1: the versions differ, and in more than the review saw. With `allowJs`, `a.*.js` finds `a.min.js` in 6.0.3 and
  not in 7.0.2, which wants `.min.` in the pattern, for a folder's name as well. And `*.*` finds `.a.js` in 6.0.3, while a
  wildcard at the start never matches a first dot in 7.0.2. The rule computes both lists and reports `config` when
  they differ, as it does for a `null` list. `exclude` and `**` are the same in both.
- N2, `?` and a character outside the basic plane, is left: 6.0.3 counts such a character as two.

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny, the release build and the
  `typescript` component.
- The comparison with `tsc --listFilesOnly` is recorded here.
- No tag is pushed.

## Results of the final round

Thirteen tasks went through one full round together, joined on `task/T-146-merge` at `93f3ba84`: T-136 to
T-140, T-143 to T-147, T-152, T-153 and T-157. On the farm, with git 2.54.0 (2026-12-30), every step exits 0:
`cargo fmt --all --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`,
`cargo deny --locked check`, the release build, the components of `frontend`, `git`, `ledger`, `nestjs` and
`typescript`, and `cargo test --locked` for the whole workspace: 2,027 passed, 0 failed, 7 ignored.

## Resume point

2026-12-30: merged by the lead. The release is v0.3.9 and its plugins, T-164.
