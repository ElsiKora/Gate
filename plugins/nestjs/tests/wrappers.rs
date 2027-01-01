//! `nestjs/wrappers` against synthetic services.

mod host;

use host::{Request, Row, SKIP_DIST, check, error, paths_with, row, rows, run_with, targets};

const RULE: &str = "wrappers";
const SERVICE: &str = "src/modules/book/service.ts";

fn forwards(path: &str, line: u32, name: &str, callee: &str) -> String {
    format!("{path}:{line} {name} only forwards to {callee}; inline the call")
}

fn throw_only(path: &str, line: u32, name: &str) -> String {
    format!(
        "{path}:{line} {name} is a throw-only error wrapper; inline the complete error construction at each decision site"
    )
}

fn raw(path: &str, line: u32, constructor: &str) -> String {
    format!(
        "{path}:{line} {constructor} is constructed without ErrorString; use a direct canonical ErrorString-backed exception"
    )
}

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort();
    rows
}

/// The aspect, line and target of each finding, sorted.
fn located_targets(
    options: &str,
    exceptions: &[&str],
    files: &[(&str, &str)],
) -> Vec<(String, Option<u32>, Option<String>)> {
    let findings = run_with(
        RULE,
        &Request {
            options,
            exceptions: exceptions
                .iter()
                .map(|target| (*target).to_owned())
                .collect(),
            ..Request::default()
        },
        files,
    )
    .expect("the rule runs");
    let mut found: Vec<_> = rows(&findings)
        .into_iter()
        .zip(targets(&findings))
        .map(|((aspect, _, line, _), target)| (aspect, line, target))
        .collect();
    found.sort();
    found
}

fn at(aspect: &str, line: u32, target: Option<&str>) -> (String, Option<u32>, Option<String>) {
    (aspect.to_owned(), Some(line), target.map(str::to_owned))
}

#[test]
fn each_aspect_is_reported() {
    let text = "import { BadRequestException } from \"@nestjs/common\";\n\
                export class BookService {\n\
                 constructor(private readonly store: BookStore) {}\n\
                 load(id: string) { return this.store.load(id); }\n\
                 encode(value: unknown): string { return JSON.stringify(value); }\n\
                 freeze(value: object) { return Object.freeze(value); }\n\
                 fail(): never { throw new TypeError(\"failure\"); }\n\
                 reject(invalid: boolean): void { if (invalid) throw new BadRequestException(\"raw\"); }\n\
                }\n";

    assert_eq!(
        sorted(check(RULE, "{}", &[(SERVICE, text)])),
        sorted(vec![
            row(
                "one-call-forwarding",
                SERVICE,
                Some(4),
                &forwards(SERVICE, 4, "load", "this.store.load")
            ),
            row(
                "intrinsic-alias",
                SERVICE,
                Some(5),
                &forwards(SERVICE, 5, "encode", "JSON.stringify")
            ),
            row(
                "intrinsic-alias",
                SERVICE,
                Some(6),
                &forwards(SERVICE, 6, "freeze", "Object.freeze")
            ),
            row(
                "throw-only-error",
                SERVICE,
                Some(7),
                &throw_only(SERVICE, 7, "fail")
            ),
            row(
                "raw-nest-exception",
                SERVICE,
                Some(8),
                &raw(SERVICE, 8, "BadRequestException")
            ),
        ])
    );
}

#[test]
fn boundaries_built_values_guards_and_factory_messages_pass() {
    let service = "import { BadRequestException } from \"@nestjs/common\";\n\
                   import { EErrorStringAction, ErrorString } from \"@elsikora/nestjs-crud-automator\";\n\
                   import { BOOK_MESSAGE } from \"./constant\";\n\
                   export class BookService {\n\
                    private readonly reason = REASON;\n\
                    constructor(private readonly store: BookStore) {}\n\
                    @Step() execute(value: Value) { return this.store.execute(value); }\n\
                    onModuleDestroy() { return this.store.stop(); }\n\
                    revoke(session: Session) { return this.store.revoke(session.id, this.reason); }\n\
                    key(value: { id: string }): string { return JSON.stringify([value.id]); }\n\
                    unreachable(value: never): never { throw new TypeError(\"unreachable\"); }\n\
                    reject(invalid: boolean): void {\n\
                     if (invalid) throw new BadRequestException(ErrorString({ entity: BookEntity, type: EErrorStringAction.INVALID_DATA }));\n\
                     if (!invalid) throw new BadRequestException(BOOK_MESSAGE.INVALID);\n\
                    }\n\
                   }\n";
    let barrel = "export { BOOK_MESSAGE } from \"./message.constant\";\n";
    let constant = "import { EErrorStringAction, ErrorString } from \"@elsikora/nestjs-crud-automator\";\n\
                    export const BOOK_MESSAGE = Object.freeze({ INVALID: ErrorString({ entity: BookEntity, type: EErrorStringAction.INVALID_DATA }) });\n";

    assert_eq!(
        check(
            RULE,
            "{}",
            &[
                (SERVICE, service),
                ("src/modules/book/constant/index.ts", barrel),
                ("src/modules/book/constant/message.constant.ts", constant),
            ]
        ),
        []
    );
}

#[test]
fn files_outside_the_source_root_declarations_and_broken_files_are_skipped() {
    let wrapper = "export function load(id: string) { return store.load(id); }\n";

    assert_eq!(
        check(
            RULE,
            "{}",
            &[
                ("test/book.ts", wrapper),
                ("src/types/book.d.ts", wrapper),
                (
                    "src/broken.ts",
                    "export function load(id: string) { return store.load(id); }\nclass {"
                ),
            ]
        ),
        []
    );
}

#[test]
fn a_private_constant_failure_guard_is_read_through_its_branch() {
    let guarded = "export class BookService {\n\
                    private check(failed: boolean): void { if (failed) { throw new TypeError(\"x\"); } }\n\
                    run(): void { this.check(true); }\n\
                   }\n";
    let varied = "export class BookService {\n\
                   private check(failed: boolean): void { if (failed) { throw new TypeError(\"x\"); } }\n\
                   run(flag: boolean): void { this.check(true); this.check(flag); }\n\
                  }\n";

    assert_eq!(
        check(RULE, "{}", &[(SERVICE, guarded)]),
        [row(
            "throw-only-error",
            SERVICE,
            Some(2),
            &throw_only(SERVICE, 2, "check")
        )]
    );
    assert_eq!(check(RULE, "{}", &[(SERVICE, varied)]), []);
}

const LIBRARY: &str = "src/modules/library/service.ts";
const LIBRARY_TEXT: &str = "import { ServiceUnavailableException, ServiceUnavailableException as Unavailable } from \"@nestjs/common\";\n\
import * as nest from \"@nestjs/common\";\n\
export class LibraryService {\n\
 open(closed: boolean, late: boolean): void {\n\
  if (closed) throw new ServiceUnavailableException({ status: ELibraryStatus.CLOSED });\n\
  if (late) throw new Unavailable({\n\
   status: ELibraryStatus.CLOSED, // only the status\n\
  });\n\
  try { check(); } catch { throw new nest.ServiceUnavailableException({ status: ELibraryStatus.CLOSED }); }\n\
 }\n\
 closed(): never {\n\
  const error = new ServiceUnavailableException({ status: ELibraryStatus.CLOSED });\n\
  throw error;\n\
 }\n\
}\n";

