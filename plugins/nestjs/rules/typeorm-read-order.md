# `nestjs/typeorm-read-order`

The order of a database read does not hang on the order of object keys.

## What it checks and why

`TypeORM` sorts by the first key of `order` first. A lint rule that sorts the keys of every object, and its
automatic fix, therefore change the read without a word: `order: { stepPosition: "ASC", accountId: "ASC" }`
becomes account first. Nothing fails; the read returns other rows, or the same rows in another order. So an
order of several columns is written as a list of steps with one key each: such a lint rule sorts the keys of
an object, and leaves the elements of a list where they are.

`TypeORM` walks the keys of `order` as the object holds them, and goes into the object of a relation or an
embedded entity where it meets it. This was read from `SelectQueryBuilder.buildOrder` of `TypeORM` 1.1.2.
So the rule counts columns at every level: each key is one, the object of a relation counts its own keys,
and `{ direction, nulls }` is the value of one column. An object of two columns or more is a finding.

It reads every tracked `.ts` file below `roots` (declaration files and the folders of
`[languages.typescript] skip-folders` left out).

**Reads.** The rule knows no types. The method's name and the argument's place make a call a read:

| Call | Where the options are |
| --- | --- |
| `<x>.<m>(...)`, `<m>` one of `find`, `findAndCount`, `findOne`, `findOneOrFail` (a repository, an entity manager), `get`, `getList`, `getMany` (a service the automator builds) or `read-methods` | the first or second argument |
| `<x>.setFindOptions(options)` | the first argument |
| `<x>.orderBy({ ... })` of a query builder | the first argument is the order itself |

`count` and `exists` take the same options, but their answer has no order. Only the property `order` of the
options is read. The options and their `order` are followed through parentheses, `as`, `satisfies`, `!`,
`Object.freeze`, both sides of a conditional and of `??`, `||` and `&&`, spreads into an object literal,
`const` bindings, members of object literals (`BOOK_CONSTANT.ORDER`, `BOOK_ORDERS["newest"]`), and imports of
a top-level `const` or a default export. An import is followed when the file that declares the value and
every barrel on the way are below one of the `roots`; they need not be below the same one. An `order` that a
later property or a later spread certainly replaces is not read.

**Forms.**

| Form | Answer |
| --- | --- |
| `order: { createdAt: "ASC", id: "ASC" }` | finding |
| `order: { author: { name: "ASC", id: "ASC" } }` | finding: two columns of a relation |
| `order: { author: { name: "ASC" } }` | passes |
| `order: { createdAt: { direction: "ASC", nulls: "LAST" } }` | passes |
| `order: { [column]: "ASC", id: "ASC" }` | finding |
| `order: { ...base, id: "ASC" }` | finding, also when `base` is not known |
| `order: ORDER`, `order` | the object behind the `const` or the import is read |
| `order: orderSteps([{ createdAt: "ASC" }, { id: "ASC" }])`, or any other call | passes |
| `order: orderSteps([{ createdAt: "ASC", id: "ASC" }])` | finding: an argument, or an element of a list in one, is an object of several columns, each written as a direction |
| `.orderBy({ "book.createdAt": "ASC", "book.id": "ASC" })` | finding; `{ order, nulls }` is one column |

**What is no order.** An object with a value that is no direction is not reported, so
`client.get({ order: { sku: "A-1", quantity: 2 } })` passes: a string other than `ASC` and `DESC` in any
case, a number other than `1` and `-1`, a boolean, `null`, a list, a template with a value in it, a function or
a `new` expression. A name or a call can be a direction, so an object with such values in a read is reported.

The finding is at the `order` property; for `orderBy`, at the method's name; when the options stand in
another file, at the read's method name. One `order` property is one finding, however many reads of its file
use the options it stands in. A constant that holds the order itself is reported at each `order` that names
it.

Each finding's key is the enclosing `Class.member` or named function (`module` at the top level) and the
columns as they are written, such as `BookService.list:createdAt,id`; the columns of several objects, as the
two sides of a conditional give, are joined with `|`. When a fix sorts the keys of an order
the baseline holds, the key changes and the order is reported again. Two reads with the same columns in one
function have the same key and stay two findings, each at its line; a baseline holds one entry for each, so a
third is new.

Scope: project. Language: `typescript`. Reads history: no. One aspect (`""`). Findings carry no target. No
preset turns the rule on: its finding asks for a function the project writes itself.

### What it does not see

- Whether the written order is the right one.
- The default order of an entity, `@Entity({ orderBy: { ... } })`.
- An order that a function returns, or that a parameter, a `let`, a destructured name or a class member
  holds; one that is assigned (`options.order = { ... }`); and an unknown spread alone (`{ ...base }`).
