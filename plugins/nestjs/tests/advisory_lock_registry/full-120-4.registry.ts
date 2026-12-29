import type { IDatabaseAdvisoryLockFamilyDefinition, IDatabaseAdvisoryLockKey } from "../interface";

import { EDatabaseAdvisoryLockFamily, EDatabaseAdvisoryLockOperation } from "../enum";

const CART_RESOURCES: IDatabaseAdvisoryLockFamilyDefinition["resources"] = Object.freeze({});

const CART_DEFINITION: IDatabaseAdvisoryLockFamilyDefinition = Object.freeze({
    allowedOperations: Object.freeze([EDatabaseAdvisoryLockOperation.TRANSACTION_LOCK_EXCLUSIVE]),
    familyId: EDatabaseAdvisoryLockFamily.CART,
    isDynamic: true,
    isProduction: true,
    predecessorFamilies: Object.freeze([]),
    rank: 1,
    resources: CART_RESOURCES,
});

const CART_LINE_RESOURCES: IDatabaseAdvisoryLockFamilyDefinition["resources"] = Object.freeze({});

const CART_LINE_DEFINITION: IDatabaseAdvisoryLockFamilyDefinition = Object.freeze({
    allowedOperations: Object.freeze([
        EDatabaseAdvisoryLockOperation.TRANSACTION_TRY_LOCK_EXCLUSIVE,
        EDatabaseAdvisoryLockOperation.TRANSACTION_LOCK_EXCLUSIVE,
    ]),
    familyId: EDatabaseAdvisoryLockFamily.CART_LINE,
    isDynamic: true,
    isProduction: true,
    predecessorFamilies: Object.freeze([EDatabaseAdvisoryLockFamily.CART]),
    // eslint-disable-next-line @elsikora/typescript/no-magic-numbers -- Generated manifest owns the frozen lock-order rank.
    rank: 2,
    resources: CART_LINE_RESOURCES,
});

const CART1_RESOURCES: IDatabaseAdvisoryLockFamilyDefinition["resources"] = Object.freeze({
    ID: Object.freeze({
        allowedOperations: Object.freeze([EDatabaseAdvisoryLockOperation.SESSION_LOCK_EXCLUSIVE]),
        // eslint-disable-next-line @elsikora/typescript/no-magic-numbers -- Generated manifest owns the frozen resource ABI.
        resourceId: 12_345,
    }),
});

const CART1_DEFINITION: IDatabaseAdvisoryLockFamilyDefinition = Object.freeze({
    allowedOperations: Object.freeze([]),
    familyId: EDatabaseAdvisoryLockFamily.CART1,
    isDynamic: false,
    isProduction: false,
    predecessorFamilies: Object.freeze([]),
    rank: null,
    resources: CART1_RESOURCES,
});

const CARTS_RESOURCES: IDatabaseAdvisoryLockFamilyDefinition["resources"] = Object.freeze({});

const CARTS_DEFINITION: IDatabaseAdvisoryLockFamilyDefinition = Object.freeze({
    allowedOperations: Object.freeze([EDatabaseAdvisoryLockOperation.TRANSACTION_LOCK_EXCLUSIVE]),
    familyId: EDatabaseAdvisoryLockFamily.CARTS,
    isDynamic: true,
    isProduction: true,
    predecessorFamilies: Object.freeze([EDatabaseAdvisoryLockFamily.CART]),
    // eslint-disable-next-line @elsikora/typescript/no-magic-numbers -- Generated manifest owns the frozen lock-order rank.
    rank: 9999,
    resources: CARTS_RESOURCES,
});

const PRICE_LIST_IMPORT_RESOURCES: IDatabaseAdvisoryLockFamilyDefinition["resources"] = Object.freeze({});

const PRICE_LIST_IMPORT_DEFINITION: IDatabaseAdvisoryLockFamilyDefinition = Object.freeze({
    allowedOperations: Object.freeze([EDatabaseAdvisoryLockOperation.SESSION_LOCK_EXCLUSIVE]),
    familyId: EDatabaseAdvisoryLockFamily.PRICE_LIST_IMPORT,
    isDynamic: true,
    isProduction: true,
    predecessorFamilies: Object.freeze([]),
    // eslint-disable-next-line @elsikora/typescript/no-magic-numbers -- Generated manifest owns the frozen lock-order rank.
    rank: 3,
    resources: PRICE_LIST_IMPORT_RESOURCES,
});

const PURCHASE_ORDER_APPROVALS_RESOURCES: IDatabaseAdvisoryLockFamilyDefinition["resources"] = Object.freeze({});

