# T-179: A finding without a place names its project

| Field | Value |
| --- | --- |
| Status | in progress |
| Release | a later core |
| Writer | a writer session on `task/T-179-core-project-of-a-finding-without-a-place` |
| Reviewer | an independent review session |
| Depends on | - |
| Touches | `crates/gate-host/src/report.rs`, `crates/gate-host/src/findings.rs`, their tests, `crates/gate/tests`, `docs/guide/writing-a-rule.md`, `docs/architecture.md`, the core's `CHANGELOG.md`, this task file |

## Goal

In a repository with several projects a finding that has no location is printed without a hint of where it belongs. The
text format prints `error[rule]: message` and the GitHub format an annotation without a file. The reader has to guess the
project.

## Scope

1. The text format and the GitHub format name the project of a finding that has no location.
2. The design says what is printed for a finding of the whole repository, for a commit, and in a repository with one
   project, and looks at JSON and SARIF: whether they carry the project already, and what is missing there.
3. A finding with a file is printed as before. The keys that a baseline matches on do not change.

## Design

Approved by the lead. Read from the source of `origin/main` at `c0f02af3`.

### What happens today

A finding holds `project`: the name of its project, or nothing for a rule of repository scope. The core's own
findings (`gate/...`) hold none, except what a generator reports for a project (`gate/sync#<plugin>/<generator>`).

| Format | A finding without a place, in project `web` | Its project |
| --- | --- | --- |
| text | `error[acme/scripts]: the script lint is missing` | not printed |
| GitHub | `::error title=acme/scripts::the script lint is missing` | not printed |
| JSON | `"location": null, "project": "web"` | there; `null` for repository scope |
| SARIF | no `locations`, `"properties": { "project": "web" }` | there; left out for repository scope |

When `web` and `api` both lack the script, the text and the GitHub format print the same line twice.

### What is printed

In the text format the project takes the slot of the place, as a commit does today. In the GitHub format it is a
line of its own in the message, as `commit:`, `help:` and `norm:` are. The words are those of `gate run`, which
calls its scopes `repository` and `project <name>`.

| Finding | Text | GitHub: the message's extra line |
| --- | --- | --- |
| with a file | as before | as before |
| no place, in a project | `error[acme/scripts] project web: ...` | `scope: project web` |
| no place, of a repository-scope rule | `error[acme/branches] repository: ...` | `scope: repository` |
| a commit, of a repository-scope rule | as before: `error[acme/commits] commit 1a2b3c4: ...` | as before |
| a commit, in a project | `error[acme/commits] commit 1a2b3c4, project web: ...` | `scope: project web`, after `commit:` |
| no place, reported by a generator of the root's `[generate]` | `error[gate/sync#acme/pages] repository: ...` | `scope: repository` |
| no place, the core's own, without a project (`gate/budget`, an index of `gate/whole-files`) | as before | as before |

- **A commit in a project** belongs here too: a project-scope rule may read history, and two projects can then
  report the same commit with the same words.
- **The core's own findings** speak of the run or of the index. `repository` in front of a time limit would be
  wrong.
- **A repository with one project** prints the name as well. A repository-scope rule can report there too, so the
  name still tells the two apart; the text does not change when a second project comes; and
  `render_finding`, which `gate sync --check` uses without a report, needs to know nothing of the other
  projects.
- `gate sync` and `gate sync --check` print a generator's finding without a place the same way, since they share
  the function. The refusals of `gate run` are the core's own and do not change.

### JSON and SARIF

Both carry the project already, so neither changes. Two things are missing in SARIF, and both stay as they are:

- A viewer that shows only the message shows no project. SARIF has `logicalLocations` for a place that is no
  file. A result would then have `locations` where it has none today.
- `partialFingerprints."gate/v1"` is made of rule, aspect, path and key or message, not of the project. Two
  projects with the same finding without a place share it, and a service that tracks results by it can take
  them for one. A baseline does not mix them up: an entry also compares the project. To change the fingerprint
  would break every baseline, so this task does not.

### What changes for an existing user

- Lines of the text and the GitHub format, for findings without a place and for commits in a project. Whoever
  reads the text by a pattern such as `^error\[[^]]*\]: ` has to change it; the JSON format is the one for
  programs. The changelog says so first.
- No option, exit code, order, fingerprint, exception or baseline entry changes.

### The code

- `findings.rs`: one method of `Finding` gives the label, `project <name>`, `repository` or none, so that both
  formats use the same rule. It tells the core's own findings by the plugin part of the rule id, `gate`, through
  the function that already does so for norms (`is_core_rule`). No plugin can have that name, and a new
  `gate/...` finding needs no entry in a list. What a generator reports also comes under a rule of the core;
  it is told by its aspect, which is the generator's `<plugin>/<name>`, and belongs to its scope.
- `report.rs`: `render_finding` and `github` use it. No signature changes.
- No page describes the output formats today: the README names them in one line. The two forms go where a rule's
  author reads about `None` as a location, `docs/guide/writing-a-rule.md`, section 7, and one sentence into
  `docs/architecture.md`, section 6.

### Tests

1. `crates/gate-host/tests/host/findings.rs`, text and GitHub, each line whole: with a file in a project; no place
   in a project; no place in the repository; a commit in the repository; a commit in a project; `gate/budget`.
2. The same finding in two projects gives two lines that differ, and the fingerprint is the one of today, held as
   a fixed value.
3. JSON and SARIF of these findings hold what they hold today.
4. `crates/gate/tests/plugins.rs`: the probe reports the same words in two projects and once for the repository,
   through `gate check` in both formats. What a generator reports for a project without a place is a case of
   the first test: the probe's generator reports with a file only.
5. One present test held such a line, a commit of a rule in a project; it holds the new one.

### The lead's answer

Approved on 2026-12-31 as written: `repository` is printed, a commit in a project names it, and SARIF and the
fingerprint stay. The two gaps of SARIF are named in this file only. The changelog says first that lines of
the text and the GitHub format change, and that JSON is the format for programs.

## Done when

- Tests hold each form: with a file, with a commit, without a place in a project, without a place in the repository.
- One round on the farm exits 0 on the pushed tip.
- No tag is pushed. The lead releases.

## Resume point

2026-12-31: the design is written, no code. The lead approved it. The code, the tests and the texts are
written, not compiled. Next: a short run on the farm.
2026-12-31: the review of `67343cec` asked for five small changes; they are written. Next: the short run of the new
tip.
