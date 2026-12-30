# T-161: `markdown`, `nestjs` and `agents` read code fences as Markdown does

| Field | Value |
| --- | --- |
| Status | planned, after the second batch |
| Release | later releases of the three plugins |
| Writer | a writer session on `task/T-161-fences-in-other-plugins` |
| Reviewer | an independent review session |
| Depends on | T-147 merged: it has the reader to share |
| Touches | `plugins/markdown`, `plugins/nestjs`, `plugins/agents`, a place for the shared reader, their pages, tests and changelogs, `docs/plan.md`, this task file |

## Goal

T-147 makes the `ledger` rules read fences with a Markdown parser. By its writer's reading, three more
plugins have a scanner of their own with the same fault: a line that starts with an inline span of three
backticks is taken for a fence that never closes, and the rest of the file is not read.

## Scope

1. Confirm the fault in each plugin with a failing test.
2. Design first. Write the shape in this file and message the lead before any code: where the shared reader
   lives, what it costs each component in size and fuel, and which findings can change.
3. After the lead's yes, move the three plugins to it and remove their scanners.

## Done when

- One round on the farm exits 0 on the pushed tip, with the three components.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from T-147.
