# T-093: the arguments of an exception's message-factory call can be required to be static

| Field | Value |
| --- | --- |
| Status | reviewed and mended, waits for the last farm round |
| Release | the next release of the `nestjs` plugin |
| Writer | a writer session on `task/T-093-static-message-arguments` |
| Reviewer | a session that did not write it; the lead decides after one fix round |
| Depends on | - |
| Touches | `plugins/nestjs/src/rules/semantics/wrappers`, `plugins/nestjs/tests/wrappers.rs`, `plugins/nestjs/rules/wrappers.md`, `plugins/nestjs/CHANGELOG.md`, this task file |

## Goal

`nestjs/wrappers#raw-nest-exception` asks that the first argument of a Nest exception is a call of the message
factory. It does not look at what the factory is given. `ErrorString({ entity: Book, property: field, type })` with
`field` and `type` from a request passes, and builds an error code at run time that no catalogue lists.

## Required outcome

1. A new aspect of `nestjs/wrappers` reports a factory call, the message of a Nest exception, that is given a value
   which is not static. It has its own finding text and its own key, so a justified case can be an exception.
2. **It is off until a project turns it on by an option.** Without the option the findings, texts and keys of the
   plugin are the same as in 0.3.9. Code in use has such calls, and an update must not bring findings nobody asked for.
3. Static is: a literal (a template without a substitution too), an enum member, a class identifier, and an object
   or array literal of static values, each also when reached through what the rule follows today (`const` bindings,
   imports, re-exports, frozen object literals) and, for a value inside the message, through object literals that are
   not frozen. A spread is static when what it spreads is. A conditional
   expression whose two results are static names a closed set of codes, and the design says whether it passes.
4. Everything else is not static: a parameter, a `let`, a call, a property of `this`, a template with a substitution.
   A value the rule cannot follow is not called static, and the finding says which argument it is about.
5. A call reached through a constant is judged once, where it is written, however many exceptions use it.
6. The rule stays as fast as it is: a project without the option pays nothing.

## To settle in the design

- The name of the aspect and of the option, and the option's form. The existing `message-factory` table is a natural
  place for it.
- The target of the finding: what stays the same when lines above it move, as for `raw-nest-exception`.
- Enum members and classes of packages and of files outside the source root, which the rule cannot open: an import
  of a value that is used as `Name.MEMBER` or `Name`.
- A conditional, `??`, `as const`, `satisfies` and computed keys.
- A throw helper whose parameter is the whole message: what is said, and where.

## Proof

- Tests for each form of points 3 and 4, for the option being off, for one report of a shared constant, and for an
  exception that names the finding.
- A comparison, outside this repository, of the built plugin with 0.3.9 on trees in use: with the option off there is
  no difference; with it on, each finding of a sample is looked at.
- The full round is green.

## Design

Read from the code of 0.3.9. No product code is written before the lead's yes.

### 1. Names

| Thing | Name | Form |
| --- | --- | --- |
| Aspect | `dynamic-message-argument` | named for what is wrong, as `raw-nest-exception` is |
| Option | `static-arguments` in the table `message-factory` | boolean, default `false` |

```toml
[rules]
"nestjs/wrappers" = { level = "error", options = { message-factory = { static-arguments = true } } }
```

`package` and `name` keep their defaults when only `static-arguments` is set. The new aspect stands in the rule's list of aspects also
when the option is off; it then has no findings.

### 2. What is judged

The call that `raw-nest-exception` accepts: the first argument of a Nest exception, written there or reached through constants. That
check finds the call today and answers yes or no; it will return the call and its file. Every argument of the call is judged, also a
second one and a positional one. Other arguments of the exception, such as `{ cause }`, are not.

A construction without a factory message stays a `raw-nest-exception` and gets no second finding.

### 3. What is static, form by form

Parentheses, `as const`, `as T`, `satisfies T`, `<T>x` and `x!` are looked through: they change no value. So `field as EField` is what
`field` is.

| Form | Static |
| --- | --- |
| string, number, boolean, `null`, bigint and regular expression literals; a number with a sign; a template without a substitution; the global `undefined` | yes |
| an enum member, `EBook.MISSING` or `EBook["MISSING"]` | yes |
| a class by its name, or a `const` that holds a class expression | yes |
| an object literal | when each value is, and each computed key |
| an array literal | when each element is; a hole is |
| `...x` in an object, an array or the arguments | when `x` is |
| a built-in `Object.freeze(x)` | when `x` is |
| a name or a property read, `SHELF.FIELD`, `...SHELF.FIELD.MISSING` | when what it leads to is, see section 4 |
| `a ? b : c` | when `b` and `c` are; `a` is not looked at |
| `a ?? b`, `a \|\| b`, `a && b` | when both sides are |
| a parameter, a `let` or `var`, a loop or `catch` variable | no |
| a call, `new`, `await`, a tagged template, a function, a method or an accessor of an object literal | no |
| `this`, a property of it, a static property of a class | no |
| a template with a substitution, `"a" + b` and every other operator, also over literals | no |
| a choice by a key that is not a literal, `SHELF[kind]`, `EBook[key]` | no |
| anything the rule cannot follow | no |

