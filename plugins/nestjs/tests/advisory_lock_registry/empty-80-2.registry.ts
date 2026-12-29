import type {
  IDatabaseAdvisoryLockFamilyDefinition,
  IDatabaseAdvisoryLockKey,
} from "../interface";

import {
  EDatabaseAdvisoryLockFamily,
  EDatabaseAdvisoryLockOperation,
} from "../enum";

// eslint-disable-next-line @elsikora/typescript/typedef -- Generated constant preserves manifest-derived literal key types.
export const DATABASE_ADVISORY_LOCK_REGISTRY_CONSTANT = Object.freeze({
  FAMILY_DEFINITIONS: Object.freeze({}),
  RESOURCE_DOMAIN: "shop",
  SCHEMA_VERSION: 1,
  STATIC_KEYS: Object.freeze({}),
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
