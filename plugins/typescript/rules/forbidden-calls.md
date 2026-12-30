# `typescript/forbidden-calls`

No call of a named member below a path.

## What it checks and why

Some code must not use a method that is fine elsewhere: reports that must build their SQL with
parameters may not call a client's raw `query`, a domain folder may not call `publish` on a queue. A
review misses one such call among many. This rule names the member, the files and what to do instead,
and reports each use.

Each entry of `calls` covers the files its `paths` match and names the `members` nobody may call
there, on any receiver or on the `receivers` it names. The rule reads every file the plugin parses
(`.ts`, `.tsx`, `.mts`, `.cts`, `.js`, `.jsx`, `.mjs`, `.cjs`) outside
`[languages.typescript] skip-folders`. A file that does not parse is skipped; `typescript/parse`
reports it.

**The match is by name.** The plugin parses and does not type-check, so the rule does not know which
type declares the member; [below](#what-the-name-match-sees-and-does-not) is what that means.

- **`#call`**: the member is called. That is `x.query(…)`, `x["query"](…)`, `x[KEY](…)` with a
  [constant key](#a-constant-key), `x?.query(…)`, `x.query?.(…)`, `x.query<Row>(…)`,
  `x.query.call(…)`, `x.query.apply(…)`, `x.query.bind(…)`, `new x.query(…)`, the member as a template
  tag, `` x.query`…` ``, and as a decorator, `@x.query`.
- **`#reference`**: the member is read without being called, which is how a call escapes `#call`:
  `const run = x.query`, `execute(x.query)`, `Reflect.apply(x.query, …)`, `const { query } = x`,
  `({ query: run } = x)`, `import run = x.query`, the JSX tag `<x.query />`.
- **`#unused-path`**: a glob of `paths` matches no source file. Without it, renaming the folder would
  turn the rule off without a word. The glob is judged against every tracked file of the project,
  also in a run on a few changed files. A glob that matches only files below `skip-folders` counts as
  unused, because the rule reads none of them; one that matches only a file that does not parse
  counts as used. The finding is at the `options-file`, or else at the project's `gate.toml`; a
  project without either gets it without a location.

**`paths` reach the project's own files only.** A file of a project nested in this one belongs to
that project, and a rule here reports nothing on it
([which project owns a path](../../../docs/guide/monorepo.md#-which-project-owns-a-path)). A glob that
matches only such files enforces nothing, and `#unused-path` cannot tell: to the rule, the glob matches
files. Set the rule in the nested project's own `gate.toml`, or in a profile that covers it, with
`paths` relative to that project. A file outside the project that `reads` grants is not judged either,
and a glob that matches only such files is reported as unused.

Not reported: a write (`x.query = stub`), a `delete`, a type (`typeof x.query` in a type), and a
member read further (`request.query.page`, `const { query: { page } } = request`), which is data and
not a function.

**The receiver** is the last name of the expression before the member, read through parentheses, type
assertions, `!`, `await` and optional chaining:

| Code | Receiver |
| --- | --- |
| `dataSource.query()`, `this.dataSource.query()`, `this.#dataSource.query()` | `dataSource` |
| `source.manager.query()`, `source["manager"].query()`, `source[MANAGER].query()` with a constant key, `const { manager: { query } } = source` | `manager` |
| `source.createQueryRunner().query()` | `createQueryRunner`, the function called |
| `new orm.DataSource(options).query()` | `DataSource`, the class constructed |
| `this.query()`, `super.query()` | `this`, `super` |
| `runners[index].query()`, `(first ?? second).query()`, a destructured parameter | none |

A receiver without a name is reported only by an entry without `receivers`. An entry without
`receivers` is the strict form: it misses no direct call whose member has a known name, and it also
reports unrelated members with the same name.

**The order of the entries matters.** Entries may overlap. One use gives one finding, by the first
entry that matches it, so the order decides which `help` is shown: write the narrow entry before the
wide one. When `call`, `apply` or `bind` is itself a forbidden member, `x.query.call(x)` is two uses,
one of `query` and one of `call`.

Scope: project. Language: `typescript`. Reads history: no. Aspects: `call`, `reference`,
`unused-path`.

### A constant key

A computed key names the member when it is a string literal, or a `const` of the same file whose
initializer is one:

```ts
const KEY = "query";
dataSource[KEY](text); // #call, dataSource.query
const { [KEY]: run } = dataSource; // #reference, dataSource.query
```

A template without substitutions counts as a literal, and parentheses, `as const`, `satisfies` and a
type annotation change nothing. The name is looked up in its scope: a parameter or a variable that
shadows the constant decides instead. The finding is at the use, not at the constant. The same holds
for the key of a receiver, `source[MANAGER].query()`, and for `call`, `apply` and `bind`.

Every other key has no known name, so the member is not reported: an imported constant, a `let` or a
`var`, a constant whose value is another constant, a concatenation or a call, a constant without an
initializer of its own (`declare const`, a destructured name, the variable of a `for … of`), an enum
member, an object's property, and a parameter typed by the literal. As the key of a receiver, such a
key leaves the receiver without a name, which only an entry without `receivers` reports.

## What the name match sees and does not

A rule that knows types would match the declaration of the member instead. Against it, the name match
also reports:

- a call on a value typed `any`, and on a wrapper with a member of the same name;
- a call on an unrelated object with a member of the same name;
- data of the same name, read whole: `const filter = request.query` is a `#reference`, because a name
  does not tell a function from a value. There are two ways out: name the `receivers` that are meant,
  or [turn that one aspect off](#turning-reference-off).

It does not report, where a rule that knows types would:

- a receiver under another name, when `receivers` is set: `const db = dataSource; db.query()`;
- the later call of a name bound earlier. The read is reported instead, where it stands, and when it
  stands outside `paths` nothing is;
- a key that is neither a literal nor [a constant of the file](#a-constant-key): `x[name]()`;
- a call of a value typed as the member, `(run: DataSource["query"]) => run(text)`. The type is not
  reported either, because `Request["query"]` names data in the same form. Where the function is
  taken from an object, that use is reported where it stands, as a `#reference`, or as a `#call` when it
  is bound or wrapped: cover the callers' files with `paths` too.

Neither sees a helper outside `paths` that makes the call itself, or `Reflect.get(x, "query")`. A
private member, `this.#query()`, is another member and is not reported.

A template tag counts as a call. A library whose safe form is a tag of the same member name, such as
`` x.query`…` `` beside `x.query(text)`, cannot use this rule for that member.

### Turning `#reference` off

`levels` sets the level of one aspect. This entry reports calls and leaves reads alone:

```toml
[rules."typescript/forbidden-calls"]
level = "error"
levels = { reference = "off" }

[[rules."typescript/forbidden-calls".options.calls]]
paths = ["src/reports/**"]
members = ["query"]
help = "write the statement with the sql tag, which binds its parameters"
```

Every form listed under `#reference` then passes. That includes `const { query } = x` and
`execute(x.query)`, and two that make the call in place: `Reflect.apply(x.query, …)` and
`(0, x.query)(…)`.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `calls` | array of entries, at least one | required | The forbidden calls. |

Each entry:

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `paths` | array of glob, at least one | required | The files the entry covers, relative to the project root; `*` does not cross `/`. |
| `members` | array of names, at least one | required | The members nobody may call there, compared exactly. |
| `receivers` | array of names | `[]` | The receivers whose members are meant, compared exactly; empty for any receiver. |
| `help` | string | required | What to do instead, printed as the finding's help. |

An empty or repeated glob or name, a name that is not an identifier (`this.dataSource`), a glob that
does not parse and an empty `help` are configuration errors. So a member whose name is not an
identifier, such as `x["find-all"]()`, cannot be forbidden. The rule is in no preset, because it
means nothing without its options.

```toml
[rules."typescript/forbidden-calls"]
level = "error"

[[rules."typescript/forbidden-calls".options.calls]]
paths = ["src/reports/**"]
members = ["query"]
receivers = ["dataSource", "manager", "queryRunner"]
help = "write the statement with the sql tag, which binds its parameters"
```

## Example finding

`src/reports/store.ts`:

```ts
const rows = await this.dataSource.query(text);
const { query } = this.manager;
```

```text
error typescript/forbidden-calls#call src/reports/store.ts:1
  src/reports/store.ts calls dataSource.query, which is forbidden in src/reports/**
  help: write the statement with the sql tag, which binds its parameters
error typescript/forbidden-calls#reference src/reports/store.ts:2
  src/reports/store.ts reads manager.query without calling it, and its call is forbidden in
  src/reports/**
  help: write the statement with the sql tag, which binds its parameters
```

The target of `#call` and `#reference` is `<path>:<receiver>.<member>`
(`src/reports/store.ts:dataSource.query`), or `<path>:<member>` when the receiver has no name, so an
exception accepts one receiver's member in one file and not the whole file. The target of
`#unused-path` is the glob.

## How to fix it

Do what the finding's help says. For `#unused-path`, correct the glob to where the files are now, or
remove it.
