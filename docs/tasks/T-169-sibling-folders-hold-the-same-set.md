# T-169: Sibling folders hold the same set

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, not released yet) |
| Release | a later `repository`, with T-168 |
| Writer | a writer session on `task/T-169-sibling-folders-hold-the-same-set` |
| Reviewer | an independent review session |
| Depends on | T-168 (one design settles the plugin of both) |
| Touches | `plugins/repository` (a new rule `sibling-folders`, its page and tests), its `CHANGELOG.md`, `README.md`, `docs/guide/plugins.md`, `docs/plan.md`, this task file |

## Goal

Folders side by side often stand for the same thing: brands, tenants, locales, regions. What one of them holds,
each must hold. A missing logo or a missing CSS variable shows only on the page of that one brand.
`frontend/messages` compares the locales of one messages folder, and nothing else is compared.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Cover:
   - **The set.** A glob for the folders (`src/shared/themes/*`) and what is compared: the paths of the
     files, the names of the CSS custom properties in a named file, the keys of a named JSON file.
   - **What is right.** The union of all folders, or one folder named as the model. Say which gives the finding
     a reader can act on, and that one fault gives one finding.
   - **A required list.** Files that each folder must hold, `index.ts` among them. It works with a single
     folder too, where there is nothing to compare. A folder that must be imported through its `index.ts` gets
     its file this way, because `typescript/barrel-imports` is silent about a folder without one.
   - **Optional files.** How a project names what may differ.
   - **Nothing read.** A glob that matches no folder is a finding.
   - **Which plugin.** CSS and JSON are read by `frontend` today, other files by nobody.
2. After the lead's yes, implement it. Fixtures: `a` has `logo.svg` and `b` has not; the theme of `a` has
   `--accent` and that of `b` has not; the words of `a` have `home.title` and those of `b` have not; a folder
   without `index.ts`; one single folder with a required list.

## Design

### The plugin

`repository`, as a new rule `repository/sibling-folders`: "Sibling folders hold the same set". Most of what it
compares is files of any kind, which no language plugin reads. JSON is read with the parser the SDK brings, and
the names of CSS custom properties need a small scanner, no CSS parser. It shares with
`repository/folder-words` (T-168) the code that finds the folders, and has the same scope: repository, globs
relative to the repository root, no preset. Without options it says nothing.

### Options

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

| Option of a set | Default | Meaning |
| --- | --- | --- |
| `folders` | none, needed | Globs of the folders that stand for the same kind of thing. |
| `except` | `[]` | Globs of folders that `folders` matches and that are not one of the kind. |
| `required` | `[]` | Globs of files. Each folder holds at least one file for each. |
| `files` | `[]` | Globs of the files whose paths are compared; `["**"]` for all. |
| `css` | `[]` | CSS files whose custom properties are compared, by name. |
| `json` | `[]` | JSON files whose keys are compared, as dotted paths. |
| `optional` | `[]` | What may differ: a glob of files, or `<file>#<name>` for a property or a key. |

Everything but `folders` and `except` is relative to one folder of the set, and `<name>` in it stands for that
folder's name: `messages.<name>.json`. `*` does not cross `/` in a path; in a name after `#` it matches anything.
`sets` is a list, because themes and locales of one repository are compared with different files.

A set that has `folders` alone compares nothing and is a configuration error, as is an empty `folders`, a glob that
does not parse, and an entry of `css` or `json` that is a glob: it names one file.

### What is right

The union of all folders, without a model. A model folder has to be kept right by hand, and what the model itself
lacks would be reported at every other folder. With the union, **one thing that differs is one finding**, however
many folders lack it. It stands on the smaller side, which is mostly the one to change:

- fewer or as many folders lack the thing as have it: at the first folder that lacks it;
- fewer have it: at the first folder that has it. A stray file is then named itself, not all its siblings.

Something is compared only among the folders that have what holds it. A folder without `images/` gets one finding
for `images/` and none for the files in it; words without the object `home` get one for `home`.

`required` is judged for each folder alone, so it works with a single folder. A file that a `required` glob matches is
not compared by `files`: with `logo.*` one folder may have `logo.svg` and another `logo.png`. A file of `css` or
`json` is required too, unless `optional` names it; a folder without it is then left out of the comparison.

Only names are compared, never values: not the text of a message, the value of a property or the bytes of a file.
A list in JSON is one value, whatever its length. A dot in a key counts as a level: `"home.title"` and `home: { title }`
are the same key `home.title`, since a reader of the finding could not tell them apart either. The properties of a CSS file are taken together, whatever the
selector or the media query they stand in.

### Findings

