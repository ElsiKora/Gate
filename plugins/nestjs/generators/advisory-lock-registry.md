# `nestjs/advisory-lock-registry`

The TypeScript family enum and registry of the database advisory locks, written from the manifest in
the form Prettier gives them.

## What it writes

Two files below `folder`:

- `enum/family.enum.ts`: the enum `EDatabaseAdvisoryLockFamily`, one member per family with its
  `familyId`, sorted by `familyId`, and one `Object.freeze` of it.
- `generated/registry.constant.ts`: the constant `DATABASE_ADVISORY_LOCK_REGISTRY_CONSTANT` and the
  private constants it refers to, families and resources sorted by name.

| Manifest | Registry |
| --- | --- |
| each family | `<FAMILY>_RESOURCES` and `<FAMILY>_DEFINITION`, and an entry of `FAMILY_DEFINITIONS` with `allowedOperations`, `familyId`, `isDynamic` (`resourceKind` is `DYNAMIC`), `isProduction` (`scope` is `PRODUCTION`), `predecessorFamilies`, `rank` and `resources` |
| each resource | an entry of `<FAMILY>_RESOURCES` with `allowedOperations` and `resourceId` |
| each `STATIC` family | `<FAMILY>_STATIC_KEYS`, and an entry of `STATIC_KEYS` with one key per resource: `family`, `familyId` and `resourceKey` |
| `resourceDomain`, `schemaVersion` | `RESOURCE_DOMAIN`, `SCHEMA_VERSION` |

Each entry of `FAMILY_DEFINITIONS` has the general type `IDatabaseAdvisoryLockFamilyDefinition`, not
the literal types of its values, so code that needs one family's `rank` or `isDynamic` as a literal
type declares it itself.

Operations and predecessors keep the manifest's order. Every object and array is frozen. Names sort
with `_` first, then digits, then letters. An identifier or rank of five digits or more has `_`
between its thousands. Lines end in LF.

Three lint directives explain themselves with fixed texts. They are part of the output, and no option
changes them, so a lint that admits only approved reasons can name them word for word:

| Above | Reason |
| --- | --- |
| a `rank` other than -1, 0 and 1 | `Generated manifest owns the frozen lock-order rank.` |
| a `resourceId` or `resourceKey` other than -1, 0 and 1 | `Generated manifest owns the frozen resource ABI.` |
| `DATABASE_ADVISORY_LOCK_REGISTRY_CONSTANT` | `Generated constant preserves manifest-derived literal key types.` |

The generator owns no glob: it writes these two files and removes none. When you change `folder`,
delete the files at the old place.

## Set it up

The names in the two files are fixed, and they import from files the project writes with the names
below. A new project follows these steps. The paths are below `folder`, `src/common/advisory-lock` by
default.

1. Write `registry.manifest.json`, the manifest, in the form
   [`nestjs/advisory-lock-manifest`](../rules/advisory-lock-manifest.md) checks:

   ```json
   {
     "schemaVersion": 1,
     "resourceDomain": "shop",
     "families": [
       {
         "name": "CART",
         "familyId": 7,
         "scope": "PRODUCTION",
         "resourceKind": "STATIC",
         "rank": 1,
         "predecessors": [],
         "allowedOperations": [],
         "resources": [
           { "name": "SWEEP", "resourceId": 70, "allowedOperations": ["TRANSACTION_LOCK_EXCLUSIVE"] }
         ]
       }
     ]
   }
   ```

2. Write `enum/operation.enum.ts`, the operations. This is the enum the same rule checks at its
   defaults:

   ```ts
   export enum EDatabaseAdvisoryLockOperation {
     SESSION_LOCK_EXCLUSIVE = "SESSION_LOCK_EXCLUSIVE",
     SESSION_LOCK_SHARED = "SESSION_LOCK_SHARED",
     SESSION_TRY_LOCK_EXCLUSIVE = "SESSION_TRY_LOCK_EXCLUSIVE",
     SESSION_TRY_LOCK_SHARED = "SESSION_TRY_LOCK_SHARED",
     SESSION_UNLOCK_EXCLUSIVE = "SESSION_UNLOCK_EXCLUSIVE",
     SESSION_UNLOCK_SHARED = "SESSION_UNLOCK_SHARED",
     TRANSACTION_LOCK_EXCLUSIVE = "TRANSACTION_LOCK_EXCLUSIVE",
     TRANSACTION_LOCK_SHARED = "TRANSACTION_LOCK_SHARED",
     TRANSACTION_TRY_LOCK_EXCLUSIVE = "TRANSACTION_TRY_LOCK_EXCLUSIVE",
     TRANSACTION_TRY_LOCK_SHARED = "TRANSACTION_TRY_LOCK_SHARED",
   }

   Object.freeze(EDatabaseAdvisoryLockOperation);
   ```

3. Write `interface/family-definition.interface.ts`, for example:

   ```ts
   import type { EDatabaseAdvisoryLockFamily, EDatabaseAdvisoryLockOperation } from "../enum";

   export interface IDatabaseAdvisoryLockFamilyDefinition {
     readonly allowedOperations: ReadonlyArray<EDatabaseAdvisoryLockOperation>;
     readonly familyId: number;
     readonly isDynamic: boolean;
     readonly isProduction: boolean;
     readonly predecessorFamilies: ReadonlyArray<EDatabaseAdvisoryLockFamily>;
     readonly rank: number | null;
     readonly resources: Readonly<
       Record<
         string,
         {
           readonly allowedOperations: ReadonlyArray<EDatabaseAdvisoryLockOperation>;
           readonly resourceId: number;
         }
       >
     >;
   }
   ```

