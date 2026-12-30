# T-177: The UI-kit rules of `frontend` can be stricter

| Field | Value |
| --- | --- |
| Status | planned |
| Release | a later `frontend` |
| Writer | a writer session on `task/T-177-frontend-stricter-kit-rules` |
| Reviewer | an independent review session |
| Depends on | T-155; T-173 (both touch how an import is resolved) |
| Touches | `plugins/frontend` (`kit-look`, `kit-packages`, `colors`, `kit-stories`, their pages and tests), `plugins/frontend/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

A consumer planted 202 faults and ran its own lint and the rules of 0.4.3 on the same commit. 164 were red on both sides. For
the rest it keeps selectors of its own and would drop them if the rules took the cases. Each is a stricter reading, so it is
an option that is off until a project sets it, or a form that a rule plainly missed.

## The cases

| Rule | Case | What the lead expects |
| --- | --- | --- |
| `kit-look` | an element with a capital letter that is no part of the kit (`<Link className="text-main">`), a part that the file does not import, `const Part = b ? Button : Input`, `memo(Button)` | one option that judges every component by its class, whatever it is imported from. The consumer needs this most |
| `kit-look` | a tagged template, `` className={tw`bg-card`} `` | read, if it brings no false finding |
| `kit-look` | a variant that reaches into a part, `[&>svg]:mt-2` | the design says whether it is a look of its own kind, and whether an option turns it on |
| `kit-look` | the value of an object, `pick({ wide: "bg-card" })`; a text right after a cut, `` `${b}bg-card` `` | probably stay unseen: a value is often the name of a variant, and a cut word is not a class |
| `kit-packages` | a file of `importers` may take every package, and by a late `import()` too | an entry can name the files and the packages it is for, and whether a late import is allowed |
| `colors` | a color's name inside a call, `fill={pick("red")}` | the design weighs it: in the place of a color a word such as `red` is hardly anything else |
| `colors` | a color made from another, `hsl(var(--accent))`, `rgb(from var(--accent) r g b)` | an option: such a color is a new shade that stands in no file of values |
| `kit-stories` | a folder directly in the kit without a component, such as one `index.ts` | the design says how a project names the folders that are no part, such as fonts, so that any other is reported |

## Scope

1. Design first. Write the shape in this file and message the lead before any code: options, defaults, texts, and what stays
   unseen. Without the new options no finding changes, but for forms that a rule plainly missed, which the changelog names first.
2. After the lead's yes, implement it, with a right and a wrong fixture for each case.
3. Measure on exports of the two consumers of T-155, outside this repository, and record counts only.

## Done when

- One round on the farm exits 0 on the pushed tip, with the `frontend` component.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from a consumer's measured comparison.
