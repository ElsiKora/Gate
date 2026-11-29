# T-122: `nestjs/process-clock`, every read of the process clock has a registered owner

| Field | Value |
| --- | --- |
| Status | done (reviewed, one fix round; gates green on `40411692`; merged) |
| Release | the next `nestjs` release, with T-121 |
| Writer | a writer session, branch `task/T-122-nestjs-process-clock`, cut from T-121's head `f3b53fa9` |
| Reviewer | a session that did not write it; the lead decides after one fix round |
| Depends on | T-121 (`task/T-121-field-inventory-upper-alnum`); the lead merges T-121 first |
| Touches | `plugins/nestjs/` (a new rule under `src/rules/`, its page, `src/rules/structure/mod.rs`, `Cargo.toml`, `CHANGELOG.md`, tests), `Cargo.lock`, `docs/guide/plugins.md`, `docs/plan.md`, this task file |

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
3. **Owners** (amended at design). Their form follows `notification-egress`:
   - roots, which may nest, the deepest root owning a file;
   - classes from a closed set given in the options;
   - a decision per owner, judged against the `decisions` index exactly as `notification-egress`
     judges its decisions: a decision the index does not list as `accepted` stops the run, and
     without `decisions` every decision counts as accepted. There is no finding for it.

   No owner, class or decision of any consumer is written into Gate.
4. **Aspects:**
   - `unowned-read`: a read below no owner, reported at the read;
   - `unused-owner`: an owner whose root holds no read, reported at the configuration;
   - an aspect for an unknown class.
5. **The interface stays `gate:plugin@0.3.0`.** If the work needs a change to it, stop and report
   to the lead before writing code.
6. **Test files are exempt by default** (at review). Test files beside the sources do not run in
   the product, and one exception per read in specs is noise. The option `exempt`, globs relative
   to the project, defaults to `["**/*.spec.ts", "**/*.test.ts"]`; a file matching a glob is not
   scanned, and an empty list scans everything. An empty or repeated entry, or a glob that does
   not parse, stops the run.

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

## Design (accepted by the lead)

- **Options:** `owner-classes` (required, the closed set); `owners`, `[{ root, classes, decision }]`
  (required; roots nest, the deepest owns a file); `reads`, further dotted globals such as
  `performance.now` or `Temporal.Now.*`, default `[]`; `decisions`, the index path.
- **A read:** the member `now` of the global `Date`, called or not, so `const c = Date.now`
  counts (fails closed); `new Date` with no argument; a call `Date(...)` with any arguments (it
  returns the current time either way); a reference to a `reads` path. The global `Date` is an
  oxc reference with no symbol, read as a value, bare or as `globalThis.Date` /
  `globalThis["Date"]`, so a local or imported `Date`, a parameter or a type position is no read.
  The page says plainly that the held reference and `Date(value)` count, with the way out: move
  the read under an owner.
- **Aspects:** `unowned-read`, one finding per read at the read, keyed by form and count
  (`Date.now#2`); `unused-owner`, at the owner's line in the options; `unknown-class`, at the
  owner's line, the owner still owning its root. Unlike `notification-egress`, an unknown class
  is a finding, not a stop; the page says so.
- **Stops the run:** an empty or repeated owner class; an owner with no or a repeated class; a
  root that is not a unique folder below the source root ending with `/`; a malformed, repeated,
  `Date` or `globalThis` `reads` entry; an untracked index; an unaccepted decision.
- **Reuse:** the unbound-global and `globalThis` test moved from `notification-egress` into
  `crate::shared::globals`, and the deepest-root lookup into `crate::shared::roots`; both rules
  call them. The move is behaviour-neutral: `notification-egress`'s code paths, messages and keys
  are unchanged and its tests pass unedited.
- **False negatives** (on the page): aliases (`const D = Date`, `const { now } = Date`),
  subclasses, `Reflect.construct`, `new Date(...[])`, `global.Date` / `window.Date`, a computed
  `globalThis` key, `Intl.DateTimeFormat().format()`, library clocks, and files outside the
  source root, `.d.ts` and skipped folders.

## Lane round

On `2e4f1d74` (T-121's merge `6d9ff473` included), `one-gate.sh` in Gate's lane, in this branch's
worktree, from 2026-11-29T12:03:23+00:00 to 2026-11-29T12:46:38+00:00. The log's first line is
`git rev-parse HEAD`, `2e4f1d74`, and the tree was clean. Each code is cargo's own status, echoed
on the line right after its call, with no pipe.

| Command | Exit |
| --- | --- |
| `cargo test --locked -j 4 -p gate-plugin-nestjs --test process_clock --test notification_egress --test presets` | 0 (8, 7 and 1 passed) |
| `cargo fmt --all --check` | 0 |
| `cargo clippy --locked --all-targets -j 4 -- -D warnings` | 0 |
| `cargo test --locked -j 4 --no-fail-fast` | 0 (1731 passed, 0 failed, 7 ignored) |
| `cargo deny --locked check` | 0 |
| `cargo build --release --locked -j 4` | 0 |

The `notification_egress` tests are unedited, so the move of the global test and the deepest-root
lookup into `crate::shared` is behaviour-neutral.

## Fix round (at review)

The review found nothing High or Medium. The lead took one round:

- L1: Decision 6, the option `exempt`;
- L2 and L3: page text;
- L4: four tests;
- N1: the page's unseen forms;
- N2: the Touches row.

The first lane job on `afdbeeb5` passed `cargo test --locked -j 4 -p gate-plugin-nestjs` (exit 0, 441
passed), but `cargo clippy --locked -j 4 -p gate-plugin-nestjs --all-targets -- -D warnings` exited
101 on two test lints, which `40411692` fixes.

On `40411692`, `one-gate.sh` in Gate's lane, in this branch's worktree, from
2026-11-29T13:27:37+00:00 to 2026-11-29T14:04:11+00:00. The log's first line is
`git rev-parse HEAD`, `40411692`, and the tree was clean. Each code is cargo's own status, echoed on
the line right after its call.

| Command | Exit |
| --- | --- |
| `cargo test --locked -j 4 -p gate-plugin-nestjs --test process_clock --test notification_egress --test presets` | 0 (12, 7 and 1 passed) |
| `cargo fmt --all --check` | 0 |
| `cargo clippy --locked --all-targets -j 4 -- -D warnings` | 0 |
| `cargo test --locked -j 4 --no-fail-fast` | 0 (1735 passed, 0 failed, 7 ignored) |
| `cargo deny --locked check` | 0 |
| `cargo build --release --locked -j 4` | 0 |

## Resume point

The fix round is done and its full lane round on `40411692` is green (above). Next: the lead
decides. A finding left after this round goes to the backlog, not a second round.