**A conditional passes.** The aspect exists so that every code can be found in the source. `open ? EBook.OPEN : EBook.SHUT` adds two
codes, both written there, and a catalogue can list them. To report it would make people write the same exception twice under an `if`,
which says nothing more. The same reason holds for `??`, `||` and `&&`, with both sides judged because either can be the result.

**A choice by key does not pass**, though the values of a written map are a closed set too: the key may be missing, and then the code
is built from `undefined`. A conditional has no such hole.

**A sum or a template over constants does not pass**, though its value is fixed: its text stands nowhere in the source, so a search
for the code does not find it.

### 4. What is followed, and what a name leads to

As today: `const` bindings, object destructuring, property reads with literal names, imports and re-exports below the source root. Two
things are added for this aspect alone.

- **Object literals need not be frozen.** For the message itself the rule asks for `Object.freeze`. For a value inside the message a
  property of `const SHELF = { … } as const` or of a plain `const` object literal is read too: code in use declares such constants in all
  three ways, and whether constants are frozen is not the business of this aspect. The last property of the name counts; a spread or a
  computed key after it makes the read one that cannot be followed.
- **Enums and classes have an answer.** Today an enum, a class and a parameter all end as "unresolved". With the option on, the
  follower says that a name leads to an enum, to a class, or to an import it cannot open. A class or an enum that is merged with an
  interface or a namespace of the same name is still one.

**An import the rule cannot open** is a package, a file outside the source root, or a file that is not a `.ts` source. `Name` and
`Name.MEMBER` of it are static; anything deeper, `Name.FIELD.MISSING`, is not. Such a name cannot be told from an enum or a class, and the
enum of the factory's own package, used in nearly every call, is one of them. What is let through by this is an imported object whose
property changes at run time, `settings.field`; an import is never a value of a request. For a package of `package-exports-file` a name
that the file does not list is no export, and is not static.

The names an import brings through `import * as x` count from the name after `x`: `x.EBook.MISSING` is static, `x` alone is not.

### 5. The finding

One finding for each call, however many of its values are not static, so that one exception is enough for one call.

```text
<path>:<line> <factory> is called with non-static <values>; use a literal, an enum member or a class for each
```

```text
src/modules/book/service.ts:12 ErrorString is called with non-static property, type; use a literal, an enum member or a class for each
```

Help: `write the values where the exception is constructed; a conditional between static values is static`.

`<values>` are in source order, joined by a comma and a space:

| The value stands | It is named |
| --- | --- |
| in an object literal that is the first argument | by its key: `property`, and deeper `entity.name` |
| in an object literal that is a later argument | `argument 2.name` |
| as an argument itself | `argument 1` |
| in an array literal | `fields[0]` |
| in a spread | `...` and what is spread in canonical form: `...source` |
| as a computed key | the key in canonical form in brackets: `[key]` |

A value reached through a constant is named by its place in the call, not by what is wrong in the constant: `type` for `type: SHELF.TYPE`.
In a conditional the value is named once, also when both results are not static.

- **Place.** The line where the call starts, in the file where it is written. For a message in a constant that is the constant's file.
- **Once.** A call is remembered by its file and its position, so a shared constant gives one finding for all exceptions that use it.
- **Key.** `<scope>: <values>`, such as `BookService.reject: property, type`, with the scope of section 6, or the factory's name where there is
  none. The values are in the key so that a baseline entry for one bad value does not also accept a second one that is added later.

### 6. The target

```text
<path>: <scope>[ catch][ parameters <name>[, <name>]]: <call>
```

```text
src/modules/book/service.ts: BookService.reject parameters field: ErrorString({ entity: Book, property: field, type: EBook.INVALID })
```

The grammar is the one of `raw-nest-exception`, with the factory's call in canonical form in place of the construction, and the factory's
export name as the callee. Scope, `catch`, the parameters and the line form `<path>:<line>: <call>` for a call that reads another local binding
are the same. It names the call and not the exception, because a shared call has no one exception.

One scope is added, for this aspect only: a call in the value of a top-level `const` has that constant's name as its scope,
`src/modules/book/constant/message.constant.ts: BOOK_MESSAGE: ErrorString({ … })`. Without it every shared message would have the line
form, which moves when a line is added above. The targets of `raw-nest-exception` do not change: there such a construction keeps the line form.

An exception for this aspect changes nothing else in the rule. The rule reads its exceptions' targets to decide what is no throw-only
construction, and a target that holds no construction never matches there.

### 7. Throw helpers

| Helper | What is said |
| --- | --- |
| `fail(message: string) { throw new BadRequestException(message); }` | `raw-nest-exception` at the helper, as today. The new aspect says nothing: there is no factory call in it, and a call that is given to `fail(…)` is not seen as the message of an exception. |
| `fail(field: string) { throw new BadRequestException(ErrorString({ entity: Book, property: field, … })); }` | the new aspect at the helper, `non-static property`, also when every caller passes a literal. `throw-only-error` is reported beside it as today. |

### 8. What stays unseen (for the page)

