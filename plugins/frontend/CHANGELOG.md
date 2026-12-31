# Changelog

All notable changes to the `frontend` plugin are recorded here. The plugin follows semantic
versioning; a rule id, aspect, option or finding message that changes is a breaking change.

## [0.4.5](https://github.com/ElsiKora/Gate/compare/plugin-frontend-v0.4.4...plugin-frontend-v0.4.5) (2026-12-31)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.11.

**In a project that has `frontend/native-controls` on**, a role is now read that a key takes from an object or a list written there,
`role={{ open: "dialog", shut: "group" }[state]}`. The rule passed it over before.

**In a project that sets `forbid-made-colors` of `frontend/colors`**, a made color is now also reported when a sign or a dot stands
before what is computed, `` `hsl(-${turn}deg 50% 50%)` ``, or a sign before a variable of any kind, `hsl(-$turn, 50%, 50%)`, `hsl(-var(--turn) 50% 50%)`.

A finding of these two rules that is there stays as it is, with one rare exception under `forbid-made-colors`: where such a color holds another made
one, the outer is now reported in place of the inner, as for every made color. `hsl(-$turn, 50%, lightness(rgba($main, 1)))` gave
`rgba($main, 1)` and now gives the whole. An exception or a baseline entry for the inner one then matches nothing: replace it.

**In a project with the pack `nextjs`**, a finding of `frontend/env-access#outside` goes: the literal `process.env.NEXT_RUNTIME` in
the `instrumentation.ts` at the project root. A project that accepted that finding has an entry that may
now match nothing, and the check fails with an error that names it:

- `gate/exceptions` for an exception with the target `instrumentation.ts#process.env`: remove it from `gate.exceptions.toml`.
  It accepts every read of `process.env` in that file. If it still accepts another one, it is not reported, and stays.
- `gate/baseline` for an entry of `gate/baseline.json`: run `bin/gate baseline prune`, which removes it.

### Features

