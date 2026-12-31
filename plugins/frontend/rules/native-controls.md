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
  (`role={open ? "dialog" : undefined}`), in an object or a list written there of which a key takes one value
  (`role={{ open: "dialog", shut: "group" }[state]}`), in a list of roles, and in
  `createElement("div", { role: "button" })`. With the option [`roles-in-calls`](#options) also in what a call gets
  (`role={pick("button")}`). Target `<path>#role:button`. An element that is a control itself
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
- An element whose name is a choice between two components: `createElement(open ? Button : Card, { role: "button" })`,
  and one whose name a key takes: `createElement({ open: "dialog", shut: "div" }[state])`.
- A role that a template cuts (`` `tab${rest}` ``), one that comes in a variable, also in a map with a name (`roles[state]`),
  and one in properties that are spread (`{...given}`).
- A role in a call without the option [`roles-in-calls`](#options), and with it what a function returns that the call gets:
  `useMemo(() => "dialog", [])`.
- A role that is computed in another way, also in a call: put together with `+` (`"button " + rest`), taken by name (`{ … }.open`), by
  two keys, from a choice of two objects, through `?.[…]`, or from what a call returns (`pick("button")[0]`).

Packs: all four.

Scope: project. Language: `typescript`. Reads history: no. Aspects: `element`, `role`, `input`.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `roles` | list of roles, at least one | `alertdialog`, `button`, `checkbox`, `combobox`, `dialog`, `grid`, `listbox`, `menu`, `menubar`, `menuitem`, `menuitemcheckbox`, `menuitemradio`, `meter`, `option`, `progressbar`, `radio`, `radiogroup`, `searchbox`, `slider`, `spinbutton`, `switch`, `tab`, `table`, `tablist`, `textbox`, `tree`, `treegrid`, `treeitem` | The roles only the kit gives an element. The list replaces the default. |
| `roles-in-calls` | boolean | `false` | Whether a role counts in what a call gets that stands in the place of a role. |

The rule reads the plugin's `pack` and needs its `kit` ([the plugin's page](README.md#the-ui-kit)). It is in no
preset.

```toml
[plugins.frontend]
options = { pack = "react-vite", kit = "src/shared/ui" }

[rules]
"frontend/native-controls" = "error"
```

**`roles-in-calls`** reads the arguments of the call, those of a call inside it, the elements of a list and the values of an
object there, and the list a call stands on: `role={["tab", rest].join(" ")}`. A key, a condition and a comparison are none. What
a call gets need not be what it returns: `roleOf("table")` and `role.replace("button", "link")` are reported too. Leave it off
when the app has such helpers. It adds findings and changes none that is there without it.

## Example finding

```text
error frontend/native-controls#element src/pages/home/ui/home-page.tsx:12
  src/pages/home/ui/home-page.tsx draws a native button outside the kit src/shared/ui/
```

## How to fix it

Use the part of the kit that draws the control. When there is none, add it to the kit.
