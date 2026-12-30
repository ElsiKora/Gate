# T-162: The order of a database read does not hang on the order of object keys

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, not released yet) |
| Release | a later `nestjs` |
| Writer | a writer session on `task/T-162-order-of-a-database-read` |
| Reviewer | an independent review session |
| Depends on | T-156 merged (both touch `plugins/nestjs`) |
| Touches | `plugins/nestjs` (a new rule, its page and tests, the README), `plugins/nestjs/CHANGELOG.md`, `docs/guide/plugins.md`, `docs/plan.md`, this task file |

## Goal

`TypeORM` sorts by the first key of `order` first. A common lint rule sorts the keys of every object by the
alphabet, and its automatic fix changes the read without a word: `order: { stepPosition: "ASC", accountId:
"ASC" }` becomes account first. A consumer read wrong rows for that reason, and another showed a list in the
wrong order. No test had seen either.

The rule goes by structure and not by names: in a read, an `order` that is an object literal with two keys or
more is reported. An order of several keys is written as a list of steps with one key each, and one function
of the project turns the list into the object.

What no rule can tell is whether the written order is the right one.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Cover:
   - **Which calls.** The reads of a `TypeORM` repository and entity manager, and those of the services that
     `@elsikora/nestjs-crud-automator` builds. How the rule knows such a call without types, and what an
     `order` of something else looks like, so that it is not reported.
   - **Which forms.** An object literal in place, one behind a constant of the file, a spread, nested
     objects for the order of a relation, a computed key, and `orderBy({ ... })` of a query builder.
   - **The way out.** The form the finding asks for, and how the function that builds the object is not
     reported itself. Say whether the project names that function in an option.
   - Measured read-only on real services, with counts only recorded here.
2. After the lead's yes, implement it. Fixtures: each form above, a pass with one key, a pass with the list,
   and an `order` that is no read.
3. Say in the design whether a preset turns the rule on. Existing services have such literals.

## Design (2026-12-30, accepted by the lead)

The rule is `nestjs/typeorm-read-order`. It has one aspect (`""`), scope project, language `typescript`.

### What `TypeORM` does

`find` walks the keys of `order` as the object holds them and calls `addOrderBy` for each, and it goes into
the object of a relation or an embedded entity at that point (`SelectQueryBuilder.buildOrder` of 1.1.2). So
the keys at every level count. A `{ direction, nulls }` object is the value of one column.

### Which calls are a read

By the method's name and the argument's place, as `nestjs/typeorm-lock-owner` does it, with the repository
left out: this rule does not need it.

| Call | Where the options are |
| --- | --- |
| `R.<m>(options)`, `M.<m>(E, options)`, `<m>` one of `find`, `findAndCount`, `findOne`, `findOneOrFail` | first or second argument |
| `S.<m>(options)`, `<m>` one of `get`, `getList`, `getMany`: the services the automator builds | first or second argument |
| `<chain>.setFindOptions(options)` | first argument |
| `<chain>.orderBy({ ... })` | the first argument is the order itself |

`count` and `exists` take the same options, but their answer has no order, so they are left out.

The options are followed through parentheses, `as`, `satisfies`, `!`, both branches of a conditional, a
spread of an object into the literal, and a `const`. Only the property named `order` of such an object is
read. An `order` anywhere else is not: the options of a route, an argument of `save`, what a test expects of
a double.

What an `order` of something else looks like when it does stand in such a call (`client.get({ order: { sku:
"A-1", quantity: 2 } })`): a value in it is no direction. A string other than `ASC` and `DESC` in any case,
a number other than `1` and `-1`, a boolean, `null`, a list, a template with a value in it, a function or a
`new` expression says that the object is no order, and it is not reported. A name or a call as a value says
nothing, so such an object in a read is reported.

### Which forms are reported

An order is counted in columns: each key is one, the object of a relation counts its own keys, and
`{ direction, nulls }` is one. Two columns or more in one object are a finding.

