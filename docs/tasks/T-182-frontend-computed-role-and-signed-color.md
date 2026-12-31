# T-182: `native-controls` reads a role from a call, `colors` a sign before a cut

| Field | Value |
| --- | --- |
| Status | done (merged and measured 2026-12-31, not released yet) |
| Release | `frontend` 0.4.5 |
| Writer | a writer session on `task/T-182-frontend-computed-role-and-signed-color` |
| Reviewer | an independent review session |
| Depends on | T-177 |
| Touches | `plugins/frontend` (`native-controls`, `colors`, the readers they share, their pages and tests), `plugins/frontend/CHANGELOG.md`, this task file |

## Goal

A consumer dropped its own checks for the rules of 0.4.4 and keeps selectors for two forms that the rules do not see.

| Rule | Case | What the lead expects |
| --- | --- | --- |
| `native-controls` | a role that stands as a text inside a computed value: a call, `role={pick("button")}`, or a choice by key, `role={{ open: "dialog", shut: "group" }[state]}` | the design weighs it: read without an option only if a text in that place can hardly be anything but a role; else an option that is off until a project sets it |
| `colors` | a computed color with a sign before the cut, `` `hsl(-${turn}deg 50% 50%)` ``, with `forbid-made-colors` | read as `made`, like the same color without the sign |

## Scope

1. Design first: what is read, the target of each finding, what stays unseen, and the false findings that were weighed.
2. A role in a plain variable, in spread properties or cut by a template stays unseen.
3. Without the option `forbid-made-colors` no finding of `colors` changes.
4. Measure on exports of the consumers' trees, outside this repository, and record counts only.

## Design

Read from the code of 0.4.4.

### 1. A role chosen by key: read without an option

`role={{ open: "dialog", shut: "group" }[state]}`, `role={["tab", "link"][index]}`.

- **Why no option.** The value of this expression is one of the written values and nothing else. It is the same choice as
  `open ? "dialog" : "group"`, which the rule reads since its first release. A text there can only be a role.
- **What is read.** The values of an object, or the elements of a list, that is written out right where a key in brackets takes
  one of them. Each value is read as any value of `role` is: a choice in it, `??` after it, a list of roles in one text, and `as const`
  around the object. The keys are no roles. What is spread into the object is not read, the rest of it is.
- **Pieces.** In `` `x-${{ a: "button" }[state]}` `` the text touches `x-`, so it is no whole word and gives nothing, as in a choice.
- **Finding.** Unchanged in form: aspect `role`, target `<path>#role:dialog`, the line of the attribute, one finding per element for the
  first role of the list, and the text of today: `<path> gives an element the role dialog outside the kit src/shared/ui/`.
- **Also in** `createElement("div", { role: {…}[state] })`, through the same reader.

### 2. A role in a call: a new option, off by default

`role={pick("button")}` with `roles-in-calls = true` (boolean, default `false`; the name follows `names-in-calls` of `colors`).

- **Why an option.** What goes into a call is not what comes out. The names of roles are also the names of kinds of components, and
  those are what such a helper gets: `roleOf("table")` may answer `grid` or nothing, `role.replace("button", "link")` takes the
  role away, `known.includes("tab")` compares. A reader cannot tell these from `pick("button")`.
- **What is read with it.** What `names-in-calls` reads (`Reach::Calls`): the arguments of the call, those of a call inside it, the
  elements of a list and the values of an object among them, and what the call stands on (`["tab", rest].join(" ")`). Section 1
  holds inside a call too.
- **Finding.** The same aspect, target, line and message as in section 1.
- **No finding changes when the option is turned on.** The role is first looked for as without the option, and only when there is none
  in the calls. Otherwise `role={open ? pick("tab") : "dialog"}` would turn from `role:dialog` into `role:tab`, and an exception
  or a baseline would lose it.

### 3. A color with a sign before the cut: read as `made`

`` `hsl(-${turn}deg 50% 50%)` ``, `"hsl(-" + turn + "deg 50% 50%)"`, with `forbid-made-colors`.

- **The cause.** `is_made` asks whether nothing stands before the cut. Here `-` does, and `-` alone is no number either, so the color is
  neither `literal` nor `made`.
- **The change.** Before the cut may stand what a number starts with: a sign, a dot, or both (`-`, `+`, `.`, `-.`). `number()`, which
  finds literal colors, already skips the same characters; both will use one helper, so that they cannot differ again.
- **Also** a sign before a variable, `hsl(-$turn, 50%, 50%)` in SCSS and `hsl(-@turn, …)` in Less: the same color without the sign is
  `made` today. It is the same line of code (question 2).
- **Not for `color(`.** Its first argument is a color space, which has no sign. `color-mix(-` counts already.
- **Finding.** Aspect `made`, target `<path>#hsl(-…`, message `<path> makes the color hsl(-… from another one; colors stand in <values>`.
  No key of a present finding changes, because these forms give none today, except where such a color holds another
  made one: the outer is then reported in place of the inner.
- **Without the option** nothing changes: `made_colors` is called only with it, and the helper leaves the answers of `number()` as they
  are.

### Code

| File | Change |
| --- | --- |
| `src/elements.rs` | `Reach` gets two variants: `Keyed` (as `Choice`, and what a key takes from a written object or list) and `KeyedCalls` (the same, and what a call gets). The loops over a list and an object move from `given()` into one method that both use. |
| `src/rules/native_controls.rs` | The option `roles-in-calls`; `role()` asks `Choice`, then `Keyed`, then with the option `KeyedCalls`. |
| `src/colors.rs` | The helper for the start of a number, used in `number()` and `is_made()`. |

