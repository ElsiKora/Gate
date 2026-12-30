# T-170: `typescript/barrel-imports` reads late imports

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, not released yet) |
| Release | a later `typescript` |
| Writer | a writer session on `task/T-170-barrel-imports-late-imports` |
| Reviewer | an independent review session |
| Depends on | nothing |
| Touches | `plugins/typescript` (`barrel-imports`, its page and tests), the shared reader of imports, `plugins/typescript/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

`typescript/barrel-imports` reads static imports alone. A late `import("@/shared/themes/a/logo")` and
Vite's `import.meta.glob("../themes/*/theme.ts")` reach past a folder's barrel, and nothing says so. A folder
that is loaded late is mostly reached in just these ways.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Cover:
   - `import("…")` with a fixed path, and with options or a phase. The shared reader skips the last two today,
     which other rules feel as well: name them and what changes for each.
   - `import.meta.glob`, with one pattern, a list, patterns with `!` and with options. A pattern is judged by
     the tracked files that it matches.
   - A path that is computed cannot be judged. The page says so.
   - Whether this is on by default. An update must not surprise: measure on real trees, read-only, and record
     counts only.
   - Whether `#not-exported` can say anything about a late import whose names are taken from the result.
2. After the lead's yes, implement it, with a fixture for each form, right and wrong.

That a folder must have a barrel at all belongs to T-169.

## Design

### The option

`late-imports`, a boolean, `false` by default. With `true` the rule also reads `import()` and
`import.meta.glob()`, in tests as in other files; `exempt` leaves tests out. It is off because an update must not surprise. Measured on 2026-12-30 with a script over
exports of eight real trees (41,182 TypeScript files), the rule's other options at their defaults:

| | Count |
| --- | --- |
| `import()` with a fixed path | 2,633 |
| of them, to a tracked file | 2,049 |
| past a barrel, in tests | 1,900 |
| past a barrel, elsewhere | 35 |
| `import()` with a computed path | 97 |
| `import()` with options or a phase | 0 |
| calls of `import.meta.glob`, all in one tree | 16 |
| of them, past a barrel | 6 |

One of the eight trees has the rule on. It would get no finding. The script reads text, not a syntax tree, so the
numbers show the size, not the exact findings. One option covers both forms: both reach the same files, and
nobody asked for one without the other.

### The two readers of imports

The languages library has two, and only one skips options and a phase:

- `loads::file_loads` reads `import("x", { … })`, `import.defer("x")` and `import.source("x")` already, with a test.
  `nestjs/kind-imports` and the reading of installed migrations use it. `barrel-imports` uses its part for
  top-level declarations, `static_loads`.
- `modules::module_loads` skips them. `nestjs/adapter-boundary`, `nestjs/import-direction`,
  `nestjs/import-aliases` and `nestjs/notification-egress` use it. If it read them, each of the four would see such
  an import as the runtime load it is, and could report a new finding. No other finding would change.
- `ImportBindings` does not follow the names of `await import("x", { … })`. That is a third place of the kind.

`barrel-imports` needs the first alone, so this task leaves the other two as they are. They belong to a small
change of `nestjs`, with its own changelog entry.

The library gets `late_loads(file)`: the `import()` loads of `file_loads`, without its search for `require`, which
builds the semantic model. A file whose text holds no `import` followed by `(`, `.` or a comment is not walked.
With the option off nothing is walked, so the rule costs what it costs today.

### `import()`

A fixed path is a string or a template without `${}`. It is resolved and judged as a static import is, with
options, with a phase and without. The messages and the help stay those of today:

`<path> imports <specifier> (<target>) past the barrel <barrel> of <folder>`

The key is `import(<specifier>)`, not the specifier alone. Else a baseline entry for a static import could take
the late one of the same path in its place. For the same reason the key of a name is `<name> from import(<specifier>)`.

`#not-exported` speaks where the names are written at the import: `const { a, default: b } = await import("x")`.
The reader gives these names today. It gives none for a rest element, a computed key, `import.source`,
`(await import("x")).a`, `.then(({ a }) => …)` or `lazy(() => import("x"))`; the path is still judged. TypeScript
reports a missing name in all of these itself, so the rule does not follow the result further.

### `import.meta.glob`

The call is read as Vite reads it (its `importMetaGlob.ts`):

- **Patterns.** One string, or a list. A pattern with `!` in front takes files away from all the others, wherever it
  stands. `*` does not cross `/`; `**`, `?`, `[…]` and `{a,b}` work. As in picomatch, `[id]` is the folder of that name
  and one of the letters, and `(a|b)` is a group although Vite turns extended globs off. A pattern with an
  unescaped `(` or `|`, or a range such as `{1..3}`, cannot be read.
