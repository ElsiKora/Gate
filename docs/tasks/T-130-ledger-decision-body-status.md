# T-130: `ledger/decisions` compares the decision's own status

| Field | Value |
| --- | --- |
| Status | planned |
| Release | next `ledger` (0.3.5) |
| Writer | a writer session on `task/T-130-ledger-decision-body-status` |
| Reviewer | an independent review session |
| Depends on | `main` at `3d306116` or later |
| Touches | `plugins/ledger` (`ledger/decisions`, its page and tests), `plugins/ledger/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

`ledger/decisions` compares the decision index with the ADR coverage table, including each
decision's status. Each decision is also written in its canonical file, which the index names, and
that entry carries a status of its own:

```markdown
- `D-AREA-001`: Short title.
  - Status: `proposed`.
```

Nobody compares that status. A consumer set a decision to `proposed` in its canonical file but left
`accepted` in the index and in the coverage. The check passed, and every rule that trusts the
index, such as `agents/rule-owner`, went on treating the decision as accepted.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. It covers:
   - **The entry.** How the rule finds a decision's entry in its canonical file: a list item that
     starts with the backticked identifier. The entry's status line is the first child line that
     starts with a configurable prefix, `- Status:` by default, with the status backticked.
   - **Aspect.** One new aspect, for example `decision-body-status`, with three findings:
     - the canonical file has no entry for the decision;
     - the entry has no status line;
     - the entry's status differs from the index.
     Name the target for each, and write the messages.
   - **Old data.** Whether the aspect is on by default. A consumer whose canonical files are
     written another way would get new findings, so the lead decides. If it is on, the changelog
     says how to turn it off.
2. After the lead's yes, implement it, with synthetic fixtures for each finding and for a passing
   tree. Include an entry whose status line is not the first child, and a canonical file that holds
   several decisions.
3. Update the rule page, and add an `## Unreleased` section to `plugins/ledger/CHANGELOG.md`.
4. Change nothing else: not the core, not the interface, and no other aspect of `ledger/decisions`.

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny, the release build and the
  `ledger` component. Run tests with `-j 4` and `-- --test-threads=4`.
- Each exit code is read from cargo's own status.
- The agreed design, the tests and the round's exit codes are in this file.
- No tag is pushed. The lead releases.

## Resume point

2026-12-29: planned by the lead. Next: the writer writes the design and messages the lead.
