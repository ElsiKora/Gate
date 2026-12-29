# T-134: `typescript/forbidden-calls`: no call of a named member below a path

| Field | Value |
| --- | --- |
| Status | planned |
| Release | next `typescript` (0.3.3) |
| Writer | a writer session on `task/T-134-typescript-forbidden-member-calls` |
| Reviewer | an independent review session |
| Depends on | `main` at `c3d5c2ef` or later |
| Touches | `plugins/typescript` (a new rule, its page and tests, the README), `plugins/typescript/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

Two consumers keep a type-aware ESLint rule of about 100 lines. It forbids one database method's
calls below one folder, so that code there goes through parameterized SQL. The consumers frame what
Gate should take more generally: no call of a member by name below a path. A configurable
rule in `typescript` replaces the script in both products.

Gate's TypeScript library parses but does not type-check. So the rule matches by name, not by the
type that declares the member. The rule page says so, and also says what the name match catches
that a type-aware match would not, and the reverse.

## Scope

1. Design first. Write the shape in this file and message the lead before any code.
   - **Options.** A list of entries, each with the paths it applies to (globs), the member names, an
     optional list of receivers (for example `dataSource`, `manager`, `queryRunner`), and a message.
     Name each option and its default.
   - **What counts as a call:**
     - `x.query(...)`, and `x["query"](...)` with a literal;
     - `x.query.call(...)`, `.apply(...)` and `.bind(...)`;
     - optional chaining.
     Say which aliasing it cannot see, such as `const q = x.query`, and whether it reports the
     read itself.
   - **Findings.** The aspect and target, with the call's line, and the message text.
   - **Presets.** None: the rule is in no preset, because it has no meaning without options.
2. After the lead's yes, implement it, with synthetic fixtures for each call form, inside and
   outside the paths, with and without a receiver list.
3. Write the rule page, add it to the README, and add an `## Unreleased` section to
   `plugins/typescript/CHANGELOG.md`.
4. Change nothing else: not the core, not the interface, and no other rule.

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny, the release build and the
  `typescript` component. Run tests with `-j 4` and `-- --test-threads=4`.
- Each exit code is read from cargo's own status.
- The agreed design, the tests and the round's exit codes are in this file.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: planned by the lead. Next: the writer writes the design and messages the lead.