const PURCHASE_ORDER_APPROVALS_DEFINITION: IDatabaseAdvisoryLockFamilyDefinition = Object.freeze({
    allowedOperations: Object.freeze([EDatabaseAdvisoryLockOperation.SESSION_LOCK_EXCLUSIVE]),
    familyId: EDatabaseAdvisoryLockFamily.PURCHASE_ORDER_APPROVALS,
    isDynamic: true,
    isProduction: true,
    predecessorFamilies: Object.freeze([]),
    // eslint-disable-next-line @elsikora/typescript/no-magic-numbers -- Generated manifest owns the frozen lock-order rank.
    rank: 4,
    resources: PURCHASE_ORDER_APPROVALS_RESOURCES,
});

const STOCK_RESOURCES: IDatabaseAdvisoryLockFamilyDefinition["resources"] = Object.freeze({
    RE_COUNT: Object.freeze({
        allowedOperations: Object.freeze([EDatabaseAdvisoryLockOperation.TRANSACTION_LOCK_SHARED]),
        resourceId: 0,
    }),
    REBUILD: Object.freeze({
        allowedOperations: Object.freeze([
            EDatabaseAdvisoryLockOperation.SESSION_TRY_LOCK_EXCLUSIVE,
            EDatabaseAdvisoryLockOperation.SESSION_UNLOCK_EXCLUSIVE,
        ]),
        resourceId: -1,
    }),
});

const STOCK_DEFINITION: IDatabaseAdvisoryLockFamilyDefinition = Object.freeze({
    allowedOperations: Object.freeze([]),
    familyId: EDatabaseAdvisoryLockFamily.STOCK,
    isDynamic: false,
    isProduction: true,
    predecessorFamilies: Object.freeze([
        EDatabaseAdvisoryLockFamily.CART,
        EDatabaseAdvisoryLockFamily.CART_LINE,
        EDatabaseAdvisoryLockFamily.CARTS,
    ]),
    // eslint-disable-next-line @elsikora/typescript/no-magic-numbers -- Generated manifest owns the frozen lock-order rank.
    rank: 10_000,
    resources: STOCK_RESOURCES,
});

const WAREHOUSE_TRANSFER_RECONCILIATION_SCHEDULE_RESOURCES: IDatabaseAdvisoryLockFamilyDefinition["resources"] =
    Object.freeze({
        NIGHTLY_PURCHASE_ORDER_RECONCILIATION: Object.freeze({
            allowedOperations: Object.freeze([EDatabaseAdvisoryLockOperation.SESSION_LOCK_SHARED]),
            resourceId: 1,
        }),
        NIGHTLY_STOCK_LEVEL_RECONCILIATION: Object.freeze({
            allowedOperations: Object.freeze([EDatabaseAdvisoryLockOperation.SESSION_LOCK_SHARED]),
            // eslint-disable-next-line @elsikora/typescript/no-magic-numbers -- Generated manifest owns the frozen resource ABI.
            resourceId: 2_147_483_647,
        }),
        WEEKLY_SUPPLIER_INVOICE_RECONCILIATION: Object.freeze({
            allowedOperations: Object.freeze([EDatabaseAdvisoryLockOperation.SESSION_LOCK_SHARED]),
            // eslint-disable-next-line @elsikora/typescript/no-magic-numbers -- Generated manifest owns the frozen resource ABI.
            resourceId: -4096,
        }),
    });

const WAREHOUSE_TRANSFER_RECONCILIATION_SCHEDULE_DEFINITION: IDatabaseAdvisoryLockFamilyDefinition = Object.freeze({
    allowedOperations: Object.freeze([]),
    familyId: EDatabaseAdvisoryLockFamily.WAREHOUSE_TRANSFER_RECONCILIATION_SCHEDULE,
    isDynamic: false,
    isProduction: false,
    predecessorFamilies: Object.freeze([]),
    rank: null,
    resources: WAREHOUSE_TRANSFER_RECONCILIATION_SCHEDULE_RESOURCES,
});

const CART1_STATIC_KEYS: Readonly<Record<"ID", Readonly<IDatabaseAdvisoryLockKey>>> = Object.freeze({
    ID: Object.freeze({
        family: EDatabaseAdvisoryLockFamily.CART1,
        familyId: EDatabaseAdvisoryLockFamily.CART1,
        // eslint-disable-next-line @elsikora/typescript/no-magic-numbers -- Generated manifest owns the frozen resource ABI.
        resourceKey: 12_345,
    }) as unknown as Readonly<IDatabaseAdvisoryLockKey>,
});

const STOCK_STATIC_KEYS: Readonly<Record<"RE_COUNT" | "REBUILD", Readonly<IDatabaseAdvisoryLockKey>>> = Object.freeze({
    RE_COUNT: Object.freeze({
        family: EDatabaseAdvisoryLockFamily.STOCK,
        familyId: EDatabaseAdvisoryLockFamily.STOCK,
        resourceKey: 0,
    }) as unknown as Readonly<IDatabaseAdvisoryLockKey>,
    REBUILD: Object.freeze({
        family: EDatabaseAdvisoryLockFamily.STOCK,
        familyId: EDatabaseAdvisoryLockFamily.STOCK,
        resourceKey: -1,
    }) as unknown as Readonly<IDatabaseAdvisoryLockKey>,
});

