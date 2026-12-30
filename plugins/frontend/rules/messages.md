# `frontend/messages`

Every locale has the same messages, none empty, and the code uses only messages that exist.

## What it checks and why

Messages are JSON files in one folder, `src/shared/i18n/messages/` (a library's `src/i18n/messages/`):
nested objects of strings, a key being the dotted path of a leaf. The option `layout` says how the folder
is laid out:

| `layout` | The files |
| --- | --- |
| `locale-files` (default) | `<locale>.json`, one file per locale |
| `area-files` | `<locale>/<area>.json`, one file per locale and area |

- `locale-keys`: a key one locale has and the base locale lacks, or the other way round, reported at
  the locale that differs; with `area-files` also a whole area, once (`<folder>/<locale>#<area>.json` when
  the locale lacks it). With i18next a plural form (`items_few`) one locale has and another lacks is not
  reported when that locale has another form of the same key: each language has its own plural forms.
  The aspect also reports a base locale without messages, at the folder ([below](#an-app-without-messages)).
- `empty`: a message that is empty or white space.
- `unknown-key`: a literal key the code passes to its translation function that the base locale
  lacks. The function is bound as the pack's library binds it: in `nextjs`, next-intl's
  `const t = useTranslations("ns")` or `await getTranslations("ns" | { namespace })`, with `t(…)`,
  `t.rich(…)`, `t.markup(…)` and `t.raw(…)`; in the other packs, react-i18next's
  `const { t } = useTranslation(ns, { keyPrefix })`. With
  i18next, `t(key, { count })` is satisfied by `key` or any of `key_zero`, `key_one`, `key_two`,
  `key_few`, `key_many`, `key_other` and their `key_ordinal_<form>`; `t(key, { context: "x" })` by
  `key_x` or `key`, and with both by the plural forms of either.
- `unread`: a file or folder of the messages folder that the layout does not read, a `README.md` or an
  `index.ts` too, and a messages file whose JSON is not an object. A folder is one finding. Names that
  start with `.` are left out.
- `duplicate`: in `nextjs` with `area-files`, a top-level key that two files of one locale have.

A file that is not JSON stops the run with an error that names it. Target `<path>#<key>`.

### An app without messages

An app that has no messages folder and does not import its pack's translation library gets no finding and
needs no setting. An app that must have messages says so with `required = true`: a base locale that has no file
or no message is then reported whether or not code imports the library. Without it, such a base locale is
reported in two cases:

- it has no file, and the messages folder holds another file or code imports the library;
- its files hold no message (`{}`), and code imports the library. With `area-files` one area that holds a
  message is enough. The messages the other locales have are then not compared.

The library is `react-i18next` or `i18next`, in `nextjs` `next-intl`, imported by value: type-only imports,
tests and stories do not count, and neither does a file whose name starts with `.`. When the base locale is
there in the other layout (`en/` under `locale-files`, `en.json` under `area-files`), only `unread` is reported,
which names it.

An app whose messages are not in its repository (a translation service, a library whose host app supplies
them) gives the rule nothing to read. It turns the rule off:

```toml
[rules]
"frontend/messages" = "off"
```

### Areas

The two libraries map an area to a file in different ways, and the rule follows each one's documentation.

**i18next: an area is a namespace.** Each file is one, named like the file, and a finding names its message
`home:title`. The area of a call is, in this order:

1. the one the key names, `t("home:title")`; a key that is a sentence keeps its colon, as in i18next;
2. the call's own, `t("title", { ns: "home" })`, or each of a list, `{ ns: ["home", "common"] }`;
3. the hook's, `useTranslation("home")`, or the first of `useTranslation(["home", "common"])`, the only one
   of a list react-i18next searches unless it is told otherwise;
4. `default-area`.

`fallback-areas` are searched after it. An app that sets i18next's `ns` but no `defaultNS` has the first of
`ns` as its default, and writes that name in `default-area`.

A `keyPrefix` goes in front of the whole key, as in i18next, so `t("home:title")` under the hook's `keyPrefix`
finds no message and is reported. The call's own `keyPrefix` replaces the hook's, and an empty one takes it
away: `t("home:title", { keyPrefix: "" })`.

**next-intl: an area is only a file.** The files of a locale are spread into one object, so a namespace is a
key inside a file, and `duplicate` reports a key that one file would take from another. A project that
wants its namespaces named like its files writes one top-level key per file, named like the file:
`home.json` holds `{ "home": { "title": "…" } }`.

### What it does not see

- Messages in another place (`public/locales/`, a `.ts` object). The app gets the finding about the missing
  base locale through its import.
- A translation library that is not the pack's; `frontend/packages` reports the ones it knows.
- A key that is not a literal, and every key of a hook whose place the code does not write out:
  - in both layouts, next-intl's namespace (`useTranslations(name)`), i18next's `keyPrefix`, and the options of an
    i18next hook that are a variable or have a spread;
  - with `area-files`, i18next's namespace (`useTranslation(name)`). With `locale-files` one file is one
    namespace, so the name does not matter and the key is checked.
- Part of what a call with options that are not written out asks for: a variable or a spread
  (`t("title", values)`), a `keyPrefix` in a variable, and with `area-files` an `ns` in one. The options may name
  another prefix, area or form, so the key is reported only when no message has it in any area, neither as
  written, nor at the end of a longer key (`home.title`), nor with a form or a key after it (`title_one`,
  `title.short`). A `title` that exists in the wrong place is missed. A prefix or an area outside the messages
  folder can still give a false finding.
- A hook that the project's own module passes on: `import { useTranslation } from "@/shared/i18n"`. Only a
  direct import of the library is followed.
- A hook whose result is not bound as above: `const words = useTranslation()`, `const [t] = useTranslation()`,
  `useTranslations("Home")("title")`.
- next-intl's `t.has(…)` and `createTranslator`; `<Trans i18nKey>`, `i18n.t`, a `t` passed to another
  function, a list of keys and the selector form `t(($) => $.home.title)`.
- An app that takes its translations from a package of its workspace, imports neither library and has no
  messages folder. It gets no finding about a missing base locale either, unless `required` is set.
- The library's own settings: other separators, `nsMode`, how the loader joins the files. `default-area`
  and `fallback-areas` repeat two of them, and the rule does not compare them with the code.

Packs: all four; `duplicate` for `nextjs`.

Scope: project. Language: `typescript`. Reads history: no. Aspects: `locale-keys`, `empty`, `unknown-key`,
`unread`, `duplicate`. Findings name their path as the target unless the text above names another.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `base-locale` | string | `"en"` | The locale every other locale and every key in the code is checked against. |
| `layout` | `"locale-files"` or `"area-files"` | `"locale-files"` | How the messages folder is laid out. |
| `default-area` | string | `"translation"` | i18next's `defaultNS`: the area of a call that names none. |
| `fallback-areas` | list of strings | none | i18next's `fallbackNS`: the areas searched after the call's own. |
| `required` | boolean | `false` | The app must have messages: a base locale without a file or a message is reported even when no code imports the library. |

`default-area` and `fallback-areas` are read only with `area-files` in a pack that uses i18next; set anywhere
else they are a configuration error, as is an empty name.

```toml
[rules]
"frontend/messages" = { level = "error", options = { layout = "area-files", default-area = "common" } }
```

Every rule also reads the plugin's `pack` ([the plugin's page](README.md)).

## Example finding

```text
error frontend/messages src/widgets/home/ui/home.tsx:4
  src/widgets/home/ui/home.tsx shows the message home.missing, which src/shared/i18n/messages/en.json lacks
```

## How to fix it

Add the message to every locale, translate the missing ones, write the empty ones, or correct the key in the code.
For `unread`, set the `layout` the folder has, or move the file out of the folder: code belongs one level
up, in the `i18n` segment.