| Form | Answer |
| --- | --- |
| `order: { createdAt: "ASC", id: "ASC" }` | finding |
| `order: { author: { name: "ASC", id: "ASC" } }` | finding: two columns of a relation |
| `order: { author: { name: "ASC" } }`, `order: { createdAt: { direction: "ASC", nulls: "LAST" } }` | passes, one column |
| `order: { ["createdAt"]: "ASC", id: "ASC" }`, `order: { [column]: "ASC", id: "ASC" }` | finding: a computed key is a column |
| `order: { ...base, id: "ASC" }` | finding, also when `base` is not known |
| `order: { ...base }`, `base` not known | passes, unseen |
| `order: isNewest ? { createdAt: "DESC", id: "ASC" } : { id: "ASC" }` | finding: each branch is read |
| `order`, `order: ORDER`, `order: BOOK_CONSTANT.ORDER` | the object behind the `const` is read, in this file or behind an import that resolves to a file below `roots` |
| `order: anyFunction(...)` | passes, unless an argument, or an element of a list in one, is an object of two or more columns whose every value is written as a direction |
| `.orderBy({ "book.createdAt": "ASC", "book.id": "ASC" })` | finding; `{ order, nulls }` is one column |

The task asks for a constant of the file. An imported one is added because `nestjs/constant-files` sends a
service's constants to files of their own, so an order moved there would leave the rule's sight. The rule
follows the exports itself: `Sources::owner` of `gate-typescript` answers for classes, functions and aliases,
and has no owner for a `const` that holds an object.

### The way out

One function of the project takes a list of steps with one key each and builds the object:

```ts
order: orderSteps([{ stepPosition: "ASC" }, { accountId: "ASC" }]);
```

The rule names no function and has no option for one. A call is no object literal, so any function passes,
`Object.assign({ a: "ASC" }, { b: "ASC" })` and `Object.fromEntries` too. The function itself has no literal
of two columns and is in no read, so it is not reported. The check of the arguments is what keeps the way out
honest: `orderSteps([{ stepPosition: "ASC", accountId: "ASC" }])` has the same fault and is a finding.

The rule's page gives such a function. A plain `Object.assign({}, ...steps)` is not enough for it: two steps
of one relation replace each other, and `author.name`, `id`, `author.id` cannot be said in one object at
all. The function on the page joins neighbouring steps of a relation and throws for a key that comes back
after another one, and for a step with more than one key.

For a query builder the way out needs no function: `orderBy` for the first column, `addOrderBy` for each next.

### Findings

At the line of the `order` property; for `orderBy` at the method's name; when the options come from another
file, at the read. One place is reported once, however many reads use it.

| Case | Text |
| --- | --- |
| object | `<path>:<line> gives the order of a read as one object of several columns, so sorting its keys changes the read.` |
| argument of a call | `<path>:<line> builds the order of a read from an object of several columns, so sorting its keys changes the read.` |
| `orderBy` | `<path>:<line> gives orderBy one object of several columns, so sorting its keys changes the read.` |

