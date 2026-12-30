# T-168: A word stands only in its own folder

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-30, not released yet) |
| Release | a later `repository` |
| Writer | a writer session on `task/T-168-words-in-their-own-folder` |
| Reviewer | an independent review session |
| Depends on | nothing |
| Touches | `plugins/repository` (a new rule `folder-words`, its page and tests), its `CHANGELOG.md`, `README.md`, `docs/guide/plugins.md`, `docs/plan.md`, this task file |

## Goal

A product with several brands, tenants or customers wants the name of each in its own folder and nowhere else.
A name in a shared component shows one brand's word to the users of another. No plugin checks this.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Cover:
   - **Which plugin.** The rule reads text and names of files, not a language. `repository` is the first to
     look at.
   - **The entries.** Words, the folders where they may stand, the roots and the file endings that are read.
     Upper and lower case count as the same. A file's name is read as well as its text.
   - **Words from folder names.** The names of the folders that a glob matches are words, each allowed in its
     own folder, so that a new brand is covered without a change of the configuration.
   - **What counts as a word.** `acme` in `acme.example`, `AcmeLogo`, `acme_id` and `pacmen`: say which are
     reported and why. A short or common name (`one`, `go`) must not drown the rule.
   - **Nothing read.** A root or a glob that matches nothing is a finding.
   - **Cost.** Measured on a tree of some thousand files.
2. After the lead's yes, implement it, with synthetic names in every fixture: the word in the text of a shared
   component, in an address, in a file's name, in JSON, and the same word in its own folder.

## Design

### The plugin

`repository`, as a new rule `repository/folder-words`: "A word stands only in its own folder". The rule reads
names and text of any file, which is what this plugin does; it needs `globset` beside the crates the plugin
has. `repository/sibling-folders` (T-169) joins it and shares the code that finds the folders.

Scope: repository, like the other rules of the plugin. Globs are relative to the repository root. The names
often stand in one application and are looked for in a package beside it, which a project's call cannot see.
In a repository with one project nothing differs. The rule is in no preset. Without options it says nothing,
so a repository that turns on the whole family (`"repository/*"`) sees no change after an update.

### Options

```toml
[rules."repository/folder-words"]
level = "error"

[rules."repository/folder-words".options]
folders = ["src/shared/themes/*", "test/themes/*"]
except = ["src/shared/themes/lib"]
places = ["src/app/themes/<name>.css"]
words = { one = ["one.example", "one shop"] }
roots = ["src", "test"]
extensions = ["ts", "tsx", "css", "json", "svg"]
exempt = ["src/generated"]
```

| Option | Default | Meaning |
| --- | --- | --- |
| `folders` | `[]` | Globs of folders. The name of each is a word that may stand in that folder alone. |
| `except` | `[]` | Globs of folders that `folders` matches and that are not one of the kind. |
| `places` | `[]` | More places of a name, with `<name>` in each: a file, or a folder with all it holds. |
| `words` | `{}` | The words of a name, which replace the name itself. A key that no folder has is a name of its own, and its place is the one `places` gives. |
| `roots` | none | What is read: files, or folders with all they hold. Needed as soon as another option is set. |
| `extensions` | every text file | The endings of the files whose text is read. The names of all files under the roots are read. |
| `exempt` | `[]` | What is not read under the roots, neither text nor names: generated code, a list of all the names. |

One grammar for every glob: `*` does not cross `/`, and a glob that matches a folder takes all it holds.
Two folders of one name (`src/shared/themes/acme`, `test/themes/acme`) are two places of one name. A new folder
is covered at once. `except` names the odd folders, instead of a marker file naming the right ones: a new helper
folder is then loud until it is named, while a new theme without its marker would be silent.

Configuration errors: an option is set and `roots` is empty; neither `folders` nor `words` is set; an entry
of `places` lacks `<name>`; a glob does not parse; a word has no letter and no digit.

### What counts as a word

The rule splits text where a reader does: at every character that is no letter and no digit, between a letter
and a digit, and at a capital (`acmeLogo`, `ACMELogo`). A word is found when it starts and ends at such a
split. Upper and lower case count as the same. The parts of a word of several parts are joined by nothing, or
by one of `-`, `_`, `.`, a space, or the character the word itself has there.

| Text | Word | Reported |
| --- | --- | --- |
| `acme.example`, `https://www.acme.example/a`, `help@acme.example` | `acme` | yes |
| `AcmeLogo`, `isAcme`, `ACME_ID`, `acme_id`, `acme2` | `acme` | yes |
| `pacmen`, `acmeology`, `acmeshop.example` | `acme` | no: a longer word. A name written as one with another word goes into `words`. |
| `PaperKite`, `paper_kite`, `Paper Kite`, `paperkite.example` | `paper-kite` | yes |
| `paper`, `kite` | `paper-kite` | no: only the whole name |
| capitals inside a word (`aCme`) | `acme` | yes |
| `"\nacme"`, `%2Facme` | `acme` | yes: an escape is not a part of the word after it |
| `"\nova"`, `%2Fable` | `nova`, `fable` | no: the first letter belongs to the escape |

Where two words overlap, the one that starts first counts, and of two that start together the longer: with the
folders `acme` and `acme-shop`, the text `acme-shop` is a word of the second alone.

**Short and common names.** A folder name of one or two letters and digits is not looked for. It is one finding,
`short`, which asks for the words in `words`. A common name (`one`) is looked for like any other, and its first
run may be long; `words = { one = ["one.example", "one shop"] }` then replaces it, and only those are looked for.
A limit ("found in more than n files") was left out: a name just below it would give a list and just above it one
finding, for the same fault.

