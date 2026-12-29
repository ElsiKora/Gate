//! `nestjs/advisory-lock-registry` against synthetic manifests: both files byte for byte as Prettier
//! 3.8.3 and 3.10.2 format them (`tests/advisory_lock_registry`, named by manifest, print width and
//! tab width), what each fault of a manifest gives, and option errors.

mod support;

use gate_sdk::{GenerateOutput, Location};
use support::Fixture;

const MANIFEST: &str = "src/common/advisory-lock/registry.manifest.json";
const ENUM: &str = "src/common/advisory-lock/enum/family.enum.ts";
const REGISTRY: &str = "src/common/advisory-lock/generated/registry.constant.ts";

/// The manifest `$name` and the two files Prettier formats at `$form`, `<width>-<tab>`.
macro_rules! expected {
    ($name:literal, $form:literal) => {
        (
            include_str!(concat!("advisory_lock_registry/", $name, ".manifest.json")),
            include_str!(concat!(
                "advisory_lock_registry/",
                $name,
                "-",
                $form,
                ".family-enum.ts"
            )),
            include_str!(concat!(
                "advisory_lock_registry/",
                $name,
                "-",
                $form,
                ".registry.ts"
            )),
        )
    };
}

fn generate(
    options: &str,
    plugin_options: &str,
    files: &[(&str, &str)],
) -> gate_sdk::Result<GenerateOutput> {
    gate_sdk::generate(
        &nestjs::PLUGIN,
        &Fixture::new(files),
        "advisory-lock-registry",
        "",
        options,
        plugin_options,
    )
}

/// The written files as text.
fn written(output: &GenerateOutput) -> Vec<(&str, &str)> {
    output
        .files
        .iter()
        .map(|file| {
            assert!(!file.seed, "{} is written on every sync", file.path);
            (
                file.path.as_str(),
                std::str::from_utf8(&file.contents).expect("UTF-8"),
            )
        })
        .collect()
}

/// The findings as `(path, message)`.
fn problems(output: &GenerateOutput) -> Vec<(&str, &str)> {
    output
        .findings
        .iter()
        .map(|finding| {
            let Some(Location::File(location)) = &finding.location else {
                panic!("the finding names the manifest: {:?}", finding.location);
            };
            (location.path.as_str(), finding.message.as_str())
        })
        .collect()
}

/// The registry written from `manifest` with `options`; the run reports nothing.
fn registry(options: &str, manifest: &str) -> String {
    let output = generate(options, "", &[(MANIFEST, manifest)]).expect("runs");
    assert_eq!(problems(&output), []);
    let files = written(&output);
    assert_eq!(files[1].0, REGISTRY);
    files[1].1.to_owned()
}

/// Asserts that `manifest` gives one finding with `reason` and neither file.
fn refused(manifest: &str, reason: &str) {
    let output = generate("{}", "", &[(MANIFEST, manifest)]).expect("runs");
    assert_eq!(written(&output), [], "{reason}");
    assert_eq!(
        problems(&output),
        [(
            MANIFEST,
            format!("The advisory-lock registry cannot be written from {MANIFEST}: {reason}")
                .as_str()
        )]
    );
}

const FULL: &str = include_str!("advisory_lock_registry/full.manifest.json");
const SMALL: &str = include_str!("advisory_lock_registry/small.manifest.json");

/// `SMALL` with `from`, which it holds once, replaced by `to`.
fn small(from: &str, to: &str) -> String {
    assert_eq!(SMALL.matches(from).count(), 1, "{from}");
    SMALL.replace(from, to)
}

#[test]
fn both_files_are_what_prettier_writes_at_each_setting() {
    for (options, (manifest, family_enum, registry)) in [
        (
            r#"{"print-width": 100, "tab-width": 1}"#,
            expected!("full", "100-1"),
        ),
        ("{}", expected!("full", "80-2")),
        (
            r#"{"print-width": 120, "tab-width": 4}"#,
            expected!("full", "120-4"),
        ),
        (
            r#"{"print-width": 100, "tab-width": 1}"#,
            expected!("small", "100-1"),
        ),
        ("{}", expected!("small", "80-2")),
        (
            r#"{"print-width": 120, "tab-width": 4}"#,
            expected!("small", "120-4"),
        ),
        ("{}", expected!("empty", "80-2")),
    ] {
        let output = generate(options, "", &[(MANIFEST, manifest)]).expect("runs");
        let files = written(&output);
        assert_eq!(problems(&output), []);
        assert_eq!(files.len(), 2);
        assert_eq!((files[0].0, files[1].0), (ENUM, REGISTRY));
        // The texts alone, so a difference is readable.
        assert!(
            files[0].1 == family_enum,
            "{options}\n{}\nis not\n{family_enum}",
            files[0].1
        );
        assert!(
            files[1].1 == registry,
            "{options}\n{}\nis not\n{registry}",
            files[1].1
        );
    }
}

