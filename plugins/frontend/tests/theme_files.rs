//! The option `theme-files` of `frontend/style-files` against synthetic trees: the one finding it
//! takes away, the ones it leaves, a glob that permits nothing, and the errors of the option.

mod support;

use support::{Row, check, check_with, row, run_configured, run_on_change, run_raw};

const NEXT: &str = "nextjs";
const VITE: &str = "react-vite";
const START: &str = "tanstack-start";
const LIBRARY: &str = "react-library";

/// The option as an app with one folder per brand writes it.
const THEMES: &str = r#"{ "theme-files": ["src/shared/themes/*/theme.css"] }"#;

const GLOBALS: (&str, &str) = (
    "src/app/styles/globals.css",
    "@import \"../../shared/themes/acme/theme.css\";\n",
);
const ACME: (&str, &str) = ("src/shared/themes/acme/theme.css", "");
const SAMPLE: (&str, &str) = ("src/shared/themes/sample/theme.css", "");

/// The message of an unused glob in an app.
fn unused(glob: &str) -> String {
    format!("theme-files names {glob}, which matches no global stylesheet outside src/app/styles/")
}

/// The aspect, path, target and message of each finding.
fn told(pack: &str, options: &str, files: &[(&str, &str)]) -> Vec<[String; 4]> {
    run_raw(
        "style-files",
        options,
        &format!(r#"{{ "pack": "{pack}" }}"#),
        files,
    )
    .expect("the rule runs")
    .into_iter()
    .map(|finding| {
        let path = match &finding.location {
            Some(gate_sdk::Location::File(file)) => file.path.clone(),
            _ => String::new(),
        };
        [
            finding.aspect,
            path,
            finding.target.unwrap_or_default(),
            finding.message,
        ]
    })
    .collect()
}

#[test]
fn a_theme_file_may_stand_beside_its_brand_and_nothing_else_may() {
    let themes = [GLOBALS, ACME, SAMPLE];
    let beside = [
        GLOBALS,
        ACME,
        SAMPLE,
        ("src/shared/themes/acme/extra.css", ""),
        ("src/shared/themes/acme/theme.module.css", ""),
        // `*` does not cross a slash.
        ("src/shared/themes/acme/dark/theme.css", ""),
        ("src/shared/ui/button/button.css", ""),
    ];
    for pack in [VITE, START, NEXT] {
        assert_eq!(
            check_with("style-files", pack, THEMES, &themes),
            vec![],
            "{pack}"
        );
        assert_eq!(
            check_with("style-files", pack, THEMES, &beside),
            vec![
                row("global", "src/shared/themes/acme/dark/theme.css", None),
                row("global", "src/shared/themes/acme/extra.css", None),
                row("global", "src/shared/ui/button/button.css", None),
                row("orphan", "src/shared/themes/acme/theme.module.css", None),
            ],
            "{pack}"
        );
        // Without the option each theme is a global stylesheet out of its place, as before.
        for options in ["{}", r#"{ "theme-files": [] }"#] {
            assert_eq!(
                check_with("style-files", pack, options, &themes),
                vec![row("global", ACME.0, None), row("global", SAMPLE.0, None),],
                "{pack}"
            );
        }
    }
}

#[test]
fn a_theme_file_is_imported_from_the_app_layer_alone() {
    let card = "import \"@/shared/themes/acme/theme.css\";\nimport \"../../themes/sample/theme.css\";\nimport acme from \"@/shared/themes/acme/theme.css?url\";\nexport function Card() { return null; }\n";
    let files = [GLOBALS, ACME, SAMPLE, ("src/shared/ui/card/card.tsx", card)];
    for pack in [VITE, START, NEXT] {
        assert_eq!(
            check_with("style-files", pack, THEMES, &files),
            vec![
                row("import", "src/shared/ui/card/card.tsx", Some(1)),
                row("import", "src/shared/ui/card/card.tsx", Some(2)),
                row("import", "src/shared/ui/card/card.tsx", Some(3)),
            ],
            "{pack}"
        );
    }
}

#[test]
fn a_theme_never_takes_the_part_of_the_one_global_stylesheet() {
    let globals = "import \"@/app/styles/globals.css\";\n";
    let acme = "import \"@/shared/themes/acme/theme.css\";\n";
    let sample = "import \"@/shared/themes/sample/theme.css\";\n";
    let theme = |name: &str, first: &str| {
        format!(
            "src/app/providers/theme.tsx imports @/shared/themes/{name}/theme.css, a second global stylesheet beside {first}"
        )
    };
    let second = |code: &str, options: &str| -> Vec<String> {
        let files = [GLOBALS, ACME, SAMPLE, ("src/app/providers/theme.tsx", code)];
        told(VITE, options, &files)
            .into_iter()
            .filter(|[_, path, ..]| path == "src/app/providers/theme.tsx")
            .map(|[_, _, _, message]| message)
            .collect()
    };

    for code in [format!("{globals}{acme}"), format!("{acme}{globals}")] {
        assert_eq!(second(&code, THEMES), [theme("acme", GLOBALS.0)], "{code}");
    }
    // Only themes: the first one is the one.
    let themes = format!("{acme}{sample}");
    assert_eq!(second(&themes, THEMES), [theme("sample", ACME.0)]);
    assert_eq!(second(acme, THEMES), Vec::<String>::new());
    // A wide glob makes no theme of the stylesheet in the global styles' own folder.
    let wide = r#"{ "theme-files": ["src/**/*.css"] }"#;
    assert_eq!(
        second(&format!("{acme}{globals}"), wide),
        [theme("acme", GLOBALS.0)]
    );
    // A theme outside what the rule judges by its place is no theme: `unused-theme` says that the
    // glob permits nothing, and the glob moves no other finding.
    let outside = [
        GLOBALS,
        ("public/brand.css", ""),
        (
            "src/app/providers/theme.tsx",
            "import \"../../../public/brand.css\";\nimport \"@/app/styles/globals.css\";\n",
        ),
    ];
    let public = r#"{ "theme-files": ["public/brand.css"] }"#;
    let moved = row("global", "src/app/providers/theme.tsx", Some(2));
    assert_eq!(
        check("style-files", VITE, &outside),
        std::slice::from_ref(&moved)
    );
    assert_eq!(
        check_with("style-files", VITE, public, &outside),
        vec![moved, row("unused-theme", "", None)]
    );
    // Without the option the first import in path order is the one, as before.
    assert_eq!(
        second(&format!("{acme}{globals}"), "{}"),
        [format!(
            "src/app/providers/theme.tsx imports @/app/styles/globals.css, a second global stylesheet beside {}",
            ACME.0
        )]
    );
}

#[test]
fn a_theme_gives_way_across_files_and_as_an_address() {
    // The rule reads `providers/` before `routes/`.
    let globals = "import globals from \"@/app/styles/globals.css?url\";\n";
    let acme = "import acme from \"@/shared/themes/acme/theme.css?url\";\n";
    for (first, second, line) in [(acme, globals, 0), (globals, acme, 1)] {
        let importers = ["src/app/providers/theme.tsx", "src/app/routes/__root.tsx"];
        let files = [GLOBALS, ACME, (importers[0], first), (importers[1], second)];
        for pack in [VITE, START] {
            assert_eq!(
                check_with("style-files", pack, THEMES, &files),
                vec![row("global", importers[line], Some(1))],
                "{pack} {first}"
            );
        }
    }
}

#[test]
fn a_library_keeps_a_theme_outside_its_ui_segment() {
    let options = r#"{ "theme-files": ["src/config/themes/*/theme.css"] }"#;
    let files = [
        ("src/ui/globals.css", ""),
        ("src/config/themes/acme/theme.css", ""),
        ("src/config/themes/acme/extra.css", ""),
        ("src/index.ts", "import \"./ui/globals.css\";\n"),
    ];
    assert_eq!(
        check_with("style-files", LIBRARY, options, &files),
        vec![row("global", "src/config/themes/acme/extra.css", None)]
    );
}

#[test]
fn an_unused_glob_is_reported_where_the_options_are_written() {
    let at = |options_file: Option<&str>, config_file: &str| {
        let mut findings = run_configured(
            "style-files",
            THEMES,
            r#"{ "pack": "react-vite" }"#,
            &[],
            None,
            (options_file, config_file),
        )
        .expect("the rule runs");
        assert_eq!(findings.len(), 1, "{findings:?}");
        let finding = findings.remove(0);
        // The place moves neither the target nor the key, so an exception or a baseline entry stays.
        let glob = Some("src/shared/themes/*/theme.css");
        assert_eq!(finding.target.as_deref(), glob);
        assert_eq!(finding.key.as_deref(), glob);
        finding.location
    };
    assert_eq!(
        at(Some("rules/styles.json"), "gate.toml"),
        Some(gate_sdk::Location::file("rules/styles.json"))
    );
    assert_eq!(
        at(None, "gate.toml"),
        Some(gate_sdk::Location::file("gate.toml"))
    );
    assert_eq!(at(None, ""), None);
}

#[test]
fn a_glob_that_permits_nothing_is_reported() {
    let files = [
        GLOBALS,
        ACME,
        ("src/shared/ui/card/card.tsx", "export const Card = 1;\n"),
        ("src/shared/ui/card/card.module.css", ""),
        ("public/theme.css", ""),
    ];
    for glob in [
        // A folder that has moved.
        "src/themes/*/theme.css",
        // What needs no permission, or is none of the rule's files.
        "src/shared/ui/*/*.module.css",
        "src/app/styles/*.css",
        "public/*.css",
        "./src/shared/themes/*/theme.css",
    ] {
        let options =
            format!(r#"{{ "theme-files": ["src/shared/themes/*/theme.css", "{glob}"] }}"#);
        assert_eq!(
            told(VITE, &options, &files),
            [[
                "unused-theme".to_owned(),
                String::new(),
                glob.to_owned(),
                unused(glob),
            ]]
        );
    }

    let gone =
        run_raw("style-files", THEMES, r#"{ "pack": "react-vite" }"#, &[]).expect("the rule runs");
    assert_eq!(
        gone[0].help.as_deref(),
        Some(
            "correct the glob to where the theme files are, relative to the project root, or remove it"
        )
    );
    // A library's global styles have another folder, and Next.js reads stylesheets of `app/` too.
    let library = [("src/ui/theme.css", "")];
    assert_eq!(
        told(LIBRARY, r#"{ "theme-files": ["src/ui/*.css"] }"#, &library)[0][3],
        "theme-files names src/ui/*.css, which matches no global stylesheet outside src/ui/"
    );
    let route = [("app/acme/theme.css", "")];
    let options = r#"{ "theme-files": ["app/*/theme.css"] }"#;
    assert_eq!(
        check_with("style-files", NEXT, options, &route),
        Vec::<Row>::new()
    );
    assert_eq!(
        check_with("style-files", VITE, options, &route),
        vec![row("unused-theme", "", None)]
    );
}

#[test]
fn a_run_on_a_change_judges_a_glob_by_the_whole_tree() {
    let files = [GLOBALS, ACME, ("README.md", "")];
    for changed in [&["README.md"][..], &[]] {
        assert_eq!(
            run_on_change(
                "style-files",
                THEMES,
                r#"{ "pack": "react-vite" }"#,
                &files,
                Some(changed),
            )
            .expect("the rule runs"),
            vec![]
        );
    }
    assert_eq!(check("style-files", VITE, &files).len(), 1);
}

#[test]
fn the_globs_are_checked() {
    let form =
        "write a glob relative to the project root, such as \"src/shared/themes/*/theme.css\"";
    for (globs, message) in [
        (
            r#"[" "]"#,
            format!("theme-files holds an empty glob; {form}, or remove it"),
        ),
        (
            r#"["a/*.css", "a/*.css"]"#,
            "theme-files holds the glob \"a/*.css\" twice; list it once".to_owned(),
        ),
        (
            r#"["a/[.css"]"#,
            "theme-files glob \"a/[.css\" is not valid: ".to_owned(),
        ),
    ] {
        let error = run_raw(
            "style-files",
            &format!(r#"{{ "theme-files": {globs} }}"#),
            r#"{ "pack": "react-vite" }"#,
            &[],
        )
        .expect_err("the glob is refused");
        assert!(error.is_config(), "{}", error.message());
        assert!(error.message().contains(&message), "{}", error.message());
    }
}
