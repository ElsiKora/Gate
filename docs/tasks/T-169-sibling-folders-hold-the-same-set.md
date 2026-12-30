# T-169: Sibling folders hold the same set

| Field | Value |
| --- | --- |
| Status | planned, third batch |
| Release | the plugin the design names |
| Writer | a writer session on `task/T-169-sibling-folders-hold-the-same-set` |
| Reviewer | an independent review session |
| Depends on | T-168 (one design settles the plugin of both) |
| Touches | one plugin (the design names it), its pages and tests, its `CHANGELOG.md`, `docs/guide/plugins.md`, `docs/plan.md`, this task file |

## Goal

Folders side by side often stand for the same thing: brands, tenants, locales, regions. What one of them holds,
each must hold. A missing logo or a missing CSS variable shows only on the page of that one brand.
`frontend/messages` compares the locales of one messages folder, and nothing else is compared.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Cover:
   - **The set.** A glob for the folders (`src/shared/brand/brands/*`) and what is compared: the paths of the
     files, the names of the CSS custom properties in a named file, the keys of a named JSON file.
   - **What is right.** The union of all folders, or one folder named as the model. Say which gives the finding
     a reader can act on, and that one fault gives one finding.
   - **A required list.** Files that each folder must hold, `index.ts` among them. It works with a single
     folder too, where there is nothing to compare. A folder that must be imported through its `index.ts` gets
     its file this way, because `typescript/barrel-imports` is silent about a folder without one.
   - **Optional files.** How a project names what may differ.
   - **Nothing read.** A glob that matches no folder is a finding.
   - **Which plugin.** CSS and JSON are read by `frontend` today, other files by nobody.
2. After the lead's yes, implement it. Fixtures: `a` has `logo.svg` and `b` has not; the theme of `a` has
   `--accent` and that of `b` has not; the words of `a` have `home.title` and those of `b` have not; a folder
   without `index.ts`; one single folder with a required list.

## Done when

- One round on the farm exits 0 on the pushed tip, with the component of the plugin.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from a consumer's request.
