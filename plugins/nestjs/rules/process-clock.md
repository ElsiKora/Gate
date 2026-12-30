# `nestjs/process-clock`

Every read of the process clock lies below a registered clock owner.

## What it checks and why

When a value's time must come from one clock, a database's for example, a check cannot follow the
value through the code. What it can see is where the process clock is read. The options register
who may read it: each clock owner is a source root with its classes and the decision that admits
it. A new read anywhere else fails, so taking the time from the process is a reviewed choice, not a
habit of a call site.

The sources are the `.ts` files below `layout.source-root` (not `.d.ts`), outside the folders of
`[languages.typescript] skip-folders`, that match no glob of `exempt`. By default `exempt` holds
`**/*.spec.ts` and `**/*.test.ts`: test files beside the sources do not run in the product, and one
exception per read in them would be noise. An empty `exempt` scans every file. A file belongs to the
owner with the deepest root that contains it; roots may nest.

The global `Date` is the name `Date` that no binding in scope shadows (no class, import, parameter,
variable or function of that name), read as a value, bare or as the member `Date` of the unshadowed
`globalThis`, static or by a string key (`globalThis.Date`, `globalThis["Date"]`). Parentheses,
`as`, `satisfies` and `!` are looked through. A read is:

- a reference to the member `now` of the global `Date`, static or by a string key, **called or
  not**: `Date.now()`, `Date.now?.()`, and also `const now = Date.now` or `items.map(Date.now)`,
  since a held reference reads the clock later;
- `new Date` with no argument: `new Date()`, `new Date`;
- a call of the global `Date`, **with any arguments**: `Date()` and `Date(value)` both return the
  current time as a string;
- a reference to a global path of `reads`, called or not, matched the same way: its first segment
  the global, each further segment a member, static or by a string key, a last `*` any member.

A held reference and a call of `Date` with arguments count because both read the clock. A write,
a `delete` and a `typeof` of `Date.now` count as reads too: `Date.now = () => 0`, `delete Date.now`
and `typeof Date.now === "function"` each touch the clock, and the rule fails closed. When one is
meant, move it under an owner root, or into a file that `exempt` matches.

These are no reads: `new Date(value)`, `new Date(0)`, `Date.parse(...)`, `Date.UTC(...)`, a
local or imported `Date`, `Date` in a type (`: Date`, `typeof Date.now` in a type), and a member
`now` of anything other than the global `Date` (`clock.now()`, `this.Date.now()`).

The aspects:

- `#unowned-read`: a read in a file below no owner root. Reported at the read, one finding per
  read; the key is the read's form and its count in the file (`Date.now#2`).
- `#unused-owner`: an owner whose root owns no file with a read; with nested roots, the files the
  deeper root owns are not the outer owner's. Reported in the options file at the owner's line;
  with inline options at the project's own `gate.toml` without a line, or without a location in a project
  that only profiles of the root describe. The host does not say where inline options came from, so those a
  profile gives to a project with a `gate.toml` of its own are placed at that file too.
- `#unknown-class`: an owner names a class outside `owner-classes`. Reported at the owner's line.
  The owner still owns its root, so its reads are not reported a second time. Unlike
  `nestjs/notification-egress`, where such a class stops the run, here it is a finding.

The run stops on options that contradict themselves: an empty or repeated owner class, an owner
with no class or a repeated one, a root that is not a unique folder below the source root ending
with `/`, a `reads` entry that is no dotted path of a global, is repeated or starts with `Date` (its
reads are built in) or `globalThis` (the `globalThis` form of every read counts already), an empty,
repeated or invalid glob of `exempt`, a
`decisions` index that is not tracked, or a decision that the index does not list as `accepted`.

A file that cannot be parsed is skipped; `typescript/parse` reports it.

### What it does not see

- A clock read through a value that holds `Date` or one of its members under another name:
  `const D = Date; new D()`, `const { now } = Date; now()`, a parameter that is passed the global.
- A local binding named `Date` that holds the global: `const { Date } = globalThis` or
  `const Date = globalThis.Date`, and then `Date.now()` or `new Date()`. The binding shadows the
  global, so its reads are no reads.
- A subclass: `class Clock extends Date {}` and then `new Clock()`.
- Indirect construction and calls: `Reflect.construct(Date, [])`, `new Date(...[])`,
  `Date.call(null)`, `Date.apply(null, [])`, `Reflect.apply(Date, null, [])` and `(0, Date)()`.
- A member reached by a template-literal key: ``Date[`now`]``, ``globalThis[`Date`]``.
- The global reached other than bare or through `globalThis`: `global.Date`, `window.Date`,
  `self.Date`, `globalThis[key]` with a computed key; code in `eval` or `Function` strings.
- APIs that read the clock without naming it: `new Intl.DateTimeFormat().format()` with no
  argument, timers, and globals that `reads` does not list (`performance.now`, `process.hrtime`
  and `Temporal.Now.*` are off by default).
- Library clocks (`dayjs()`, `DateTime.now()` of luxon): imported bindings, not globals, which
  `reads` does not cover.
- Files the rule does not scan: outside `layout.source-root` (a test or script folder there, for
  example), `.d.ts`, `.js`, skipped folders and dependencies; and below the source root, the files
  `exempt` matches, by default the specs and tests (`*.spec.ts`, `*.test.ts`).

Scope: project. Language: `typescript`. Reads history: no. Aspects: `unknown-class`,
`unowned-read`, `unused-owner`. Findings carry no target. The rule is in no preset; a project
enables it with its own options.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `owner-classes` | list of strings | required | The closed set of owner classes, each once. |
| `owners` | list of `{ root, classes, decision }` | required | The clock owners: a root folder ending with `/`, its classes and the decision that admits it. |
| `reads` | list of strings | `[]` | Further reads, each a dotted path of a global: `performance.now`, `process.hrtime`, `Temporal.Now.*`. |
| `exempt` | list of globs | `["**/*.spec.ts", "**/*.test.ts"]` | Files the rule does not scan, relative to the project root; `*` does not cross `/`. `[]` scans every file. |
| `decisions` | path | none | A Markdown decision index; without it every decision counts as accepted. Rows start with ``| `D-`` and have at least four cells, the status in the second. |

```toml
[rules]
"nestjs/process-clock" = { level = "error", options-file = "gate/options/nestjs/process-clock.json" }
```

```json
{
  "owner-classes": ["DATABASE_TIME", "SCHEDULER"],
  "owners": [{ "root": "src/infrastructure/clock/", "classes": ["DATABASE_TIME"], "decision": "D-0001" }],
  "reads": ["performance.now"],
  "decisions": "docs/decisions.md"
}
```

Every path option is relative to the project root and written in its normalized form: no `./`, `.`
or `..` segment and no doubled `/`; a file or folder has no trailing `/`, a path prefix keeps the one
it is written with. Another form stops the run with an error that shows the normalized form.

## Example finding

```text
error nestjs/process-clock#unowned-read src/modules/user/user.service.ts:4
  src/modules/user/user.service.ts reads the process clock through Date.now, but lies under no clock owner of the nestjs/process-clock policy; take the time from its owner, or register its root with a class and an accepted decision
```

## How to fix it

Take the time from the owner that the options register for it, or move the read under an owner
root. Register a new owner with its class and an accepted decision only when the process clock is
the right clock there. Remove owners the source no longer needs.
