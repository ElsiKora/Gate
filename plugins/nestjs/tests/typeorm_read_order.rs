//! `nestjs/typeorm-read-order` against synthetic trees: each form of an order in a read, the way
//! out, and what is no order of a read.

mod host;

use host::{Request, check, error, row, run, run_with};

const RULE: &str = "typeorm-read-order";
const FILE: &str = "src/modules/book/reader.ts";

fn object(path: &str, line: u32) -> String {
    format!(
        "{path}:{line} gives the order of a read as one object of several columns, so sorting its keys changes the read."
    )
}

fn step(path: &str, line: u32) -> String {
    format!(
        "{path}:{line} builds the order of a read from an object of several columns, so sorting its keys changes the read."
    )
}

fn builder(path: &str, line: u32) -> String {
    format!(
        "{path}:{line} gives orderBy one object of several columns, so sorting its keys changes the read."
    )
}

/// The path, line and key of each finding over `files`.
fn places(options: &str, files: &[(&str, &str)]) -> Vec<(String, u32, String)> {
    let findings = run(RULE, options, "{}", files).expect("the rule runs");
    let keys = findings
        .iter()
        .map(|finding| finding.key.clone().expect("every finding has a key"));

    host::rows(&findings)
        .into_iter()
        .zip(keys)
        .map(|((_, path, line, _), key)| (path, line.expect("every finding has a line"), key))
        .collect()
}

/// The key's columns of the one finding when `list` reads with the given `order`; `None` when it
/// passes.
fn columns(order: &str) -> Option<String> {
    let text = format!(
        "import {{ orderSteps }} from \"./order\";\n\
         export function list(repository, base, other, column, direction, isNewest) {{\n\
         \x20 return repository.find({{ order: {order} }});\n\
         }}\n"
    );
    let found = places("{}", &[(FILE, &text)]);

    match found.as_slice() {
        [] => None,
        [(path, 3, key)] if path == FILE => {
            Some(key.strip_prefix("list:").expect("the function").to_owned())
        }
        other => panic!("one finding at the order: {other:?}"),
    }
}

