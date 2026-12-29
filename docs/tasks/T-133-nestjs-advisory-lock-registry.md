# T-133: A `nestjs` generator writes the advisory lock registry from its manifest

| Field | Value |
| --- | --- |
| Status | planned |
| Release | next `nestjs` (0.3.6) |
| Writer | a writer session on `task/T-133-nestjs-advisory-lock-registry` |
| Reviewer | an independent review session |
| Depends on | `main` at `c3d5c2ef` or later |
| Touches | `plugins/nestjs` (a new generator, its page and tests, the README), `plugins/nestjs/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

`nestjs/advisory-lock-manifest` checks the manifest of a service's database advisory locks. Three
consumers also keep a script of about 540 lines that writes a TypeScript registry of those locks
from the manifest, in Prettier's form, plus a step that runs the script. The input and the output
are both tracked. So this is a generator: `gate sync` writes the registry, `gate sync --check`
fails when it is stale, and the products drop the script and the step.

## Scope

1. Design first. Write the shape in this file and message the lead before any code.
   - Read `nestjs/advisory-lock-manifest` and its manifest format. Name the generator, its options
     (the registry's path, at least), and what it writes for each manifest entry.
   - Write the output byte for byte as Prettier would, with the consumer's Prettier settings named
     as options or fixed defaults. Say which settings matter for this file's shape, and how the
     generator stays equal to Prettier's output without running Prettier.
   - Say what an empty or invalid manifest gives. An invalid one is the check's finding, not
     the generator's error, unless the generator cannot write.
   - The lead sends the design to the consumer, who compares it with its script's output.
2. After the lead's yes, implement it.
   - Write synthetic fixtures: a manifest, and the expected registry byte for byte.
   - Include an entry with every field the manifest has, and an empty manifest.
   - Show that `gate sync --check` fails on a stale registry and passes on a fresh one.
3. Write the generator page, add it to the README, and add an `## Unreleased` section to
   `plugins/nestjs/CHANGELOG.md`.
4. Change nothing else: not the core, not the interface, and no rule's findings.

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny, the release build and the
  `nestjs` component. Run tests with `-j 4` and `-- --test-threads=4`.
- Each exit code is read from cargo's own status.
- The agreed design, the tests and the round's exit codes are in this file.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: planned by the lead. Next: the writer writes the design and messages the lead.
