# `frontend/kit-catalog`

The catalog of the UI kit has one row for each part, which names its stories.

## What it checks and why

A catalog tells which parts there are and what each is for, so that nobody builds a second button. It is worth reading only
while it is complete. The rule compares it with the kit: a part without a row and a row without a part are both
reported, and so are the stories.

The catalog is one Markdown file. A row is a table row whose first cell is one name in backquotes and nothing else: the
part's folder as it is written. Its last cell names the part's stories, each in backquotes and in any order. The cells
between are free, and so is the rest of the page.

```markdown
| Part | What it is for | Stories |
| --- | --- | --- |
| `button` | An act. One main button on a page. | `Rest`, `Busy`, `FoundByName` |
```

- `part`: [a part](README.md#the-ui-kit) has no row (target: its folder); a row names no part of the kit, or a part that
  has a row already (target `<catalog>#<part>`, one finding that names all the lines). A part without a row is one finding, not one more for each story.
- `story`: the part's stories file exports a story that the row does not name (target `<stories file>#<story>`), or the row
  names one that the file does not export (target `<catalog>#<part>:<story>`). A row that names stories of a part without a
  stories file is one finding (target `<catalog>#<part>`).
- `input`: nothing else is reported then. Target: the folder, at the project's `gate.toml`, or the
  catalog, at the rule's options file when it has one.
  - `kit` names a folder that holds no file, or no part of a kit.
  - `catalog` names a file that is not tracked, or one without a row.

**The findings stand in the kit**, at the part or at the kit's folder; those about a row name the catalog as their target and
its line in the message. `docs/` is often a project of its own, and a finding at a file of another project is not reported
([which project owns a path](../../../docs/guide/monorepo.md#-which-project-owns-a-path)). An app whose catalog lies in one
grants it to the plugin, so that a change of the catalog alone selects the app as well. The path is written from the
repository root, `catalog` from the app's:

```toml
[plugins.frontend]
reads = ["apps/web/docs/catalog.md"]
```

The stories of a part are the exports of `<Part>/<Part>.stories.tsx`, as [`frontend/kit-stories`](kit-stories.md) reads them.

| Right | Wrong |
| --- | --- |
| a row for each part, with its stories | a folder without a row |
| | a row that names `Old`, which nobody exports |

### What it does not see

- What the row says a part is for.
- A row in HTML, in a list or in a code block.
- Another table of the page: a row there that starts with a lone name in backquotes is read as a part's.
- The stories of a file that does not parse; [`typescript/parse`](../../typescript/rules/parse.md) reports it.

Packs: all four.

Scope: project. Language: `typescript`. Reads history: no. Aspects: `part`, `story`, `input`.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `catalog` | path | none, required | The catalog, relative to the project root. |

The rule reads the plugin's `pack` and needs its `kit` ([the plugin's page](README.md#the-ui-kit)). It is in no
preset.

```toml
[rules]
"frontend/kit-catalog" = { level = "error", options = { catalog = "src/shared/ui/catalog.md" } }
```

## Example finding

```text
error frontend/kit-catalog#part src/shared/ui/button
  src/shared/ui/button has no row in src/shared/ui/catalog.md
```

## How to fix it

Write the row with the part, and take it out with the part. Name each new story in the last cell.