const WAREHOUSE_TRANSFER_RECONCILIATION_SCHEDULE_STATIC_KEYS: Readonly<
    Record<
        | "NIGHTLY_PURCHASE_ORDER_RECONCILIATION"
        | "NIGHTLY_STOCK_LEVEL_RECONCILIATION"
        | "WEEKLY_SUPPLIER_INVOICE_RECONCILIATION",
        Readonly<IDatabaseAdvisoryLockKey>
    >
> = Object.freeze({
    NIGHTLY_PURCHASE_ORDER_RECONCILIATION: Object.freeze({
        family: EDatabaseAdvisoryLockFamily.WAREHOUSE_TRANSFER_RECONCILIATION_SCHEDULE,
        familyId: EDatabaseAdvisoryLockFamily.WAREHOUSE_TRANSFER_RECONCILIATION_SCHEDULE,
        resourceKey: 1,
    }) as unknown as Readonly<IDatabaseAdvisoryLockKey>,
    NIGHTLY_STOCK_LEVEL_RECONCILIATION: Object.freeze({
        family: EDatabaseAdvisoryLockFamily.WAREHOUSE_TRANSFER_RECONCILIATION_SCHEDULE,
        familyId: EDatabaseAdvisoryLockFamily.WAREHOUSE_TRANSFER_RECONCILIATION_SCHEDULE,
        // eslint-disable-next-line @elsikora/typescript/no-magic-numbers -- Generated manifest owns the frozen resource ABI.
        resourceKey: 2_147_483_647,
    }) as unknown as Readonly<IDatabaseAdvisoryLockKey>,
    WEEKLY_SUPPLIER_INVOICE_RECONCILIATION: Object.freeze({
        family: EDatabaseAdvisoryLockFamily.WAREHOUSE_TRANSFER_RECONCILIATION_SCHEDULE,
        familyId: EDatabaseAdvisoryLockFamily.WAREHOUSE_TRANSFER_RECONCILIATION_SCHEDULE,
        // eslint-disable-next-line @elsikora/typescript/no-magic-numbers -- Generated manifest owns the frozen resource ABI.
        resourceKey: -4096,
    }) as unknown as Readonly<IDatabaseAdvisoryLockKey>,
});

// eslint-disable-next-line @elsikora/typescript/typedef -- Generated constant preserves manifest-derived literal key types.
export const DATABASE_ADVISORY_LOCK_REGISTRY_CONSTANT = Object.freeze({
    FAMILY_DEFINITIONS: Object.freeze({
        [EDatabaseAdvisoryLockFamily.CART]: CART_DEFINITION,
        [EDatabaseAdvisoryLockFamily.CART_LINE]: CART_LINE_DEFINITION,
        [EDatabaseAdvisoryLockFamily.CART1]: CART1_DEFINITION,
        [EDatabaseAdvisoryLockFamily.CARTS]: CARTS_DEFINITION,
        [EDatabaseAdvisoryLockFamily.PRICE_LIST_IMPORT]: PRICE_LIST_IMPORT_DEFINITION,
        [EDatabaseAdvisoryLockFamily.PURCHASE_ORDER_APPROVALS]: PURCHASE_ORDER_APPROVALS_DEFINITION,
        [EDatabaseAdvisoryLockFamily.STOCK]: STOCK_DEFINITION,
        [EDatabaseAdvisoryLockFamily.WAREHOUSE_TRANSFER_RECONCILIATION_SCHEDULE]:
            WAREHOUSE_TRANSFER_RECONCILIATION_SCHEDULE_DEFINITION,
    }),
    RESOURCE_DOMAIN: "shop-advisory-lock-resource",
    SCHEMA_VERSION: 1,
    STATIC_KEYS: Object.freeze({
        CART1: CART1_STATIC_KEYS,
        STOCK: STOCK_STATIC_KEYS,
        WAREHOUSE_TRANSFER_RECONCILIATION_SCHEDULE: WAREHOUSE_TRANSFER_RECONCILIATION_SCHEDULE_STATIC_KEYS,
    }),
} as const satisfies {
    readonly FAMILY_DEFINITIONS: Readonly<Record<EDatabaseAdvisoryLockFamily, IDatabaseAdvisoryLockFamilyDefinition>>;
    readonly RESOURCE_DOMAIN: string;
    readonly SCHEMA_VERSION: number;
    readonly STATIC_KEYS: Readonly<Record<string, Readonly<Record<string, Readonly<IDatabaseAdvisoryLockKey>>>>>;
});