### Findings

One finding per file and word, however many lines hold it, and one per name of a file or folder: ten files in
a folder `acme-button` are one finding, at the folder. The part of a path that an entry of `roots`
writes out before its first glob character is not judged.

| Aspect | Text | At | Target | Key |
| --- | --- | --- | --- | --- |
| `text` | `src/shared/ui/footer.tsx has acme in line 3, a word of src/shared/themes/acme`; for more, `in lines 3, 9 and 14`, and after five lines `and 4 more` | the first line | `<path>:<word>` | the word |
| `name` | `src/shared/assets/acme-logo.svg has acme in its name, a word of src/shared/themes/acme` | the file or folder | `<path>:<word>` | the word |
| `short` | `src/shared/themes/go has a name too short to look for` | the folder | the folder | the name |
| `unmatched` | `folders names src/shared/theme/*, which matches no folder`; `roots` and `exempt`: `which matches no tracked file`; `extensions names tsx, md, and no file under the roots has one of them`; `words names acme, which has no folder and no place`; `except`: `which matches no folder that folders matches`; `places`: `which matches no tracked file for any name` | none | `<option>:<entry>` | the same |

Help of `text` and `name`: "keep what belongs to acme in src/shared/themes/acme and let shared code ask for it;
when acme means something else here, write the words that only acme uses in `words`". Of `short`: "write the words
that only this folder uses: words = { go = ["go.example"] }". Of `unmatched`: "fix the entry, or remove it".

`unmatched` is judged by the whole list of tracked files, also in a run over a few changed files
(`--staged`, `--changed`): the interface always gives a rule the whole list, and the changed paths beside it,
which this rule does not ask for. An entry of `places` is unmatched only when it matches for no name at all. A
name whose place does not exist yet is no finding here; that a folder lacks a file is `repository/sibling-folders`
(T-169). An entry of `except` is unmatched when it matches none of the folders that `folders` matches.
An entry of `folders` whose folders `except` takes out, and one of `roots` whose files `exempt` takes out, does nothing
either: `folders names src/*, and except takes every folder it matches`, `roots names src, and exempt takes every file
under it`.

The name of a folder is judged by itself, whatever it holds: `apps/acme-web` above `apps/acme-web/themes/acme` is a
finding with and without another file in it. A folder above a file or folder that `places`
matches may have the name when the entry writes it there with `<name>`.

A word is printed as the configuration or the folder writes it, in the output of the project that has it.

### What stays unseen

- a name joined to other lower-case letters (`acmeshop`), a plural (`acmes`), another alphabet, a misspelling;
- a name split over two strings, two lines or by markup (`<b>Ac</b>me`), and one written as `\u0061`;
- a name in a script without spaces and capitals, unless it stands alone; a name after a single
  backslash that starts with `n`, `r` or `t` (`C:\nova`);
- text inside pictures and other binary files (a NUL byte in the first 8000), whose names are read;
- a second use of a word in a file that has an exception or a baseline entry for it.

### Cost

The rule reads the files under `roots` with one of the `extensions`, once each, and searches one pattern of all
words first; only a file with a hit is looked at word by word. A model of the rule (a script, not the plugin) on
a real application, 2026-12-30: 624 files with 1,164,865 bytes of text gave 5 findings, 4 right and 1 a common
word that the page's `words` answers; with the generated code 1786 files, 3,709,129 bytes and 7 findings. The time
of the component is measured on the farm on a synthetic tree of 3000 files, see the results below.

### Tests

- each row of the table above, in text; the word in an address, in JSON, in a file's name, in a folder's name (one
  finding for the folder), and the same word in its own folder and in a place with `<name>`;
- the name of one folder in the folder beside it; two folders of one name; the longer of two words;
- a new folder is covered without a change of the options; `except` takes one out;
- `words` replaces the name; a key without a folder with a place; `short`, and `words` that answer it;
- several lines are one finding with the first line; the key stays when lines move;
- `extensions` limits the text and not the names; `exempt`; a binary file; a file outside the roots is not read;
- every `unmatched`; every configuration error; no options, no finding and no read;
- both presets are unchanged; the example of the page runs end to end in `crates/gate/tests/plugins.rs`.

### Decided by the lead, 2026-12-30

Repository scope, with the option in the root file alone. `words` replaces the name; there is no list of texts
that do not count, and one file that uses a common word takes an exception.

## Done when

- One round on the farm exits 0 on the pushed tip, with the component of the plugin.
- No tag is pushed. The lead releases.

## Results of the final round

- **The short run on `fc9d75f8`**: clippy and every test exit 0.
- **Measured on the farm** with the component of `4ad83381`, `gate check --timings` on the synthetic tree of 3,000 files and
  7,624,161 bytes, at load 71: the call takes 83 ms and 778,103,232 units of fuel, 20 ms of it for reading. The second and the third
  run come from the cache in 2 ms. Each run gives the expected 29 findings.
- **The independent review of `fc9d75f8`**: merge, with minor points, all taken in.
- **The full round on `49e25cf8`**, joined with the other tasks of the batch (2026-12-30, on the farm): fmt, clippy, `cargo deny`, the release
  build, the components of all 13 plugins and every test of the workspace exit 0; tests passed 2199 failed 0 ignored 7.

## Resume point

2026-12-30: merged by the lead. The release is `repository` 0.3.2 (T-174).