Help, in the same order: "pass a list of steps with one key each to a function that builds the object, such
as orderSteps([{ createdAt: \"ASC\" }, { id: \"ASC\" }])"; "give each step one key"; "call orderBy for the
first column and addOrderBy for each next one".

The key is the enclosing function and the columns as they are written: `BookService.list:createdAt,id`, a
relation's as `author.name`, a computed key as `[column]`, an unknown spread as `...base`. So a project that
starts with a baseline still hears when a fix sorts an order the baseline holds: the key is another one.
Findings carry no target.

### Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `roots` | list of paths | `[layout.source-root]` | The folders whose tracked `.ts` files are read. Add the test root to hold tests to it as well. |
| `read-methods` | list of strings | `[]` | More methods whose first or second argument is a find-options object, such as a read helper of the project. The built-in ones stay: the option adds, it does not loosen. |

### Presets

None turns it on. It is the first rule whose finding asks for a function the project has to write, existing
services have such orders, and an update should not turn a build red. It joins the rules left out of the
presets, with that reason in the guide and in `tests/presets.rs`. A project turns it on by name and takes a
baseline for what it has. For an existing user nothing changes.

### Measured

On exports of three services, with a throwaway script that parses the files and follows this design (except
that it only counts orders behind an import, and found none):

| | Sources | Tests |
| --- | --- | --- |
| Reads with an `order` | 197 | 179 |
| One column | 150 | 153 |
| Reported | 42 | 26 |
| A call builds it (`Object.assign` of one-key objects) | 3 | 0 |
| A conditional of calls, behind a `const` | 2 | 0 |

- Every one of the 42 is an object in place in a database read; none is an `order` of something else.
- No `order` in a read holds a value that is no direction, so the screen for them cost no finding here.
- No spread, no nested relation, no order or options object of two columns behind a `const`, and no
  `orderBy({ ... })`: those forms are covered because they are the ways around the rule.
- 204 `order` objects of two keys or more stand in the options of generated routes. None is an argument of a
  read, and none is reported.

### What stays unseen

- Whether the written order is the right one.
- An order that a function returns, a parameter holds, a `let` holds, or an assignment sets
  (`options.order = { ... }`), and an unknown spread alone.
- A read through a method the rule does not know, a destructured method or `repository["find"]`.
- A list whose step takes its direction from a name: `orderSteps([{ createdAt: direction, id: direction }])`.
- The default order of an entity (`@Entity({ orderBy: { ... } })`). None of the three services has one.
- A file that does not parse; `typescript/parse` reports it.

### Tests

Each row of the table of forms, with its exact text, line and key. Then: each read method, the second
argument of an entity manager, `setFindOptions`, a method of `read-methods`; options behind a `const`, in a
conditional and in a spread; an order behind an import, a barrel and a member of a constant; one constant
used by two reads; a list with a step of two keys; the function of the page itself; an `order` that is no
read (a route's options, `save`, an expectation) and one with a value that is no direction; a file outside
`roots`; option errors; the key before and after a sort; the lists of the presets.

### Code

`plugins/nestjs/src/rules/semantics/typeorm_read_order.rs`. It shares `binding` and the function that names
the enclosing member with `typeorm_lock_owner`, whose modules open to the crate for that; nothing of that
rule changes.

### Decisions of the lead (2026-12-30)

An order behind an import is read. No preset turns the rule on. The default order of an entity stays unseen,
and the page says so. Added on the lead's points:

- Two reads with the same columns in one function have the same key and stay two findings, each at its line.
  A baseline entry accepts one finding, so a baseline holds one for each and a third is new.
- The page's function was run in Node on seventeen cases. It was not run against a database.
- The function has no type error against the types of `TypeORM` 1.1.2. The workstation has TypeScript 6.0.3 as
  a library without `tsc`, so a script of a few lines asks the library for what `tsc --project` reports:
  `node check.js <typescript.js> tsconfig.json`, exit 0, 0 diagnostics. The `tsconfig.json` has `strict`,
  `noUncheckedIndexedAccess`, `exactOptionalPropertyTypes`, `"module": "ESNext"`,
  `"moduleResolution": "Bundler"`, `"types": []`, `skipLibCheck`, `noEmit`, and `paths` that lead `typeorm`
  to the package. It checks the function's file as the page has it and this one beside it:

  ```ts
  import type { Repository } from "typeorm";
  import { orderSteps } from "./order-steps";
  interface Author { id: string; name: string }
  interface Book { id: string; createdAt: Date; author: Author }
  export async function read(repository: Repository<Book>): Promise<Book[]> {
    return repository.find({ order: orderSteps<Book>([{ createdAt: "DESC" }, { author: { name: "ASC" } }, { id: "ASC" }]) });
  }
  // @ts-expect-error an unknown column
  export const wrong = orderSteps<Book>([{ titel: "ASC" }]);
  ```

  Without the `@ts-expect-error` line the same command exits 1 and names `titel`, so the types were read.
- A file without a syntax tree is left to `typescript/parse`, as in the plugin's other rules, and the rule has
  no budget of its own.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `nestjs` component.
- No tag is pushed. The lead releases.

### The review of `9dcea8e6` (2026-12-30)

One major, five minors, four nits, all taken. What changed in the behaviour since the design:

- `Object.freeze` of the global `Object` is followed, for a constant, a member, the options and the order.
- A member is followed by a string key as well (`BOOK_ORDERS["newest"]`).
- An `order` that a later spread certainly replaces is not read, as one that a later property replaces.
- A key that comes twice through a spread keeps its first place and takes the last value, a relation too.
- Options that are one of two imported constants give a finding for each. The two sides of one `order` stay
  one finding, whose key now lists the columns of both, so a sort of either changes it.

The second look said merge, with three minors, taken as well: a file's own export hides the same name of a
star, the two sides of an `orderBy` are both in the key, and the page names an exported namespace and the
shorter side of a spread as unseen.

## Results of the final round

- **The short run on `67f99b13`**: clippy exits 0, and 492 tests pass, none fails. The run before it, on `9dcea8e6`, had
  shown that no order behind an import was seen.
- **The independent review of `9dcea8e6`**: fix first, one major point (`Object.freeze` hid an order), five minor and four small
  ones. All are taken in, and so are the three minor points of the second look.
- **The full round on `49e25cf8`**, joined with the other tasks of the batch (2026-12-30, on the farm): fmt, clippy, `cargo deny`, the release
  build, the components of all 13 plugins and every test of the workspace exit 0; tests passed 2199 failed 0 ignored 7.

## Resume point

2026-12-30: merged by the lead. The release is `nestjs` 0.3.8 (T-174).
