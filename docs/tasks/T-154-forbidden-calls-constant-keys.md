# T-154: `typescript/forbidden-calls` sees a call through a constant key

| Field | Value |
| --- | --- |
| Status | in progress: the design waits for the lead |
| Release | a later `typescript` |
| Writer | a writer session on `task/T-154-forbidden-calls-constant-keys` |
| Reviewer | an independent review session |
| Depends on | nothing; T-136 touches the same plugin |
| Touches | `plugins/typescript` (`typescript/forbidden-calls`, its page and tests), `plugins/typescript/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

The rule reads a member's name from a literal. A consumer that replaced a type-aware check with it found
two calls that the old check saw and this one passes:

- `db[KEY]()`, where `KEY` is a constant with the value `"query"`;
- a call of a parameter whose type is the member's, such as `run: DataSource["query"]`.

## Scope

1. Resolve a key that is a `const` of the same file with a literal value, for `#call` and `#reference`.
   A key that is imported, reassigned or computed stays unseen, and the page says so.
2. The second case needs types, which the plugin does not read. Say in the design whether an indexed
   access type with a forbidden member name, `X["query"]`, can be reported as `#reference` without
   false reports; if not, name the limit on the page.
3. Write the shape in this file and message the lead before any code. Then tests for each case, and for
   a shadowed name.

## Design (waiting for the lead)

### A key that is a constant

A computed key gives a name when it is a string literal, as now, or an identifier that names a constant
of the same file. The identifier is resolved through the file's scopes, not by its text. It is such a
constant when its symbol is declared by a `const` declarator whose pattern is the plain name and whose
initializer is a string literal or a template without substitutions, read through parentheses, `as`,
`satisfies`, `<T>` and `!`. So `const KEY = "query"`, `const KEY = "query" as const` and
`const KEY: Key = "query"` all count, at the top of the file or in a block. A type with the same name,
`type KEY = typeof KEY`, does not hide the constant.

One helper answers this, and every place that reads a computed key asks it:

| Place | Example with `const KEY = "query"` | Today | After |
| --- | --- | --- | --- |
| a member called | `db[KEY]()`, `db?.[KEY]()`, `new db[KEY]()`, `db[KEY].call(db)` | nothing | `#call`, `db.query` |
| a member read | `const run = db[KEY]`, `execute(db[KEY])` | nothing | `#reference`, `db.query` |
| a pattern's key | `const { [KEY]: run } = db`, `({ [KEY]: run } = db)` | nothing | `#reference`, `db.query` |
| an adapter's key | `db.query[CALL](db)` with `const CALL = "call"` | nothing | `#call`, `db.query` |
| the receiver's key | `source[MANAGER].query()` with `const MANAGER = "manager"` | `#call`, `query`; nothing with `receivers` | `#call`, `manager.query` (question 1) |

A write and a `delete` through a constant key pass, as they do with a literal key.

The aspects, the options and the message texts do not change. The finding stands at the line of the key
in the member expression, not at the line of the constant, and names the member by its value:
`<path> calls db.query, which is forbidden in <glob>`.

### What stays unseen, and the page says so

- an imported constant, also one of the same project: following it would resolve modules, and a
  finding in one file would then depend on another;
- a `let` or a `var`, also when nothing assigns it again;
- a constant whose value is computed: another constant (`const B = A`), a concatenation, a call, a
  conditional;
- a constant without an initializer of its own: `declare const KEY: "query"`, a destructured name, the
  variable of a `for ... of`;
- an enum member or an object's property, `db[Key.Query]()`, `db[KEYS.query]()`;
- a parameter whose type is the literal, `(key: "query") => db[key]()`.

A parameter, a variable or an import that shadows the constant is a different symbol, so its own
declaration decides.

### An indexed access type, `DataSource["query"]`

It is not reported, and the page names the limit. A report as `#reference` would be false in these cases,
which a name cannot tell from the consumer's:

- **Data.** `type Filter = Request["query"]` names the type of a value that is no function. This is the
  common use of the form.
- **A type about the member.** `Parameters<DataSource["query"]>`, `ReturnType<DataSource["query"]>` and a
  stub typed `const stub: DataSource["query"] = ...` take no member out of an object.

Two more reasons are against it. The rule passes every other type that names the member, such as
`typeof x.query`. And `receivers` holds the names of values, `dataSource`, while the type gives the name of
a type, `DataSource`, so an entry with `receivers` would never match it.

The call `run(...)` of such a parameter is a call of a name bound elsewhere, which is already a limit of the
page. The function has to be read from an object first, and that read, `start(dataSource.query)`, is
`#reference` where it stands when that file is below `paths`. The page says to cover the callers' files too.

A narrower form was weighed: `#call` on `run(...)` when the parameter's own annotation is such a type. It
is left out. It sees the inline annotation only, not `type Run = DataSource["query"]`, not a property, and it
reports a call of a safe stand-in that only has the member's type.

### What changes for an existing user

- New findings where a constant key hid a use.
- `<n>` in the key `<receiver>.<member>#<n>` counts uses in source order. A new finding above an old one with
  the same name takes the old one's number, so a baseline shows one new finding for each new use, but it
  may show it at the later line.
- With a yes to question 1, a finding on `source[MANAGER].query()` moves from the target `<path>:query` to
  `<path>:manager.query`, and its key likewise. A baseline entry or an exception for it has to be written again.

The changelog says all three.

### Code

`sites.rs` only. `sites` passes the file's `Semantic` where it passes the nodes now, and a function
`key_text(semantic, expression)` replaces the calls of `string_like(unwrap(...))`. The library's
`ValueReader` is not used: it follows imports, object properties and concatenations, resolves modules, and
gives up on a constant that shares its name with a type. The options, `mod.rs` and the language library do
not change.

### Tests, in `plugins/typescript/tests/forbidden_calls.rs`

1. Each form of the table above, with its aspect, its line and its name; the line is the use's.
2. The forms of the constant: `as const`, `satisfies`, an annotation, a template, parentheses, a constant in
   the enclosing function, a constant declared below the function that uses it, an exported constant, and one
   that shares its name with a type.
3. Shadowing, both ways: an inner `const KEY = "page"`, a parameter `KEY` and an inner `let KEY` pass below an
   outer `const KEY = "query"`; an inner `const KEY = "query"` is reported below an outer `"page"`.
4. Each form of "What stays unseen" passes, with a reported control on the line below, as the present
   passing tests have.
5. A write and a `delete` through a constant key pass; so does a constant with another value or a number.
6. `receivers` with a constant receiver key, following the answer to question 1.
7. `DataSource["query"]` as a parameter's type, an alias, inside `Parameters<...>`, and the call of such a
   parameter pass.
8. A literal use below a use by constant: the two keys are `#1` and `#2` in source order.

### Questions for the lead

1. **The receiver's key.** The task names the member's key only. Resolving the receiver the same way closes
   the same hole for an entry with `receivers`, where `source[MANAGER].query()` passes today. Its price is the
   moved target and key above, only for an entry without `receivers`. Recommended: yes, so that a key means one
   thing in the rule.
2. **A constant that names a constant**, `const B = A`. The task says a literal value, so it stays unseen.
   Recommended: keep it so.
3. **The indexed access type.** Recommended: a limit on the page, no finding.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `typescript` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: the design is written on `task/T-154-forbidden-calls-constant-keys` and waits for the lead's
answers. No product code is written. Next: the code in `sites.rs`, the tests, the page and the changelog.
