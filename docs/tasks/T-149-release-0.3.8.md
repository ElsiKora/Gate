# T-149: Release 0.3.8 of the core and six plugins

| Field | Value |
| --- | --- |
| Status | in progress |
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
- For later: `release-check.sh` does not compare the plugin versions in the README's note.

## Resume point

2026-12-29: the review's points are in. Next: the round's exit codes, then the merge and the tags.