| Aspect | Text | At | Target |
| --- | --- | --- | --- |
| `required` | `src/shared/themes/b has no index.ts, which every folder of src/shared/themes/* must have` | the folder | `<folder>/<entry>` |
| `file` | `src/shared/themes/b lacks logo.svg, which src/shared/themes/a has` | the folder | `<folder>/<path>` |
| `css` | `src/shared/themes/b/theme.css lacks --accent, which src/shared/themes/a/theme.css has` | the file | `<file>#<property>` |
| `json` | `src/shared/themes/b/words.json lacks home.title, which src/shared/themes/a/words.json has` | the file | `<file>#<key>` |
| `unmatched` | `folders names src/shared/theme/*, which matches no folder`; `except` the same; `files names *.svg, which matches no file of the folders`; `optional names theme.css#--old, which nothing in the folders matches`; `css` and `json`, when every folder may lack the file: `which no folder of the set has` | none | `<option>:<entry>` |

The key of the first four is the entry, path, property or key; that of `unmatched` its target.

With several folders on a side the text names up to three, each by its path, and counts the rest:
`src/shared/themes/b and src/shared/themes/c lack logo.svg, which src/shared/themes/a has`. On the other side it turns
round, and the finding stands at the stray file: `src/shared/themes/a has extra.svg, which src/shared/themes/b and
src/shared/themes/c lack`. A missing folder ends in a slash: `lacks images/`.

What is there in two forms is not missing. A key that holds keys in one file and a value in another is one finding,
`src/shared/themes/b/words.json has a value at home, where src/shared/themes/a/words.json has keys`, turned round when
fewer have keys. A file that has both, `"nav"` and `"nav.home"`, is compared for each: `lacks a value at nav`, `lacks
keys at nav`. Target and key of these end in `:form`, `:value` and `:keys`, so that two differences at one path are
two identities. For `files`: `src/shared/themes/b has a file at logo, where src/shared/themes/a has a folder`. What is in
the keys or the folder is compared among those that have them. What `required` or `optional` takes out is silent: it shows
that its folder or object is there and makes no difference by itself. The help is: "give it the same form in every folder, or
name it in `optional` when the folders may differ in it".

A new folder can move a finding from one folder to another, and a baseline entry or an exception then no longer
matches. The page says so.

Help of `required`: "add the file". Of `file`, `css` and `json`: "add it where it is missing, remove it where nothing
needs it, or name it in `optional` when the folders may differ in it". Of `unmatched`: "fix the entry, or remove it".

A JSON file that is not JSON stops the run with an error that names it, as in `frontend/messages`.

### What stays unseen

- a file that is there and empty, a value that is wrong or was copied from the sibling;
- one property that a file has in one selector and lacks in another (a dark theme beside a light one);
- properties of a stylesheet that the file imports, and those written by code;
- that `a/a-logo.svg` and `b/b-logo.svg` are the same thing: for `files` they are two files. `required` with
  `<name>-logo.svg` says it, and takes them out of `files`;
- what two JSON files call by different keys, and a key written twice in one file.

`frontend/messages` stays as it is: it knows plural forms and the code that reads the keys. A project does not need
both for one messages folder, and the page says so.

### Cost

The rule lists paths and reads the files of `css` and `json` alone. The model of the rule on the application of
T-168, on 2026-12-30, two folders: all paths compared gave 13 paths on one side only, the JSON files 1 key each,
the CSS files none of 47 properties. So the list `files` is off until a project names it: two folders that
are both right may hold pictures of their own, and `required` with `json` and `css` says what matters.

### Tests

- the five fixtures of the scope: `logo.svg`, `--accent`, `home.title`, a folder without `index.ts`, one folder with
  a required list;
- three folders: one lacks a file, one alone has a file, two lack one; each is one finding, at the right folder;
- a missing folder and a missing JSON object are one finding each; a file missing in a folder that one has not;
- `required` with a glob, with `<name>`, and its files left out of `files`; a missing `css` file is one finding;
- a key that is an object in one file and a text in another, on each side; a key with a dot beside a nested one;
- `optional` for a file, a property and a key; `except`; two globs in one set; two sets;
- CSS: a comment, a string, `var(--x)` used and not declared, a property in a media query; JSON: a list, an empty
  object, an object against a text, a file that is no JSON;
- every `unmatched`; every configuration error; no options, no finding and no read;
- both presets are unchanged; the example of the page runs end to end in `crates/gate/tests/plugins.rs`.

### Decided by the lead, 2026-12-30

The union, with the finding on the smaller side. An entry of `optional` that nothing matches is a finding.

## Done when

- One round on the farm exits 0 on the pushed tip, with the component of the plugin.
- No tag is pushed. The lead releases.

## Results of the final round

- **The short run on `e2ed3744`**: every test of the plugin passes; clippy exits 0 on `4ad83381`, whose code is the same.
- **The independent review of `4bc484e9`**: fix first, two major points (a missing key passed, a folder that is there was called
  missing), and smaller ones. All are taken in. The second look found one slip of the fix, mended as well.
- **The full round on `49e25cf8`**, joined with the other tasks of the batch (2026-12-30, on the farm): fmt, clippy, `cargo deny`, the release
  build, the components of all 13 plugins and every test of the workspace exit 0; tests passed 2199 failed 0 ignored 7.

## Resume point

2026-12-30: merged by the lead. The release is `repository` 0.3.2 (T-174).
