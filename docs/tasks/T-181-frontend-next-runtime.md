# T-181: `env-access` accepts `NEXT_RUNTIME` in Next.js instrumentation

| Field | Value |
| --- | --- |
| Status | reviewed, waits for the merge |
| Release | a later `frontend` |
| Writer | a writer session on `task/T-181-frontend-next-runtime` |
| Reviewer | an independent review session |
| Depends on | - |
| Touches | `plugins/frontend` (`env-access`, its page and tests), `plugins/frontend/CHANGELOG.md`, this task file |

## Goal

Next.js's own guide reads `process.env.NEXT_RUNTIME` in `instrumentation.ts` to choose what a runtime loads. The rule
reports it as `outside`, and no module can take the read: the bundler replaces it where it stands. So correct code has
a finding that nobody can mend. T-145 named it as a follow-up.

## Scope

1. With the pack `nextjs`, a literal read of `process.env.NEXT_RUNTIME` in `instrumentation.ts` is no finding, at the
   project root. `src/instrumentation.ts` stays reported: Next.js never loads it in a project with the pack's
   root `app/` and `pages/` (see the design).
2. The design says, from Next.js's public documentation, whether any other file reads the key by the framework's own
   guide (`instrumentation-client.ts`, `middleware.ts`, `proxy.ts`), and names the page it rests on. Without such a
   page the file stays reported.
3. Everything else stays as it is: another key in that file, `process.env[key]`, destructuring, the same key in any
   other file, the other packs.

## Design

### What Next.js says

Read on 2026-12-31, the documentation of the released Next.js 16.5.3 and its source at that tag.

| File | What the documentation says of `NEXT_RUNTIME` | Page |
| --- | --- | --- |
| `instrumentation.ts` | read `process.env.NEXT_RUNTIME` to import what only one runtime supports, in `register` and in `onRequestError` | [guide](https://nextjs.org/docs/app/guides/instrumentation#importing-runtime-specific-code), [file convention](https://nextjs.org/docs/app/api-reference/file-conventions/instrumentation#specifying-the-runtime), [OpenTelemetry guide](https://nextjs.org/docs/app/guides/open-telemetry) |
| a module that `instrumentationInject` names | the same read; such modules are for deployment adapters and plugins, and only the configuration knows their paths | [option](https://nextjs.org/docs/app/api-reference/config/next-config-js/instrumentationInject) |
| `instrumentation-client.ts` | nothing; the build puts an empty text there | [file convention](https://nextjs.org/docs/app/api-reference/file-conventions/instrumentation-client) |
| `proxy.ts` | nothing; it runs on Node.js by default and cannot set `runtime` | [file convention](https://nextjs.org/docs/app/api-reference/file-conventions/proxy) |
| `middleware.ts` | nothing | [version 15](https://nextjs.org/docs/15/app/api-reference/file-conventions/middleware) |

So `instrumentation.ts` is the one file with the exception. The other files stay reported. These pages were read, and some
related ones without the key; not every page of the documentation.

A module could hold the read and export the value, since the build replaces it there too. But then the condition is no
longer a constant where `import()` stands, and the build for one runtime may take in the code of the other (not tried). So the
read belongs in the file itself.

### `src/instrumentation.ts`: not accepted

Next.js looks for the file beside the folder it found for `app` or `pages`, and a folder at the root wins over one
in `src/` (`findDir` in `lib/find-pages-dir.ts`, `rootDir` in `build/index.ts`; the page on the
[`src` folder](https://nextjs.org/docs/app/api-reference/file-conventions/src-folder) says the same of `app` and `pages`).
The pack `nextjs` has its App Router in the root `app/` and demands `pages/README.md` at the root. In such a project
Next.js never loads `src/instrumentation.ts`, and `frontend/layout#root-file`, where it is on, reports the file already. An exception
there would accept a read in code that does not run. The page of the rule says where the file belongs.

### The rule

- `check` drops a read before it becomes `outside` when all of this holds: the pack is `nextjs`, the path is
  `instrumentation.ts`, the syntax is `process.env`, and the literal member is `NEXT_RUNTIME`. A constant names the file
  and the key, with the guide's address beside it. No option, no new aspect.
- Any place in the file counts, not only `register`: the documentation reads it in `onRequestError` too, and a helper
  in the same file is replaced as well.
- `reads`, `NEXT_ROOT_FILES`, `Project` and the public keys (`NEXT_BUILT_INS`) stay as they are. In `environment.ts` the key
  is still a `prefix` finding; in `server-environment.ts` it still has none. No shared reader changes, so T-182 is not touched.
- A read in another form in that file (`process.env["NEXT_RUNTIME"]`, `const { NEXT_RUNTIME } = process.env`) stays
  `outside` with the same message, target and key. Its help is wrong today: it sends the key to
  `server-environment.ts`. When every key the read names is `NEXT_RUNTIME`, the help in this file becomes
  "read it here as process.env.NEXT_RUNTIME". Neither the help nor the page nor the changelog says what a bundler does
  with the other forms: that is not proven for both bundlers. A help is no part of a finding's key.

An update only takes findings away. An exception for this read (target `instrumentation.ts#process.env`) that then matches
nothing is a `gate/exceptions` error with the help to remove it, and a baseline entry a `gate/baseline` error with the help
to run `gate baseline prune` (`unmatched` and `stale` in `crates/gate-host/src/findings.rs`). The exception's target
covers every read of `process.env` in the file, so one that still accepts another key is not reported and stays.

### Tests (`plugins/frontend/tests/code.rs`)

1. Right: the guide's `register` with both comparisons, and `onRequestError`; no finding.
2. Wrong, in `instrumentation.ts`: another key beside the accepted one (one finding, on its own line), `process.env[key]`, the
   key in brackets, destructuring, `process.env` passed along, `import.meta.env.NEXT_RUNTIME`; with the helps.
3. Wrong, the literal read elsewhere: `instrumentation-client.ts`, `proxy.ts`, `middleware.ts`, `src/instrumentation.ts`,
   `app/layout.tsx`, a file of `src/`; and `prefix` in `environment.ts`.
4. The other packs: the literal read in a file of `src/` stays `outside` in all three. They do not read a root
   `instrumentation.ts` at all, as `the_code_rules_read_next_s_root_files` holds for `react-vite`.

### Page and changelog

`env-access.md`: one sentence under `outside` and one paragraph with the guide's example and the link. `CHANGELOG.md`:
`### Bug Fixes` under `## Unreleased`.

### Decided by the lead

The design is approved: `src/instrumentation.ts` stays reported, and the help for the other forms is corrected in the words above.

## Done when

- Right and wrong fixtures hold each line of the scope; the rule's page names the exception.
- One round on the farm exits 0 on the pushed tip, with the `frontend` component.
- No tag is pushed. The lead releases.

## Resume point

Reviewed: merge, with two small points on the changelog, the page and a test, which are in. It waits for the merge.
