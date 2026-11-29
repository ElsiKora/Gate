# T-122: `nestjs/process-clock`, every read of the process clock has a registered owner

| Field | Value |
| --- | --- |
| Status | open (proposed by the first consumer; no date asked) |
| Release | the next `nestjs` release, with T-121 |
| Writer | not assigned |
| Reviewer | a session that did not write it; the lead decides after one fix round |
| Depends on | `main` at `fd293b8` |
| Touches | `plugins/nestjs/` (a new rule under `src/rules/`, its page, `src/lib.rs`, `CHANGELOG.md`, tests), `docs/guide/plugins.md`, `docs/plan.md`, this task file |

## Goal

When a value's time must come from one clock, a database's for example, a check cannot follow the
value through the code. What a check can see is where the process clock is read. The consumer
proposed a structural rule in the form of `nestjs/notification-egress`:

- every read of the process clock below the source root lies below a registered clock owner;
- an owner is a source root with its classes from a closed set and the decision that admits it;
- a new read outside every owner fails;
- an owner that no longer covers any read is reported.

## Decisions (the lead's)

1. **Home and id.** A new rule `nestjs/process-clock`, project scope, TypeScript only, in no
   preset, since it needs the project's owners.
2. **What a read is**, by default:
   - a call of `Date.now()`;
   - `new Date()` with no argument;
   - a call of `Date()`.

   Each counts only when no local binding shadows `Date`, read directly or through `globalThis`.
   An option, `reads`, may add further reads: `performance.now` or `Temporal.Now.*`, for example.
   Those are off by default.
3. **Owners.** Their form follows `notification-egress`:
   - roots, which may nest, the deepest root owning a file;
   - classes from a closed set given in the options;
   - a decision per owner, judged by `ledger` the way other decisions are.

   No owner, class or decision of any consumer is written into Gate.
4. **Aspects:**
   - `unowned-read`: a read below no owner, reported at the read;
   - `unused-owner`: an owner whose root holds no read, reported at the configuration;
   - an aspect for an unknown class.
5. **The interface stays `gate:plugin@0.3.0`.** If the work needs a change to it, stop and report
   to the lead before writing code.

## First step: the design, to the lead

Before writing code, send the lead a short design covering:

- the options;
- how a read is found and how shadowing is ruled out;
- what is reused from `notification-egress`;
- the false negatives the page will list, such as a clock read through a variable that holds `Date`.

## Proof

- Synthetic fixtures for each aspect, each with its pass and its fail, and a pass for each named
  false positive: a local `Date` class, `new Date(value)` and `Date.parse(...)`.
- No consumer's product, folder, owner or decision id appears anywhere in the repository.
- All cargo runs go through the lane, and each exit code is read from cargo's own status.

## Resume point

Not started.