#[test]
fn a_raw_exception_target_names_its_scope_catch_position_and_canonical_construction() {
    let open = "src/modules/library/service.ts: LibraryService.open: new ServiceUnavailableException({ status: ELibraryStatus.CLOSED })";
    let caught = "src/modules/library/service.ts: LibraryService.open catch: new ServiceUnavailableException({ status: ELibraryStatus.CLOSED })";
    let closed = "src/modules/library/service.ts: LibraryService.closed: new ServiceUnavailableException({ status: ELibraryStatus.CLOSED })";

    assert_eq!(
        located_targets("{}", &[], &[(LIBRARY, LIBRARY_TEXT)]),
        [
            at("raw-nest-exception", 5, Some(open)),
            at("raw-nest-exception", 6, Some(open)),
            at("raw-nest-exception", 9, Some(caught)),
            at("raw-nest-exception", 12, Some(closed)),
            at("throw-only-error", 11, None),
        ]
    );
}

#[test]
fn a_construction_an_exception_names_is_no_throw_only_error_construction() {
    // The exception is spelled differently; the rule compares canonical forms.
    let exception = "src/modules/library/service.ts: LibraryService.closed: new ServiceUnavailableException( { status : ELibraryStatus.CLOSED , } )";
    let found = located_targets("{}", &[exception], &[(LIBRARY, LIBRARY_TEXT)]);

    assert!(
        found
            .iter()
            .all(|(aspect, _, _)| aspect == "raw-nest-exception"),
        "{found:?}"
    );
    assert_eq!(found.len(), 4);
}

#[test]
fn a_construction_passed_first_to_a_call_is_named_with_the_call() {
    let path = "src/common/filter/failure.filter.ts";
    let text = "import { IntrinsicException } from \"@nestjs/common\";\n\
                export class FailureFilter extends BaseExceptionFilter {\n\
                 handleUnknownError(exception: unknown, host: ArgumentsHost): void {\n\
                  super.handleUnknownError(new IntrinsicException(), host);\n\
                  super.handleUnknownError(host, new IntrinsicException());\n\
                 }\n\
                 local(): void {\n\
                  const handle = (error: unknown) => error;\n\
                  handle(new IntrinsicException());\n\
                  relay(new IntrinsicException());\n\
                 }\n\
                }\n";
    let target =
        |scope: &str, construction: &str| format!("{path}: FailureFilter.{scope}: {construction}");
    let call = target(
        "handleUnknownError",
        "super.handleUnknownError(new IntrinsicException())",
    );
    let second = target("handleUnknownError", "new IntrinsicException()");
    let local = target("local", "new IntrinsicException()");
    let relayed = target("local", "relay(new IntrinsicException())");

    assert_eq!(
        located_targets("{}", &[], &[(path, text)]),
        [
            at("raw-nest-exception", 4, Some(&call)),
            at("raw-nest-exception", 5, Some(&second)),
            at("raw-nest-exception", 9, Some(&local)),
            at("raw-nest-exception", 10, Some(&relayed)),
        ]
    );
    // An exception that names only the construction names it in the call too.
    assert_eq!(
        located_targets("{}", &[&local], &[(path, text)])[3],
        at("raw-nest-exception", 10, Some(&local))
    );
}

#[test]
fn callback_parameters_are_named_and_other_local_reads_are_not() {
    let path = "src/runtime/start.function.ts";
    let text = "import { BadRequestException, ValidationPipe } from \"@nestjs/common\";\n\
                export function startLibrary(application: Application): void {\n\
                 application.useGlobalPipes(new ValidationPipe({ exceptionFactory: (errors: Array<BookError>, context: string) => new BadRequestException({ context, errors }) }));\n\
                }\n\
                export class ShelfFactory {\n\
                 create(limit: number): void {\n\
                  check();\n\
                  throw new BadRequestException({ limit });\n\
                 }\n\
                 relay(): void {\n\
                  check();\n\
                  throw new BadRequestException({ value: arguments[0] });\n\
                 }\n\
                }\n\
                class Shelf {}\n\
                function Shelf2() {}\n\
                throw new BadRequestException({ code: \"TOP\" });\n";

    assert_eq!(
        located_targets("{}", &[], &[(path, text)]),
        [
            at(
                "raw-nest-exception",
                3,
                Some(&format!(
                    "{path}: startLibrary parameters errors, context: new BadRequestException({{ context, errors }})"
                ))
            ),
            at(
                "raw-nest-exception",
                8,
                Some(&format!(
                    "{path}: ShelfFactory.create parameters limit: new BadRequestException({{ limit }})"
                ))
            ),
            at(
                "raw-nest-exception",
                12,
                Some(&format!(
                    "{path}:12: new BadRequestException({{ value: arguments[0] }})"
                ))
            ),
            at(
                "raw-nest-exception",
                17,
                Some(&format!(
                    "{path}:17: new BadRequestException({{ code: \"TOP\" }})"
                ))
            ),
        ]
    );
}

#[test]
fn own_parameters_are_named_and_reassigned_or_defaulted_ones_and_locals_are_not() {
    let path = "src/modules/shelf/finder.ts";
    let text = "import { BadRequestException } from \"@nestjs/common\";\n\
                export class ShelfFinder {\n\
                 findListed(baseUrl: string): void {\n\
                  check();\n\
                  throw new BadRequestException({ baseUrl });\n\
                 }\n\
                 moved(limit: number): void {\n\
                  check();\n\
                  limit = limit + 1;\n\
                  throw new BadRequestException({ limit });\n\
                 }\n\
                 local(): void {\n\
                  check();\n\
                  const shelf = read();\n\
                  throw new BadRequestException({ shelf });\n\
                 }\n\
                 nested(owner: string, items: Array<Item>): void {\n\
                  check();\n\
                  items.forEach((item: Item) => { throw new BadRequestException({ item, owner }); });\n\
                 }\n\
                }\n\
                export function listShelves(page: number, size = 10): void {\n\
                 if (page > 1) throw new BadRequestException({ page });\n\
                 throw new BadRequestException({ size });\n\
                }\n";
    let named = |scope: &str, construction: &str| {
        Some(format!(
            "{path}: {scope}: new BadRequestException({{ {construction} }})"
        ))
    };
    let lined = |line: u32, construction: &str| {
        Some(format!(
            "{path}:{line}: new BadRequestException({{ {construction} }})"
        ))
    };
    let expected = [
        (
            5,
            named("ShelfFinder.findListed parameters baseUrl", "baseUrl"),
        ),
        (10, lined(10, "limit")),
        (15, lined(15, "shelf")),
        (
            19,
            named("ShelfFinder.nested parameters owner, item", "item, owner"),
        ),
        (23, named("listShelves parameters page", "page")),
        (24, lined(24, "size")),
    ];

    assert_eq!(
        located_targets("{}", &[], &[(path, text)]),
        expected
            .iter()
            .map(|(line, target)| at("raw-nest-exception", *line, target.as_deref()))
            .collect::<Vec<_>>()
    );

    // The scope form stays as it is when a line is added above it; the line form moves.
    let moved = text.replacen('\n', "\n// A line added above.\n", 1);
    let found = located_targets("{}", &[], &[(path, &moved)]);
    assert_eq!(
        found[0],
        at(
            "raw-nest-exception",
            6,
            named("ShelfFinder.findListed parameters baseUrl", "baseUrl").as_deref()
        )
    );
    assert_eq!(
        found[1],
        at("raw-nest-exception", 11, lined(11, "limit").as_deref())
    );
}