#[test]
fn names_sort_with_the_underscore_first_then_digits_then_letters() {
    let text = registry("{}", FULL);
    let places: Vec<usize> = ["CART", "CART_LINE", "CART1", "CARTS"]
        .iter()
        .map(|name| {
            text.find(&format!("const {name}_DEFINITION"))
                .expect("defined")
        })
        .collect();
    assert!(places.is_sorted(), "{places:?}");
}

#[test]
fn a_fault_between_entries_is_the_rules_and_the_files_say_what_the_manifest_says() {
    // An unknown predecessor and operation, and a rank a production family may not have.
    let manifest = small(r#""predecessors": []"#, r#""predecessors": ["GONE"]"#)
        .replace("TRANSACTION_LOCK_EXCLUSIVE", "UNKNOWN_LOCK")
        .replace(r#""rank": 1"#, r#""rank": -20000.0"#);
    let text = registry("{}", &manifest);
    for line in [
        "  predecessorFamilies: Object.freeze([EDatabaseAdvisoryLockFamily.GONE]),\n",
        "      allowedOperations: Object.freeze([\n        EDatabaseAdvisoryLockOperation.UNKNOWN_LOCK,\n      ]),\n",
        "  rank: -20_000,\n",
    ] {
        assert!(text.contains(line), "{line}in\n{text}");
    }

    // A dynamic family with a resource has no static key, and a static one without has none to name.
    let dynamic = registry("{}", &small("STATIC", "DYNAMIC"));
    assert!(dynamic.contains("SWEEP: Object.freeze({"));
    assert!(!dynamic.contains("CART_STATIC_KEYS"));
    let resources = SMALL.find(r#""resources": ["#).expect("resources");
    let bare = format!("{}\"resources\": [] }} ] }}", &SMALL[..resources]);
    assert!(
        registry(r#"{"print-width": 120}"#, &bare).contains(
            "const CART_STATIC_KEYS: Readonly<Record<never, Readonly<IDatabaseAdvisoryLockKey>>> = Object.freeze({});\n"
        )
    );
}

#[test]
fn a_manifest_the_files_cannot_print_is_one_finding_and_writes_neither_file() {
    for (manifest, reason) in [
        (
            "{".to_owned(),
            "it is not JSON: EOF while parsing an object at line 1 column 1",
        ),
        ("[]".to_owned(), "the manifest has no `families`"),
        (
            small(r#""families": ["#, r#""families": {}, "other": ["#),
            "families is not a list",
        ),
        (
            small(r#""schemaVersion": 1"#, r#""schemaVersion": "1""#),
            "schemaVersion is not an integer JavaScript holds exactly",
        ),
        (
            small(r#""shop""#, r#""the \"shop\"""#),
            "resourceDomain is not text of printable ASCII characters without a double quote or a backslash",
        ),
        (
            small(r#""CART""#, r#""cart""#),
            "families[0].name is not an upper-case name",
        ),
        (
            small(r#""familyId": 7"#, r#""familyId": 2147483648"#),
            "families[0].familyId is not a signed int32",
        ),
        (
            small(r#""PRODUCTION""#, r#""STAGING""#),
            "families[0].scope is not `PRODUCTION` or `NON_PRODUCTION`",
        ),
        (
            small(r#""STATIC""#, r#""FIXED""#),
            "families[0].resourceKind is not `DYNAMIC` or `STATIC`",
        ),
        (small(r#""rank": 1,"#, ""), "families[0] has no `rank`"),
        (
            small(r#""rank": 1"#, r#""rank": 1.5"#),
            "families[0].rank is not an integer JavaScript holds exactly",
        ),
        (
            small(r#""rank": 1"#, r#""rank": 9007199254740992"#),
            "families[0].rank is not an integer JavaScript holds exactly",
        ),
        (
            small(r#""predecessors": []"#, r#""predecessors": ["A.B"]"#),
            "families[0].predecessors[0] is not an upper-case name",
        ),
        (
            small(r#""SWEEP""#, "7"),
            "families[0].resources[0].name is not an upper-case name",
        ),
        (
            small(r#""resourceId": 70"#, r#""resourceId": null"#),
            "families[0].resources[0].resourceId is not a signed int32",
        ),
        (
            small("TRANSACTION_LOCK_EXCLUSIVE", "A] /* "),
            "families[0].resources[0].allowedOperations[0] is not a name of ASCII letters, digits and `_`",
        ),
    ] {
        refused(&manifest, reason);
    }

    // The last family alone is at fault: the enum, which prints every earlier one, is not written.
    let last = FULL.rfind(r#""rank": 4"#).expect("the last rank");
    let mut late = FULL.to_owned();
    late.replace_range(last..last + 9, r#""rank": "4""#);
    refused(
        &late,
        "families[7].rank is not an integer JavaScript holds exactly",
    );

    let untracked = generate("{}", "", &[]).expect("runs");
    assert_eq!(written(&untracked), []);
    assert_eq!(
        problems(&untracked),
        [(
            MANIFEST,
            "The advisory-lock registry cannot be written from src/common/advisory-lock/registry.manifest.json: it is not tracked; track it, or set `manifest-path` to the manifest"
        )]
    );
}

#[test]
fn the_folder_follows_the_source_root_and_the_options() {
    for (options, plugin_options, manifest, folder) in [
        (
            "{}",
            r#"{"layout": {"source-root": "apps/api"}}"#,
            "apps/api/common/advisory-lock/registry.manifest.json",
            "apps/api/common/advisory-lock/",
        ),
        (
            r#"{"folder": "src/lock"}"#,
            "",
            "src/lock/registry.manifest.json",
            "src/lock/",
        ),
        (r#"{"folder": ""}"#, "", "registry.manifest.json", ""),
        (
            r#"{"folder": "src/lock", "manifest-path": "locks.json"}"#,
            "",
            "locks.json",
            "src/lock/",
        ),
    ] {
        let output = generate(options, plugin_options, &[(manifest, SMALL)]).expect("runs");
        let paths: Vec<&str> = written(&output).iter().map(|(path, _)| *path).collect();
        assert_eq!(
            paths,
            [
                format!("{folder}enum/family.enum.ts"),
                format!("{folder}generated/registry.constant.ts")
            ]
        );
    }
}

#[test]
fn the_lint_rules_are_the_projects_and_empty_ones_write_no_directive() {
    let named = registry(
        r#"{"magic-numbers-rule": "no-magic-numbers", "typedef-rule": "typedef"}"#,
        SMALL,
    );
    assert_eq!(named.matches("-next-line no-magic-numbers -- ").count(), 2);
    assert_eq!(named.matches("-next-line typedef -- ").count(), 1);

    let none = registry(r#"{"magic-numbers-rule": "", "typedef-rule": ""}"#, SMALL);
    let expected: String = include_str!("advisory_lock_registry/small-80-2.registry.ts")
        .split_inclusive('\n')
        .filter(|line| !line.contains("eslint-disable"))
        .collect();
    assert_eq!(none, expected);
}

#[test]
fn an_option_in_another_form_is_an_error() {
    for (options, message) in [
        (
            r#"{"folder": "./src/lock"}"#,
            "option `folder` is \"./src/lock\", which is not a normalized path relative to the project root; write \"src/lock\"",
        ),
        (
            r#"{"manifest-path": "../locks.json"}"#,
            "option `manifest-path` is \"../locks.json\", which leaves the project root; write a path relative to the project root",
        ),
        (
            r#"{"folder": "src", "manifest-path": "src/enum/family.enum.ts"}"#,
            "option `manifest-path` is \"src/enum/family.enum.ts\", a file the generator writes; name the manifest",
        ),
        (
            r#"{"typedef-rule": "a\nb"}"#,
            "option `typedef-rule` is \"a\\nb\", which is not the name of one lint rule; write the name without spaces, or \"\" for no directive",
        ),
        (
            r#"{"print-width": 79}"#,
            "option `print-width` is 79, which is not from 80 to 1000; write the project's Prettier `printWidth` within that range",
        ),
        (
            r#"{"print-width": 1001}"#,
            "option `print-width` is 1001, which is not from 80 to 1000; write the project's Prettier `printWidth` within that range",
        ),
        (
            r#"{"tab-width": 0}"#,
            "option `tab-width` is 0, which is not from 1 to 8; write the project's Prettier `tabWidth` within that range",
        ),
        (
            r#"{"tab-width": 9}"#,
            "option `tab-width` is 9, which is not from 1 to 8; write the project's Prettier `tabWidth` within that range",
        ),
        (
            r#"{"tab-width": 65536}"#,
            "option `tab-width` is 65536, which is not from 1 to 8; write the project's Prettier `tabWidth` within that range",
        ),
    ] {
        let error = generate(options, "", &[(MANIFEST, SMALL)]).expect_err("an option error");
        assert!(error.is_config());
        assert_eq!(
            error.message(),
            format!("generator advisory-lock-registry: {message}")
        );
    }
}

#[test]
fn the_limits_of_the_widths_are_allowed() {
    for options in [
        r#"{"print-width": 80, "tab-width": 1}"#,
        r#"{"print-width": 1000, "tab-width": 8}"#,
    ] {
        registry(options, SMALL);
    }
}

#[test]
fn an_unknown_option_is_an_error_that_lists_the_options() {
    let error = generate(r#"{"printWidth": 100}"#, "", &[(MANIFEST, SMALL)])
        .expect_err("an unknown option");
    assert!(error.is_config());
    assert!(
        error.message().starts_with(
            "the options of generator advisory-lock-registry do not match its options type: unknown field `printWidth`, expected one of `folder`, `manifest-path`, `print-width`, `tab-width`, `magic-numbers-rule`, `typedef-rule`"
        ),
        "{}",
        error.message()
    );
}
