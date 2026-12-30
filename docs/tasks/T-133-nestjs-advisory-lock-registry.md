# T-133: A `nestjs` generator writes the advisory lock registry from its manifest

| Field | Value |
| --- | --- |
| Status | done (merged 2026-12-29, not released yet) |
| Release | next `nestjs` (0.3.6) |
| Writer | a writer session on `task/T-133-nestjs-advisory-lock-registry` |
| Reviewer | an independent review session |
| Depends on | `main` at `c3d5c2ef` or later |
| Touches | `plugins/nestjs` (a new generator, its page and tests, the README), `plugins/nestjs/CHANGELOG.md`, `crates/gate/tests/plugins.rs` (one end-to-end test), `docs/guide/plugins.md` (the generator's entry; the plugin has no README), `docs/plan.md`, this task file |

## Goal

`nestjs/advisory-lock-manifest` checks the manifest of a service's database advisory locks. Three
consumers also keep a script of 180 to 190 lines that writes two TypeScript files from the manifest,
in Prettier's form: the enum of the lock families and the registry. A step runs the script. The input
and the output are all tracked. So this is a generator: `gate sync` writes both files,
`gate sync --check` fails when one is stale, and the products drop the script and the step.

## Scope

1. Design first. Write the shape in this file and message the lead before any code.
   - Read `nestjs/advisory-lock-manifest` and its manifest format. Name the generator, its options
     (the registry's path, at least), and what it writes for each manifest entry.
   - Write the output byte for byte as Prettier would, with the consumer's Prettier settings named
     as options or fixed defaults. Say which settings matter for this file's shape, and how the
     generator stays equal to Prettier's output without running Prettier.
   - Say what an empty or invalid manifest gives. An invalid one is the check's finding, not
     the generator's error, unless the generator cannot write.
   - The lead sends the design to the consumer, who compares it with its script's output.
2. After the lead's yes, implement it.
   - Write synthetic fixtures: a manifest, and the expected registry byte for byte.
   - Include an entry with every field the manifest has, and an empty manifest.
   - Show that `gate sync --check` fails on a stale registry and passes on a fresh one.
3. Write the generator page, add it to the README, and add an `## Unreleased` section to
   `plugins/nestjs/CHANGELOG.md`.
4. Change nothing else: not the core, not the interface, and no rule's findings.

## Done when

- One lane round on the pushed tip exits 0 for fmt, clippy, test, deny, the release build and the
  `nestjs` component. Run tests with `-j 4` and `-- --test-threads=4`.
- Each exit code is read from cargo's own status.
- The agreed design, the tests and the round's exit codes are in this file.
- No tag is pushed. The lead releases.

## Design (approved by the lead with shape A, 2026-12-29)

### What the three scripts do today

- Each script writes **two** files from the manifest: the family enum (`enum/family.enum.ts`) and
  the registry (`generated/registry.constant.ts`). The generator has to write both, or the products
  keep half of the script.
- The scripts write **two shapes** of the registry. Two products nest every literal in the exported
  constant. The third first writes private constants (`<FAMILY>_RESOURCES`, `<FAMILY>_DEFINITION`,
  `<FAMILY>_STATIC_KEYS`) and refers to them, because its lint admits at most three nested calls.
  The exported value is the same.
- Each script is 180 to 190 lines on the products' main branches, not 540, and validates nothing.

### One shape

The generator writes only the shape with private constants (A in the first draft), so Gate keeps one
way to write a registry. The third product's script says its lint accepts no other. The first two
products get one rewrite of a generated file; its exported value is the same. The lock folder and its
unit tests of a product with nested literals compile against this shape with no error. An
option for both shapes was rejected.

The first consumer accepts the shape. The lead reports that its lint, its Prettier check, its type
checks of source and tests and its build passed on a trial branch with the sample kept outside this
repository. The entries of `FAMILY_DEFINITIONS` have the general definition type there, not literal
types, and no reader needs those; the page says so. The second product's result is awaited.

### Name and options

`nestjs/advisory-lock-registry`. It owns no glob: it writes exactly two files.

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `folder` | path | `layout.source-root` + `/common/advisory-lock` | The lock folder. The generator writes `enum/family.enum.ts` and `generated/registry.constant.ts` below it. |
| `manifest-path` | path | `folder` + `/registry.manifest.json` | The manifest, as in `nestjs/advisory-lock-manifest`. |
| `print-width` | integer, 80 to 1000 | `80` | Prettier's `printWidth`. |
| `tab-width` | integer, 1 to 8 | `2` | Prettier's `tabWidth`. |
| `magic-numbers-rule` | string | `"@elsikora/typescript/no-magic-numbers"` | The lint rule disabled above a rank or resource id other than -1, 0 and 1; `""` writes no directive. |
| `typedef-rule` | string | `"@elsikora/typescript/typedef"` | The lint rule disabled above the exported constant; `""` writes no directive. |

- `folder` replaces a separate path for each file: the registry imports `../enum` and
  `../interface`, so two free paths could write imports that do not resolve.
- The two width defaults are Prettier's own. The three products set `print-width = 100` and
  `tab-width = 1`.
- The names in the output are fixed: `EDatabaseAdvisoryLockFamily`,
  `EDatabaseAdvisoryLockOperation`, `IDatabaseAdvisoryLockFamilyDefinition`,
  `IDatabaseAdvisoryLockKey` and `DATABASE_ADVISORY_LOCK_REGISTRY_CONSTANT`. The project writes the
  operation enum, the two interfaces and the `index.ts` files.

### What it writes

- **Family enum**: one member per family, `<NAME> = <familyId>`, sorted by `familyId`, then one
  `Object.freeze(EDatabaseAdvisoryLockFamily)`.
- **Registry**, families and resources sorted by name:

| Manifest | Output |
| --- | --- |
| each family | `<NAME>_RESOURCES`, then `<NAME>_DEFINITION` with `allowedOperations`, `familyId`, `isDynamic` (`resourceKind` is `DYNAMIC`), `isProduction` (`scope` is `PRODUCTION`), `predecessorFamilies`, `rank` and `resources`; an entry of `FAMILY_DEFINITIONS` |
| each resource | an entry of `<NAME>_RESOURCES` with `allowedOperations` and `resourceId` |
| each `STATIC` family | `<NAME>_STATIC_KEYS`, one key per resource with `family`, `familyId` and `resourceKey`; an entry of `STATIC_KEYS` |
| `resourceDomain`, `schemaVersion` | `RESOURCE_DOMAIN`, `SCHEMA_VERSION` |

- Operations and predecessors keep the manifest's order. Every array and object is frozen.
- A number of five digits or more has `_` between its thousands.
- Names sort as the scripts' `localeCompare` sorts them: `_`, then digits, then letters. Byte order
  puts `_` last and gives another file.
- The reasons of the three lint directives are fixed, word for word, because a product's lint admits
  only approved wording: "Generated manifest owns the frozen lock-order rank.", "Generated manifest
  owns the frozen resource ABI." and "Generated constant preserves manifest-derived literal key
  types." The page lists them, and the byte-for-byte fixtures hold them.
- Lines end in LF. No marker line is added, since the scripts write none.

### Equal to Prettier without running it

- Settings that change these files: `printWidth` and `tabWidth` (the two options), and
  `trailingComma: "all"`, `singleQuote: false`, `semi: true`, `bracketSpacing: true` and
  `useTabs: false`, which are fixed at Prettier's defaults. `endOfLine` is always LF, as in the
  scripts. Another value of a fixed setting is not supported, and the page says so.
- The width decides whether these break: an import, an array of operations or predecessors, a value
  after its key, a type argument, the start of a private constant, and a short `FAMILY_DEFINITIONS`
  or `STATIC_KEYS` object. Prettier has several layouts for the last three, so "break when the line
  is too long" is not enough. The generator therefore builds the file as Prettier's own document
  (groups, indents, optional line breaks) and prints it with Prettier's algorithm, limited to the
  syntax these files have.
- Measured outside this repository, on the scripts' own source text:
  - Prettier 3.8.3 and 3.10.2 both give the committed enum and registry of all three products byte
    for byte. They also agree with each other on 1077 random manifests.
  - A throwaway model with only the "too long" rule equals Prettier on only 241 of 366 random
    manifests in this shape at width 100 and indent 1, so the document printer is needed.
- Proof for the implementation: fixtures in the plugin's tests hold Prettier's output for synthetic
  manifests at 100/1, 80/2 and 120/4. Outside the repository, the built component runs over random
  manifests at the same settings and must equal both Prettier versions with no difference.
- That comparison covers 800 random manifests at five kinds of setting (100/1, 80/2, 120/4, 80/8 and
  random ones). It runs on the build farm with the `gate` built from the same commit, not with the
  released core, and with the component `scripts/build-component.sh` builds.
- A later Prettier that formats these files differently fails the project's own Prettier check, so
  it cannot go unnoticed where that check runs.

### Empty, invalid and missing manifests

| Manifest | Generator | `nestjs/advisory-lock-manifest` |
| --- | --- | --- |
| `families` is `[]` | writes an empty enum and a registry with empty `FAMILY_DEFINITIONS` and `STATIC_KEYS`, as the scripts do | reports the header |
| breaks a rule between entries (a duplicate, a rank order, an unknown predecessor or operation, a dynamic family with resources) | writes what the manifest says | reports it |
| cannot be written: not JSON, a missing field or one of the wrong type, a name that is not upper-case, an operation that is not ASCII letters, digits and `_`, an id outside int32, a rank JavaScript does not hold exactly, a `scope` or `resourceKind` that is not one of its two values, a `resourceDomain` with a double quote, a backslash or a character outside printable ASCII | writes neither file and reports one finding, `gate/sync#nestjs/advisory-lock-registry`, at the manifest with the field and the reason | reports it, except those characters in `resourceDomain` |
| not tracked | writes neither file and reports one finding at `manifest-path` | reports it |

The last two are findings because writing nothing in silence would let `gate sync --check` pass over
a stale registry when the rule is off.

The generator hands the core both files or neither. The core writes files one after another, so an
I/O error between the two leaves the first one changed; the run then fails, `gate sync --check`
reports the stale file, and the next `gate sync` repairs it.

### Tests

- Both files byte for byte: a manifest with every field, both kinds, both scopes, a `null` rank, a
  negative id and ids -1, 0 and 1, at the three settings; an empty manifest.
- Names whose order differs between byte order and `localeCompare`.
- Each row of the table above; each option, and a path that is not in normal form.
- `gate sync --check` fails on a stale registry and on a stale enum, and passes after `gate sync`.

## Results

First run on the build farm, 2026-12-29, on `1e1fdbfa`:

| Command | Exit code | Result |
| --- | --- | --- |
| `cargo clippy --locked --workspace --all-targets --keep-going -- -D warnings` | 101 | one lint, `similar_names` in `shared/prettier.rs`; fixed |
| `cargo test --locked -p gate-plugin-nestjs --no-fail-fast -- --test-threads=8` | 101 | one test failed: it expected a line at the wrong depth. Both Prettier versions accept the text the generator printed, so the test was corrected and not the generator. Every fixture matched. |

The independent review of `1e1fdbfa` found nothing that must be fixed, four points that should be
and seven nits. All eleven are fixed:

- The generator checks the ranges of `print-width` and `tab-width` itself, because the core reads no
  generator's schema. An unknown option was already an error; a test now holds it.
- The finding's id is written in full, `gate/sync#nestjs/advisory-lock-registry`.
- `crates/gate/tests/plugins.rs` runs the built component: `gate sync --check` fails on a stale enum
  and on a stale registry, names only the stale file, and passes after `gate sync`. A manifest that
  cannot be written from leaves both files as they were.
- The page is a list of steps for a new project. Its files, taken from the page into an empty project
  with the `small` fixture's output, compile with `tsc` in strict mode (exit 0), and
  `nestjs/recommended` with `nestjs/advisory-lock-manifest` reports nothing in the lock folder
  (released core 0.3.7). Without `generated/index.ts` it reports `nestjs/barrel-exports#missing`.

No name, resource domain or identifier above 7 of a fixture occurs in a consumer's manifest or generated files.

## Results of the final round

On `2915b7bf`, on the farm with git 2.54.0: fmt 0, clippy 0, `cargo deny` 0, the release build 0, the
`nestjs` component 0, `cargo test --locked -p gate` 0 and `cargo test --locked --workspace --exclude gate`
0; 1,791 passed, 0 failed, 7 ignored. The reviewer confirmed the fix round and found nothing new.

**The comparison with Prettier** on the same commit: the built component wrote both files for 800
random manifests through `gate sync`, and all 800 enums and all 800 registries are equal to Prettier's
output byte for byte.

The second product answered on 2026-12-30: its lint, Prettier check, type check and the 124 test cases that
read the registry pass on the sample, and the exported value is the same.

## Resume point

2026-12-29: merged by the lead. The release is `nestjs` 0.3.6.
