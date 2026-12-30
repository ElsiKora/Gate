# `repository/folder-words`

A word stands only in its own folder.

## What it checks and why

A product with several brands, tenants or customers keeps each in a folder of its own. The name of one in a
shared component shows the word of one brand to the users of another. The rule takes the names of the folders as
words and looks for them in the text and in the names of all other files, so a new folder is covered without a
change of the options. Without options it reads nothing and reports nothing.

| Aspect | Reported when | At |
| --- | --- | --- |
| `text` | a file holds a word that is not its own; one finding for each file and word, with the lines | the first line |
| `name` | a file or folder has such a word in its name; a folder is one finding, whatever it holds, also one above a folder of `folders` | the file or folder |
| `short` | the name of a folder has fewer than three letters and digits, and `words` gives none for it | the folder |
| `unmatched` | an entry of an option does nothing: it matches nothing, or `except` or `exempt` takes all it matches; `extensions` is judged as a whole, when no file under the roots has one of them | none |

Scope: repository. Reads history: no. Aspects: `text`, `name`, `short`, `unmatched`. The target of `text` and
`name` is `<path>:<word>` and their key the word, so an exception or a baseline entry keeps matching when lines
move, and covers a second use of the word in that file too. The target of `short` is the folder, that of
`unmatched` `<option>:<entry>`.

### What counts as a word

Text is split where a reader splits it: at every character that is no letter and no digit, between a letter and a
digit, and at a capital. A word starts and ends at such a split. Upper and lower case count as the same.

| Text | Word | Reported |
| --- | --- | --- |
| `acme.example`, `https://www.acme.example/a`, `help@acme.example` | `acme` | yes |
| `AcmeLogo`, `isAcme`, `ACME_ID`, `acme_id`, `acme2` | `acme` | yes |
| `"\nacme"` in a string, `%2Facme` in an address | `acme` | yes |
| `pacmen`, `acmeology`, `acmeshop.example` | `acme` | no |
| `"\nova"` in a string, `%2Fable` in an address | `nova`, `fable` | no: the first letter belongs to the escape |
| `PaperKite`, `paper_kite`, `Paper Kite`, `paperkite.example` | `paper-kite` | yes |
| `paper`, `kite` | `paper-kite` | no |

The parts of a word are joined by nothing, by one of `-`, `_`, `.` and a space, or by the character the word itself
has there. Of two words that overlap, the one that starts first counts, and of two that start together the longer:
beside the folders `acme` and `acme-shop`, the text `acme-shop` is a word of the second alone.

A name that is a common word (`one`) is looked for like any other, and may be found in many files. Write the words
that only that folder uses in `words`; they replace the name. For a name of one or two letters the rule asks for them
with `short`.

### What it does not see

- A name joined to other small letters (`acmeshop`), its plural (`acmes`), a misspelling, or the name in another
  alphabet. Write them in `words`, with the name itself.
- A name in a script without spaces and capitals, such as Chinese or Thai, inside other text. It is found where it
  stands alone, between characters that are no letters.
- A name after a single backslash that starts with `n`, `r` or `t` (`C:\nova`): it reads like the escape of a string.
- A name split over two strings or lines, or by markup, and one written with character codes.
- Text in pictures and other binary files, which have a NUL byte in their first 8000 bytes. Their names are read.

## Options

Every glob is relative to the root of the repository. `*` does not cross `/`, and a glob that matches a folder takes
all it holds.

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `folders` | list of globs | `[]` | The folders. The name of each is a word that may stand in that folder alone; two folders of one name are two places of it. |
| `except` | list of globs | `[]` | Folders that `folders` matches and that are not one of the kind. |
| `places` | list of globs | `[]` | More places of a name, with `<name>` in each. A folder above such a place that the entry writes with `<name>` may have it in its name: `src/app/acme` when `src/app/<name>/theme.css` matches `src/app/acme/theme.css`. |
| `words` | table of lists | `{}` | The words of a name, which replace the name itself. A key that no folder has is a name of its own, and its place is the one `places` gives. |
| `roots` | list of globs | `[]` | What is read. The part of a path that an entry writes out before its first glob character is not judged. |
| `extensions` | list of strings | `[]` | The endings of the files whose text is read, without the dot; every text file when empty. The names of all files are read. |
| `exempt` | list of globs | `[]` | What is not read under the roots, neither text nor names: generated code, a list of all the names. |

`roots`, and `folders` or `words`, are needed as soon as an option is set; without them the configuration is refused,
as it is for an entry of `places` without `<name>`, an empty list in `words` and an ending with a dot.

`unmatched` is judged by all tracked files, also in a run over a few changed files. An entry of `places` is reported
only when it matches for no name at all: that one folder has no such file yet is no finding of this rule.

The rule is repository-scope, so it is set in the root `gate.toml`, in a monorepo too, and no preset turns it on.

```toml
[rules."repository/folder-words"]
level = "error"

[rules."repository/folder-words".options]
folders = ["src/shared/themes/*"]
except = ["src/shared/themes/tools"]
places = ["src/app/themes/<name>.css"]
words = { one = ["one.example", "one shop"] }
roots = ["src"]
extensions = ["ts", "tsx", "css", "json", "svg"]
exempt = ["src/generated"]
```

## Example finding

```text
error repository/folder-words#text src/shared/ui/footer.tsx:3
  src/shared/ui/footer.tsx has acme in line 3, a word of src/shared/themes/acme
  help: keep what belongs to acme in src/shared/themes/acme and let shared code ask for it; when acme means something else here, write the words that only acme uses in `words`
```

## How to fix it

Move the text, the address or the picture into the folder it belongs to, and let the shared code take it from
there. A file that has to name them all, such as a list for the build, goes into `exempt`, and a file that uses a common
word in its other sense takes an exception for its target.