#[test]
fn an_order_of_several_columns_is_a_finding() {
    for (order, expected) in [
        (r#"{ createdAt: "ASC", id: "ASC" }"#, "createdAt,id"),
        (
            r#"{ id: "asc", createdAt: -1, rank: 1 }"#,
            "id,createdAt,rank",
        ),
        (
            "{ createdAt: direction, id: Direction.DESC }",
            "createdAt,id",
        ),
        (
            r#"{ author: { name: "ASC", id: "ASC" } }"#,
            "author.name,author.id",
        ),
        (
            r#"{ author: { country: { code: "ASC" } }, id: "ASC" }"#,
            "author.country.code,id",
        ),
        (
            r#"{ createdAt: { direction: "ASC", nulls: "LAST" }, id: "ASC" }"#,
            "createdAt,id",
        ),
        (r#"{ ["createdAt"]: "ASC", id: "ASC" }"#, "createdAt,id"),
        (r#"{ [column]: "ASC", "id": "ASC" }"#, "[column],id"),
        (r#"{ ...base, id: "ASC" }"#, "...base,id"),
        ("{ ...base, ...other }", "...base,...other"),
        (r#"{ ...{ createdAt: "ASC", id: "ASC" } }"#, "createdAt,id"),
        (
            r#"{ ...(isNewest ? { createdAt: "DESC" } : {}), id: "ASC" }"#,
            "createdAt,id",
        ),
        (
            r#"{ ...(isNewest && { createdAt: "DESC" }), id: "ASC" }"#,
            "createdAt,id",
        ),
        (
            r#"isNewest ? { id: "ASC" } : { createdAt: "DESC", id: "ASC" }"#,
            "createdAt,id",
        ),
        (
            r#"base ?? { createdAt: "DESC", id: "ASC" }"#,
            "createdAt,id",
        ),
        (
            r#"isNewest ? { createdAt: "DESC", id: "ASC" } : { rank: "ASC", id: "ASC" }"#,
            "createdAt,id|rank,id",
        ),
        (
            r#"{ ...{ author: { name: "ASC" }, id: "ASC" }, author: { id: "ASC" } }"#,
            "author.id,id",
        ),
        (
            r#"({ createdAt: "ASC", id: "ASC" } as const) satisfies object"#,
            "createdAt,id",
        ),
    ] {
        assert_eq!(columns(order).as_deref(), Some(expected), "{order}");
    }
}

#[test]
fn an_order_of_one_column_and_an_unknown_one_pass() {
    for order in [
        r#"{ createdAt: "ASC" }"#,
        r#"{ createdAt: { direction: "ASC", nulls: "LAST" } }"#,
        r#"{ author: { name: "ASC" } }"#,
        r#"{ author: { name: { nulls: "LAST", direction: "ASC" } } }"#,
        r#"{ [column]: "ASC" }"#,
        r#"{ ...{ id: "DESC" }, id: "ASC" }"#,
        r#"{ ...{ author: { name: "ASC" } }, author: { id: "ASC" } }"#,
        r#"isNewest ? { createdAt: "DESC" } : { id: "ASC" }"#,
        r#"{ ...(isNewest ? undefined : {}), id: "ASC" }"#,
        "{ ...base }",
        "{}",
        "base",
        "undefined",
    ] {
        assert_eq!(columns(order), None, "{order}");
    }
}

#[test]
fn a_call_passes_unless_a_step_has_several_columns() {
    for order in [
        r#"orderSteps([{ stepPosition: "ASC" }, { accountId: "ASC" }])"#,
        r#"Object.assign({ stepPosition: "ASC" }, { accountId: "ASC" })"#,
        r#"Object.fromEntries([["stepPosition", "ASC"], ["accountId", "ASC"]])"#,
        r#"orderSteps([{ createdAt: { direction: "ASC", nulls: "LAST" } }, { id: "ASC" }])"#,
        r#"orderSteps({ field: "createdAt", direction: "ASC" })"#,
        "orderSteps({ field: column, direction })",
        "orderSteps(base)",
    ] {
        assert_eq!(columns(order), None, "{order}");
    }

    for (order, expected) in [
        (
            r#"orderSteps([{ id: "ASC" }, { stepPosition: "ASC", accountId: "ASC" }])"#,
            "stepPosition,accountId",
        ),
        (
            r#"orderSteps([...[{ stepPosition: "ASC", accountId: Direction.ASC }]])"#,
            "stepPosition,accountId",
        ),
        (
            r#"Object.assign({ stepPosition: "ASC", accountId: "ASC" }, { id: "ASC" })"#,
            "stepPosition,accountId",
        ),
        (
            r#"isNewest ? orderSteps([{ author: { name: "ASC", id: "ASC" } }]) : base"#,
            "author.name,author.id",
        ),
    ] {
        assert_eq!(columns(order).as_deref(), Some(expected), "{order}");
    }
}

#[test]
fn a_value_that_is_no_direction_makes_the_object_no_order() {
    for value in [
        r#""A-1""#,
        "2",
        "-2",
        "0",
        "true",
        "null",
        "[]",
        "`A-${column}`",
        "() => 1",
        "new Date()",
        "!direction",
    ] {
        let order = format!(r#"{{ quantity: "ASC", sku: {value} }}"#);
        assert_eq!(columns(&order), None, "{order}");
    }

    assert_eq!(columns("{ quantity: 1, sku() {} }"), None);
}

#[test]
fn each_read_of_a_repository_a_manager_a_service_and_a_builder_is_read() {
    let text = r#"export class BookService {
  async list(manager, repository, builder) {
    const order = 1;
    await repository.find({ order: { createdAt: "ASC", id: "ASC" } });
    await repository.findAndCount({ order: { createdAt: "ASC", id: "ASC" } });
    await repository?.findOne({ where: {}, order: { createdAt: "ASC", id: "ASC" } });
    await manager.findOneOrFail(BookEntity, { order: { createdAt: "ASC", id: "ASC" } });
    await this.get({ order: { createdAt: "ASC", id: "ASC" } });
    await this.getList({ order: { createdAt: "ASC", id: "ASC" } });
    await this.shelf.getMany({ order: { createdAt: "ASC", id: "ASC" } });
    await builder.setFindOptions({ order: { createdAt: "ASC", id: "ASC" } }).getMany();
  }
}
"#;
    let expected: Vec<_> = (4_u32..=11)
        .map(|line| {
            (
                FILE.to_owned(),
                line,
                "BookService.list:createdAt,id".to_owned(),
            )
        })
        .collect();

    assert_eq!(places("{}", &[(FILE, text)]), expected);
}

#[test]
fn what_is_no_read_is_not_reported() {
    let text = r#"const ROUTE = { order: { createdAt: "ASC", id: "ASC" } };

@ApiController({ routes: { getList: { request: { order: { createdAt: "ASC", id: "ASC" } } } } })
export class BookController {
  async run(repository, expect, other, find) {
    await repository.save({ order: { createdAt: "ASC", id: "ASC" } });
    await repository.count({ order: { createdAt: "ASC", id: "ASC" } });
    await repository.find({ where: { order: { createdAt: "ASC", id: "ASC" } } });
    await repository.find({ sort: { createdAt: "ASC", id: "ASC" } });
    await repository.find(other, 1, { order: { createdAt: "ASC", id: "ASC" } });
    await other.getOrders({ order: { createdAt: "ASC", id: "ASC" } });
    await find({ order: { createdAt: "ASC", id: "ASC" } });
    expect(repository.find).toHaveBeenCalledWith({ order: { createdAt: "ASC", id: "ASC" } });
    return { order: { createdAt: "ASC", id: "ASC" }, ROUTE };
  }
}
"#;

    assert_eq!(check(RULE, "{}", &[(FILE, text)]), []);
}

#[test]
fn a_query_builder_takes_its_columns_one_by_one() {
    let text = r#"export function list(builder, direction) {
  const ORDER = { "book.title": "ASC", "book.id": "ASC" } as const;
  builder
    .where("1 = 1")
    .orderBy({ "book.createdAt": "ASC", "book.id": "ASC" });
  builder.orderBy(ORDER);
  builder.orderBy({ "book.createdAt": { order: "ASC", nulls: "NULLS LAST" }, "book.id": direction });
  builder.orderBy({ "book.createdAt": { order: "ASC", nulls: "NULLS LAST" } });
  builder.orderBy("book.createdAt", "ASC").addOrderBy("book.id", "ASC");
  builder.orderBy({ column: "createdAt", order: "asc" });
  builder.orderBy(direction ? { "book.rank": "ASC", "book.id": "ASC" } : ORDER);
}
"#;

    assert_eq!(
        check(RULE, "{}", &[(FILE, text)]),
        [5, 6, 7, 11].map(|line| row("", FILE, Some(line), &builder(FILE, line)))
    );
    assert_eq!(
        places("{}", &[(FILE, text)])
            .into_iter()
            .map(|(_, _, key)| key)
            .collect::<Vec<_>>(),
        [
            "list:book.createdAt,book.id",
            "list:book.title,book.id",
            "list:book.createdAt,book.id",
            "list:book.rank,book.id|book.title,book.id",
        ]
    );
}

#[test]
fn the_options_are_followed_through_constants_conditionals_and_spreads() {
    let text = r#"const ORDER = { createdAt: "ASC", id: "ASC" } as const;
const SHARED = {
  order: { title: "ASC", id: "ASC" },
};

export async function list(repository, isNewest) {
  const options = {
    order: ORDER,
    take: 10,
  };
  const order = ORDER;
  await repository.find(options);
  await repository.find({ order });
  await repository.find(isNewest ? { take: 1 } : { order: { rank: "ASC", id: "ASC" } });
  await repository.find({ ...SHARED, take: 1 });
  await repository.findOne({ ...SHARED, take: 2 });
  await repository.find({ ...SHARED, order: { id: "ASC" } });
  let later = ORDER;
  await repository.find({ order: later });
  const { inner } = { createdAt: "ASC", id: "ASC" };
  await repository.find({ order: inner });
}

export function shadowed(repository, ORDER) {
  return repository.find({ order: ORDER });
}
"#;
    let at = |line: u32, key: &str| (FILE.to_owned(), line, key.to_owned());

    assert_eq!(
        places("{}", &[(FILE, text)]),
        [
            // One constant that two reads use is one finding, where the order is written.
            at(3, "module:title,id"),
            at(8, "list:createdAt,id"),
            at(13, "list:createdAt,id"),
            at(14, "list:rank,id"),
        ]
    );
}

#[test]
fn an_order_behind_an_import_is_read() {
    let constant = "src/modules/book/constant/book.constant.ts";
    let constants = r#"export const BOOK_ORDER = { createdAt: "ASC", id: "ASC" } as const;
export const BOOK_CONSTANT = {
  ONE: { id: "ASC" },
  ORDER: { title: "ASC", id: "ASC" },
} as const;
export const BOOK_OPTIONS = { order: { rank: "ASC", id: "ASC" } } as const;
export let BOOK_LATER = { createdAt: "ASC", id: "ASC" };
"#;
    // The two barrels export one another, and both have every constant.
    let barrel = "export { BOOK_ORDER as SHELF_ORDER } from \"./book.constant\";\n\
                  export * from \"./book.constant\";\n\
                  export * from \"./other\";\n";
    let other = "import { BOOK_ORDER } from \"./book.constant\";\n\
                 const LOCAL = { rank: \"ASC\", title: \"ASC\" } as const;\n\
                 export { BOOK_ORDER as AGAIN, LOCAL as RENAMED };\n\
                 export * from \"./index\";\n\
                 export default LOCAL;\n";
    let text = r#"import { BOOK_CONSTANT, BOOK_LATER, BOOK_OPTIONS, SHELF_ORDER } from "./constant";
import * as Constants from "./constant";
import Other, { AGAIN, RENAMED } from "./constant/other";
import { OUTSIDE } from "outside";

export async function list(repository) {
  await repository.find({ order: SHELF_ORDER });
  await repository.find({ order: BOOK_CONSTANT.ORDER });
  await repository.find({ order: Constants.BOOK_ORDER });
  await repository
    .find(BOOK_OPTIONS);
  await repository.find({ order: BOOK_CONSTANT.ONE });
  await repository.find({ order: BOOK_LATER });
  await repository.find({ order: OUTSIDE });
  await repository.find({ order: AGAIN });
  await repository.find({ order: RENAMED });
  await repository.find({ order: Other });
  await repository.find(BookEntity, { order: Constants.MISSING });
}
"#;
    let at = |line: u32, key: &str| (FILE.to_owned(), line, key.to_owned());

    assert_eq!(
        places(
            "{}",
            &[
                (constant, constants),
                ("src/modules/book/constant/index.ts", barrel),
                ("src/modules/book/constant/other.ts", other),
                (FILE, text),
            ]
        ),
        [
            at(7, "list:createdAt,id"),
            at(8, "list:title,id"),
            at(9, "list:createdAt,id"),
            // The order is written in another file, so the read is the place.
            at(11, "list:rank,id"),
            at(15, "list:createdAt,id"),
            at(16, "list:rank,title"),
            at(17, "list:rank,title"),
        ]
    );
}

#[test]
fn a_frozen_object_is_the_object() {
    let constant = "src/modules/book/book.constant.ts";
    let constants = r#"export const BOOK_CONSTANT = Object.freeze({
  ORDER: { title: "ASC", id: "ASC" },
  RANK: Object.freeze({ rank: "ASC", id: "ASC" } as const),
});
export const BOOK_OPTIONS = Object.freeze({ order: { createdAt: "ASC", id: "ASC" } });
"#;
    let text = r#"import { BOOK_CONSTANT, BOOK_OPTIONS } from "./book.constant";

const ORDER = Object.freeze({ createdAt: "ASC", id: "ASC" });

export async function list(repository) {
  await repository.find({ order: BOOK_CONSTANT.ORDER });
  await repository.find({ order: BOOK_CONSTANT.RANK });
  await repository.find(BOOK_OPTIONS);
  await repository.find({ order: ORDER });
  await repository.find({ order: Object.freeze({ createdAt: "ASC", id: "ASC" }) });
  await repository.find({ order: Object.freeze({ id: "ASC" }) });
}

export function local(repository, Object) {
  return repository.find({ order: Object.freeze({ createdAt: "ASC", id: "ASC" }) });
}
"#;
    let files = [(constant, constants), (FILE, text)];
    let mut expected: Vec<_> = (6..=10)
        .map(|line| row("", FILE, Some(line), &object(FILE, line)))
        .collect();
    // A local `Object` is a function like any other.
    expected.push(row("", FILE, Some(15), &step(FILE, 15)));

    assert_eq!(check(RULE, "{}", &files), expected);
    assert_eq!(
        places("{}", &files)
            .into_iter()
            .map(|(_, _, key)| key)
            .collect::<Vec<_>>(),
        [
            "list:title,id",
            "list:rank,id",
            "list:createdAt,id",
            "list:createdAt,id",
            "list:createdAt,id",
            "local:createdAt,id",
        ]
    );
}

#[test]
fn a_member_is_followed_by_a_written_key_that_nothing_later_replaces() {
    let text = r#"const ORDERS = { newest: { createdAt: "DESC", id: "ASC" } };
const SPREAD_LATER = { newest: { createdAt: "DESC", id: "ASC" }, ...other };
const KEY_LATER = { newest: { createdAt: "DESC", id: "ASC" }, [other]: 1 };
const EARLIER = { ...other, [other]: 1, newest: { createdAt: "DESC", id: "ASC" }, oldest: 1 };

export async function list(repository, sort) {
  await repository.find({ order: ORDERS["newest"] });
  await repository.find({ order: ORDERS?.["newest"] });
  await repository.find({ order: EARLIER.newest });
  await repository.find({ order: ORDERS[sort] });
  await repository.find({ order: ORDERS.missing });
  await repository.find({ order: SPREAD_LATER.newest });
  await repository.find({ order: KEY_LATER.newest });
}
"#;

    assert_eq!(
        places("{}", &[(FILE, text)]),
        [7_u32, 8, 9].map(|line| (FILE.to_owned(), line, "list:createdAt,id".to_owned()))
    );
}

#[test]
fn an_order_that_a_later_one_replaces_is_not_read() {
    let text = r#"const OWN = { order: { id: "ASC" } };
const TAKE = { take: 10 };

export async function list(repository, unknown, isNewest) {
  const shared = {
    order: { createdAt: "ASC", id: "ASC" },
  };
  await repository.find({ ...shared, ...OWN });
  await repository.find({ order: { rank: "ASC", id: "ASC" }, ...OWN });
  await repository.find({ order: { rank: "ASC", id: "ASC" }, ...{ ...OWN, take: 1 } });
  await repository.find({ order: { rank: "ASC", id: "ASC" }, ...(isNewest ? OWN : { order: undefined }) });
  await repository.find({ order: { rank: "ASC", id: "ASC" }, ...TAKE });
  await repository.find({ order: { rank: "ASC", id: "ASC" }, ...unknown });
  await repository.find({ order: { rank: "ASC", id: "ASC" }, ...(isNewest && OWN) });
}
"#;

    assert_eq!(
        places("{}", &[(FILE, text)]),
        [12_u32, 13, 14].map(|line| (FILE.to_owned(), line, "list:rank,id".to_owned()))
    );
}

#[test]
fn every_side_of_the_options_is_read() {
    let constant = "src/modules/book/book.constant.ts";
    let constants = r#"export const A_OPTIONS = { order: { createdAt: "ASC", id: "ASC" } };
export const B_OPTIONS = { order: { rank: "ASC", id: "ASC" } };
"#;
    let text = r#"import { A_OPTIONS, B_OPTIONS } from "./book.constant";

export async function list(repository, given, isNewest) {
  await repository.find(given ?? { order: { createdAt: "ASC", id: "ASC" } });
  await repository.find(given || { order: { createdAt: "ASC", id: "ASC" } });
  await repository.find(isNewest && { order: { createdAt: "ASC", id: "ASC" } });
  await repository.find(isNewest ? A_OPTIONS : B_OPTIONS);
  await repository.find(isNewest ? A_OPTIONS : A_OPTIONS);
}
"#;
    let at = |line: u32, key: &str| (FILE.to_owned(), line, key.to_owned());

    assert_eq!(
        places("{}", &[(constant, constants), (FILE, text)]),
        [
            at(4, "list:createdAt,id"),
            at(5, "list:createdAt,id"),
            at(6, "list:createdAt,id"),
            at(7, "list:createdAt,id"),
            at(7, "list:rank,id"),
            at(8, "list:createdAt,id"),
        ]
    );
}

#[test]
fn a_constant_is_reported_in_each_file_that_reads_by_it() {
    let reader = "import { ORDER } from \"./order\";\n\
                  export const list = (repository) => repository.find({ order: ORDER });\n";
    let files = [
        (
            "src/order.ts",
            "export const ORDER = { title: \"ASC\", id: \"ASC\" };\n",
        ),
        ("src/reader.ts", reader),
        ("src/writer.ts", reader),
    ];

    assert_eq!(
        places("{}", &files),
        ["src/reader.ts", "src/writer.ts"].map(|path| (
            path.to_owned(),
            2_u32,
            "list:title,id".to_owned()
        ))
    );
}

#[test]
fn a_files_own_export_hides_the_one_of_a_star() {
    let base = "src/modules/book/base.ts";
    let constants = r#"export const ORDER = { title: "ASC", id: "ASC" };
export const RANK = { rank: "ASC", id: "ASC" };
export const SHELF = { shelf: "ASC", id: "ASC" };
export const KEPT = { createdAt: "ASC", id: "ASC" };
"#;
    let barrel = r#"export * from "./base";
export const { ORDER } = build();
export class RANK {}
export * as SHELF from "./base";
"#;
    let text = r#"import { KEPT, ORDER, RANK, SHELF } from "./barrel";

export async function list(repository) {
  await repository.find({ order: ORDER });
  await repository.find({ order: RANK });
  await repository.find({ order: SHELF });
  await repository.find({ order: KEPT });
}
"#;

    assert_eq!(
        places(
            "{}",
            &[
                (base, constants),
                ("src/modules/book/barrel.ts", barrel),
                (FILE, text),
            ]
        ),
        [(FILE.to_owned(), 7_u32, "list:createdAt,id".to_owned())]
    );
}

#[test]
fn constants_that_name_each_other_end() {
    let text = r#"import { FAR } from "./far";

export const NEAR = FAR;
const FIRST = SECOND;
const SECOND = FIRST;
const LOOP = { ...LOOP, take: 1 };
const LEFT = { ...RIGHT, id: "ASC" };
const RIGHT = { ...LEFT, rank: "ASC" };

export async function list(repository) {
  await repository.find({ order: NEAR });
  await repository.find({ order: FIRST });
  await repository.find(LOOP);
  await repository.find({ order: LEFT });
}
"#;
    let far = "import { NEAR } from \"./reader\";\n\nexport const FAR = NEAR;\n";
    let found = places("{}", &[(FILE, text), ("src/modules/book/far.ts", far)]);

    // Only the last names columns of its own, two of them.
    assert_eq!(
        found.iter().map(|(_, line, _)| *line).collect::<Vec<_>>(),
        [14],
        "{found:?}"
    );
}

#[test]
fn two_reads_of_one_function_with_the_same_columns_are_two_findings() {
    let text = r#"export async function list(repository, other) {
  await repository.find({ order: { createdAt: "ASC", id: "ASC" } });
  await other.find({ order: { createdAt: "ASC", id: "ASC" } });
}
"#;

    // Their key is the same, so a baseline holds an entry for each and takes a third as new.
    assert_eq!(
        places("{}", &[(FILE, text)]),
        [2_u32, 3].map(|line| (FILE.to_owned(), line, "list:createdAt,id".to_owned()))
    );
    assert_eq!(
        check(RULE, "{}", &[(FILE, text)]),
        [2, 3].map(|line| row("", FILE, Some(line), &object(FILE, line)))
    );
}

#[test]
fn a_sort_of_the_keys_changes_the_key() {
    assert_eq!(
        columns(r#"{ stepPosition: "ASC", accountId: "ASC" }"#).as_deref(),
        Some("stepPosition,accountId")
    );
    assert_eq!(
        columns(r#"{ accountId: "ASC", stepPosition: "ASC" }"#).as_deref(),
        Some("accountId,stepPosition")
    );
}

#[test]
fn the_findings_say_what_to_do() {
    let text = r#"export async function list(repository, builder) {
  await repository.find({
    where: {},
    order: { createdAt: "ASC", id: "ASC" },
  });
  await repository.find({ order: orderSteps([{ createdAt: "ASC", id: "ASC" }]) });
  await builder.orderBy({ createdAt: "ASC", id: "ASC" }).getMany();
}
"#;
    let findings = run(RULE, "{}", "{}", &[(FILE, text)]).expect("the rule runs");

    assert_eq!(
        host::rows(&findings),
        [
            row("", FILE, Some(4), &object(FILE, 4)),
            row("", FILE, Some(6), &step(FILE, 6)),
            row("", FILE, Some(7), &builder(FILE, 7)),
        ]
    );
    assert_eq!(
        findings
            .iter()
            .map(|finding| finding.help.as_deref())
            .collect::<Vec<_>>(),
        [
            Some(
                "pass a list of steps with one key each to a function that builds the object, such as orderSteps([{ createdAt: \"ASC\" }, { id: \"ASC\" }])"
            ),
            Some("give each step one key"),
            Some("call orderBy for the first column and addOrderBy for each next one"),
        ]
    );
}

/// The function of the rule's page, between its two markers.
fn page_function() -> &'static str {
    let page = include_str!("../rules/typeorm-read-order.md");
    let (_, rest) = page
        .split_once("```ts\n// order-steps.ts\n")
        .expect("the page has the function");

    rest.split_once("```").expect("the block ends").0
}

#[test]
fn the_function_of_the_page_is_no_finding() {
    let reader = r#"import { orderSteps } from "../../shared/order-steps";

export function list(repository) {
  return repository.find({ order: orderSteps([{ stepPosition: "ASC" }, { accountId: "ASC" }]) });
}
"#;

    assert!(page_function().contains("export function orderSteps"));
    assert_eq!(
        check(
            RULE,
            "{}",
            &[
                ("src/shared/order-steps.ts", page_function()),
                (FILE, reader)
            ]
        ),
        []
    );
}

#[test]
fn the_roots_and_the_projects_own_methods_are_options() {
    let text = r#"import { ORDER } from "../src/order";

export async function list(repository, helper) {
  await repository.find({ order: ORDER });
  await helper.readMany(repository, { order: { createdAt: "ASC", id: "ASC" } });
}
"#;
    let constant = "export const ORDER = { title: \"ASC\", id: \"ASC\" } as const;\n";
    let scenario = "test/book.test.ts";
    let files = [("src/order.ts", constant), (scenario, text)];
    let at = |line: u32, key: &str| (scenario.to_owned(), line, key.to_owned());

    assert_eq!(places("{}", &files), []);
    // The roots may overlap, and an order of one root is followed from the other.
    assert_eq!(
        places(r#"{ "roots": ["src", "test", ""] }"#, &files),
        [at(4, "list:title,id")]
    );
    // A barrel of one root leads into the other, and only when both are read.
    let through = [
        ("src/order.ts", constant),
        ("test/index.ts", "export * from \"../src/order\";\n"),
        (
            scenario,
            "import { ORDER } from \"./index\";\n\
             export const list = (repository) => repository.find({ order: ORDER });\n",
        ),
    ];
    assert_eq!(
        places(r#"{ "roots": ["src", "test"] }"#, &through),
        [at(2, "list:title,id")]
    );
    assert_eq!(places(r#"{ "roots": ["test"] }"#, &through), []);
    // An added method leaves the built-in ones.
    assert_eq!(
        places(
            r#"{ "roots": ["src", "test"], "read-methods": ["readMany"] }"#,
            &files
        ),
        [at(4, "list:title,id"), at(5, "list:createdAt,id")]
    );
}

#[test]
fn a_file_without_a_syntax_tree_and_a_skipped_folder_are_not_read() {
    let read = "export const list = (repository) => repository.find({ order: { a: \"ASC\", b: \"ASC\" } });\n";
    let broken = format!("{read}export const = ;\n");
    let findings = run_with(
        RULE,
        &Request {
            options: "{}",
            languages: host::SKIP_GENERATED,
            ..Request::default()
        },
        &[
            ("src/broken.ts", &broken),
            ("src/generated/book.ts", read),
            ("src/reader.ts", read),
            ("src/types.d.ts", read),
        ],
    )
    .expect("the rule runs");

    assert_eq!(
        host::rows(&findings),
        [row(
            "",
            "src/reader.ts",
            Some(1),
            &object("src/reader.ts", 1)
        )]
    );
}

#[test]
fn an_option_that_cannot_work_is_an_error() {
    assert_eq!(
        error(RULE, r#"{ "roots": [] }"#, &[]),
        "rule typeorm-read-order: the option `roots` is empty; list at least one folder, or leave the option out to read layout.source-root"
    );
    assert_eq!(
        error(RULE, r#"{ "read-methods": ["readMany", ""] }"#, &[]),
        "rule typeorm-read-order: the option `read-methods` has an empty entry; remove it, or name a method there"
    );
    assert!(
        error(RULE, r#"{ "roots": ["./src"] }"#, &[]).contains("roots"),
        "the error names the option"
    );
}
