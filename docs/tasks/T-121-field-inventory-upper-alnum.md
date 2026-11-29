# T-121: `nestjs/field-inventory` admits upper-case alphanumeric codes

| Field | Value |
| --- | --- |
| Status | in progress (asked by the first consumer for two products; no date asked) |
| Release | the next `nestjs` release |
| Writer | a writer session, branch `task/T-121-field-inventory-upper-alnum` |
| Reviewer | a session that did not write it; the lead decides after one fix round |
| Depends on | `main` at `fd293b8` |
| Touches | `plugins/nestjs/src/rules/structure/field_inventory/`, its page, its tests, `plugins/nestjs/CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

`nestjs/field-inventory` has eight code kinds. None admits a code of upper-case letters and digits
only, such as a code a user types in:

- `UPPER_SNAKE` admits an underscore and needs a leading letter;
- `MARKET_TICKER` is three to five letters.

## Decision (the lead's)

The new kind is general, not named after one product's field: `UPPER_ALNUM`, with the grammar
`^[A-Z0-9]+$`. It is one more kind beside the eight, and no existing kind, grammar or message
changes. The consumer's field takes this name.

## Proof

- The rule's tests show a field of kind `UPPER_ALNUM` that passes. The same field fails on a
  lower-case letter, an underscore, a hyphen and an empty value, each with the rule's existing
  message for a code that does not match its kind.
- The page lists the kind and its grammar. The CHANGELOG has an Unreleased entry.
- All cargo runs go through the lane, and each exit code is read from cargo's own status.

## Resume point

The kind, its tests (`upper_alphanumeric_codes_keep_their_grammar` in
`plugins/nestjs/tests/field_inventory.rs`), the page's grammar table and the CHANGELOG entry are
committed. Next: the lane round on the pushed tip, then the report to the lead.
