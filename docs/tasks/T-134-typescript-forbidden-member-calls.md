# T-134: `typescript/forbidden-calls`: no call of a named member below a path

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-29, not released yet) |
| Release | next `typescript` (0.3.3) |
| Writer | a writer session on `task/T-134-typescript-forbidden-member-calls` |
| Reviewer | an independent review session |
| Depends on | `main` at `c3d5c2ef` or later |
| Touches | `plugins/typescript` (a new rule, its page and tests), `README.md`, `plugins/typescript/CHANGELOG.md`, `docs/guide/plugins.md`, `docs/plan.md`, `crates/gate/tests/plugins.rs` (the page's examples end to end), this task file |

## Goal

Two consumers keep a type-aware ESLint rule of about 100 lines. It forbids one database method's
calls below one folder, so that code there goes through parameterized SQL. The consumers frame what
Gate should take more generally: no call of a member by name below a path. A configurable
rule in `typescript` replaces the script in both products.

Gate's TypeScript library parses but does not type-check. So the rule matches by name, not by the
type that declares the member. The rule page says so, and also says what the name match catches
that a type-aware match would not, and the reverse.

## Scope

1. Design first. Write the shape in this file and message the lead before any code.
   - **Options.** A list of entries, each with the paths it applies to (globs), the member names, an
     optional list of receivers (for example `dataSource`, `manager`, `queryRunner`), and a message.
     Name each option and its default.
   - **What counts as a call:**
     - `x.query(...)`, and `x["query"](...)` with a literal;
     - `x.query.call(...)`, `.apply(...)` and `.bind(...)`;
     - optional chaining.
     Say which aliasing it cannot see, such as `const q = x.query`, and whether it reports the
     read itself.
   - **Findings.** The aspect and target, with the call's line, and the message text.
   - **Presets.** None: the rule is in no preset, because it has no meaning without options.
2. After the lead's yes, implement it, with synthetic fixtures for each call form, inside and
   outside the paths, with and without a receiver list.
3. Write the rule page, add it to the README, and add an `## Unreleased` section to
   `plugins/typescript/CHANGELOG.md`.
4. Change nothing else: not the core, not the interface, and no other rule.

## Design (approved by the lead)

### Options

One option, `calls`, a list of entries. It has no default and must hold at least one entry.

| Key of an entry | Type | Default | Meaning |
| --- | --- | --- | --- |
| `paths` | list of globs, at least one | none, required | The files the entry covers, relative to the project root; `*` does not cross `/`. |
| `members` | list of names, at least one | none, required | The member names nobody may call there, compared exactly. |
| `receivers` | list of names | `[]`: any receiver | Only a member of a receiver with one of these names is reported. |
| `help` | string, not empty | none, required | What to do instead, printed as the finding's `help:` line. |

```toml
[rules."typescript/forbidden-calls"]
level = "error"
options.calls = [
  { paths = ["src/reports/**"], members = ["query"], receivers = ["dataSource", "manager", "queryRunner"], help = "write the statement with the sql tag, which binds its parameters" },
]
```

The scope calls the last key a message. The design names it `help`, because that is where it is
printed: the rule writes the message (what is wrong) and the project writes the help (what to do).

An empty list, an empty or repeated name, a name that is not an identifier, an empty `help`, a glob that does not parse and an unknown
key are configuration errors.

**Files.** Every file the plugin parses (`.ts`, `.tsx`, `.mts`, `.cts`, `.js`, `.jsx`, `.mjs`,
`.cjs`) that `paths` matches, outside `[languages.typescript] skip-folders`. A file that does not
parse is skipped; `typescript/parse` reports it.

### The receiver's name

It is the last name of the expression before the member, read through parentheses, `as`,
`satisfies`, `!`, `await` and optional chaining:

| Code | Receiver |
| --- | --- |
| `dataSource.query()`, `this.dataSource.query()`, `this.#dataSource.query()` | `dataSource` |
| `source.manager.query()`, `source["manager"].query()` | `manager` |
| `source.createQueryRunner().query()` | `createQueryRunner`, the function called |
| `new orm.DataSource(options).query()` | `DataSource`, the class constructed |
| `this.query()`, `super.query()` | `this`, `super` |
| `runners[index].query()`, `(first ?? second).query()` | none |

A receiver without a name is reported only by an entry without `receivers`. So an entry without
`receivers` is the strict form: it misses no direct call, and it also reports unrelated members with
the same name.

### Aspects

- **`#call`**: the member is called. `x.query(...)`, `x["query"](...)`, `` x[`query`](...) ``,
  `x?.query(...)`, `x.query?.(...)`, `x.query!(...)`, `x.query<Row>(...)`; `x.query.call(...)`,
  `.apply(...)` and `.bind(...)`, also by a literal key; `new x.query(...)`; and the member as a
  template tag or as a decorator, `@x.query`.
- **`#reference`**: the member is read without being called, which is how a call escapes the first
  aspect: `const run = x.query`, `execute(x.query)`, `Reflect.apply(x.query, ...)`,
  `const { query } = x`, `const { query: run } = x`, `({ query } = x)`, `import run = x.query` and
  the JSX tag `<x.query />`. In a nested pattern,
  `const { manager: { query } } = x`, the receiver is `manager`. A destructured parameter has no
  receiver name.
- **`#unused-path`**: a glob of `paths` that matches no file the rule reads. Without it, renaming
  the folder would turn the rule off without a word.

`#reference` does not report a write (`x.query = stub`), a `delete`, a type (`typeof x.query` in a type),
or a member read further (`request.query.page`), which is data and not a function. It does report
`const filter = request.query`, because a name cannot tell the two apart. A project where that is
noise names `receivers`, or turns the one aspect off with `levels = { reference = "off" }` in the
rule's entry.
This is why the read is an aspect of its own and not an option.

### What it cannot see

- A call through a name bound earlier: the rule reports the read (`const run = x.query`), not
  `run()`. When the read is in a file outside `paths`, nothing is reported.
- A key that is not a literal: `x[name]()`, also when `name` is a constant.
- A receiver under another name, when `receivers` is set: `const db = dataSource; db.query()`.
- A helper outside `paths` that calls the member itself, `Reflect.get(x, "query")`, and spreading
  or copying the object.
- A private member, `this.#query()`, is another member and is not reported.

Against a type-aware match of the declaring type:

- The name match also catches a call on a value typed `any`, on a wrapper with the same member name,
  and on an unrelated object with that name (`receivers` narrows it).
- The type-aware match also catches a renamed receiver, the later call of a bound name, and a key
  whose type is a literal.

### Findings

| Aspect | Location | Target | Key | Message |
| --- | --- | --- | --- | --- |
| `call` | the member name's line | `<path>:<receiver>.<member>` | `<receiver>.<member>#<n>` | `<path> calls dataSource.query, which is forbidden in src/reports/**` |
| `reference` | the member name's line | the same | the same | `<path> reads dataSource.query without calling it, and its call is forbidden in src/reports/**` |
| `unused-path` | the options file, or the project's `gate.toml` | the glob | the glob | `paths names src/reports/**, which matches no source file` |

Without a receiver name the target is `<path>:<member>` and the message says `calls query`. `<n>`
counts the findings of one aspect with the same receiver and member in one file, in source order, as
`nestjs/process-clock` does. The target lets an exception accept one receiver's member in one file and
not the whole file. One call gives one finding, by the first entry that matches it.

### Presets

None. `LEFT_OUT` in `plugins/typescript/tests/presets.rs` gets the rule with its reason (`calls` has
no default), and so does `docs/guide/plugins.md`, which lists each plugin's rules and the ones no
preset turns on.

### The lead's answers

The design at `d0e23d6b` was approved on 2026-12-29, with yes to `#reference` on by default, `help`,
`#unused-path` and the template tag as a call, and to `docs/guide/plugins.md`. Added by the lead:

- The page puts the known false report, `const filter = request.query`, beside its two ways out.
- `#unused-path` judges a glob against the project's whole tree, never the changed files only, with a
  test; a glob that matches only files under `skip-folders` counts as unused, and the page says so.
- The page says that a library whose safe form is a tag of the same member name cannot use the rule
  for that member.
- The page says that the order of overlapping entries decides which `help` is shown, with a test.

Settled while writing: a name in `members` or `receivers` must be an identifier, because
`this.dataSource` would never match; and a glob that several entries name is reported unused once.

### The review of `2e2f0903`

One M, four S and eight N; the one fix round answers all of them.

- The entry that turns `#reference` off was one the core refuses. The page now holds a whole entry
  with `levels`, and an end-to-end test loads every `toml` example of the page.
- `paths` reach the project's own files only, and the page says so: the host drops a finding on a
  nested project's file, which the plugin cannot see. A file granted through `reads` is not judged.
- A decorator without parentheses is `#call`; `import run = x.query` and a JSX tag are `#reference`.
- Each source that must pass has a reported call below it, so one that does not parse fails its test.
- A pattern's computed key is read through an assertion, as a member's is; an empty glob and a
  repeated one have an error of their own; the page says what turning `#reference` off lets pass, when
  one use is two findings, where `#unused-path` is placed and which names cannot be forbidden; the
  README names the plugin's presets.

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny, the release build and the
  `typescript` component. Run tests with `-j 4` and `-- --test-threads=4`.
- Each exit code is read from cargo's own status.
- The agreed design, the tests and the round's exit codes are in this file.
- No tag is pushed. The lead releases.

## Results of the final round

On `f0c04ba5`, on the farm with git 2.54.0: fmt 0, clippy 0, the release build 0, the `typescript`
component 0, `cargo test --locked -p gate` 0 and `cargo test --locked --workspace --exclude gate` 0;
1,774 passed, 0 failed, 7 ignored. `cargo deny` exits 1 only for the three advisories that T-141 fixed
on `main`. The reviewer confirmed the fix round.

At the merge the lead added half a sentence to the page, that a glob which matches only files granted
through `reads` is reported as unused, and corrected the README's presets of `ledger`, `markdown` and
`nestjs`.

## Resume point

2026-12-29: merged by the lead. The release is `typescript` 0.3.3.
