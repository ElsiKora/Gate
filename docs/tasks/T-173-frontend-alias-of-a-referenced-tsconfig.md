# T-173: `frontend` follows an alias that stands in a referenced tsconfig

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, not released yet) |
| Release | later `frontend` and `typescript`; `nestjs` and `cdk` with their next release |
| Writer | a writer session on `task/T-173-frontend-alias-of-a-referenced-tsconfig` |
| Reviewer | an independent review session |
| Depends on | T-155 |
| Touches | `languages/typescript` (`resolver.rs`, `lib.rs`, their tests), `plugins/typescript` (one call in `barrel-imports`, its page and tests), `plugins/frontend` (tests, pages), `docs/guide/configuration.md`, the changelogs of the four plugins, `docs/plan.md`, this task file |

## Goal

The root `tsconfig.json` of a stock Vite app holds `references` alone, and `@/*` stands in `tsconfig.app.json`. The shared
resolver does not follow references, so it finds no file for `@/shared/api`. `frontend/import-direction` and
`frontend/api-boundary#client-import` then report nothing for such an import, and nothing says so.
`frontend/import-alias` accepts this very tree. A project that sets `[languages.typescript] tsconfig` is not affected.

## Scope

1. Confirm the fault in both rules with a failing test on the two files, and look for it in the plugin's other rules.
2. Design first. Write the shape in this file and message the lead before any code: the resolver follows references, or the
   rules fall back to the path as written, as `frontend/kit-look` does. Say what each choice changes for `nestjs`, `typescript`
   and `node`, which share the resolver, and which findings an update can bring.
3. After the lead's yes, implement it. The changelog names the new findings first.

## Design

### What is silent today

Measured on 2026-12-30 with the released core 0.3.10, `frontend` 0.4.3 and `typescript` 0.3.5, on a synthetic app with one
fault for each way a rule asks the resolver. The same files, three ways to write the tsconfig:

| Pack | `@/*` in `tsconfig.json` | `references` alone, `@/*` in `tsconfig.app.json` | the same, `tsconfig = "tsconfig.app.json"` |
| --- | --- | --- | --- |
| `react-vite` | 15 findings | 2 | 15 |
| `tanstack-start` | 16 findings | 2 | 16 |

The two that stay are `kit-look` and `kit-imports`, which fall back to the path as written. By plugin:

- **`frontend`**: four rules, not two, and `kit-look` and `kit-imports` for an alias other than `@/`. `import-direction`; `api-boundary#client-import`; `import-paths`, all it says about an
  alias (`public-api`, `absolute-inside`, `alias`); `server-boundary#server-import`. An import by a relative path is seen.
- **`typescript`**: `barrel-imports`, both aspects, a late import and a glob with an alias too. A barrel with `export * from
  "@/…"` counts as open, so `#not-exported` is silent about it by a relative import as well. The other rules resolve nothing.
- **`nestjs`** (from the code, not run): the rules that follow an import to its file: `barrel-exports`, `raw-config-access`,
  `controller-owners`, `automator-metadata`, `field-inventory`, `notification-egress`, `process-clock`,
  `entity-descriptions`, `native-functions`, `native-repository`, `typeorm-read-order`, `typeorm-lock-owner` and the
  wrapper rules. Rules that read `layout.path-aliases` alone are not affected.
- **`cdk`** (from the code, not run): the rules that follow a construct or a name through an import.
- **`node`** does not use the resolver, and `node/tsconfig` reads the references itself.

### One mend, in the shared resolver

A fallback to the path as written knows one alias, `@/`, and no extension, no `index.ts` and no other plugin. Five of the
rules above would need it, each in its own words. So the resolver follows the references:

1. **The configured tsconfig answers first, as today.** An import that it resolves keeps its answer.
2. Only an import that is not relative and that it does **not** resolve goes on. The referenced tsconfig whose `files`,
   `include` and `exclude` name the importing file answers, as in the TypeScript compiler. A reference may have references.
3. A file that no tsconfig on the way names, such as a test that `exclude` leaves out, gets the answer of the references
   whose folder holds it, when all that have one give the same file. The configured tsconfig does not ask for its `include`
   today either.

oxc's own switch (`TsconfigReferences::Auto`) does not do: it takes the first reference whose folder holds the importing file,
whatever its `include` says, and then leaves out the `paths` of the configured tsconfig. It would break the third row below.
Its public `find_tsconfig` says which reference names a file, and that is used for step 2.

| Tree | Today | With the mend |
| --- | --- | --- |
| `references` alone, `@/*` in `tsconfig.app.json` | nothing | the file |
| the same, `tsconfig.node.json` listed first | nothing | the file: `include` decides, not the order |
| own `paths`, and a reference to `tsconfig.node.json` without any (an older Vite template) | the file | the same |
| own `paths` in the solution file, the same in the reference | the file | the same |
| own `paths` in the solution file, others in the reference | the solution file's | the same, though the compiler takes the reference's; not seen in any tree, and named on the page |
| two references map `@/*` differently | nothing | each file by the reference that names it; for a file that none names, nothing |
| a tsconfig that owns the file and references another project it depends on | nothing for an alias of that project | the same: the reference does not name the file |
| a reference outside the project, granted or not | nothing | the same: it is left out, and names no file of this project |
| a reference that is missing | nothing | the same: it is left out |
| a reference to itself or in a circle | nothing | each is read once |

