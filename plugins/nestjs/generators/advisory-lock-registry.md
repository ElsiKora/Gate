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
with `_` first, then digits, then letters. A number of five digits or more has `_` between its
thousands. Lines end in LF.

Three lint directives explain themselves with fixed texts. They are part of the output, and no option
changes them, so a lint that admits only approved reasons can name them word for word:

| Above | Reason |
| --- | --- |
| a `rank` other than -1, 0 and 1 | `Generated manifest owns the frozen lock-order rank.` |
| a `resourceId` or `resourceKey` other than -1, 0 and 1 | `Generated manifest owns the frozen resource ABI.` |
| `DATABASE_ADVISORY_LOCK_REGISTRY_CONSTANT` | `Generated constant preserves manifest-derived literal key types.` |

The generator owns no glob: it writes these two files and removes none. When you change `folder`,
delete the files at the old place.

## What the project writes

The names in the two files are fixed. A new project writes these files in `folder`, with these names:

1. `registry.manifest.json`: the manifest, in the form
   [`nestjs/advisory-lock-manifest`](../rules/advisory-lock-manifest.md) checks.
2. `enum/operation.enum.ts`: the enum `EDatabaseAdvisoryLockOperation`, one member per operation. The
   same rule checks it.
3. `enum/index.ts`: exports `EDatabaseAdvisoryLockFamily` and `EDatabaseAdvisoryLockOperation`.
4. An interface file each for `IDatabaseAdvisoryLockFamilyDefinition` and
   `IDatabaseAdvisoryLockKey`, for example:

   ```ts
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

   export interface IDatabaseAdvisoryLockKey {
     readonly family: EDatabaseAdvisoryLockFamily;
     readonly familyId: number;
     readonly resourceKey: number;
   }
   ```

5. `interface/index.ts`: exports the two interfaces.
6. `generated/index.ts`: exports `DATABASE_ADVISORY_LOCK_REGISTRY_CONSTANT` from
   `./registry.constant`, where the project imports folders through a barrel.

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
says. An empty `families` gives an empty enum and an empty registry.

The generator writes neither file, and reports one finding of `gate/sync#advisory-lock-registry` at
the manifest, when:

- the manifest is not tracked or is not JSON;
- a field is missing or has another type;
- a name of a family, a resource or a predecessor is not upper-case letters, digits and `_`, or an
  operation is not an identifier;
- a `familyId` or `resourceId` is not a signed int32;
- `scope` or `resourceKind` is not one of its two values;
- `resourceDomain` holds a double quote, a backslash or a character outside printable ASCII.

## Options

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `folder` | path | `layout.source-root` + `/common/advisory-lock` | The lock folder. The registry imports `../enum` and `../interface`, so both files keep their places in it. |
| `manifest-path` | path | `folder` + `/registry.manifest.json` | The manifest. A project that sets it for `nestjs/advisory-lock-manifest` sets it here too. |
| `print-width` | integer, 80 to 1000 | `80` | Prettier's `printWidth`. |
| `tab-width` | integer, 1 to 8 | `2` | Prettier's `tabWidth`. |
| `magic-numbers-rule` | string | `"@elsikora/typescript/no-magic-numbers"` | The lint rule disabled above each rank and resource identifier other than -1, 0 and 1; `""` writes no directive. |
| `typedef-rule` | string | `"@elsikora/typescript/typedef"` | The lint rule disabled above the exported constant; `""` writes no directive. |

`layout` is the shared block of `[plugins.nestjs] options` ([its page](../rules/layout.md)). Every
path is relative to the project root and in its normalized form; another form stops the run with an
error that shows it.

```toml
[generate]
"nestjs/advisory-lock-registry" = { options = { print-width = 100 } }
```

## Example

At the defaults, a static family `CART` with `familyId` 7, `rank` 1 and the resource `SWEEP` with
`resourceId` 70 gives, among others:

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