#[test]
fn rest_and_property_parameters_are_named_and_destructured_or_redeclared_ones_are_not() {
    let path = "src/modules/shelf/store.ts";
    let text = "import { BadRequestException } from \"@nestjs/common\";\n\
                export class ShelfStore {\n\
                 constructor(private readonly limit: number) {\n\
                  check();\n\
                  throw new BadRequestException({ limit });\n\
                 }\n\
                 find({ id }: Query): void {\n\
                  check();\n\
                  throw new BadRequestException({ id });\n\
                 }\n\
                 redo(size: number): void {\n\
                  check();\n\
                  var size;\n\
                  throw new BadRequestException({ size });\n\
                 }\n\
                 all(...ids: Array<string>): void {\n\
                  check();\n\
                  throw new BadRequestException({ ids });\n\
                 }\n\
                }\n";
    let named = |scope: &str, construction: &str| {
        format!("{path}: ShelfStore.{scope}: new BadRequestException({{ {construction} }})")
    };
    let lined = |line: u32, construction: &str| {
        format!("{path}:{line}: new BadRequestException({{ {construction} }})")
    };

    assert_eq!(
        located_targets("{}", &[], &[(path, text)]),
        [
            at(
                "raw-nest-exception",
                5,
                Some(&named("constructor parameters limit", "limit"))
            ),
            at("raw-nest-exception", 9, Some(&lined(9, "id"))),
            at("raw-nest-exception", 14, Some(&lined(14, "size"))),
            at(
                "raw-nest-exception",
                18,
                Some(&named("all parameters ids", "ids"))
            ),
        ]
    );
}

#[test]
fn an_arrow_field_s_own_parameters_are_named() {
    let path = "src/modules/shelf/guard.ts";
    let text = "import { BadRequestException } from \"@nestjs/common\";\n\
                export class ShelfGuard {\n\
                 guard = (limit: number): void => {\n\
                  check();\n\
                  throw new BadRequestException({ limit });\n\
                 };\n\
                 run = (owner: string, items: Array<Item>): void => {\n\
                  check();\n\
                  items.forEach((item: Item) => { throw new BadRequestException({ item, owner }); });\n\
                 };\n\
                 accessor verify = (code: string, items: Array<Item>): void => {\n\
                  check();\n\
                  items.forEach((item: Item) => { throw new BadRequestException({ code, item }); });\n\
                 };\n\
                }\n";
    let named = |scope: &str, construction: &str| {
        format!("{path}: ShelfGuard.{scope}: new BadRequestException({{ {construction} }})")
    };

    // The field's arrow is the member's own function, for a property and for an accessor: its
    // parameters are named, and a callback within it adds its own after them. Were the arrow
    // taken for a callback, the reads of `owner` and `code` would keep the line form.
    assert_eq!(
        located_targets("{}", &[], &[(path, text)]),
        [
            at(
                "raw-nest-exception",
                5,
                Some(&named("guard parameters limit", "limit"))
            ),
            at(
                "raw-nest-exception",
                9,
                Some(&named("run parameters owner, item", "item, owner"))
            ),
            at(
                "raw-nest-exception",
                13,
                Some(&named("verify parameters code, item", "code, item"))
            ),
        ]
    );
}

#[test]
fn a_function_scope_named_like_a_class_of_the_file_is_not_named() {
    let path = "src/runtime/shelf.ts";
    let text = "import { BadRequestException } from \"@nestjs/common\";\n\
                export function Shelf(): void { check(); throw new BadRequestException(\"x\"); }\n\
                namespace inner { export class Shelf {} }\n";

    assert_eq!(
        located_targets("{}", &[], &[(path, text)]),
        [at(
            "raw-nest-exception",
            2,
            Some(&format!("{path}:2: new BadRequestException(\"x\")"))
        )]
    );
}

#[test]
fn plain_errors_are_an_option() {
    let text = "export function fail(): void { throw new BookError(\"x\"); }\n";

    assert_eq!(check(RULE, "{}", &[(SERVICE, text)]), []);
    assert_eq!(
        check(
            RULE,
            r#"{ "plain-errors": ["BookError"] }"#,
            &[(SERVICE, text)]
        ),
        [row(
            "throw-only-error",
            SERVICE,
            Some(1),
            &throw_only(SERVICE, 1, "fail")
        )]
    );
}

#[test]
fn exception_packages_and_suffix_are_options() {
    let text = "import { BookFault } from \"@library/errors\";\n\
                export function fail(flag: boolean): void { if (flag) throw new BookFault(\"x\"); }\n";
    let options = r#"{ "exception-packages": ["@library/errors"], "exception-suffix": "Fault" }"#;

    assert_eq!(check(RULE, "{}", &[(SERVICE, text)]), []);
    assert_eq!(
        check(RULE, options, &[(SERVICE, text)]),
        [row(
            "raw-nest-exception",
            SERVICE,
            Some(2),
            &raw(SERVICE, 2, "BookFault")
        )]
    );
}

#[test]
fn the_message_factory_is_an_option() {
    let text = "import { BadRequestException } from \"@nestjs/common\";\n\
                import { Message } from \"@library/messages\";\n\
                export function fail(flag: boolean): void {\n\
                 if (flag) throw new BadRequestException(Message(\"x\"));\n\
                 throw new BadRequestException(\"y\");\n\
                }\n";
    let options = r#"{ "message-factory": { "package": "@library/messages", "name": "Message" } }"#;

    assert_eq!(
        check(RULE, "{}", &[(SERVICE, text)]),
        [
            row(
                "raw-nest-exception",
                SERVICE,
                Some(4),
                &raw(SERVICE, 4, "BadRequestException")
            ),
            row(
                "raw-nest-exception",
                SERVICE,
                Some(5),
                &raw(SERVICE, 5, "BadRequestException")
            ),
        ]
    );
    assert_eq!(
        check(RULE, options, &[(SERVICE, text)]),
        [row(
            "raw-nest-exception",
            SERVICE,
            Some(5),
            &format!(
                "{SERVICE}:5 BadRequestException is constructed without Message; use a direct canonical Message-backed exception"
            )
        )]
    );
}

#[test]
fn intrinsic_calls_are_an_option() {
    let text = "export function copy(value: Book) { return Book.copy(value); }\n";

    assert_eq!(
        check(RULE, "{}", &[(SERVICE, text)]),
        [row(
            "one-call-forwarding",
            SERVICE,
            Some(1),
            &forwards(SERVICE, 1, "copy", "Book.copy")
        )]
    );
    assert_eq!(
        check(
            RULE,
            r#"{ "intrinsic-calls": [["Book", "copy"]] }"#,
            &[(SERVICE, text)]
        ),
        [row(
            "intrinsic-alias",
            SERVICE,
            Some(1),
            &forwards(SERVICE, 1, "copy", "Book.copy")
        )]
    );
}

#[test]
fn lifecycle_and_framework_methods_are_options() {
    let lifecycle = "export class BookService { onShelve() { return this.store.stop(); } }\n";
    let handler_path = "src/modules/book/handler/book.handler.ts";
    let handler =
        "export class BookHandler { handle(event: Event) { return this.store.save(event); } }\n";

    assert_eq!(
        check(RULE, "{}", &[(SERVICE, lifecycle)]),
        [row(
            "one-call-forwarding",
            SERVICE,
            Some(1),
            &forwards(SERVICE, 1, "onShelve", "this.store.stop")
        )]
    );
    assert_eq!(
        check(
            RULE,
            r#"{ "lifecycle-methods": ["onShelve"] }"#,
            &[(SERVICE, lifecycle)]
        ),
        []
    );
    assert_eq!(check(RULE, "{}", &[(handler_path, handler)]).len(), 1);
    assert_eq!(
        check(
            RULE,
            r#"{ "framework-methods": { "/handler/": ["handle"] } }"#,
            &[(handler_path, handler)]
        ),
        []
    );
}