`Choice`, `Classes` and `Calls` keep their meaning on purpose. `colors` asks `Choice` and `Calls` for the places of colors and
addresses, and `kit-look` asks `Classes`. If `Choice` itself read a key, `fill={{ on: "red" }[state]}` would become a new `literal`
finding, and `href={{ a: "#add" }[key]}` would lose one. Scope 3 forbids both.

`env-access` (T-181) uses neither `elements.rs` nor `colors.rs`.

### What stays unseen (for the pages)

- `native-controls`: a role in a variable, also a map with a name (`const roles = { open: "dialog" }`, `role={roles[state]}`); in
  properties that are spread; cut by a template; what a function given to a call returns (`useMemo(() => "dialog", [])`); a member
  of a written object by name (`{ … }.open`); and without the option a role in a call.
- `native-controls`: an element's name chosen by key, `createElement({ open: "dialog", shut: "div" }[state])` (question 3).
- `colors`: a first argument that a call of SCSS makes, as before.

### False findings that were weighed

| Form | Result |
| --- | --- |
| `role={{ button: "group" }[kind]}` | none: a key is no role |
| `role={known.includes("tab") ? "group" : undefined}` | none, also with the option: a condition is not read |
| `role={{ open: "dialog", shut: "group" }["shut"]}` | one, though the key is fixed; nobody writes it, so it is left |
| `role={roleOf("table")}` | none; one with the option, and the page says so |
| `role={say("open the dialog")}` | none; one with the option, since a role may stand in a list of words |
| `` `Open lab(-${id})` `` | one `made` with the option, as the page already says for `` `Open lab(${id})` `` |

### Tests

- `tests/kit.rs`: found are an object by key, a list by key, a choice inside a value, `??` after it, and `createElement`; silent are a key named
  like a role, a map in a variable, a text that a template cuts, and `pick("button")` without the option. With the option: an argument, an
  inner call, a list and an object in a call; silent are a condition and a function. One test holds that turning the option on keeps
  the key of a present finding.
- `src/colors.rs`: `hsl(-`, `hsl(+`, `hsl(.`, `hsl(-.` before a cut and `hsl(-$turn, …)` are made; the same texts without a cut, and
  `color(-` before one, are not.
- `tests/colors.rs`: the template and the sum with the option, and no finding without it; `fill={{ on: "red" }[state]}` stays unseen with
  every option.

### Changelog

First, as the one thing that can come without a new setting: `native-controls` reads a role chosen by key. Then the option
`roles-in-calls`. Then, for projects with `forbid-made-colors`, the sign.

### Measuring, after GO

The component of the pushed tip against 0.4.4 on the exports of both consumers: without the new option, with `roles-in-calls`, and with
`forbid-made-colors`. Each difference is looked at, and counts alone are written down. The forms are also planted in a copy.

### The lead's answers

Yes to the design and to its three questions:

1. A role chosen by key is read without an option, one in a call with `roles-in-calls`, default `false`.
2. The dot before a cut and the sign before a variable of SCSS or Less are taken along. The changelog names them for projects that
   have `forbid-made-colors` on.
3. An element's name chosen by key in `createElement` stays unseen, and the page says so.

One point of the code goes further than the design: the role is looked for in three steps, a plain choice, then a key, then with the
option a call. So the update changes no key of a present finding either, as in `role={open ? { a: "tab" }[kind] : "dialog"}`.

## Measured

2026-12-31, on exports of the two consumers' trees outside this repository, with core 0.3.10: the released `frontend` 0.4.4 against
the component of 2d8b0bb9, `gate check --format json --rule frontend/native-controls --rule frontend/colors`. Findings of both
rules together:

| Settings | First tree, 0.4.4 | First tree, new | Second tree, 0.4.4 | Second tree, new |
| --- | --- | --- | --- | --- |
| no option | 0 | 0 | 11 | 11 |
| `forbid-made-colors` | 0 | 0 | 12 | 12 |
| `forbid-made-colors` and `roles-in-calls` | - | 0 | - | 12 |

The findings are the same one by one, in every field of the report. The 12 are 11 `literal` and 1 `made`; `native-controls` has none
on either tree. The reason is that neither tree holds one of the forms today: a text search finds no role by key or in a call, and no
sign or dot at the start of a color function before a variable or a cut. So the trees show that nothing present changes, and not how
often the new findings are right.

That the forms are found was tried in a copy of the first tree, one form to a file:

| Planted | 0.4.4 | New |
| --- | --- | --- |
| 4 roles by key | 0 | 4, without an option |
| 3 roles in a call | 0 | 3 with `roles-in-calls`, 0 without |
| 5 colors with a sign or a dot, 1 of them SCSS and 1 Less | 0 | 5 with `forbid-made-colors`, 0 without |
| 7 forms that stay unseen | 0 | 0 with every option |
| 4 forms that were found before | 4 | 4, the same |

## Done when

- A right and a wrong fixture for each case; both pages say what is seen now and what is not.
- One round on the farm exits 0 on the pushed tip, with the `frontend` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-31: merged and measured; no finding of either consumer changes. The release, T-183, is the lead's.
