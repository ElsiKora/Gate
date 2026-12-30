# `frontend/native-controls`

Outside the UI kit nobody draws a control by hand.

## What it checks and why

An app with a UI kit looks and behaves the same on every screen as long as every screen uses it. One
button drawn by hand has its own focus mark, its own states and its own mistakes. The rule reports it in
every `.ts` and `.tsx` file [outside the kit](README.md#the-ui-kit): in `src/`, and in `nextjs` also in the root `app/`
and in the files Next.js looks up at the project root. Tests and stories are included; the generated API client is not
read.

- `element`: a native `button`, `details`, `dialog`, `input`, `label`, `meter`, `progress`, `select`, `style`,
  `summary`, `table` or `textarea`: as a JSX element, as a member of a library (`<motion.button>`), or through
  `createElement("button")`: on any receiver, imported under another name, and with a choice of names
  (`createElement(open ? "button" : "div")`). Target `<path>#button`.
- `role`: another element with a control's role: `<div role="button">`, also in a choice
  (`role={open ? "dialog" : undefined}`), in a list of roles, and in
  `createElement("div", { role: "button" })`. Target `<path>#role:button`. An element that is a control itself
  gives one finding, for the element.
- `input`: `kit` names a folder that holds no file, or no part of a kit. Nothing else is reported then. Target:
  the folder, at the project's `gate.toml`.

| Right | Wrong |
| --- | --- |
| `<Button>` | `<button>` |
| `<Tabs>` | `<div role="tab">` |
| `<section role="tabpanel">` | `createElement("input")` |

### What it does not see

- A tag in a variable or a property: `const Tag = "button"`, `<Card as="button">`.
- `styled.button`, and HTML in a string.
- An element whose name is a choice between two components: `createElement(open ? Button : Card, { role: "button" })`.
- A role that is computed, that a template cuts (`` `tab${rest}` ``) or that comes in a variable, and one in properties that are spread (`{...given}`).

Packs: all four.

Scope: project. Language: `typescript`. Reads history: no. Aspects: `element`, `role`, `input`.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `roles` | list of roles, at least one | `alertdialog`, `button`, `checkbox`, `combobox`, `dialog`, `grid`, `listbox`, `menu`, `menubar`, `menuitem`, `menuitemcheckbox`, `menuitemradio`, `meter`, `option`, `progressbar`, `radio`, `radiogroup`, `searchbox`, `slider`, `spinbutton`, `switch`, `tab`, `table`, `tablist`, `textbox`, `tree`, `treegrid`, `treeitem` | The roles only the kit gives an element. The list replaces the default. |

The rule reads the plugin's `pack` and needs its `kit` ([the plugin's page](README.md#the-ui-kit)). It is in no
preset.

```toml
[plugins.frontend]
options = { pack = "react-vite", kit = "src/shared/ui" }

[rules]
"frontend/native-controls" = "error"
```

## Example finding

```text
error frontend/native-controls#element src/pages/home/ui/home-page.tsx:12
  src/pages/home/ui/home-page.tsx draws a native button outside the kit src/shared/ui/
```

## How to fix it

Use the part of the kit that draws the control. When there is none, add it to the kit.