#[test]
fn reporter_adapters_are_an_option() {
    let path = "src/infrastructure/report/adapter.ts";
    let text = "import { ReporterPort } from \"@common/report\";\n\
                export class ReportAdapter extends ReporterPort {\n\
                 report(error: Error) { return this.sink.report(error); }\n\
                }\n";
    let options = r#"{ "reporter-adapters": [{ "module": "@common/report", "port": "ReporterPort", "method": "report", "path-prefix": "src/infrastructure/" }] }"#;

    assert_eq!(
        check(RULE, "{}", &[(path, text)]),
        [row(
            "one-call-forwarding",
            path,
            Some(3),
            &forwards(path, 3, "report", "this.sink.report")
        )]
    );
    assert_eq!(check(RULE, options, &[(path, text)]), []);
    // The port is `port`; `class` is no option, and the error names the field to use.
    let refused = error(RULE, &options.replace("\"port\"", "\"class\""), &[]);
    assert!(refused.contains("`class`"), "{refused}");
    assert!(refused.contains("`port`"), "{refused}");
}

#[test]
fn a_reporter_adapter_may_implement_an_interface_port() {
    let path = "src/infrastructure/report/adapter.ts";
    let text = "import type { ReporterPort } from \"@common/report\";\n\
                import { AuditPort } from \"@common/audit\";\n\
                export class ReportAdapter implements ReporterPort {\n\
                 report(error: Error) { return this.sink.report(error); }\n\
                }\n\
                export class AuditAdapter implements AuditPort {\n\
                 report(error: Error) { return this.sink.report(error); }\n\
                }\n";
    let options = r#"{ "reporter-adapters": [{ "module": "@common/report", "port": "ReporterPort", "method": "report", "path-prefix": "src/infrastructure/" }] }"#;

    // The class implementing the port forwards at a boundary; the one implementing another
    // interface does not.
    assert_eq!(
        check(RULE, options, &[(path, text)]),
        [row(
            "one-call-forwarding",
            path,
            Some(7),
            &forwards(path, 7, "report", "this.sink.report")
        )]
    );
}

#[test]
fn a_port_of_the_same_name_from_another_module_is_no_boundary() {
    let options = r#"{ "reporter-adapters": [{ "module": "@common/report", "port": "ReporterPort", "method": "report", "path-prefix": "src/infrastructure/" }] }"#;
    let forwarder = " report(error: Error) { return this.sink.report(error); }\n}\n";
    let implements_text = format!(
        "import {{ ReporterPort }} from \"@common/other\";\nexport class OtherAdapter implements ReporterPort {{\n{forwarder}"
    );
    let extends_text = format!(
        "import {{ ReporterPort }} from \"@common/other\";\nexport class OtherAdapter extends ReporterPort {{\n{forwarder}"
    );
    let implements_path = "src/infrastructure/report/implemented.ts";
    let extends_path = "src/infrastructure/report/extended.ts";

    // The name is the port's, but the module is not the port's, so neither forwarder is a
    // boundary.
    assert_eq!(
        sorted(check(
            RULE,
            options,
            &[
                (implements_path, implements_text.as_str()),
                (extends_path, extends_text.as_str())
            ]
        )),
        sorted(vec![
            row(
                "one-call-forwarding",
                extends_path,
                Some(3),
                &forwards(extends_path, 3, "report", "this.sink.report")
            ),
            row(
                "one-call-forwarding",
                implements_path,
                Some(3),
                &forwards(implements_path, 3, "report", "this.sink.report")
            ),
        ])
    );
}

#[test]
fn a_reporter_adapter_port_is_found_among_several_aliased_generic_or_beside_a_base() {
    let options = r#"{ "reporter-adapters": [{ "module": "@common/report", "port": "ReporterPort", "method": "report", "path-prefix": "src/infrastructure/" }] }"#;
    let forwarder = " report(error: Error) { return this.sink.report(error); }\n}\n";
    let several = format!(
        "import {{ ReporterPort }} from \"@common/report\";\nimport {{ OtherPort }} from \"@common/other\";\nexport class SeveralAdapter implements OtherPort, ReporterPort {{\n{forwarder}"
    );
    let aliased = format!(
        "import {{ ReporterPort as Port }} from \"@common/report\";\nexport class AliasedAdapter implements Port {{\n{forwarder}"
    );
    let generic = format!(
        "import {{ ReporterPort }} from \"@common/report\";\nexport class GenericAdapter<T> implements ReporterPort<T> {{\n{forwarder}"
    );
    let based = format!(
        "import {{ ReporterPort }} from \"@common/report\";\nimport {{ Base }} from \"@common/base\";\nexport class BasedAdapter extends Base implements ReporterPort {{\n{forwarder}"
    );
    let files = [
        ("src/infrastructure/report/several.ts", several.as_str()),
        ("src/infrastructure/report/aliased.ts", aliased.as_str()),
        ("src/infrastructure/report/generic.ts", generic.as_str()),
        ("src/infrastructure/report/based.ts", based.as_str()),
    ];

    // Each class implements the port, so each forwarder is a boundary.
    let found = check(RULE, options, &files);
    assert!(found.is_empty(), "{found:?}");
}

const TABLE: &str = "//! Generated.\n\
pub const PACKAGES: [(&str, &[&str]); 2] = [\n\
    (\"@elsikora/nestjs-crud-automator\", &AUTOMATOR),\n\
    (\"@nestjs/common\", &NEST_COMMON),\n\
];\n\
\n\
const AUTOMATOR: [&str; 1] = [\"ErrorString\"];\n\
\n\
const NEST_COMMON: [&str; 1] = [\n\
    \"BadRequestException\", // the only one\n\
];\n";

#[test]
fn the_package_exports_file_lists_the_known_exports() {
    let text = "import { BadRequestException, NotFoundException } from \"@nestjs/common\";\n\
                export function fail(flag: boolean): void {\n\
                 if (flag) throw new BadRequestException(\"x\");\n\
                 throw new NotFoundException(\"y\");\n\
                }\n";
    let options = r#"{ "package-exports-file": "tools/packages.rs" }"#;

    assert_eq!(check(RULE, "{}", &[(SERVICE, text)]).len(), 2);
    assert_eq!(
        check(
            RULE,
            options,
            &[(SERVICE, text), ("tools/packages.rs", TABLE)]
        ),
        [row(
            "raw-nest-exception",
            SERVICE,
            Some(3),
            &raw(SERVICE, 3, "BadRequestException")
        )]
    );
}

#[test]
fn a_missing_or_malformed_package_exports_file_is_an_error() {
    let options = r#"{ "package-exports-file": "tools/packages.rs" }"#;

    assert!(
        error(RULE, options, &[]).contains("tools/packages.rs is not a tracked text file"),
        "{}",
        error(RULE, options, &[])
    );
    assert!(
        error(
            RULE,
            options,
            &[(
                "tools/packages.rs",
                "pub const PACKAGES: [(&str, &[&str]); 1] = [(\"a\", &MISSING)];\n"
            )]
        )
        .contains("names the list MISSING")
    );
    assert!(
        error(
            RULE,
            options,
            &[("tools/packages.rs", "const OTHER: [&str; 0] = [];\n")]
        )
        .contains("declares no PACKAGES table")
    );
}