- A factory call that is not the message of a Nest exception the rule knows: one that is logged, returned, given to a helper, or given to an
  exception class of the project's own.
- Everything about a construction that an exception of `raw-nest-exception` accepts.
- A constant object that is changed after it is declared, and an import that cannot be opened and is no enum or class.
- Whether an enum has the member, and whether a catalogue lists the code.

### 9. Cost with the option off

The check for a factory message does the same steps and returns the call instead of `true`. Then one boolean is tested. The follower gives
its new answers only when it is made with the option on; else an enum or a class is "unresolved" at the same step as today, so no further
file is read and no finding can differ.

With the option on, each followed value is judged once in a run and remembered by file, position and properties. That also ends cycles and
keeps constants that use each other from being read again and again. No file is parsed that the rule does not parse already.

### 10. Code

| File | Change |
| --- | --- |
| `wrappers/mod.rs` | the option, the aspect, the finding, the calls already judged |
| `wrappers/exception.rs` | `factory_message` returns the call and its file; the test for a built-in `Object.freeze` becomes a function that two places use |
| `wrappers/provenance.rs` | the answers "enum or class" and "import that cannot be opened", given only with the option on |
| `wrappers/arguments.rs` (new) | what is static, and the names of the values that are not |
| `wrappers/target.rs` | the scope and the parameters for a call too, and the scope of a top-level `const` for it |
| `canonical.rs` | prints a call in canonical form |

With the option on, `raw-nest-exception` and `throw-only-error` have the same findings as without it: both take the new answers for
"unresolved", and where star re-exports disagree the result stays unresolved.

### 11. Tests

In `tests/wrappers.rs`, on synthetic services:

1. Off: a service with every non-static form has no finding without the option and with `static-arguments = false`.
2. On, silent: each static form of section 3; enum and class declared in the file, imported, re-exported by name and by star, default and
   namespace imports, merged with an interface; `Name` and `Name.MEMBER` of the factory's package, of another package and of a file outside
   the source root; `{ name: "X" }`, `{ name: SHELF.FIELD }`, `...SHELF.FIELD.MISSING`; constants that are frozen, `as const` and plain.
3. On, found, each with its exact text: each non-static form of section 3; a cast of a parameter; a conditional with one static result;
   `Name.FIELD.MISSING` of a package; a constant whose value is a call; a constant that refers to itself.
4. The names of the values: several in one call, nested, positional, second argument, array, spread, computed key.
5. A shared constant: two services that use it give one finding, in the constant's file, with the constant's name in the target.
6. The target: a method, `catch`, a parameter, a local variable in the line form; the same target after a line is added above.
7. An exception that names the finding: its target equals the finding's, and `throw-only-error` of the same method stays.
8. The two helpers of section 7.
9. `raw-nest-exception` and `throw-only-error` have the same rows, targets and keys with the option on and off.
10. A renamed factory, `message-factory = { package, name, static-arguments }`, and its name in the text.

In `canonical.rs`: a printed call read back gives the same text.

### 12. For an existing user

Nothing changes until the option is set. The changelog's entry says that the aspect is new and off, how to turn it on, and that a
project which turns it on should expect findings in code that passes today.

### Open questions, as they were asked

1. Names: `dynamic-message-argument` and `message-factory.static-arguments`. Yes?
2. An import that cannot be opened: `Name` and `Name.MEMBER` pass for every package. The stricter form passes only the factory's package and
   reports the others. I recommend the first: an enum of a shared package is as good as one of the project.
3. Object literals that are not frozen are read for values. I recommend it, though the outcome above speaks of frozen ones only.
4. A call that reads a local variable has the line form as its target, as for `raw-nest-exception`, and such calls will be common here. An
   exception for one must be renewed when lines move. I recommend to keep one grammar for both and not to name local variables.
5. One finding for a call, not one for each value. I recommend it: one exception for one call.

### The lead's answer

Yes to the design, to its five questions, to the scope of a top-level `const` and to conditionals. With it:

1. The page says under what stays unseen that `settings.field` of a package passes, and gives the reason why a conditional passes.
2. Required outcome 3 now says that constants which are not frozen are read.
3. The page says that a call which reads a local variable has a target with a line, and that a parameter or a constant gives one that stays.
4. Off means equal: the rows are compared with the option absent, `false` and `true`.
5. A cycle or a very deep chain of constants ends in an answer. The code says what bounds the depth, and a cycle of two constants in two
   files is tested.

## Review

The review of 91fe3710 said: merge after fixes, and nothing changes with the option off. In the one fix round:

- `binding` is under the limit of lines again; the reader of a destructured name moved out.
- A constant that shares its name with a type alias, an interface or a namespace of types is followed. Before, it was reported.
- An answer that a limit of depth cut short is not remembered, so a value is judged alike whatever was asked before. Once a limit is met,
  no more of the values above it is read: without the memory a constant that reads another twice would otherwise be read without end.
- The page lists fixed values that are reported all the same, and two more that stay unseen. None of them is fixed in the code.
- Tests for these and for the forms the review named.

## Resume point

The fix round is done. Next: the full farm round on the tip, then the lead merges.
