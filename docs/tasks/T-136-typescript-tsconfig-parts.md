# T-136: `typescript/tsconfig-parts`: a type check split into parts covers each file once

| Field | Value |
| --- | --- |
| Status | planned, after the first batch (T-127 to T-135) |
| Release | a later `typescript` |
| Writer | a writer session on `task/T-136-typescript-tsconfig-parts` |
| Reviewer | an independent review session |
| Depends on | T-134 merged (both touch `plugins/typescript`) |
| Touches | `plugins/typescript` (a new rule, its page and tests, the README), `plugins/typescript/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

A large TypeScript project can be type-checked in parts: one tsconfig per part, each run in its
own process so that none runs out of memory. If a file is in no part, it is never checked. If it is
in two parts, it is checked twice. A consumer's script checks the split before running the parts.
This rule replaces the checking half of that script. Running the parts stays a step that Gate
calls, because a rule cannot run a tool.

The consumer's shape, which the rule generalises:

- **Project.** One tsconfig names the whole: its file list, as TypeScript reads `include`,
  `exclude`, `files` and `extends`.
- **Parts.** The parts are every `*.json` in one folder.
  - Each part holds only the keys `extends`, `include` and `exclude`, and it extends the project.
- **Coverage.** Every file of the project lies in exactly one part, except the files below a shared
  path, such as `src/`, which lie in every part.
  - No part holds a file that the project lacks.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Cover:
   - **Options.** The project's tsconfig, the parts' folder, the shared paths and the allowed keys,
     each with its default.
   - **File lists.** How the rule computes a file list from tracked files:
     - TypeScript's include and exclude glob semantics (`**`, `*`, `?`, directory entries, the
       default extensions, the default excludes);
     - an `extends` chain, and its path resolution;
     - `files`;
     - JSON with comments and trailing commas.
     Name what it does not support and what it reports for that. Compare with TypeScript's own
     documented behaviour; synthetic fixtures only.
   - **Aspects.** For example `part-keys`, `part-extends`, `uncovered`, `covered-twice`,
     `outside-project` and `shared-missing`. Give each one's target and message.
   - **Tests.** Which tests show that the rule's file list equals `tsc --listFilesOnly` on the
     fixtures. The comparison runs outside this repository; the task file names its command.
2. After the lead's yes, implement it. Write pass and fail fixtures for each aspect.
3. Write the rule page, add the rule to the README, and add an `## Unreleased` entry to the
   changelog. The rule goes in no preset.

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny, the release build and the
  `typescript` component.
- The comparison with `tsc --listFilesOnly` is recorded here.
- No tag is pushed.

## Resume point

2026-12-29: planned by the lead, with the consumer's shape. It starts after the first batch.