4. Write `interface/key.interface.ts`, for example:

   ```ts
   import type { EDatabaseAdvisoryLockFamily } from "../enum";

   export interface IDatabaseAdvisoryLockKey {
     readonly family: EDatabaseAdvisoryLockFamily;
     readonly familyId: number;
     readonly resourceKey: number;
   }
   ```

5. Write the barrels. The registry imports the first two:

   ```ts
   // enum/index.ts
   export { EDatabaseAdvisoryLockFamily } from "./family.enum";
   export { EDatabaseAdvisoryLockOperation } from "./operation.enum";
   ```

   ```ts
   // interface/index.ts
   export type { IDatabaseAdvisoryLockFamilyDefinition } from "./family-definition.interface";
   export type { IDatabaseAdvisoryLockKey } from "./key.interface";
   ```

   ```ts
   // generated/index.ts
   export { DATABASE_ADVISORY_LOCK_REGISTRY_CONSTANT } from "./registry.constant";
   ```

   ```ts
   // index.ts
   export * from "./enum";
   export * from "./generated";
   export * from "./interface";
   ```

   The compiler needs only the first two. `nestjs/recommended` needs all four: its rule
   [`nestjs/barrel-exports`](../rules/barrel-exports.md) reports a source folder without a barrel, and
   it asks the same of each folder between the source root and `folder`.

6. Turn the generator on in the project's `gate.toml`, with the project's Prettier widths where they
   are not the defaults:

   ```toml
   [generate]
   "nestjs/advisory-lock-registry" = { options = { print-width = 100 } }
   ```

7. Track the manifest, since Gate reads tracked files only; write the two files; track them too:

   ```bash
   git add src/common/advisory-lock
   gate sync
   git add src/common/advisory-lock
   ```

After a change of the manifest, run `gate sync` again. `gate sync --check` fails while either file is
stale or missing.

## Prettier's form

The files are byte for byte what Prettier writes, so the project's Prettier check passes over them.
The generator does not run Prettier or read its configuration: set `print-width` and `tab-width` to
the project's `printWidth` and `tabWidth`. The other settings are Prettier's defaults, and a project
that changes one that shapes these files (`trailingComma`, `singleQuote`, `semi`, `bracketSpacing`,
`useTabs`, `objectWrap`, `quoteProps`) cannot use the generator with a Prettier check of the two
files. The form is that of Prettier 3.8.3 and 3.10.2.

## A manifest it cannot write from

A fault between the entries of the manifest, such as a duplicate, a wrong rank order or an unknown
operation, is for `nestjs/advisory-lock-manifest` to report. The generator writes what the manifest
says. An empty `families` gives an empty enum and an empty registry, whose import of
`EDatabaseAdvisoryLockOperation` is then unused; the compiler refuses that under `noUnusedLocals`.

The generator writes neither file, and reports one finding of
`gate/sync#nestjs/advisory-lock-registry` at the manifest, when:

- the manifest is not tracked or is not JSON;
- a field is missing or has another type;
- a name of a family, a resource or a predecessor is not upper-case ASCII letters, digits and `_`
  with a letter first;
- an operation is not ASCII letters, digits and `_` with no digit first, though the rule's option
  `operations` takes any text;
- a `familyId` or `resourceId` is not a signed int32;
- `schemaVersion` or a `rank` that is not `null` is not an integer JavaScript holds exactly, which is
  one from -9007199254740991 to 9007199254740991;
- `scope` or `resourceKind` is not one of its two values;
- `resourceDomain` holds a double quote, a backslash or a character outside printable ASCII.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `folder` | path | `layout.source-root` + `/common/advisory-lock` | The lock folder. The registry imports `../enum` and `../interface`, so both files keep their places in it. `nestjs/advisory-lock-manifest` does not read this option: a project that sets it sets the rule's `manifest-path` and `operation-enum-path` too. |
| `manifest-path` | path | `folder` + `/registry.manifest.json` | The manifest. A project that sets it for `nestjs/advisory-lock-manifest` sets it here too. |
| `print-width` | integer, 80 to 1000 | `80` | Prettier's `printWidth`. |
| `tab-width` | integer, 1 to 8 | `2` | Prettier's `tabWidth`. |
| `magic-numbers-rule` | string | `"@elsikora/typescript/no-magic-numbers"` | The lint rule disabled above each rank and resource identifier other than -1, 0 and 1; `""` writes no directive. |
| `typedef-rule` | string | `"@elsikora/typescript/typedef"` | The lint rule disabled above the exported constant; `""` writes no directive. |

`layout` is the shared block of `[plugins.nestjs] options` ([its page](../rules/layout.md)). Every
path is relative to the project root and in its normalized form; another form stops the run with an
error that shows it. So does a width outside its range or an option this table does not list.

## Example

At the defaults, the manifest of step 1 gives, among others:

```ts
const CART_DEFINITION: IDatabaseAdvisoryLockFamilyDefinition = Object.freeze({
  allowedOperations: Object.freeze([]),
  familyId: EDatabaseAdvisoryLockFamily.CART,
  isDynamic: false,
  isProduction: true,
  predecessorFamilies: Object.freeze([]),
  rank: 1,
  resources: CART_RESOURCES,
});
```
