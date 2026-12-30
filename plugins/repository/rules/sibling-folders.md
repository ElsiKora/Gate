# `repository/sibling-folders`

Sibling folders hold the same set.

## What it checks and why

Folders side by side often stand for the same kind of thing: brands, tenants, locales, regions. What one of them
holds, each must hold. A missing logo or a missing CSS variable shows only on the page of that one brand. The rule
compares the folders of a set by the paths of their files, by the names of the custom properties in a stylesheet
and by the keys of a JSON file, and a list says what each folder must have. Without options it reads nothing and
reports nothing.

| Aspect | Reported when | At | Target |
| --- | --- | --- | --- |
| `required` | a folder has no file for an entry of `required`, or not the file `css` or `json` names | the folder | `<folder>/<entry>` |
| `file` | one folder has a file or folder that another lacks | the folder, or the stray file | `<folder>/<path>` |
| `css` | one stylesheet declares a custom property that another does not | the stylesheet | `<file>#<property>` |
| `json` | one JSON file has a key that another lacks | the JSON file | `<file>#<key>` |
| `unmatched` | an entry of an option does nothing: it matches nothing, or `except` takes all it matches | none | `<option>:<entry>` |

Scope: repository. Reads history: no. Aspects: `required`, `file`, `css`, `json`, `unmatched`. The key of a finding is
the entry, path, property or key; that of `unmatched` its target. Where a thing is there in two forms, target and key
end in `:form`, `:value` or `:keys`, so an exception for one covers that one alone.

### What is right

The union of all folders; none is the model. Each thing that differs is one finding, however many folders lack it, and
it stands on the smaller side:

- as many folders lack the thing as have it, or fewer: at the first folder that lacks it;
- fewer have it: at the first folder that has it, so a stray file is named itself.

A thing is compared among the folders that have what holds it. A folder without `images/` gets one finding for
`images/` and none for the files in it, and words without the object `home` get one for `home`. What `required` or
`optional` takes out of the comparison still shows that its folder or object is there.

A key that holds keys in one file and a value in another is one finding, `has a value at home, where … has keys`
(`:form`), as is a file where another folder has a folder. A file that has both, `"nav"` and `"nav.home"`, is compared for
each: `lacks a value at nav` (`:value`) or `lacks keys at nav` (`:keys`).

A new folder can turn the smaller side round and move a finding to another folder; a baseline entry or an exception
for it then matches no longer.

Only names are compared, never values: not the text of a message, the value of a property or the bytes of a file. A list
in JSON is one value, whatever its length. A dot in a key counts as a level: `"home.title"` and `home: { title }` are the
same key. The properties of a stylesheet are taken together, whatever the selector or the media query they stand in.

### What it does not see

- A file that is there and empty, and a value that is wrong or was copied from the sibling.
- A property that a file declares for one selector and forgets for another, such as a dark theme beside a light one.
- The properties of a stylesheet that the file imports, and those that code sets.
- That `a/a-logo.svg` and `b/b-logo.svg` are the same thing: for `files` they are two files. Put `<name>-logo.svg` into
  `required`, which also takes them out of `files`.
- A key written twice in one JSON file.

`frontend/messages` compares the locales of one messages folder and knows plural forms; a project does not need both
for the same files. `typescript/barrel-imports` reports nothing about a folder without an `index.ts`; `required` with
`index.ts` sees that each folder has one.

## Options

`sets` is a list, and each set is compared for itself. A set has these options:

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `folders` | list of globs | needed | The folders that stand for the same kind of thing. |
| `except` | list of globs | `[]` | Folders that `folders` matches and that are not one of the kind. |
| `required` | list of globs | `[]` | Each folder holds at least one file for each entry. The files an entry takes are not compared by `files`, so with `logo.*` one folder may have `logo.svg` and another `logo.png`. |
| `files` | list of globs | `[]` | The files whose paths are compared; `["**"]` for all. |
| `css` | list of files | `[]` | The stylesheets whose custom properties are compared. |
| `json` | list of files | `[]` | The JSON files whose keys are compared, as dotted paths. |
| `optional` | list | `[]` | What may differ: a glob of files, or `<file>#<name>` for a property or a key. |

`folders` and `except` are relative to the root of the repository, the others to one folder of the set. `<name>` in them
stands for the name of that folder: `messages.<name>.json`. `*` does not cross `/` in a path and matches anything after
the `#`; a glob that matches a folder takes all it holds, and a key after the `#` all the keys in it.

A backslash escapes the character after it. A property that a finding prints as `--gap-1\.5` goes into `optional` with
two, in single quotes: `'theme.css#--gap-1\\.5'`.

A file of `css` or `json` is required, unless `optional` names it; a folder without it is then left out of the
comparison, and when no folder has it the entry is `unmatched`. `required` works with a single folder too, where there
is nothing to compare.

A set without `folders`, one that compares nothing, and a glob in `css` or `json` are configuration errors. A file of
`json` that is not JSON stops the run with an error that names it.

The rule is repository-scope, so it is set in the root `gate.toml`, in a monorepo too, and no preset turns it on.

```toml
[rules."repository/sibling-folders"]
level = "error"

[[rules."repository/sibling-folders".options.sets]]
folders = ["src/shared/themes/*"]
except = ["src/shared/themes/tools"]
required = ["index.ts", "logo.*"]
files = ["**"]
css = ["theme.css"]
json = ["words.json"]
optional = ["images/winter.png", "theme.css#--banner-*", "words.json#notice.*"]
```

## Example finding

```text
error repository/sibling-folders#css src/shared/themes/b/theme.css
  src/shared/themes/b/theme.css lacks --accent, which src/shared/themes/a/theme.css has
  help: add it where it is missing, remove it where nothing needs it, or name it in `optional` when the folders may differ in it
```

## How to fix it

Add what is missing to the folder the finding names, or remove the stray file, property or key where nothing needs it.
When the folders may differ in it, name it in `optional`. With two folders the finding names the one that lacks the
thing, which may be the one that is right.