- An order behind a namespace that is exported (`export * as Orders from "./order"`).
- A sort of the shorter side of a spread with two sides (`{ ...(isNewest ? A : B), id: "ASC" }`): the finding
  and its key take the columns of the longer side, or of the second when both are as long.
- A member with a computed key (`BOOK_ORDERS[sort]`), and one that a later spread or computed key of its
  object could replace.
- A read through a method the rule does not know, a destructured method or an element access
  (`repository["find"]`).
- A step with several keys whose direction is a name: `orderSteps([{ createdAt: direction, id: direction }])`.
- A file without a syntax tree: one with a syntax error the parser cannot recover from, or one that is not
  UTF-8 text. It is left to `typescript/parse`. A file the parser recovered from is read. Constants, nested
  objects and spreads are followed eight deep. The rule has no budget of its own; a call that runs out of the
  plugin's limits fails the run and is no clean result.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `roots` | list of paths | `[layout.source-root]` | The folders whose tracked `.ts` files are read. Add the test root to hold tests to the rule as well. |
| `read-methods` | list of strings | `[]` | More methods whose first or second argument is a find-options object, such as a read helper of the project. The built-in ones stay. |

Paths are relative to the project root and in normal form. `roots` may not be empty, and `read-methods` may
not hold an empty name.

```toml
[rules]
"nestjs/typeorm-read-order" = { level = "error", options = { roots = ["src", "test"] } }
```

## Example finding

```text
error nestjs/typeorm-read-order src/modules/book/book.service.ts:12
  src/modules/book/book.service.ts:12 gives the order of a read as one object of several columns, so sorting its keys changes the read.
```

## How to fix it

Check first that the keys stand in the order the read needs: a fix may have sorted them already.

For a query builder, call `orderBy` for the first column and `addOrderBy` for each next one.

For a find, write the order as a list of steps with one key each, and let one function of the project build
the object:

```ts
await repository.find({ order: orderSteps<Book>([{ createdAt: "DESC" }, { id: "ASC" }]) });
```

The rule asks for no particular function. This one can be copied:

```ts
// order-steps.ts
import type { FindOptionsOrder } from "typeorm";

type Order = Record<string, unknown>;

/** Builds the `order` of a read from steps with one key each; the first step sorts first. */
export function orderSteps<Entity>(steps: ReadonlyArray<FindOptionsOrder<Entity>>): FindOptionsOrder<Entity> {
	const order: Order = {};

	for (const step of steps) {
		append(order, step as Order);
	}

	return order as FindOptionsOrder<Entity>;
}

function append(order: Order, step: Order): void {
	const [entry, ...others] = Object.entries(step);

	if (entry === undefined || others.length > 0) {
		throw new Error("A step of an order has exactly one key.");
	}

	const [key, value] = entry;

	if (key === "__proto__") {
		throw new Error("An order cannot name __proto__.");
	}

	if (!Object.hasOwn(order, key)) {
		order[key] = isNested(value) ? nested(value) : value;
		return;
	}

	const known = order[key];

	if (Object.keys(order).at(-1) !== key || !isNested(known) || !isNested(value)) {
		throw new Error(`An order cannot name ${key} again.`);
	}

	append(known, value);
}

function nested(step: Order): Order {
	const order: Order = {};
	append(order, step);

	return order;
}

/** Whether a value is the order of a relation, and not the direction of a column. */
function isNested(value: unknown): value is Order {
	if (typeof value !== "object" || value === null) {
		return false;
	}

	const keys = Object.keys(value);

	return keys.length === 0 || keys.some((key: string) => key !== "direction" && key !== "nulls");
}
```

It keeps what a plain `Object.assign({}, ...steps)` loses:

- **Two columns of a relation.** `[{ author: { name: "ASC" } }, { author: { id: "ASC" } }]` gives
  `{ author: { name: "ASC", id: "ASC" } }`. With `Object.assign` the second step replaces the first.
- **A key that comes back.** `[{ author: { name: "ASC" } }, { id: "ASC" }, { author: { id: "ASC" } }]` throws.
  One object cannot say it: `TypeORM` would sort by both columns of the author and then by `id`. Write such a
  read with a query builder. A column named twice throws as well.
- **A step with two keys, or none.** `[{ createdAt: "DESC", id: "ASC" }]` throws, since its keys could be
  sorted again.
- **The value of one column.** `{ createdAt: { direction: "DESC", nulls: "LAST" } }` is one step and stays as
  it is. An object whose only keys are `direction` and `nulls` is read as such a value, by the function and by
  the rule. So a relation with a column of its own named `direction` or `nulls` can be sorted by that column
  in one step, but the step cannot be joined with a neighbour of the same relation: the function throws.
- **The name `__proto__`.** An object drops it without a word, so the function throws.

A key that is a whole number, such as `{ 1: "ASC" }`, comes first in every JavaScript object, whatever the
steps say. No entity should have such a property.
