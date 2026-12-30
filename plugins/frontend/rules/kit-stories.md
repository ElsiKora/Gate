# `frontend/kit-stories`

Every part of the UI kit has its stories in one file.

## What it checks and why

A story shows a part alone, in one of its states. It is where a part is looked at, tested and pictured, so a part without
a story changes unseen. The rule reads the folders of the kit. [A part](README.md#the-ui-kit) is a folder directly in the
kit that holds a component.

- `missing`: a part has no `<Part>/<Part>.stories.tsx`, named exactly like its folder. When its stories stand in another
  file of the folder, the help names that file. Beside the stories belongs the component they are about,
  `<Part>/<Part>.tsx`, which [`frontend/colocated-files`](colocated-files.md) asks for; the help says so when the part
  has none. Target: the folder.
- `empty`: that file exports no story. A story is what Storybook's index takes for one: an exported variable or function, or
  a name of `export { … }`. `default` and `__namedExportsOrder` are none, and neither are a type, a class, an enum, a
  destructured name and `export *`. Target: the file.
- `place`: a stories file of the kit, `*.stories.tsx` or `*.stories.ts`, that is not the one of its part: a second one in the
  part's folder, such as `button.mobile.stories.tsx`, or one outside a part. [`frontend/kit-catalog`](kit-catalog.md) and [`frontend/story-pictures`](story-pictures.md) know a story by its part and
  its name, so the stories of a second file would be asked for by nobody. Target: the file.
- `loose`: a `.tsx` component directly in the kit. It has no folder, so no rule would ask for its stories, its row and its
  pictures. Target: the file.
- `input`: `kit` names a folder that holds no file, or no part of a kit. Nothing else is reported then. Target:
  the folder, at the project's `gate.toml`.

| Right | Wrong |
| --- | --- |
| `button/button.stories.tsx` with `export const Rest` | no such file, or one with `export default` alone |
| `side-panel/parts/fold.tsx`, shown in `side-panel/side-panel.stories.tsx` | `side-panel/parts/fold.stories.tsx` beside it |
| `portal/portal.tsx` | `portal.tsx` directly in the kit |

[`frontend/colocated-files`](colocated-files.md) holds the reverse: a stories file has the file it is about beside it. The two
together give each part a component of its own name.

### What it does not see

- A state of a part that has no story.
- The options `includeStories` and `excludeStories`: a helper that a stories file exports counts as a story. Keep it out of
  the exports.
- A stories file that does not parse; [`typescript/parse`](../../typescript/rules/parse.md) reports it.

Packs: all four.

Scope: project. Language: `typescript`. Reads history: no. Aspects: `missing`, `empty`, `place`, `loose`, `input`.

## Options

None of its own. The rule reads the plugin's `pack` and needs its `kit` ([the plugin's page](README.md#the-ui-kit)). It
is in no preset.

```toml
[rules]
"frontend/kit-stories" = "error"
```

A project that keeps components directly in its kit, or several stories files to a part, turns that aspect off:
`{ level = "error", levels = { loose = "off" } }`.

## Example finding

```text
error frontend/kit-stories#missing src/shared/ui/button
  src/shared/ui/button has no button.stories.tsx
```

## How to fix it

Add the stories file with one exported story for each state of the part, beside the component of the part's name. Give a loose component a folder of its own.