`alias_targets`, which `barrel-imports` asks about a glob, gets the importing file too and answers in the order of an import:
the configured tsconfig, by its `paths` or its `baseUrl`, then the reference. Where several references answer, those whose
`paths` name the alias are compared, and a `baseUrl` only when there is none.

oxc reads `files`, `include` and `exclude` in two ways that differ from the compiler, so the resolver settles the lists before
oxc sees them: an inherited entry is a path from the file that writes it, and `exclude` leaves out all that lies below what it
matches (`src/legacy-*`).

### What an update brings

- **New findings** in the rules above, in a project whose alias stands in a reference alone. Rules of `nestjs` that report an
  import they cannot follow can also lose a finding.
- **A base that cannot be read**, `extends` of a referenced tsconfig, is reported as one of the configured tsconfig is today:
  the reference may get its `paths` or its `include` from it.
- **A reference that is not JSON** stops the run with an error that names it, as the configured tsconfig does, once an
  import asks for it. The compiler refuses such a project too.
- `[languages.typescript] tsconfig = "tsconfig.app.json"` stays right and gives the same findings.

Counted read-only on exports, on 2026-12-30:

| Trees | Trees with `references` | New findings |
| --- | --- | --- |
| eight, those of the projects that use Gate among them | 0 | 0 |
| two older Vite apps with the stock shape, 43 source files | 2 | 2, both `import-paths#public-api` |

The two apps were checked with the six rules above that need no kit, each once as it is and once with the setting; nothing
else changed. Four more older apps have the third row's shape, which keeps its answers.

### What stays unseen

- An alias that only Vite's configuration knows.
- A solution file whose own `paths` contradict those of the reference: its own are taken.
- A file that no reference names, when the references disagree about the import.
- The compiler's defaults for the files of a reference: without an `exclude` it leaves out the `outDir`, and a wildcard of
  `include` enters no folder whose name starts with a dot. Here such a file counts as named by the reference.

### Tests

Resolver (`languages/typescript`): each row of the table; a reference as a folder and as a file; `@/*` that the reference gets
through `extends`; a reference of a reference; a package that nobody resolves; the unreadable base of a reference;
`alias_targets` in the solution shape.

Rules: the two files of a stock Vite app, with one fault for each aspect named above: `import-direction`, `api-boundary`,
`import-paths` and `server-boundary` in `frontend`; a static import, a late import, a glob and `export *` in
`typescript/barrel-imports`. Each fails before the mend. The same trees with `@/*` in `tsconfig.json` give the same findings.

### Cost

- Without a readable reference nothing is read or walked: the configured tsconfig is parsed once more for its `references`.
- With references, the tsconfigs are read once for each plugin's call. Which of them answers is worked out once for each
  importing file that has an import left open, by the patterns of the references.
- An import of a package goes on to the references, since `node_modules` is not tracked. There it is compared with the keys
  of `paths` and nothing is looked up; with a `baseUrl`, the few names of a file or a folder below it are.

Measured on 2026-12-30 on the farm by a script outside this repository: `typescript/barrel-imports` alone on 6,000 modules
with up to six imports each, three of them packages and one by the alias. Median plugin time of 7 runs, the results cache
emptied before each:

| Alias | `typescript` 0.3.5 | with the mend |
| --- | --- | --- |
| in `tsconfig.json`, no references | 325 ms | 324 ms |
| in `tsconfig.app.json`, behind two references | 297 ms | 356 ms |

So a tree without references pays nothing, and one with two references 59 ms here. Those hold both the lookup of the
answering reference and the work that was skipped before, resolving 5,700 aliases; the two were not measured apart.

That tree has no fault, so all four gave 0 findings, which alone does not show that the aliases are resolved. A small tree
of the same script with one name taken past a barrel by the alias does: with the alias in `tsconfig.json` both builds report
it, and behind the references 0.3.5 reports nothing and the mend the same `#deep-path`.

### Decided by the lead, 2026-12-30

1. The mend in the resolver, the configured tsconfig first.
2. Step 3, for a file that no reference names.
3. An unreadable base of a reference is a finding, and a reference that is not JSON an error; the changelogs name both.
4. `frontend` and `typescript` are released first, `nestjs` with T-172, `cdk` with its next release.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `frontend` component.
- No tag is pushed. The lead releases.

## Results of the final round

- **The short run on `6cabb83a`**: clippy exits 0, and 894 tests pass, none fails.
- **The cost, measured again** with the component of `6cabb83a`, seven runs each on 6,000 modules, median time of the plugin: without references
  337 ms before and 334 ms after; behind two references 304 ms before, when no alias was followed, and 391 ms after. The one
  fault of that tree is found after, and not before.
- **The independent review of `73f3de61`**: fix first, one major point (`include` that a reference inherits was read from the wrong
  folder), six minor and three small ones. All are taken in, and so are the two points of the second look.
- **The full round on `0b0b38bd`**, joined with the other tasks of the batch (2026-12-30, on the farm): fmt, clippy, `cargo deny`, the release
  build, the components of all 13 plugins and every test of the workspace exit 0; tests passed 2291 failed 0 ignored 7.

## Resume point

2026-12-30: merged by the lead. The release is `frontend` 0.4.4, `typescript` 0.3.6, `nestjs` 0.3.9 and `cdk` 0.3.3 (T-178).
