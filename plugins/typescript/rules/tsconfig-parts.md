# `typescript/tsconfig-parts`

A type check split into parts covers each file once.

## What it checks and why

A large TypeScript project can be checked in parts: one tsconfig per part, each run by a `tsc` of its
own, so that none runs out of memory. A file that is in no part is then never checked, and nothing says
so. A file in two parts is checked twice. This rule compares the files of the parts with the files of the
project, before any `tsc` runs.

- **The project** is one tsconfig that names every file of the whole (`project`).
- **The parts** are the `*.json` files of one folder (`parts`), not those of its subfolders.
- **A shared folder** (`shared`), such as `src`, is one whose files every part needs.

| Aspect | What is wrong |
| --- | --- |
| `#uncovered` | a file of the project is in no part |
| `#covered-twice` | a file of the project is in two parts or more, and in no shared folder |
| `#outside-project` | a part holds files that the project does not |
| `#shared-missing` | a part lacks files of a shared folder |
| `#part-keys` | a part holds a top-level key other than `extends` and the `allowed-keys`, such as `compilerOptions`, so it checks its files another way than the project does |
| `#part-extends` | a part extends nothing, or anything but the project |
| `#config` | the list of files of the project or of a part cannot be known; the message says why |

While there is a `#config` finding, no list is compared: a list that is not known would make every file
look uncovered. `#part-keys` and `#part-extends` are still reported.

The rule does not run `tsc`. Running the parts stays a step of the project.

Scope: project. Language: `typescript`. Reads history: no. A run on a few changed files judges the whole
split. The rule checks one split; it is in no preset, because `parts` has no default.

## Which files a tsconfig names

The rule computes the list that `tsc --listFilesOnly` prints before it follows an import, from the
tracked files. Its tests hold it to a table of cases that TypeScript 6.0.3 and 7.0.2 were run on.

- `include` and `exclude` with `**`, `*` and `?`; a name without a dot and a wildcard is a folder. A
  wildcard of `include` finds no name that starts with a dot, and nothing in `node_modules`.
- `files`, which `exclude` does not touch; `**/*` when neither `include` nor `files` is given; `outDir`
  and `declarationDir`, which are excluded when there is no `exclude`.
- `extends`, one or a list, by a relative path. `include`, `exclude` and `files` are taken over whole, and
  read from the folder of the file that wrote them. `${configDir}` is the folder of the tsconfig that is
  run.
- JavaScript files with `allowJs` or `checkJs`; JSON files by an `include` that ends in `.json`, with
  `resolveJsonModule`.
- Of `a.ts`, `a.tsx`, `a.d.ts` and `a.js` side by side, the one the compiler takes.
- Comments and trailing commas.

A base outside the project, such as `../../tsconfig.base.json`, is read when the plugin is granted it with
`reads`, as [the module resolver reads it](../../../docs/guide/configuration.md).

`#config` reports what leaves a list unknown:

- a `project` that is not tracked, or a `parts` folder without a `*.json` file;
- a tsconfig that is no JSON object, or holds a value of the wrong type. `null` for `include`, `exclude` or
  `files` counts as one, because TypeScript 6 and 7 read it differently;
- an `extends` that names no file the plugin can read, an absolute path, a `#` name of `package.json`, or a
  file that leads back to it;
- a pattern `tsc` refuses: an `include` that ends in `**`, or `..` after `**`;
- an entry whose place the plugin does not know: an absolute path, one that leads above the repository,
  such as `../../**/unit` with one `../` too many, and an `outDir` or `declarationDir` above the
  repository, which `tsc` excludes with all of it;
- an empty entry, and `${configDir}` in other letters, which `tsc` does not replace;
- an entry of `files` that is not tracked;
- a tsconfig that names no tracked file;
- neither `include` nor `files` after a base that is a package, such as `@tsconfig/node24`. The plugin does
  not read a package, which may name the files. Write `include` in the project's tsconfig;
- an `include` or `files` of a base that stands before a package in a list of `extends`. The package may
  replace that list or leave it. Write the list again in the project's tsconfig;
- a wildcard of `include` that TypeScript 6 and 7 read differently, when the list depends on it: `a.*.js`
  finds `a.min.js`, and `*.*` finds `.a.js`, in version 6 only. Name such a file or its folder without a wildcard,
  or exclude it;
- `allowJs` or `resolveJsonModule` that nothing settles, when the list depends on it: a package may set the
  first, and the default of the second depends on the version of TypeScript. Set the option in the
  project's tsconfig.

## What the rule does not see

- **Files that are not tracked**, such as generated sources. A `tsc` that finds them on disk checks them.
- **What a file imports.** `tsc` also checks the files a listed file imports. So a file can still be
  checked in two parts, and a file in no part is checked after all when a listed file imports it.
- **The `exclude`, `outDir` and `declarationDir` of a package** that a tsconfig extends, and its `files`
  or `include` when the tsconfig gives the other one. Write them in the project's tsconfig.
- **An output folder beside the repository**, such as `../dist`, or an absolute one. The rule takes it to
  hold no file of the repository.
- **A clone in a folder with a dot in its name**, such as `my.app`: `tsc` does not read `"include": ["."]` at
  its root as a folder, and the rule does.
- **Files of a nested project.** A finding on such a file is
  [that project's](../../../docs/guide/monorepo.md#-which-project-owns-a-path), so it is not reported here.
- **A file system that ignores case**, where `tsc` finds `src` by `SRC`. The rule compares names exactly.
- `[languages.typescript] skip-folders` changes nothing here, because `tsc` does not know it.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `parts` | path | required | The folder whose own `*.json` files are the parts. |
| `project` | path | `"tsconfig.json"` | The tsconfig that names the files of the whole. |
| `shared` | array of path | `[]` | The folders whose files every part holds. |
| `allowed-keys` | array of string | `["include", "exclude"]` | The top-level keys a part may hold beside `extends`. |

Paths are relative to the project root, without `./` in front and without `/` at the end. A path of
another form, an entry listed twice, a shared folder below another one, `extends` in `allowed-keys` and a
`project` that lies in the folder `parts` are configuration errors.

```toml
[rules."typescript/tsconfig-parts"]
level = "error"
options = { project = "test/tsconfig.json", parts = "test/tsconfig", shared = ["src"] }
```

## Example finding

`test/tsconfig.json` includes `../src` and the folder `test`; `test/tsconfig/unit.json` includes
`../../src` and `../unit`, and `test/tsconfig/e2e.json` includes `../../src` and `../e2e`. A new file in
`test/smoke` is in neither:

```text
error typescript/tsconfig-parts#uncovered test/smoke/start.ts
  test/smoke/start.ts is in test/tsconfig.json and in no part of test/tsconfig, so no part checks it
  help: add the file to the include of one part, or take it out of test/tsconfig.json
```

One part that takes every other file, by an `exclude` of the folders the others hold, leaves no new file
uncovered.

The target of `#uncovered` and `#covered-twice` is the file, one finding for each. `#outside-project` and
`#shared-missing` are one finding for a part, and for a part and a shared folder, with the number of files
and the first five; their targets are `<part>` and `<part>:<folder>`. A baseline line or an exception for one
of these two therefore also accepts files that join it later. The target of `#part-keys` is `<part>:<key>`, and
of `#part-extends` and `#config` the tsconfig.

## How to fix it

Do what the finding's help says. A file belongs in the `include` of one part. If every part needs it, name
its folder in `shared` and include that folder in every part.
