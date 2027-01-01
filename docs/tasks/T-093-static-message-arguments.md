# T-093: the arguments of an exception's message-factory call can be required to be static

| Field | Value |
| --- | --- |
| Status | open |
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
   imports, re-exports, frozen object literals). A spread is static when what it spreads is. A conditional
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

## Resume point

Not started.
