import type {
  IDatabaseAdvisoryLockFamilyDefinition,
  IDatabaseAdvisoryLockKey,
} from "../interface";

import {
  EDatabaseAdvisoryLockFamily,
  EDatabaseAdvisoryLockOperation,
} from "../enum";

const CART_RESOURCES: IDatabaseAdvisoryLockFamilyDefinition["resources"] =
  Object.freeze({
    SWEEP: Object.freeze({
      allowedOperations: Object.freeze([
        EDatabaseAdvisoryLockOperation.TRANSACTION_LOCK_EXCLUSIVE,
      ]),
      // eslint-disable-next-line @elsikora/typescript/no-magic-numbers -- Generated manifest owns the frozen resource ABI.
      resourceId: 70,
    }),
  });

const CART_DEFINITION: IDatabaseAdvisoryLockFamilyDefinition = Object.freeze({
  allowedOperations: Object.freeze([]),
  familyId: EDatabaseAdvisoryLockFamily.CART,
  isDynamic: false,
  isProduction: true,
  predecessorFamilies: Object.freeze([]),
  rank: 1,
  resources: CART_RESOURCES,
});

const CART_STATIC_KEYS: Readonly<
  Record<"SWEEP", Readonly<IDatabaseAdvisoryLockKey>>
> = Object.freeze({
  SWEEP: Object.freeze({
    family: EDatabaseAdvisoryLockFamily.CART,
    familyId: EDatabaseAdvisoryLockFamily.CART,
    // eslint-disable-next-line @elsikora/typescript/no-magic-numbers -- Generated manifest owns the frozen resource ABI.
    resourceKey: 70,
  }) as unknown as Readonly<IDatabaseAdvisoryLockKey>,
});

// eslint-disable-next-line @elsikora/typescript/typedef -- Generated constant preserves manifest-derived literal key types.
export const DATABASE_ADVISORY_LOCK_REGISTRY_CONSTANT = Object.freeze({
  FAMILY_DEFINITIONS: Object.freeze({
    [EDatabaseAdvisoryLockFamily.CART]: CART_DEFINITION,
  }),
  RESOURCE_DOMAIN: "shop",
  SCHEMA_VERSION: 1,
  STATIC_KEYS: Object.freeze({ CART: CART_STATIC_KEYS }),
} as const satisfies {
  readonly FAMILY_DEFINITIONS: Readonly<
    Record<EDatabaseAdvisoryLockFamily, IDatabaseAdvisoryLockFamilyDefinition>
  >;
  readonly RESOURCE_DOMAIN: string;
  readonly SCHEMA_VERSION: number;
  readonly STATIC_KEYS: Readonly<
    Record<string, Readonly<Record<string, Readonly<IDatabaseAdvisoryLockKey>>>>
  >;
});
