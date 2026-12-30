# `ledger/closed-blocks`

Every code fence and comment in a ledger file is closed.

## What it checks and why

A code fence without its closing marker runs to the end of the file, and so does a comment without its
`-->`. Everything below is then hidden: a viewer shows it as code or not at all, and the ledger rules do
not read it. No other rule names the cause. A follow-up record that is hidden this way is missed by no rule
at all, and a record that another file names is reported as missing although it stands there.

- `fence`: a code fence that no marker closes. It ends with the file, or before that with its list item, block
  quote or footnote, and hides the rest of a record.
- `comment`: a `<!--` without its `-->`. In any file, one that starts a block and runs to the end of the
  file in Markdown. In a file whose comments the rules ignore, also one that Markdown shows as text, such as one
  in the middle of a line or in a code span: the rules read nothing below it.
- `input`: a path of `paths`, `adr-directory` or `decision-paths` that holds no tracked Markdown file, reported at
  that path. When the options name nothing and there is no file to read at all, the untracked `implementation`
  file is reported.
  Correct the path, or turn the input off with `levels = { input = "off" }` and a `decision`.

A file has one finding, at the first fence or comment that is not closed. The others are often its echo: the
marker that was to close a fence in a list item opens a second one when it stands outside of the item.

The rule reads:

- the files that `[plugins.ledger] options` names: the decision index, and the implementation, verification,
  follow-up and blocker records and the plan `parity.plan`, each of these with the Markdown files of its
  same-stem directory;
- the files of `paths`;
- the files of `adr-directory`, of which only the ADRs, numbered `NNNN-title.md` and not the template
  `adr-template`, are read without their comments;
- the files of `decision-paths` and the canonical files the decision index names, relative to its directory, without
  their comments.

These are the files that `ledger/decisions` reads without comments at its defaults. A rule does not see another
rule's options, so a project that sets some of them there sets these here to match:

- `adr-directory` and `adr-template`: the options of the same names.
- `coverage` and `decision-directory`: both paths in `decision-paths`.
- `ledger-root`: `<ledger-root>/decisions` in `decision-paths`, unless `decision-directory` names another place.
  Naming the root in `paths` is not enough, since those files are read with their comments. When the root is not the
  directory of the index, name the canonical files outside of these places there too.

A written `decision-paths` replaces both of its defaults, so the list has to keep the coverage file. A
roadmap or a catalog of shared mechanisms outside `docs/ledger` goes into `paths`.

What it does not see: a fence inside a comment, which hides nothing outside of it; a comment in a list item that
ends with the item, in a file that is read with its comments; a fence that a later marker closes, where the last
marker of the file is then the one that is reported; and any file the options do not name.

Scope: project. Reads history: no. Aspects: `comment`, `fence`, `input`.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `paths` | array of string | `["docs/ledger"]` | Files, and directories whose Markdown files are read at any depth. |
| `adr-directory` | string | `"docs/adr"` | The directory of the ADRs. Its other Markdown files are read with their comments. |
| `adr-template` | string | `"0000-template.md"` | The file name of the ADR template, which is read with its comments. |
| `decision-paths` | array of string | `["docs/ledger/decisions", "docs/adr/decision-coverage.md"]` | Other files, and directories of files, that are read without their comments; a file that another option names too is read so. A written list replaces both defaults. |

Each path is relative to the project and in normal form. A default path that the project does not have is
left alone; a path the project writes must hold a file.

```toml
[rules]
"ledger/closed-blocks" = { level = "error", options = { paths = ["docs/ledger", "docs/reference/mechanisms.md"] } }
```

## Example finding

`docs/ledger/follow-ups.md`:

````markdown
# Follow-ups

```text
an example

- `F-API-001`: Status `planned`; retry the upload
````

```text
error ledger/closed-blocks#fence docs/ledger/follow-ups.md:3
  the code fence that opens here is never closed, so the rest of the file is code and no ledger rule reads it; close it with its marker on a line of its own, or, if this line was to close a fence, see why the one above did not open
```

The finding's target is the file: `docs/ledger/follow-ups.md`.

## How to fix it

Write the closing marker, at least as long as the opening one, on a line of its own; in a list item, indent it
like the opening one. When the reported line was meant to close a fence, look above it: right below an HTML
tag such as `<details>` a fence needs a blank line before it. Close a comment with `-->`.