- **Keys alone.** `Object.keys(import.meta.glob(…))` loads nothing in Vite and is not judged; `Object.values` is.
- **Where a pattern starts.** `./` and `../` at the importing file; `/` and `**` at the project root; any other
  start is an alias of the tsconfig `paths`. A `baseUrl` maps every specifier, an alias of Vite's configuration
  too, so its mapping counts only when the project has files in the folder the pattern writes out, and none for a pattern that writes out no folder. The option `base` moves the start of `./` and `../`. An alias that
  only Vite's configuration knows is not read.
- **What it matches.** Tracked files a static import can name: TypeScript, JavaScript and JSON. Left out are
  `node_modules` and a file or a folder whose name starts with `.`, unless `exhaustive: true` is set or the pattern
  writes that very dot. When a pattern with `!` cannot be read, the call is not judged.
- **Options.** `import: "name"` is the name taken from each file, so a glob of barrels that do not export it is
  `#not-exported`; `"*"` or no `import` takes no single name. `eager`, `with` and `caseSensitive: false` change
  nothing here, except that the last one matches without regard to case. With `query` (or the old `as`) the files
  are read as text or addresses, not as modules, and the call is not judged, as `import "./a?raw"` is not.

Each matched file is judged as an import of it would be. One pattern gives one finding per aspect, however many
files it matches, so that a new sibling folder adds none. It names the first file in path order:

| Aspect | Message |
| --- | --- |
| `deep-path`, one file | `<path> imports <pattern> (<target>) past the barrel <barrel> of <folder>` |
| `deep-path`, more | `<path> imports <pattern> (<target> and <n> more) past the barrel <barrel> of <folder>` |
| `not-exported` | `<path> imports <name> from the barrel <barrel>, which does not export it` |

`<n>` counts the other files of the pattern that are past a barrel, of any folder. Help of `deep-path` for a glob:

`let the pattern match the folder's barrel <barrel> instead, and export from it what the import needs; or keep the import inside <folder>`

The help of `not-exported` is the one of today. The keys are `glob(<pattern>)` and `<name> from glob(<pattern>)`,
the target is the importing file, and the line is the call's.

### For an existing user

Nothing changes without the option: no finding, text, key or time.

### What stays unseen

The page says so in plain words:

- a computed path, `import(name)` or a template with `${}`, and a glob whose pattern, `base` or options are not
  written out;
- `import("x")` types and `typeof import("x")`, `require()`, `require.context()`, a test runner's `mock("x")`, and
  `new URL("x", import.meta.url)`;
- Vite's own `root`: `/` starts at the project root;
- a glob with `query`, and a stylesheet, picture or other file that TypeScript does not resolve, by a glob as by
  a static import;
- the names of a late import that are taken from the result later;
- a folder without a barrel, which T-169 is about.

### Tests

Reader (`languages/typescript`): `late_loads` gives the `import()` loads of `file_loads` and nothing else; a
comment or a line break between `import` and `(`.

Rule, each with the option on, and all together with it off (no finding):

1. `import()` past the barrel: relative, by an alias, in a template without `${}`, inside a function, with options,
   with `defer`; through the barrel: none; from inside the folder: none; `exempt` and `owners` hold;
2. names: an exported and a missing one in a destructured `await`, `default`, a rest element, `.then`;
3. a static and a late import of one path: two findings with two keys;
4. a computed path and an `import()` type: none;
5. a glob past the barrel with one file and with three in two folders: one finding, its text, key and help;
6. a glob of the barrels: none; with `import: "theme"` that one barrel lacks: `not-exported`;
7. a list with two deep patterns: two findings; `!` that takes the deep files away: none;
8. starts: `./`, `/`, `**`, an alias, `base`; an unknown alias: none;
9. names with a leading `.` with and without `exhaustive`, decided for each folder; `caseSensitive: false`;
   `node_modules`;
10. `query`, a variable as the pattern, a group, a pattern that matches nothing: none;
11. `Object.keys` and `Object.values`; a `baseUrl` with a folder that is there and with an alias it does not know;
    `[id]` as a folder and as letters; one pattern with both aspects; `owners`.

### Decided by the lead, 2026-12-30

1. The name `late-imports`, and one option for both forms, `false` by default.
2. One finding per pattern and aspect, not one per folder.
3. `module_loads` and `ImportBindings` stay out of this task; they become a small `nestjs` task.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `typescript` component.
- No tag is pushed. The lead releases.

## Results of the final round

- **The short run on `ea9ed7df`**: every test of the library and of the plugin passes. Clippy stopped at one field name, which
  `35c01bac` changes.
- **The independent review of `2b2eebde`**: fix first, two major points (two false findings on valid code), three minor and two
  small ones. All are taken in, and so are the two points of the second look.
- **The full round on `49e25cf8`**, joined with the other tasks of the batch (2026-12-30, on the farm): fmt, clippy, `cargo deny`, the release
  build, the components of all 13 plugins and every test of the workspace exit 0; tests passed 2199 failed 0 ignored 7.

## Resume point

2026-12-30: merged by the lead. The release is `typescript` 0.3.5 (T-174).