- `frontend/native-controls` takes the option `roles-in-calls`, off by default: a role counts in what a call gets too,
  `role={pick("button")}`. ([b8bf4bf](https://github.com/ElsiKora/Gate/commit/b8bf4bff20a5b3aa4de33998ad6b444285d5a35b))

### Bug Fixes

- `frontend/native-controls` reads a role chosen by key. ([b8bf4bf](https://github.com/ElsiKora/Gate/commit/b8bf4bff20a5b3aa4de33998ad6b444285d5a35b))
- `frontend/colors` with `forbid-made-colors` reads a color whose first number is computed after a sign or a dot, and one
  with a sign before its variable. ([b8bf4bf](https://github.com/ElsiKora/Gate/commit/b8bf4bff20a5b3aa4de33998ad6b444285d5a35b))
- `frontend/env-access` accepts `process.env.NEXT_RUNTIME` in Next.js's `instrumentation.ts`, where Next.js's guide reads it.
  For the same key in most other forms there, the help now says to read it as `process.env.NEXT_RUNTIME`. It sent the key to
  an environment module before. A help is no part of a finding's key, so exceptions and baselines hold. ([e2463d1](https://github.com/ElsiKora/Gate/commit/e2463d1e2b0488b794d2e5f559e7269319ff026f))

## [0.4.4](https://github.com/ElsiKora/Gate/compare/plugin-frontend-v0.4.3...plugin-frontend-v0.4.4) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.10.

In a project whose alias stands only in a tsconfig that the configured one references, as in
a stock Vite app, four rules were silent about every import by the alias. An update can bring:

- **New findings** of `frontend/import-direction`, `frontend/api-boundary#client-import`, `frontend/import-paths` (`public-api`,
  `absolute-inside` and `alias`) and `frontend/server-boundary#server-import`. `frontend/kit-look` and
  `frontend/kit-imports` saw the alias `@/` before, and now see any other, such as `~/`. Their texts, targets and keys are those of
  every other such finding.

In every project whose tsconfig has `references`, also one with the alias in the tsconfig itself, an update can also bring:

- **A finding about a base** that a referenced tsconfig `extends` and that the plugin cannot read, as for the
  configured tsconfig. Grant it with `reads`, as the help says.
- **An error that stops the run** when a referenced tsconfig is not valid JSON. It names the file, once an import asks for it.

A project whose tsconfig has no `references` gets the same findings as before from this. The [guide](../../docs/guide/configuration.md#languages) says which
tsconfig answers for which file.

**In any project** a rule can report a use it missed when a file takes a name from `await import("x", { with: … })` or
`await (import("x"))`; see Bug Fixes.

**In a project that has `frontend/kit-look` on**, the classes of a tagged template, `` <Button className={tw`bg-card`}> ``, are
read; it passed them over before. The new options, those of `frontend/colors` too, are off until a project sets them.

No existing rule id, aspect, option or finding message changes.

### Features

- `frontend/kit-look` takes two options. With `every-component` the classes of every component are judged, wherever it comes from,
  and not only those of a part of the kit. With `reach-inside` a class is reported that places something inside a part,
  `[&>svg]:mt-2`. ([cccf64d](https://github.com/ElsiKora/Gate/commit/cccf64d4c8e425e95a23310309c314f1495e8161))
- `frontend/kit-packages`: an entry of `importers` may be a table that names the files, the packages they may import, and with
  `late = false` that they import none late. A glob stays what it was. ([cccf64d](https://github.com/ElsiKora/Gate/commit/cccf64d4c8e425e95a23310309c314f1495e8161))
- `frontend/colors` takes two options. With `names-in-calls` a color's name counts in what a call gets, `fill={pick("red")}`. With
  `forbid-made-colors` the new aspect `made` reports a color made from another one, `hsl(var(--accent))`. ([cccf64d](https://github.com/ElsiKora/Gate/commit/cccf64d4c8e425e95a23310309c314f1495e8161))
- `frontend/kit-stories` takes the option `other-folders`, the folders of the kit that are no part. Once it is set, the new aspect
  `folder` reports every other folder there without a component. ([cccf64d](https://github.com/ElsiKora/Gate/commit/cccf64d4c8e425e95a23310309c314f1495e8161))

### Bug Fixes

- The module resolver follows the `references` of the tsconfig, for an import that the tsconfig itself leaves open. ([6318afb](https://github.com/ElsiKora/Gate/commit/6318afb2c37f2c5768bb40d527a99dee9958a518))
- The help of `frontend/import-paths#alias` says to remove the alias from the tsconfig that declares it, no longer from
  `tsconfig.json`. A help is no part of a finding's key, so exceptions and baselines hold. ([6318afb](https://github.com/ElsiKora/Gate/commit/6318afb2c37f2c5768bb40d527a99dee9958a518))
- A function taken from `await import("x", { with: … })` or `await (import("x"))` is followed to its package, as one
  from `await import("x")` is. So `frontend/messages` can see a translation function, `frontend/server-boundary` a
  function of TanStack Start, `frontend/state-placement` a store, and the rules on the build's configuration a plugin
  that they missed. A name taken from `await import.source("x")` is not followed any more: that is the module's source,
  not its exports. ([69376c6](https://github.com/ElsiKora/Gate/commit/69376c6621d8ef8b987f37abce957c264c40e91e))
- `frontend/kit-look` reads the classes of a tagged template. One that holds CSS, with a `;`, a `{`
  or a `:` before white space, is left out. ([cccf64d](https://github.com/ElsiKora/Gate/commit/cccf64d4c8e425e95a23310309c314f1495e8161))

## [0.4.3](https://github.com/ElsiKora/Gate/compare/plugin-frontend-v0.4.2...plugin-frontend-v0.4.3) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.10.

The new rules are in no preset, so a project that extends one gets nothing new. Of the rules that exist, `frontend/kit-look`
can report a class it passed over before (Bug Fixes, below).

**A project that turns on the whole family** with `"frontend/*"` gets the new rules with the update, and the check
stops with exit code 2 until it gives them their options: `frontend/kit-stories`, `frontend/kit-catalog` and `frontend/story-pictures` need
the option `kit`, the last two also options of their own, and `frontend/colors` its option `values`. A
project that does not want them turns them off by name, beside the rules of 0.4.2 it has off already:

```toml
[rules]
"frontend/*" = "error"
"frontend/kit-stories" = "off"
"frontend/kit-catalog" = "off"
"frontend/story-pictures" = "off"
"frontend/colors" = "off"
```

### Features

- `frontend/kit-stories`: every part of the kit has `<Part>/<Part>.stories.tsx` with at least one story, no second stories
  file, and no component stands directly in the kit. ([a767085](https://github.com/ElsiKora/Gate/commit/a767085f1430b66bc1ed3881d0726f5bd4376529))
- `frontend/kit-catalog`: the kit's catalog, a Markdown table, has one row for each part, and the row names the part's
  stories. ([a767085](https://github.com/ElsiKora/Gate/commit/a767085f1430b66bc1ed3881d0726f5bd4376529))
- `frontend/story-pictures`: every story has a picture in each theme, `<folder>/<theme>/<part>/<story>.png`, and every
  picture there belongs to a story. ([a767085](https://github.com/ElsiKora/Gate/commit/a767085f1430b66bc1ed3881d0726f5bd4376529))
- `frontend/colors`: a literal color, in a stylesheet or in code, stands in the files of `values` alone, and a raw value, a
  custom property that starts with `raw-prefix`, is read by the files of `meanings` alone. It needs no kit. ([29da27b](https://github.com/ElsiKora/Gate/commit/29da27b28e67f5f12f666536819807b29fb2bc75))

### Bug Fixes

- `frontend/kit-look`: after a computed piece of a template, only the first argument of a call is passed over, not all of
  them. `` `mt-2 ${size}${cn(" flex", "bg-card")}` `` on a part reports `bg-card`. ([a767085](https://github.com/ElsiKora/Gate/commit/a767085f1430b66bc1ed3881d0726f5bd4376529))
- `frontend/kit-look`: a class behind a line break that is written out, `"mt-2\nbg-card"`, is reported at the line of its
  text and not one further down. ([29da27b](https://github.com/ElsiKora/Gate/commit/29da27b28e67f5f12f666536819807b29fb2bc75))

## [0.4.2](https://github.com/ElsiKora/Gate/compare/plugin-frontend-v0.4.1...plugin-frontend-v0.4.2) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.10.

No finding or message of an existing rule changes. The new rules are in no preset, so a project that extends one gets
nothing new.

**A project that turns on the whole family** with `"frontend/*"` gets the new rules with the update, and the check
stops with exit code 2: they need the option `kit`, and `frontend/kit-packages` its option `packages`. A project without a UI
kit turns them off by name:

```toml
[rules]
"frontend/*" = "error"
"frontend/native-controls" = "off"
"frontend/kit-packages" = "off"
"frontend/kit-look" = "off"
"frontend/kit-imports" = "off"
```

One with a kit names its folder, `options = { pack = "react-vite", kit = "src/shared/ui" }` under `[plugins.frontend]`,
and gives `frontend/kit-packages` its `packages`.

### Features

- The option `kit`: the folder of the app's own UI kit. Only the rules below read it. A folder that holds no file, or no
  part, is a finding of each of them. ([49e25cf](https://github.com/ElsiKora/Gate/commit/49e25cf86d1089cd2de77c69b8e2ad0ba592bf1b))
- `frontend/native-controls`: outside the kit no native control (`button`, `input`, `table` and nine more), neither as an
  element nor through `createElement`, and no control's `role` on another element. ([49e25cf](https://github.com/ElsiKora/Gate/commit/49e25cf86d1089cd2de77c69b8e2ad0ba592bf1b))
- `frontend/kit-packages`: only the kit, and the files the project names, import the packages the kit is built on. ([49e25cf](https://github.com/ElsiKora/Gate/commit/49e25cf86d1089cd2de77c69b8e2ad0ba592bf1b))
- `frontend/kit-look`: from outside, a part of the kit gets a place and a width, not a class of ground, text, line, corner,
  shadow, ring, type or filter, no forced class and no property in brackets; and no element gets a `style`. ([49e25cf](https://github.com/ElsiKora/Gate/commit/49e25cf86d1089cd2de77c69b8e2ad0ba592bf1b))
- `frontend/kit-imports`: a part of the kit imports no query library, no router and no messages. The API client stays
  `frontend/api-boundary`'s to report. ([49e25cf](https://github.com/ElsiKora/Gate/commit/49e25cf86d1089cd2de77c69b8e2ad0ba592bf1b))

## [0.4.1](https://github.com/ElsiKora/Gate/compare/plugin-frontend-v0.4.0...plugin-frontend-v0.4.1) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.9. Nothing changes
for a project that sets neither option.

### Features

- `frontend/style-files` takes the option `theme-files`, globs of global stylesheets that may stand outside
  `src/app/styles/` (a library's `src/ui/`), such as `src/shared/themes/*/theme.css` for an app with several brands.
  It takes away the `global` finding about the place of these files alone. A theme counts as the one global
  stylesheet only when the code imports no other. The new aspect `unused-theme` reports
  a glob that permits nothing. ([b470cd6](https://github.com/ElsiKora/Gate/commit/b470cd6ba32a349305585d61cf4da8cfb54714e2))
- `frontend/messages` takes the option `required`, `false` by default. With `true` a base locale that has no file
  or no message is reported even when no code imports the translation library. The finding keeps its message,
  target and key; its help names the option. ([b470cd6](https://github.com/ElsiKora/Gate/commit/b470cd6ba32a349305585d61cf4da8cfb54714e2))

# [0.4.0](https://github.com/ElsiKora/Gate/compare/plugin-frontend-v0.3.3...plugin-frontend-v0.4.0) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.9. The minor
version moves because a `react-vite` or `nextjs` app has to rename files; a `tanstack-start` app does not.

### Breaking

#### Rename the environment modules of a `react-vite` or `nextjs` app

Every app pack now has the names `tanstack-start` has, since a common ESLint rule,
`unicorn/name-replacements`, refuses `env` in a file name:

| Pack | From | To |
| --- | --- | --- |
| `react-vite`, `nextjs` | `src/shared/config/env.ts` | `src/shared/config/environment.ts` |
| `nextjs` | `src/shared/config/server-env.ts` | `src/shared/config/server-environment.ts` |

Correct the imports of the two files with the rename. Until then `frontend/env-access` reports each read in
them as `outside`, as in any other file; its message and help name the new modules.

In an exception for one of the files, change the path of its target. A baseline entry cannot be edited: run
`bin/gate baseline prune`, which removes the entry, then fix the finding that is reported again under the new
path, or give it an exception.

An app that already has a file of a new name gets its findings as those of an environment module, where each
read was `outside` before:

- `prefix`: a key without the public prefix in `environment.ts`, or a read in the other pack's syntax;
- `dynamic`: a read other than by a literal member, such as `const { KEY } = process.env`;
- `server-guard`: a `nextjs` `server-environment.ts` whose first statement is not `import "server-only"`, also when
  it reads no key.

#### Stylesheets imported with `?url`

`frontend/style-files` read them in a `tanstack-start` app only. It now reads them in every pack, and can report:

- `import`: a global stylesheet imported outside the app layer. Import it from the app layer, or in a library
  from `src/index.ts`.
- `global`: a second global stylesheet. Import it from the first one.

#### Messages that were not read

`frontend/messages` can report a project of any pack that changes nothing. It passed without a word when it found
no messages file, an empty one, or files in the messages folder that it does not read. Now it reports them:

| New finding | When | What to do |
| --- | --- | --- |
| `locale-keys`, `<folder>/ has no en.json, the base locale` | the folder holds no locale file, and it holds another file or code imports `react-i18next`, `i18next` or, in `nextjs`, `next-intl` | write the messages there; set `base-locale` when the app is written in another language; turn the rule off when the messages are not in the repository |
| `locale-keys`, `<folder>/en.json holds no message of the base locale` | the base locale's file is an object without a message, such as `{}`, and code imports the library | the same; this one finding replaces those about each message the file lacks |
| `unread` | the messages folder holds a folder, a file that is not `.json`, or a `.json` that is not an object | set `layout = "area-files"` for one file per locale and area; move anything else, a `README.md` or an `index.ts` too, out of the folder |

They have the level of the rule: an error with `frontend/recommended`, a warning with `frontend/adoption`. A
project whose folder holds only `<locale>.json` files, each an object and the base locale's with a message, gets
none of them, nor does an app without translations. When the base locale is there in the other layout,
`<folder>/en/`, only `unread` is reported. What the rule already reported keeps its message,
target and key, except for a call with a `keyPrefix` of its own, below.

### Features

- `frontend/import-alias` passes Vite's own `resolve.tsconfigPaths: true` in every app pack, no longer in
  `tanstack-start` alone. Its help names that option first. ([8480784](https://github.com/ElsiKora/Gate/commit/84807848c95d74e081f0192d21ef54f7f1afda56))
- `frontend/style-files` reads a stylesheet imported with `?url` in every pack. ([8480784](https://github.com/ElsiKora/Gate/commit/84807848c95d74e081f0192d21ef54f7f1afda56))
- `frontend/env-access`: in a `nextjs` app the help of `outside` named the browser's module for every key. It
  now goes by the key, in brackets or destructured too: one without `NEXT_PUBLIC_` belongs in
  `server-environment.ts`, or takes the prefix, but only if its value may be public. For a read whose key it does
  not see the help names both modules. ([8480784](https://github.com/ElsiKora/Gate/commit/84807848c95d74e081f0192d21ef54f7f1afda56))
- `frontend/env-access`: in every pack the help of `prefix` offers the public prefix only if the value may be public. ([8480784](https://github.com/ElsiKora/Gate/commit/84807848c95d74e081f0192d21ef54f7f1afda56))
- `frontend/messages` reads one file per locale and area, `<locale>/<area>.json`, with the new option
  `layout = "area-files"`. With i18next an area is a namespace: the rule reads `t("home:title")`, the option
  `ns`, the hook's namespace and the new options `default-area` and `fallback-areas`, i18next's `defaultNS` and
  `fallbackNS`. With next-intl the files of a locale are one object, and the new aspect `duplicate` reports a
  top-level key that two of them have. The [rule's page](rules/messages.md) says what stays unseen. ([25a66b6](https://github.com/ElsiKora/Gate/commit/25a66b65e2be84005c2df05c2049905d7a396a21))

### Bug Fixes

- `frontend/messages` no longer passes when it reads no message: the findings above. ([25a66b6](https://github.com/ElsiKora/Gate/commit/25a66b65e2be84005c2df05c2049905d7a396a21))
- `frontend/messages` no longer reports false `unknown-key` findings in these cases: ([25a66b6](https://github.com/ElsiKora/Gate/commit/25a66b65e2be84005c2df05c2049905d7a396a21))
  - a next-intl namespace or an i18next `keyPrefix` in a variable (`useTranslations(name)`), which it read as
    none; such a call is now passed without a check;
  - options of an i18next call in a variable or with a spread (`t("title", values)`), which may hold `count`,
    `context` or `keyPrefix`; the key of such a call is now reported only when no message has it, in any form and
    under any prefix, so a mistyped key is still found;
  - the call's own `keyPrefix`, and options after a default text (`t("title", "Title", { count })`), which it did
    not read;
  - the keys asked of a base file whose JSON is not an object: the file alone is reported. Another locale's file
    of that kind also gets one `unread` finding, in place of one `locale-keys` finding for each message.

  Reading the call's own `keyPrefix` can also give a new `unknown-key` finding: `t("title", { keyPrefix: "form" })`
  asks for `form.title`, and passed before when the base locale had only `title`. Such a finding now names the key
  with the call's prefix, not the hook's, so an exception or a baseline entry for it has to be written again.

## [0.3.3](https://github.com/ElsiKora/Gate/compare/plugin-frontend-v0.3.2...plugin-frontend-v0.3.3) (2026-12-30)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.8.

No finding or message changes for `react-vite`, `nextjs` and `react-library`, except the
configuration error for a missing or unknown `pack`, which lists four packs.

### Features

- The pack `tanstack-start`, for a TanStack Start app built with Vite.
  - `frontend/layout` allows Start's entries in `src/` and requires `src/router.tsx`.
  - `frontend/env-access` reads the environment in `src/shared/config/environment.ts` and
    `src/shared/config/server-environment.ts`, both optional. The other packs keep `env.ts` and
    `server-env.ts`.
  - `index.server.ts` is a public API of a slice and a shared segment, as in Next.js
    (`frontend/layout`, `frontend/import-paths`, `frontend/file-names`).
  - `frontend/file-names` allows the dotted part `client`, Start's name for a browser-only file.
  - `frontend/import-paths` passes what Start's generator writes into the route tree, and
    `frontend/api-boundary` lets `src/start.ts` and `src/server.ts` import the API client.
  - `frontend/route-config` requires `tanstackStart` with the standard's route folder and route
    tree, reports `tanstackRouter` beside it, and with the new aspect `entry` an option that moves the
    source directory or one of Start's entries.
  - `frontend/import-alias` also passes Vite's own `resolve.tsconfigPaths: true`, `frontend/style-files`
    reads a stylesheet imported with `?url`, and `frontend/file-names` and `frontend/route-files` take
    an escaped dot in a route's name (`sitemap[.]xml.ts`). ([40fa4d1](https://github.com/ElsiKora/Gate/commit/40fa4d1d4a0e63e47393cc5bf5847eef5a498478))
- `frontend/server-boundary`, in both presets: in a TanStack Start app, `createServerFn` and Start's
  other server calls sit in `api` segments, `src/start.ts` or server-only modules (`placement`), browser
  code imports no server-only module (`server-import`), and Start's import protection stays on
  (`protection`). It reports nothing for the other packs. ([40fa4d1](https://github.com/ElsiKora/Gate/commit/40fa4d1d4a0e63e47393cc5bf5847eef5a498478))

## [0.3.2](https://github.com/ElsiKora/Gate/compare/plugin-frontend-v0.3.1...plugin-frontend-v0.3.2) (2026-12-15)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.7.
No rule id, aspect, option or finding message changes, and no rule changes behaviour.

It is also the first release built on the TypeScript language library as T-114 reshaped it
([f1540f5](https://github.com/ElsiKora/Gate/commit/f1540f597acd508322e43c8aba9aa66ada38299d)):
the plugin's code and tests are as in 0.3.1, and its tests pass.

### Security

- **deps:** `serde_json` moves from 1.0.154 to 1.0.157, out of RUSTSEC-2026-0649 (deserializing
  `RawValue` from a `Map` skips JSON validation), RUSTSEC-2026-0650 (parsing a `Value` from
  untrusted input can overflow the stack) and RUSTSEC-2026-0659 (deserializing a `bool` map key can
  produce a non-UTF-8 error message). None of the three reaches a rule: RUSTSEC-2026-0649 and
  RUSTSEC-2026-0650 need `serde_json`'s `raw_value` feature, which no crate of Gate enables, and
  RUSTSEC-2026-0659 needs a map with `bool` keys, which no rule reads. ([66ca3fc](https://github.com/ElsiKora/Gate/commit/66ca3fc0ea9ec37a63398f8699704ee7e479afb1))

## [0.3.1](https://github.com/ElsiKora/Gate/compare/plugin-frontend-v0.3.0...plugin-frontend-v0.3.1) (2026-11-23)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in a 0.3.0, 0.3.1 or 0.3.2 core. The
findings are the same as 0.3.0's; only the time changes.

### Performance

- Its regular expressions run on `regex-automata` built with its faster engines (the lazy DFA,
  the bounded backtracker, the one-pass DFA and literal prefilters), which report the same matches.
  ([45eda36](https://github.com/ElsiKora/Gate/commit/45eda36e3e5c54bb11ab6885169898c87b76df34))
- A parsed file builds its line index when a line is first asked for, so a file that reports
  nothing and has no syntax error never builds it. ([80518fe](https://github.com/ElsiKora/Gate/commit/80518fe35472aa6a90cbdf8da5a190b5de16cfa2))

# 0.3.0 (2026-11-21)

Built for the plugin interface `gate:plugin@0.3.0`; it loads only in a 0.3.0 core.

### Added

- The `frontend` plugin: one standard for React apps and libraries. The option `pack` names the
  framework (`react-vite`, `nextjs`, `react-library`); every rule needs it, and a missing pack is a
  configuration error that lists the three. Twenty rules: `frontend/layout`,
  `frontend/file-names`, `frontend/typescript-sources`, `frontend/import-direction`,
  `frontend/import-paths`, `frontend/component-names`, `frontend/hook-names`,
  `frontend/state-placement`, `frontend/api-boundary`, `frontend/env-access`,
  `frontend/literal-text`, `frontend/messages`, `frontend/asset-placement`, `frontend/style-files`,
  `frontend/route-files`, `frontend/client-boundary`, `frontend/colocated-files`,
  `frontend/import-alias`, `frontend/route-config` and `frontend/packages`. Two presets:
  `frontend/recommended` (every rule at `error`) and `frontend/adoption` (every rule at `warning`).
  Nuxt and Vue are not covered.
