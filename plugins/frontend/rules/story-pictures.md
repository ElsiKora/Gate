# `frontend/story-pictures`

Every story of the UI kit has its picture in each theme.

## What it checks and why

A picture test compares a story with the picture that was accepted. It says nothing about a story that has no picture yet,
and nothing about a picture whose story is gone. The rule compares the two lists. Whether a picture still shows what the
page draws stays the work of the project's own tests.

A picture stands at `<folder>/<theme>/<part>/<story>.png`:

- `<theme>` is one of the option `themes`;
- `<part>` is [the part's](README.md#the-ui-kit) folder as it is written;
- `<story>` is the story's name as Storybook writes it into the story's address, which is the name a picture test has at
  hand: lowercase words joined by hyphens, a number being a word of its own.

| Story | Picture |
| --- | --- |
| `Rest` | `rest.png` |
| `FoundByName` | `found-by-name.png` |
| `OpenURL` | `open-url.png` |
| `Size2` | `size-2.png` |

- `missing`: a story has no picture in a theme, one finding for each theme. Target: the picture.
- `unknown`: a tracked `.png` file below `folder` that is no picture of a story: the story or the part is gone, the theme is
  not one of `themes`, or the file lies at another depth. Target: the picture.
- `input`: nothing else is reported then. Target: the folder, that of the kit at the project's
  `gate.toml`, that of the pictures at the rule's options file when it has one.
  - `kit` names a folder that holds no file, or no part of a kit.
  - `folder` holds no `.png` file.

Every other file of the folder, such as a script, the settings of the comparison or a `README.md`, is no picture and is not
read. `[languages.typescript] skip-folders` does not hold for the pictures, since they often lie in a `test/` that the
rules about code skip.

| Right | Wrong |
| --- | --- |
| `dark/button/rest.png` and `light/button/rest.png` for the story `Rest` | only one of the two |
| `dark/button/found-by-name.png` | `dark/button/FoundByName.png` |

**The findings stand in the kit**, at the part's stories file or at the kit's folder, and name the picture as their target. A
`test/` folder is often a project of its own, and a finding at a file of another project is not reported
([which project owns a path](../../../docs/guide/monorepo.md#-which-project-owns-a-path)). Such an app grants the
folder to the plugin, so that a change of a picture alone selects the app as well. The path is written from the
repository root, while `folder` is written from the app's:

```toml
[plugins.frontend]
reads = ["apps/web/test/screens"]
```

### What it does not see

- Whether a picture shows its story, and whether it is a picture at all: its content is not read.
- A state of a part that has no story.
- A picture that is not tracked.
- The stories of a file that does not parse; [`typescript/parse`](../../typescript/rules/parse.md) reports it.

Packs: all four.

Scope: project. Language: `typescript`. Reads history: no. Aspects: `missing`, `unknown`, `input`.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `folder` | path | none, required | The folder of the pictures, relative to the project root and without a slash at the end. |
| `themes` | list of names, at least one | none, required | The themes, each a folder of it. |

The rule reads the plugin's `pack` and needs its `kit` ([the plugin's page](README.md#the-ui-kit)). It is in no
preset.

```toml
[rules]
"frontend/story-pictures" = { level = "error", options = { folder = "test/screens", themes = ["light", "dark"] } }
```

## Example finding

```text
error frontend/story-pictures#missing src/shared/ui/button/button.stories.tsx:6
  the story FoundByName of button has no picture test/screens/light/button/found-by-name.png
```

## How to fix it

Take the picture in the theme the finding names and commit it. Delete a picture with its story.
