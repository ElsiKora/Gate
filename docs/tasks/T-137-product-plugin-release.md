# T-137: One shared way to release a product's own plugin

| Field | Value |
| --- | --- |
| Status | planned, after the first batch (T-127 to T-135) |
| Release | the Gate repository's release, with no core or plugin version |
| Writer | a writer session on `task/T-137-product-plugin-release` |
| Reviewer | an independent review session |
| Depends on | nothing in the first batch |
| Touches | to be fixed by the design: a reusable workflow or action in this repository, its guide page, `docs/plan.md`, this task file |

## Goal

A product can keep its own Gate plugin, a crate in its repository that is pinned in its `gate.toml`.
Two consumers release such a plugin with a script of about 230 lines, inside their own
semantic-release run, and a third is about to copy it. The core does not take this over, because
it would have to name cargo and the GitHub CLI. Gate should instead offer one shared release
procedure that each product calls.

What the procedure must keep, from the consumer's description:

1. **Unchanged crate.** It releases nothing when the crate at HEAD has the same tree as at the tag
   of the pinned version, and that pin is no pre-release.
2. **Version and build.** The plugin's version is the product's release version, passed to the
   build. The build runs in the crate's own toolchain.
3. **Pin.** It rewrites the single source line of the plugin in `gate.toml`, and runs `gate lock`.
   More or fewer than one such line is an error.
4. **Check first.** It runs `gate check` with the new build before anything is published.
5. **Publishing.** The release stands on the source commit with `latest=false`.
   - A published file is never replaced.
   - If the tag holds a different file, the procedure stops before the pin moves.
   - If a file is missing there, it adds only that file.
6. **One commit.** `gate.toml` and `gate.lock` go into the product's own release commit, so main
   never pins a file that does not exist.

Point 6 is the hard one. It holds today only because the script runs inside the product's release.
A standalone workflow that runs after the release would break it.

## Scope

1. Design first. Write the shape in this file and message the lead before any code.
   - **Form.** Choose the form that keeps point 6, and say why the others do not:
     - a reusable GitHub workflow;
     - a composite action that the product's release job calls before its release commit;
     - a documented `gate` step.
   - **Inputs and outputs.** Name each one, and say how a product without semantic-release uses
     the procedure.
   - **Secrets.** Which token it needs and where that token comes from: the caller's own
     `GITHUB_TOKEN` only. It creates no new token or account.
   - **Testing.** How the procedure is tested without publishing: a dry-run mode, run on a synthetic
     plugin crate in this repository's CI.
2. After the lead's yes, implement it. Write the guide page, and test the unchanged-crate case, the
   different-file case and the missing-file case.

## Done when

- The procedure's dry run passes in this repository's CI on a synthetic crate, and the run is linked
  here.
- A guide page explains how a product adopts the procedure.
- No tag is pushed. Adoption in a product is that product's own work.

## Resume point

2026-12-29: planned by the lead, with the consumer's six points. It starts after the first batch.
