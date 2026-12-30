# T-149: Release 0.3.8 of the core and six plugins

| Field | Value |
| --- | --- |
| Status | done: released 2026-12-30 |
| Release | core 0.3.8; `git` 0.3.2, `ledger` 0.3.5, `nestjs` 0.3.6, `node` 0.3.2, `typescript` 0.3.3, `frontend` 0.3.3 |
| Writer | the lead |
| Reviewer | an independent review session |
| Depends on | T-127 to T-135, T-141 and T-142 merged |
| Touches | every place that names a released version, the changelogs, `docs/plan.md`, this task file |

## Goal

Release what the first batch brought: the core with T-127, T-132, T-135, T-141 and T-142, and the six
plugins that changed. `agents`, `cdk`, `ci`, `docker`, `docs`, `markdown` and `repository` have not
changed since their last release, nor have `gate-sdk`, the TypeScript library and the plugin
interface, so they keep their versions.

## Scope

1. Move the versions and every document that names them. `scripts/release-check.sh 0.3.8`, with `--keep`
   for each plugin, exits 0.
2. Give each changelog its version heading, the compatibility line and a link for each entry.
3. One round on the farm on the pushed tip, with the components of all 13 plugins.
4. An independent review of the changelogs against the merged tasks.
5. Merge, wait for the workflows, tag, and verify every published asset against its checksum.

## Results

- **The independent review of `2b8f8238`**: one point that had to be fixed (the README's note named old
  plugin versions), three that should be (a family wildcard turns the new rules of `typescript` and
  `node` on, an example in the lock module, the guide's row of `ledger/decisions`) and nine nits. All are
  taken in but the last, the date, which holds only when the tags are pushed on 2026-12-30.
- **The round on `2b8f8238`**, on the farm with git 2.54.0: fmt 0, clippy 0, `cargo deny` 0, the release
  build 0, the components of all 13 plugins 0, and `cargo test --locked -p gate` 0. `cargo test --locked
  --workspace --exclude gate` exited 101 for one test: 1,890 passed, 1 failed, 7 ignored. The test runs a
  file it has just installed and met "Text file busy", because other tests fork beside it. On
  `db3c87f0`, the whole test binary failed so in 1 of 40 runs and the test alone in 0 of 100; no other
  test failed. T-150 makes the test immune; the core is not affected.
- After `2b8f8238` only documents and one line of a comment changed.
- For later: `release-check.sh` does not compare the plugin versions in the README's note.

## Released

The tags stand on `78f1b430`, whose two workflows on `main` passed. All seven release runs succeeded. Each
downloaded asset matches its published checksum, and the six components equal the farm's build of
`2b8f8238` byte for byte. `v0.3.8` is the latest release.

## Resume point

2026-12-30: done.
