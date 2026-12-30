//! The loads of one file: the forms that are easy to miss beside the plain ones.

use gate_typescript::loads::{Form, Load, Names, file_loads, static_loads};
use gate_typescript::{Allocator, parse_source};

const SOURCE: &str = r#"export import shared = require("./shared");
import plain = require("./plain");
export import type Typed = require("./typed");
export import member = shared.member;
const { default: rows } = await import("./rows.json", { with: { type: "json" } });
const table = await import("./table.json", { with: { type: "json" } });
const { late } = await import.defer("./late");
const { imports } = await import.source("./module.wasm");
const { known } = await import("./known");
"#;

/// A load as the tests compare it: specifier, form, names, whether it takes types only, line.
type Row<'l> = (&'l str, Form, Option<Vec<&'l str>>, bool, usize);

fn rows(loads: &[Load]) -> Vec<Row<'_>> {
    loads
        .iter()
        .map(|load| {
            let names = match &load.names {
                Names::Listed(names) => Some(names.iter().map(String::as_str).collect()),
                Names::All => None,
            };
            (
                load.specifier.as_str(),
                load.form,
                names,
                load.type_only,
                load.line,
            )
        })
        .collect()
}

#[test]
fn an_exported_import_equals_and_a_late_import_with_options_or_a_phase_are_loads() {
    let allocator = Allocator::default();
    let file = parse_source(&allocator, "src/use.ts", SOURCE).expect("a TypeScript file");
    assert!(!file.fatal());

    let declared = [
        ("./shared", Form::ImportEquals, None, false, 1),
        ("./plain", Form::ImportEquals, None, false, 2),
        ("./typed", Form::ImportEquals, None, true, 3),
    ];
    let late = [
        (
            "./rows.json",
            Form::Dynamic,
            Some(vec!["default"]),
            false,
            5,
        ),
        ("./table.json", Form::Dynamic, None, false, 6),
        ("./late", Form::Dynamic, Some(vec!["late"]), false, 7),
        // The names of a module's source are not its exports.
        ("./module.wasm", Form::Dynamic, None, false, 8),
        ("./known", Form::Dynamic, Some(vec!["known"]), false, 9),
    ];

    assert_eq!(rows(&static_loads(&file)), declared);
    assert_eq!(
        rows(&file_loads(&file, &[])),
        declared.into_iter().chain(late).collect::<Vec<_>>()
    );
}