#[test]
fn an_unknown_option_is_an_error() {
    assert!(error(RULE, r#"{ "package-exports": {} }"#, &[]).contains("package-exports"));
}

#[test]
fn an_empty_message_factory_package_is_an_error() {
    let options = r#"{ "message-factory": { "package": "", "name": "Message" } }"#;

    assert!(error(RULE, options, &[]).contains("`message-factory.package` is empty"));
}

/// A function body inside a construction prints from its source text, which is read without
/// knowing regular expression literals: a `"` or `/*` in one could misprint it. A target is never
/// a misprint: it is the construction exactly, or the `<path>:<line>` target when the printed form
/// is not its own canonical form.
#[test]
fn a_regular_expression_in_a_printed_function_body_is_never_misprinted() {
    let path = "src/library/shelf.service.ts";
    let text = "import { BadRequestException } from \"@nestjs/common\";\n\
                export class ShelfService {\n\
                 quote(): void {\n\
                  check();\n\
                  throw new BadRequestException({ test: () => { return /\"a/.test(\"b\"); } });\n\
                 }\n\
                 comment(): void {\n\
                  check();\n\
                  throw new BadRequestException({ test: () => { return /a\\/*b/.test(\"c\"); } });\n\
                 }\n\
                }\n";
    let found = located_targets("{}", &[], &[(path, text)]);

    let exact = [
        (
            5,
            "ShelfService.quote",
            r#"new BadRequestException({ test: () => { return /"a/.test("b"); } })"#,
        ),
        (
            9,
            "ShelfService.comment",
            r#"new BadRequestException({ test: () => { return /a\/*b/.test("c"); } })"#,
        ),
    ];

    assert_eq!(found.len(), 2);
    for ((aspect, line, target), (expected, method, construction)) in found.iter().zip(exact) {
        let target = target.as_deref().unwrap_or_default();

        assert_eq!(aspect, "raw-nest-exception");
        assert_eq!(*line, Some(expected));
        assert!(
            target == format!("{path}: {method}: {construction}")
                || target.starts_with(&format!("{path}:{expected}: ")),
            "{target:?}"
        );
    }
}

#[test]
fn re_exports_are_followed_when_the_source_root_is_the_project_root() {
    let service = "import { BadRequestException } from \"@nestjs/common\";\n\
                   import { BOOK_MESSAGE } from \"./constant\";\n\
                   export class BookService {\n\
                    reject(): void { check(); throw new BadRequestException(BOOK_MESSAGE.INVALID); }\n\
                   }\n";
    let barrel = "export { BOOK_MESSAGE } from \"./message.constant\";\n";
    let constant = "import { EErrorStringAction, ErrorString } from \"@elsikora/nestjs-crud-automator\";\n\
                    export const BOOK_MESSAGE = Object.freeze({ INVALID: ErrorString({ entity: BookEntity, type: EErrorStringAction.INVALID_DATA }) });\n";
    let findings = run_with(
        RULE,
        &Request {
            plugin_options: r#"{ "layout": { "source-root": "" } }"#,
            ..Request::default()
        },
        &[
            ("modules/book/service.ts", service),
            ("modules/book/constant/index.ts", barrel),
            ("modules/book/constant/message.constant.ts", constant),
        ],
    )
    .expect("the rule runs");

    assert_eq!(rows(&findings), []);
}

#[test]
fn files_in_skipped_folders_are_still_read() {
    let wrapper = "export function load(id: string) { return store.load(id); }\n";
    let files = [
        ("src/dist/book.ts", wrapper),
        ("src/generated/book.ts", wrapper),
    ];

    assert_eq!(
        paths_with(RULE, "{}", SKIP_DIST, &files),
        ["src/dist/book.ts", "src/generated/book.ts"]
    );
}

/// The option that makes the rule judge the arguments of messages.
const STATIC_ARGUMENTS: &str = r#"{ "message-factory": { "static-arguments": true } }"#;

/// The files the arguments in the tests below are read from.
const SHELVES: [(&str, &str); 6] = [
    (
        "src/modules/book/shared/index.ts",
        "export * from \"./book.entity\";\n\
         export { EBook } from \"./book.enum\";\n\
         export * from \"./book.constant\";\n\
         export * from \"@vendor/books\";\n",
    ),
    (
        "src/modules/book/shared/book.entity.ts",
        "export interface Book { id: string }\n\
         export class Book {}\n",
    ),
    (
        "src/modules/book/shared/book.enum.ts",
        "export enum EBook { LOST = \"LOST\", SHUT = \"SHUT\" }\n\
         export namespace EBook { export type Key = string; }\n",
    ),
    (
        "src/modules/book/shared/book.constant.ts",
        "import { EBook } from \"./book.enum\";\n\
         export const PLAIN = { FIELD: \"shelf\", PART: { LOST: { property: \"shelf\", type: EBook.LOST } } };\n\
         export const ASSERTED = { FIELD: \"shelf\" } as const;\n\
         export const FROZEN = Object.freeze({ FIELD: \"shelf\", PART: Object.freeze({ LOST: { property: \"shelf\" } }) });\n\
         export const MADE = Object.freeze({ FIELD: make(), PART: \"shelf\" });\n\
         export const SPREAD = Object.freeze({ FIELD: \"shelf\", ...PLAIN });\n\
         export let moving = \"shelf\";\n",
    ),
    (
        "src/modules/book/shelf.entity.ts",
        "export default class Shelf {}\n",
    ),
    ("test/outside.ts", "export enum EOutside { A = \"A\" }\n"),
];

/// The line of the call in [`thrower`].
const THROWN: u32 = 17;

/// A service that throws one exception whose message is a factory call with `arguments`.
fn thrower(arguments: &str) -> String {
    format!(
        "import {{ BadRequestException }} from \"@nestjs/common\";\n\
         import {{ EErrorStringAction, ErrorString }} from \"@elsikora/nestjs-crud-automator\";\n\
         import * as automator from \"@elsikora/nestjs-crud-automator\";\n\
         import {{ EVendor, VendorBook }} from \"@vendor/books\";\n\
         import {{ EOutside }} from \"../../../test/outside\";\n\
         import {{ ASSERTED, Book, EBook, FROZEN, MADE, moving, PLAIN, SPREAD }} from \"./shared\";\n\
         import * as shared from \"./shared\";\n\
         import Shelf from \"./shelf.entity\";\n\
         enum ELocal {{ A = \"A\" }}\n\
         class Local {{}}\n\
         export class BookService {{\n\
          reject(field: string, type: EBook, flag: boolean, data: Data): void {{\n\
           const fixed = \"shelf\";\n\
           const {{ FIELD }} = PLAIN;\n\
           let moved = \"shelf\";\n\
           moved = field;\n\
           throw new BadRequestException(ErrorString({arguments}));\n\
          }}\n\
         }}\n"
    )
}

/// The findings about the arguments `arguments` of a factory call.
fn judged(options: &str, arguments: &str) -> Vec<Row> {
    let text = thrower(arguments);
    let mut files: Vec<(&str, &str)> = SHELVES.to_vec();
    files.push((SERVICE, &text));

    check(RULE, options, &files)
}

fn dynamic(path: &str, line: u32, values: &str) -> Row {
    row(
        "dynamic-message-argument",
        path,
        Some(line),
        &format!(
            "{path}:{line} ErrorString is called with non-static {values}; use a literal, an enum member or a class for each"
        ),
    )
}

const STATIC: [&str; 31] = [
    "",
    r#"{ entity: Book, property: "shelf", type: EBook.LOST }"#,
    "{ entity: Shelf, type: EErrorStringAction.NOT_FOUND }",
    r#"{ entity: shared.Book, type: automator.EErrorStringAction.NOT_FOUND, kind: shared.EBook["LOST"] }"#,
    "{ entity: VendorBook, type: EVendor.LOST }",
    "{ type: EOutside.A }",
    "{ entity: Local, type: ELocal.A }",
    r#"{ entity: { name: "BOOK" }, type: EBook.LOST }"#,
    "{ entity: { name: FROZEN.FIELD } }",
    "{ entity: { name: ASSERTED.FIELD } }",
    "{ entity: { name: PLAIN.FIELD } }",
    "{ property: MADE.PART }",
    "{ entity: Book, ...PLAIN.PART.LOST }",
    "{ entity: Book, ...FROZEN.PART.LOST }",
    "{ type: flag ? EBook.LOST : EBook.SHUT }",
    "{ type: flag ? EBook.LOST : field ? EBook.SHUT : ELocal.A }",
    "{ type: null ?? EBook.LOST }",
    r#"{ property: "" || "shelf", kind: "a" && "b" }"#,
    "{ a: -1, b: 1n, c: true, d: null, e: undefined, f: /x/, g: `plain` }",
    r#""shelf", EBook.LOST"#,
    r#"...["shelf", EBook.LOST]"#,
    r#"[, "shelf", ...["lost"]]"#,
    r#"{ [EBook.LOST]: "x", ["key"]: "y" }"#,
    "{ entity: class {} }",
    r#"{ property: ("shelf" as const) satisfies string }"#,
    "{ type: EBook.LOST! }",
    "{ type: <EBook>EBook.LOST }",
    r#"{ entity: Object.freeze({ name: "BOOK" }) }"#,
    "{ property: fixed }",
    "{ property: FIELD }",
    "FROZEN",
];

const DYNAMIC: [(&str, &str); 42] = [
    ("{ entity: Book, property: field, type }", "property, type"),
    ("{ type: type as EBook.LOST }", "type"),
    ("{ property: moved }", "property"),
    ("{ property: moving }", "property"),
    ("{ property: make() }", "property"),
    ("{ entity: new Book() }", "entity"),
    ("{ property: tag`x` }", "property"),
    (r#"{ property: () => "x" }"#, "property"),
    (r#"{ read() { return "x"; } }"#, "read"),
    (r#"{ get read() { return "x"; } }"#, "read"),
    ("{ entity: this }", "entity"),
    ("{ property: this.name }", "property"),
    ("{ property: data?.name }", "property"),
    ("{ property: data?.read() }", "property"),
    ("{ property: Book.TABLE }", "property"),
    ("{ property: `${PLAIN.FIELD}` }", "property"),
    (r#"{ property: "a" + "b" }"#, "property"),
    ("{ property: !flag }", "property"),
    ("{ property: PLAIN[field] }", "property"),
    ("{ type: EBook[field] }", "type"),
    ("{ type: EBook }", "type"),
    ("{ type: flag ? EBook.LOST : type }", "type"),
    ("{ type: flag ? type : field }", "type"),
    (r#"{ property: field ?? "shelf" }"#, "property"),
    (r#"{ property: flag && "shelf" }"#, "property"),
    ("{ property: VendorBook.FIELD.NAME }", "property"),
    ("{ property: shared }", "property"),
    ("{ property: unknown }", "property"),
    ("{ property: MADE.FIELD }", "property"),
    ("{ property: PLAIN.MISSING }", "property"),
    ("{ property: SPREAD.FIELD }", "property"),
    ("{ ...MADE }", "...MADE"),
    ("{ ...data }", "...data"),
    ("{ ...(flag ? data : {}) }", "...(flag ? data : {})"),
    ("...data", "...data"),
    (r#"{ entity: { name: field, id: "x" } }"#, "entity.name"),
    ("field, { name: field }", "argument 1, argument 2.name"),
    (r#"{ fields: ["x", field] }"#, "fields[1]"),
    ("[field]", "argument 1[0]"),
    (r#"{ [field]: "x" }"#, "[field]"),
    ("{ entity: { [field]: field } }", "entity[field]"),
    (r#"{ "a-b": field }"#, r#""a-b""#),
];

#[test]
fn static_arguments_pass() {
    for arguments in STATIC {
        assert_eq!(judged(STATIC_ARGUMENTS, arguments), [], "{arguments}");
    }
}

#[test]
fn each_argument_that_is_not_static_is_named() {
    for (arguments, values) in DYNAMIC {
        assert_eq!(
            judged(STATIC_ARGUMENTS, arguments),
            [dynamic(SERVICE, THROWN, values)],
            "{arguments}"
        );
    }
}

#[test]
fn arguments_are_not_judged_until_the_option_is_on() {
    for (arguments, _) in DYNAMIC {
        for options in [
            "{}",
            r#"{ "message-factory": {} }"#,
            r#"{ "message-factory": { "static-arguments": false } }"#,
        ] {
            assert_eq!(judged(options, arguments), [], "{arguments}");
        }
    }
}

const MESSAGE_PATH: &str = "src/modules/book/message.constant.ts";
const MESSAGE: &str = "import { ErrorString } from \"@elsikora/nestjs-crud-automator\";\n\
                       class Book {}\n\
                       let shelf = \"shelf\";\n\
                       export const BOOK_MESSAGE = Object.freeze({\n\
                        LOST: ErrorString({ entity: Book, property: shelf }),\n\
                        SHUT: ErrorString({ property: \"shelf\" }),\n\
                       });\n";

/// A service that throws the shared message twice.
fn sharer(name: &str) -> String {
    format!(
        "import {{ BadRequestException }} from \"@nestjs/common\";\n\
         import {{ BOOK_MESSAGE }} from \"./message.constant\";\n\
         export class {name} {{\n\
          reject(flag: boolean): void {{\n\
           if (flag) throw new BadRequestException(BOOK_MESSAGE.LOST);\n\
           throw new BadRequestException(BOOK_MESSAGE.LOST);\n\
          }}\n\
         }}\n"
    )
}

#[test]
fn a_shared_message_is_reported_once_where_it_is_written() {
    let (first, second) = (sharer("BookService"), sharer("ShelfService"));
    let files = [
        ("src/modules/book/a.service.ts", first.as_str()),
        ("src/modules/book/z.service.ts", second.as_str()),
        (MESSAGE_PATH, MESSAGE),
    ];
    let target =
        format!("{MESSAGE_PATH}: BOOK_MESSAGE: ErrorString({{ entity: Book, property: shelf }})");

    assert_eq!(
        check(RULE, STATIC_ARGUMENTS, &files),
        [dynamic(MESSAGE_PATH, 5, "property")]
    );
    assert_eq!(
        located_targets(STATIC_ARGUMENTS, &[], &files),
        [at("dynamic-message-argument", 5, Some(&target))]
    );
}

const SCOPES: &str = "import { BadRequestException } from \"@nestjs/common\";\n\
import { ErrorString } from \"@elsikora/nestjs-crud-automator\";\n\
export class BookService {\n\
 reject(field: string): void {\n\
  check();\n\
  throw new BadRequestException(ErrorString( { property : field, } ));\n\
 }\n\
 recover(field: string): void {\n\
  try { check(); } catch { throw new BadRequestException(ErrorString({ property: field })); }\n\
 }\n\
 local(): void {\n\
  const field = read(); check();\n\
  throw new BadRequestException(ErrorString({ property: field }));\n\
 }\n\
}\n\
export function fail(field: string): void {\n\
 check();\n\
 throw new BadRequestException(ErrorString({ property: field }));\n\
}\n\
export const make = (field: string): Error => { check(); return new BadRequestException(ErrorString({ property: field })); };\n";

#[test]
fn a_message_target_names_its_scope_and_its_call() {
    let call = "ErrorString({ property: field })";
    let named = |scope: &str| format!("{SERVICE}: {scope} parameters field: {call}");
    let targets = |text: &str| -> Vec<Option<String>> {
        located_targets(STATIC_ARGUMENTS, &[], &[(SERVICE, text)])
            .into_iter()
            .map(|(_, _, target)| target)
            .collect()
    };
    let expected = |local: u32| {
        [
            named("BookService.reject"),
            named("BookService.recover catch"),
            format!("{SERVICE}:{local}: {call}"),
            named("fail"),
            named("make"),
        ]
        .map(Some)
    };

    assert_eq!(targets(SCOPES), expected(13));
    // A line added above moves only the target that reads a local variable.
    let moved = SCOPES.replacen('\n', "\n// A line added above.\n", 1);
    assert_eq!(targets(&moved), expected(14));
}

#[test]
fn a_message_key_names_its_scope_and_values() {
    let keys = |text: &str| -> Vec<Option<String>> {
        run_with(
            RULE,
            &Request {
                options: STATIC_ARGUMENTS,
                ..Request::default()
            },
            &[(SERVICE, text)],
        )
        .expect("the rule runs")
        .into_iter()
        .map(|finding| finding.key)
        .collect()
    };
    let top = "import { BadRequestException } from \"@nestjs/common\";\n\
               import { ErrorString } from \"@elsikora/nestjs-crud-automator\";\n\
               throw new BadRequestException(ErrorString({ entity: read(), property: read() }));\n";

    assert_eq!(
        keys(SCOPES)[2].as_deref(),
        Some("BookService.local: property")
    );
    assert_eq!(
        keys(top),
        [Some("ErrorString: entity, property".to_owned())]
    );
}

#[test]
fn throw_helpers_are_judged_at_their_own_construction() {
    let text = "import { BadRequestException } from \"@nestjs/common\";\n\
                import { ErrorString } from \"@elsikora/nestjs-crud-automator\";\n\
                export function failWith(message: string): never { throw new BadRequestException(message); }\n\
                export function failFor(field: string): never { throw new BadRequestException(ErrorString({ property: field })); }\n\
                export function reject(field: string): void {\n\
                 check();\n\
                 failWith(ErrorString({ property: field }));\n\
                 failFor(\"shelf\");\n\
                }\n";
    let target = format!("{SERVICE}: failFor parameters field: ErrorString({{ property: field }})");
    let expected = sorted(vec![
        row(
            "raw-nest-exception",
            SERVICE,
            Some(3),
            &raw(SERVICE, 3, "BadRequestException"),
        ),
        row(
            "throw-only-error",
            SERVICE,
            Some(3),
            &throw_only(SERVICE, 3, "failWith"),
        ),
        dynamic(SERVICE, 4, "property"),
        row(
            "throw-only-error",
            SERVICE,
            Some(4),
            &throw_only(SERVICE, 4, "failFor"),
        ),
    ]);

    assert_eq!(
        sorted(check(RULE, STATIC_ARGUMENTS, &[(SERVICE, text)])),
        expected
    );
    // An exception names the message by its target, and takes no other finding away.
    let found = located_targets(STATIC_ARGUMENTS, &[&target], &[(SERVICE, text)]);
    assert!(
        found.contains(&at("dynamic-message-argument", 4, Some(&target))),
        "{found:?}"
    );
    assert!(
        found.contains(&at("throw-only-error", 4, None)),
        "{found:?}"
    );
}

#[test]
fn the_other_aspects_are_the_same_with_the_option_on_and_off() {
    let thrown = thrower("{ property: field }");
    let mut files: Vec<(&str, &str)> = SHELVES.to_vec();
    files.extend([
        (SERVICE, thrown.as_str()),
        (LIBRARY, LIBRARY_TEXT),
        (MESSAGE_PATH, MESSAGE),
        (
            "src/modules/book/raw.service.ts",
            "import { BadRequestException } from \"@nestjs/common\";\n\
             import { Book, EBook, FROZEN } from \"./shared\";\n\
             import { BookException } from \"@vendor/books\";\n\
             export class RawService {\n\
              load(id: string) { return this.store.load(id); }\n\
              reject(flag: boolean): void {\n\
               if (flag) throw new BadRequestException(EBook.LOST);\n\
               if (!flag) throw new BadRequestException(FROZEN.FIELD);\n\
               throw new BookException(Book);\n\
              }\n\
             }\n",
        ),
    ]);
    let others = |options: &str| -> Vec<_> {
        run_with(
            RULE,
            &Request {
                options,
                ..Request::default()
            },
            &files,
        )
        .expect("the rule runs")
        .into_iter()
        .filter(|finding| finding.aspect != "dynamic-message-argument")
        .map(|finding| (finding.aspect, finding.message, finding.target, finding.key))
        .collect()
    };
    let absent = others("{}");

    assert_eq!(absent.len(), 8, "{absent:?}");
    assert_eq!(
        others(r#"{ "message-factory": { "static-arguments": false } }"#),
        absent
    );
    assert_eq!(others(STATIC_ARGUMENTS), absent);
}

#[test]
fn a_renamed_factory_is_judged_by_its_name() {
    let text = "import { BadRequestException } from \"@nestjs/common\";\n\
                import { Message as message } from \"@library/messages\";\n\
                export function fail(field: string): void {\n\
                 check();\n\
                 throw new BadRequestException(message(field));\n\
                }\n";
    let options = r#"{ "message-factory": { "package": "@library/messages", "name": "Message", "static-arguments": true } }"#;

    assert_eq!(
        check(RULE, options, &[(SERVICE, text)]),
        [row(
            "dynamic-message-argument",
            SERVICE,
            Some(5),
            &format!(
                "{SERVICE}:5 Message is called with non-static argument 1; use a literal, an enum member or a class for each"
            )
        )]
    );
    assert_eq!(
        located_targets(options, &[], &[(SERVICE, text)]),
        [at(
            "dynamic-message-argument",
            5,
            Some(&format!("{SERVICE}: fail parameters field: Message(field)"))
        )]
    );
}

/// The findings about `{ property: <value> }`, where `constants` is the file the value's name is
/// imported from, and `other` a second file beside it.
fn followed(name: &str, value: &str, constants: &str, other: &str) -> Vec<Row> {
    let text = format!(
        "import {{ BadRequestException }} from \"@nestjs/common\";\n\
         import {{ ErrorString }} from \"@elsikora/nestjs-crud-automator\";\n\
         import {{ {name} }} from \"./first.constant\";\n\
         throw new BadRequestException(ErrorString({{ property: {value} }}));\n"
    );

    check(
        RULE,
        STATIC_ARGUMENTS,
        &[
            (SERVICE, &text),
            ("src/modules/book/first.constant.ts", constants),
            ("src/modules/book/second.constant.ts", other),
        ],
    )
}

#[test]
fn a_cycle_of_constants_in_two_files_is_not_static() {
    let first = |value: &str| {
        format!("import {{ B }} from \"./second.constant\";\nexport const A = {value};\n")
    };
    let second = |value: &str| {
        format!("import {{ A }} from \"./first.constant\";\nexport const B = {value};\n")
    };
    let cases = [
        ("A", "B", "A"),
        (
            "A.NAME",
            "Object.freeze({ NAME: B.NAME })",
            "Object.freeze({ NAME: A.NAME })",
        ),
        ("A", "{ part: B }", "[A]"),
        // The properties to read grow on each round, so that no value is met twice.
        ("A.NAME", "{ NAME: B.NAME.PART }", "{ NAME: A.NAME }"),
    ];

    for (value, a, b) in cases {
        assert_eq!(
            followed("A", value, &first(a), &second(b)),
            [dynamic(SERVICE, 4, "property")],
            "{value}: {a}, {b}"
        );
    }
}

/// Constants `C0` to `C<length>`, each but the first made of the one before by `link`.
fn chain(length: usize, link: &dyn Fn(usize) -> String) -> String {
    let links: Vec<String> = (1..=length)
        .map(|index| format!("export const C{index} = {};\n", link(index - 1)))
        .collect();

    format!("export const C0 = {{ V: \"shelf\" }};\n{}", links.concat())
}

#[test]
fn a_chain_of_constants_is_followed_to_a_bound() {
    let renamed = |previous: usize| format!("C{previous}");
    let wrapped = |previous: usize| format!("{{ V: C{previous}.V }}");
    // Each constant reads the one before twice: reading all of it again would never end.
    let doubled = |previous: usize| format!("{{ V: [C{previous}.V, C{previous}.V] }}");

    for link in [&renamed as &dyn Fn(usize) -> String, &wrapped, &doubled] {
        assert_eq!(followed("C20", "C20.V", &chain(20, link), ""), []);
        assert_eq!(
            followed("C3000", "C3000.V", &chain(3000, link), ""),
            [dynamic(SERVICE, 4, "property")]
        );
    }
}

#[test]
fn a_value_is_judged_alike_whatever_was_asked_before() {
    let wrapped = |previous: usize| format!("{{ V: C{previous}.V }}");
    let constants = chain(100, &wrapped);
    let service = |name: &str| {
        format!(
            "import {{ BadRequestException }} from \"@nestjs/common\";\n\
             import {{ ErrorString }} from \"@elsikora/nestjs-crud-automator\";\n\
             import {{ {name} }} from \"./chain.constant\";\n\
             throw new BadRequestException(ErrorString({{ property: {name}.V }}));\n"
        )
    };
    let (deep, near) = (service("C100"), service("C50"));
    let (first, last) = (
        "src/modules/book/a.service.ts",
        "src/modules/book/z.service.ts",
    );

    // The way from the deep end passes the nearer constant and stops before the chain's start.
    assert_eq!(
        check(
            RULE,
            STATIC_ARGUMENTS,
            &[
                (first, &deep),
                (last, &near),
                ("src/modules/book/chain.constant.ts", &constants),
            ]
        ),
        [dynamic(first, 4, "property")]
    );
}

#[test]
fn a_constant_that_shares_its_name_with_a_type_is_followed() {
    let value = "export const Field = { NAME: \"name\" } as const;\n";
    let types = [
        "export type Field = (typeof Field)[keyof typeof Field];\n",
        "export interface Field { NAME: string }\n",
        "export namespace Field { export type Key = string; }\n",
    ];

    for declared in types {
        for constants in [
            format!("{value}{declared}"),
            format!("{declared}{value}"),
        ] {
            assert_eq!(
                followed("Field", "Field.NAME", &constants, ""),
                [],
                "{constants}"
            );
        }
    }

    let variable = "export let Field = { NAME: \"name\" };\nexport type Field = string;\n";
    assert_eq!(
        followed("Field", "Field.NAME", variable, ""),
        [dynamic(SERVICE, 4, "property")]
    );
}

#[test]
fn a_name_that_the_package_exports_file_leaves_out_is_not_static() {
    let text = thrower("{ entity: Book, type: EErrorStringAction.NOT_FOUND }");
    let mut files: Vec<(&str, &str)> = SHELVES.to_vec();
    files.push((SERVICE, &text));
    let options = r#"{ "package-exports-file": "tools/packages.rs", "message-factory": { "static-arguments": true } }"#;
    let listed = TABLE.replace(
        "[&str; 1] = [\"ErrorString\"]",
        "[&str; 2] = [\"ErrorString\", \"EErrorStringAction\"]",
    );

    for (table, expected) in [
        (TABLE, vec![dynamic(SERVICE, THROWN, "type")]),
        (listed.as_str(), Vec::new()),
    ] {
        let mut files = files.clone();
        files.push(("tools/packages.rs", table));

        assert_eq!(check(RULE, options, &files), expected, "{table}");
    }
}

#[test]
fn local_bindings_are_not_taken_for_what_they_are_named_like() {
    let text = "import { BadRequestException } from \"@nestjs/common\";\n\
                import { ErrorString } from \"@elsikora/nestjs-crud-automator\";\n\
                import { EBook } from \"./shared\";\n\
                export class BookService {\n\
                 named(EBook: Kinds, { field }: Query): void {\n\
                  check();\n\
                  throw new BadRequestException(ErrorString({ type: EBook.LOST, property: field }));\n\
                 }\n\
                 frozen(): void {\n\
                  const Object = { freeze: read };\n\
                  check();\n\
                  throw new BadRequestException(ErrorString({ entity: Object.freeze({ name: \"BOOK\" }), type: EBook.LOST }));\n\
                 }\n\
                 each(list: Array<string>): void {\n\
                  for (const item of list) { throw new BadRequestException(ErrorString({ property: item })); }\n\
                  try { check(); } catch (error) { throw new BadRequestException(ErrorString({ property: error.name })); }\n\
                 }\n\
                }\n";
    let mut files: Vec<(&str, &str)> = SHELVES.to_vec();
    files.push((SERVICE, text));

    assert_eq!(
        check(RULE, STATIC_ARGUMENTS, &files),
        [
            dynamic(SERVICE, 7, "type, property"),
            dynamic(SERVICE, 12, "entity"),
            dynamic(SERVICE, 15, "property"),
            dynamic(SERVICE, 16, "property"),
        ]
    );
}

#[test]
fn renamed_default_and_namespace_exports_are_followed() {
    let text = "import { BadRequestException } from \"@nestjs/common\";\n\
                import { ErrorString } from \"@elsikora/nestjs-crud-automator\";\n\
                import ELost from \"./lost.enum\";\n\
                import { shelves } from \"./shelves\";\n\
                throw new BadRequestException(ErrorString({ type: ELost.A, kind: shelves.EBook.LOST, name: shelves.PLAIN.FIELD }));\n\
                throw new BadRequestException(ErrorString({ type: ELost, name: shelves.MADE.FIELD }));\n";
    let mut files: Vec<(&str, &str)> = SHELVES.to_vec();
    files.extend([
        (SERVICE, text),
        (
            "src/modules/book/lost.enum.ts",
            "enum ELocal { A = \"A\" }\nexport { ELocal as default };\n",
        ),
        (
            "src/modules/book/shelves.ts",
            "export * as shelves from \"./shared\";\n",
        ),
    ]);

    assert_eq!(
        check(RULE, STATIC_ARGUMENTS, &files),
        [dynamic(SERVICE, 6, "type, name")]
    );
}
