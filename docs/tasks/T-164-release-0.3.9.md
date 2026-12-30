# T-164: Release 0.3.9 of the core and five plugins

| Field | Value |
| --- | --- |
| Status | done: released 2026-12-30 |
| Release | core 0.3.9; `frontend` 0.4.0, `git` 0.3.3, `ledger` 0.3.6, `nestjs` 0.3.7, `typescript` 0.3.4 |
| Writer | the lead |
| Reviewer | an independent review session |
| Depends on | T-136 to T-140, T-143 to T-148, T-150, T-152 to T-154, T-156 and T-157 merged |
| Touches | every place that names a released version, the changelogs, `docs/plan.md`, this task file |

## Goal

Release what the second batch brought: the core with T-144, T-146, T-148, T-153 and T-157, the action of
T-137, and the five plugins that changed. `agents`, `cdk`, `ci`, `docker`, `docs`, `markdown`, `node` and
`repository` have no change in their code since their last release and keep their versions. The plugin
interface stays as it is.

`frontend` moves to 0.4.0, because a `react-vite` or `nextjs` app has to rename its environment modules.

## Scope

1. Move the versions and every document that names them. `scripts/release-check.sh 0.3.9`, with `--keep`
   for each plugin, exits 0.
2. Give each changelog its version heading, the compatibility line and a link for each entry.
3. One round on the farm on the pushed tip, with the components of all 13 plugins.
4. An independent review of the changelogs against the merged tasks.
5. Merge, wait for the workflows, tag, and verify every published asset against its checksum.

## Results

- **The round on `2c89ba07`**, on the farm with git 2.54.0 (2026-12-30): fmt, clippy, `cargo deny`, the release
  build and the components of all 13 plugins exit 0, and so does `cargo test --locked` for the whole
  workspace: 2,027 passed, 0 failed, 7 ignored. After it only documents changed.
- **The independent review of `2c89ba07`**: nothing that must be fixed, two points that should be (new findings
  that a call's own `keyPrefix` can give, and stale status lines) and nine small ones. All are taken in.
- `scripts/release-check.sh 0.3.9`, with `--keep` for each plugin, exits 0: 145 places agree.

## Released

The tags stand on `c509e953`, whose two workflows on `main` passed. All six release runs succeeded. Each
downloaded asset matches its published checksum, and the five components equal the farm's build of `2c89ba07`
byte for byte. `v0.3.9` is the latest release.

What no test proves yet: a product's release that uses the action of T-137 with the real GitHub CLI and
semantic-release.

## Resume point

2026-12-30: done.
