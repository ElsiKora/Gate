# T-172: The rules of `nestjs` read `import()` with options or a phase

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, not released yet) |
| Release | a later `nestjs` |
| Writer | a writer session on `task/T-172-nestjs-late-imports-with-options` |
| Reviewer | an independent review session |
| Depends on | T-162 and T-170 merged |
| Touches | `languages/typescript` (`modules`, the bindings of imports), `plugins/nestjs` (tests, pages), `plugins/nestjs/CHANGELOG.md`, `plugins/node` (`peer-versions`, its test and changelog), `docs/plan.md`, this task file |

## Goal

The languages library has two readers of `import()`. `loads::file_loads` reads one with options or a phase, such as
`import("x", { with: { type: "json" } })`. `modules::module_loads` skips it, and so `nestjs/adapter-boundary`,
`nestjs/import-direction`, `nestjs/import-aliases` and `nestjs/notification-egress` do not see such an import.
`ImportBindings` does not follow the names of `await import("x", { … })` either.

## Scope

1. Both read what `file_loads` reads. A test for each form, right and wrong, in each of the four rules.
2. The changelog says that each of the four can report an import that it passed before.
3. A finding about an option falls back to `gate.toml` when the host names neither an options file nor a configuration
   file, as in a project that a profile of the root describes. No such file is there. One rule of `nestjs` and
   `node/peer-versions` do so; both report without a location instead, as `typescript/forbidden-calls` does.

## Design (2026-12-30, accepted by the lead)

### What the two readers read then

| Form | `module_loads` now | then | `ImportBindings` now | then |
| --- | --- | --- | --- | --- |
| `import("x")` | load | the same | followed | the same |
| `import("x", { with: … })` | nothing | runtime load | not followed | followed |
| `import.defer("x")` | nothing | runtime load | followed | the same |
| `import.source("x")` | nothing | runtime load | followed, wrongly | not followed: it gives the module's source, not its exports |
| `await (import("x"))` | load | the same | not followed | followed |
| `import(name)`, and any of these without a fixed string | nothing | the same | not followed | the same |

`module_loads` drops its two conditions. `ImportBindings` takes the awaited import from `loads::awaited_import`,
which reads all of this already and opens to the crate; so the two cannot part again. `require` stays as it is, with
exactly one argument.

### What each of the four rules can newly report

Messages and keys do not change, and one place can move: `unclassified-egress` stands at the first use of a file, so an
`import.defer("node:https")` above a `fetch` takes the finding from the `fetch`, with the same key. Each finding is one that the plain `import("x")` gives today. A specifier
that the file also loads in another form was read before and gives nothing new.

| Rule | Aspects | Key |
| --- | --- | --- |
| `nestjs/adapter-boundary` | `external-package`, `inward-infrastructure` | the specifier |
| `nestjs/import-direction` | the contract's aspect, with `runtime-values-only` too | the specifier |
| `nestjs/import-aliases` | `owner-alias`; `entity-enum-barrel` | the specifier; `<specifier>#enum-file`, `<specifier>#own-barrel` |
| `nestjs/notification-egress` | `unclassified-package`; `unclassified-egress` | the specifier; `egress` |

`nestjs/notification-egress` can also report less: an owner, a transport module or a platform client that only such an
import uses is no `stale-owner` any more.

### Who else reads the bindings

`ImportBindings` serves more rules than the task names. Each can see a name it passed before, and none sees one less,
except behind `import.source`:

- `nestjs`: `entity-descriptions`, `module-registry`, `owner-boundaries`, `raw-config-access`, `runtime-factory`;
- `cdk`: the rules that ask which construct a name is;
- `frontend`: the rules on messages, server boundaries, state and the configuration files.

The forms are rare there. The three services measured for T-162 have 2,174 late imports of a fixed string, none with
options, a phase or parentheses (a parser script, sources and tests). `cdk` and `frontend` get the change with their
next release, so each needs a line in its changelog.

`nestjs/asset-storage` leaves out `import.defer` and `import.source` on purpose, with a comment that says so. It stays.

### Point 3: a finding about an option

What the host says (`own_config` in `gate-host`): a project's call names the project's own `gate.toml`, and nothing
when profiles alone describe the project. The repository's call names nothing when the root is itself a project,
although the root `gate.toml` is there and holds the options.

- **`nestjs`.** `typeorm-lock-owner` is the rule the task means. Six more have the fault in a plainer form: with inline
  options they write `gate.toml` without asking the host: `advisory-lock-boundary`, `automator-metadata`,
  `controller-owners`, `field-inventory`, `notification-egress` and `process-clock`. One helper in `shared/report.rs`
  answers for all seven: the options file, else the configuration file, else no location.
- **`node/peer-versions` is right as it is.** It is a repository-scope rule, whose options can stand only in the root
  `gate.toml` or an options file. Without a location, a repository whose root is a project would lose the right file
  and line, and the target `gate.toml:<glob>` that its exceptions match. So the code stays, and gets a comment and a
  test for a call without a configuration file. Nothing a user sees changes, so its changelog gets no entry.

For an existing user of `nestjs`: a project with a `gate.toml` of its own sees no change. In a project that only
profiles describe, such a finding loses the path of a file that is not there. A baseline entry matches on the path, so
an entry for one of these findings goes stale there and the finding is reported again. The changelog says so. Keys and
messages stay. The text `has no entry in gate.toml` of `field-inventory` stays too: it names where to write the entry.

### Tests

- `languages/typescript`: `module_loads` and `ImportBindings` over every row of the first table.
- Each of the four rules: an import with options, one with `defer` and one with `source`, each wrong and right; for
  `import-direction` with `runtime-values-only`; for `notification-egress` the owner that is no longer stale.
- `runtime-factory` and `raw-config-access`: a name taken from an import with options, and none from `import.source`.
- Each of the seven rules: the finding at `gate.toml` when the host names it, and without a location when not. The test
  host names `gate.toml` by default then, as the real one does for a project with its own file.
- `node/peer-versions`: the stale glob at its line in `gate.toml` when the host names no configuration file.

Pages: the four rules and `raw-config-access` name the forms; the pages of the seven say when there is no location.

### Decisions of the lead (2026-12-30)

All seven rules of `nestjs` take the one helper. `node/peer-versions` stays, with a comment and a test and without a
changelog entry. The lines for `cdk` and `frontend` come from this branch. The pages and the changelog also say what
stays wrong: inline options that a profile gives to a project with a `gate.toml` of its own are placed at that file,
since the host does not say where they came from.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `nestjs` component.
- No tag is pushed. The lead releases.

## Results of the final round

- **The short run on `fec47f41`**: clippy exits 0, and 1,001 tests pass, none fails.
- **The independent review of `cfdbccd8`**: merge; no fault in the code, four minor points and three small ones, most of them in the
  changelog. All are taken in but one for the core: a finding without a location does not show its project in the text output.
- **The full round on `0b0b38bd`**, joined with the other tasks of the batch (2026-12-30, on the farm): fmt, clippy, `cargo deny`, the release
  build, the components of all 13 plugins and every test of the workspace exit 0; tests passed 2291 failed 0 ignored 7.

## Resume point

2026-12-30: merged by the lead. The release is `nestjs` 0.3.9 (T-178).
