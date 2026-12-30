//! The rules that hold an app to its own UI kit, run natively through the SDK against synthetic
//! trees: the option that names the kit, controls drawn by hand, the kit's packages, the look of a
//! part, and what a part may ask for.

mod support;

use gate_sdk::{Finding, Location};
use support::{Row, check, row, run_configured, run_raw};

const VITE: &str = "react-vite";
const START: &str = "tanstack-start";
const NEXT: &str = "nextjs";
const LIBRARY: &str = "react-library";

/// The kit of the fixtures: one part, with a story, and a folder that is no part.
const KIT: [(&str, &str); 4] = [
    (
        "src/shared/ui/button/button.tsx",
        "export function Button() {\n  return <button className=\"bg-card\" role=\"switch\" />;\n}\n",
    ),
    (
        "src/shared/ui/button/index.ts",
        "export { Button } from \"./button\";\n",
    ),
    (
        "src/shared/ui/button/button.stories.tsx",
        "export const Rest = {};\n",
    ),
    ("src/shared/ui/fonts/text.woff2", ""),
];

/// A screen of the fixtures.
const SCREEN: &str = "src/pages/home/ui/home-page.tsx";

/// The rules that need the kit.
const RULES: [&str; 4] = ["native-controls", "kit-packages", "kit-look", "kit-imports"];

/// Options the rule runs with: its required ones.
fn required(rule: &str) -> &'static str {
    if rule == "kit-packages" {
        r#"{ "packages": ["some-icons"] }"#
    } else {
        "{}"
    }
}

/// The findings of the rule over `files` and the kit, in the pack `pack`.
fn findings(name: &str, pack: &str, options: &str, files: &[(&str, &str)]) -> Vec<Finding> {
    let files: Vec<(&str, &str)> = KIT.iter().chain(files).copied().collect();
    let plugin = format!(r#"{{ "pack": "{pack}", "kit": "src/shared/ui" }}"#);
    run_raw(name, options, &plugin, &files).expect("the rule runs")
}

/// The targets of the rule's findings over a screen that holds `code`, after the file's path.
fn targets_with(name: &str, options: &str, code: &str) -> Vec<String> {
    [VITE, START]
        .map(|pack| {
            findings(name, pack, options, &[(SCREEN, code)])
                .into_iter()
                .filter_map(|finding| finding.target)
                .map(|target| {
                    target
                        .strip_prefix(&format!("{SCREEN}#"))
                        .unwrap_or(&target)
                        .to_owned()
                })
                .collect::<Vec<String>>()
        })
        .into_iter()
        .reduce(|vite, start| {
            assert_eq!(vite, start, "both packs report the same: {code}");
            vite
        })
        .expect("two packs")
}

/// [`targets_with`] and default options.
fn targets(name: &str, code: &str) -> Vec<String> {
    targets_with(name, "{}", code)
}

/// The findings as rows of aspect, path and line.
fn rows(found: &[Finding]) -> Vec<Row> {
    found
        .iter()
        .map(|finding| match &finding.location {
            Some(Location::File(file)) => {
                row(&finding.aspect, &file.path, file.span.map(|span| span.line))
            }
            _ => row(&finding.aspect, "", None),
        })
        .collect()
}

#[test]
fn a_rule_about_the_kit_without_a_kit_says_what_to_write() {
    let refused = |rule: &str, plugin: &str| {
        run_raw(rule, required(rule), plugin, &KIT)
            .expect_err("the rule does not run")
            .message()
            .to_owned()
    };
    for rule in RULES {
        let message = refused(rule, r#"{ "pack": "react-vite" }"#);
        assert!(
            message.contains("[plugins.frontend] options has no kit")
                && message.contains("kit = \"src/shared/ui\""),
            "{rule}: {message}"
        );
    }
    for wrong in [
        "",
        "src",
        "src/",
        "shared/ui",
        "/src/shared/ui",
        "src/shared/ui/",
        "src/../ui",
        "./src/shared/ui",
        "src/shared/*",
        "../ui",
    ] {
        let plugin = format!(r#"{{ "pack": "react-vite", "kit": "{wrong}" }}"#);
        let message = refused("kit-look", &plugin);
        assert!(
            message.contains("one folder below src/"),
            "{wrong}: {message}"
        );
    }
}

#[test]
fn a_kit_that_holds_nothing_is_one_finding_of_each_rule() {
    let screen = (SCREEN, "export const a = <button style={{}} />;\n");
    for (kit, files, message) in [
        (
            "src/shared/kit",
            KIT.as_slice(),
            "kit names src/shared/kit, which holds no file",
        ),
        (
            "src/shared/ui",
            &KIT[2..],
            "kit names src/shared/ui, which holds no part: a folder with a .tsx component",
        ),
    ] {
        let plugin = format!(r#"{{ "pack": "react-vite", "kit": "{kit}" }}"#);
        let files: Vec<(&str, &str)> = files.iter().chain([&screen]).copied().collect();
        for rule in RULES {
            let found = run_raw(rule, required(rule), &plugin, &files).expect("the rule runs");
            assert_eq!(rows(&found), [row("input", "", None)], "{rule}");
            assert_eq!(found[0].message, message, "{rule}");
            assert_eq!(found[0].target.as_deref(), Some(kit), "{rule}");

            // The finding is where the options came from.
            for (from, place) in [
                ((None, "gate.toml"), "gate.toml"),
                ((Some("kit.json"), "gate.toml"), "kit.json"),
            ] {
                let found = run_configured(rule, required(rule), &plugin, &files, None, from)
                    .expect("the rule runs");
                assert_eq!(rows(&found), [row("input", place, None)], "{rule}");
            }
        }
    }
}

#[test]
fn native_controls_reports_a_control_drawn_by_hand() {
    for control in [
        "button", "details", "dialog", "input", "label", "meter", "progress", "select", "style",
        "summary", "table", "textarea",
    ] {
        for code in [
            format!("export const a = <{control} />;\n"),
            format!("export const a = createElement(\"{control}\");\n"),
            format!("export const a = React.createElement(\"{control}\", {{}}, \"x\");\n"),
            format!("export const a = document.createElement(`{control}`);\n"),
            format!("export const a = <motion.{control} />;\n"),
        ] {
            assert_eq!(targets("native-controls", &code), [control], "{code}");
        }
    }
    let found = findings(
        "native-controls",
        VITE,
        "{}",
        &[(SCREEN, "\nexport const a = <button />;\n")],
    );
    assert_eq!(rows(&found), [row("element", SCREEN, Some(2))]);
    assert_eq!(
        found[0].message,
        format!("{SCREEN} draws a native button outside the kit src/shared/ui/")
    );
}

#[test]
fn native_controls_reports_a_control_s_role() {
    for (code, role) in [
        ("<div role=\"button\" />", "button"),
        ("<div role={\"tab\"} />", "tab"),
        ("<div role={open ? \"dialog\" : undefined} />", "dialog"),
        ("<div role={kind ?? `menu`} />", "menu"),
        ("<div role={open && \"listbox\"} />", "listbox"),
        ("<div role=\"none switch\" />", "switch"),
        ("<Card role=\"slider\" />", "slider"),
        ("createElement(\"div\", { role: \"button\" })", "button"),
    ] {
        assert_eq!(
            targets("native-controls", &format!("export const a = {code};\n")),
            [format!("role:{role}")],
            "{code}"
        );
    }
    // One fault of one element.
    assert_eq!(
        targets(
            "native-controls",
            "export const a = <input role=\"combobox\" />;\n"
        ),
        ["input"]
    );
}

#[test]
fn native_controls_lets_the_rest_pass() {
    for code in [
        "<Button />",
        "<div role=\"alert\" />",
        "<section role=\"tabpanel\" />",
        "<div role={role} />",
        "<div role={read(\"button\")} />",
        "<div role={kind === \"button\" ? \"alert\" : \"status\"} />",
        "createElement(\"a\")",
        "createElement(Button)",
        "create(\"button\")",
        "<Form.Button />",
    ] {
        assert_eq!(
            targets("native-controls", &format!("export const a = {code};\n")),
            Vec::<String>::new(),
            "{code}"
        );
    }
}

#[test]
fn native_controls_takes_the_roles_of_the_project() {
    let code = "export const a = [<div role=\"feed\" />, <div role=\"button\" />];\n";
    assert_eq!(
        targets_with("native-controls", r#"{ "roles": ["feed"] }"#, code),
        ["role:feed"]
    );
    assert!(
        run_raw(
            "native-controls",
            r#"{ "roles": ["feed", "feed"] }"#,
            r#"{ "pack": "react-vite", "kit": "src/shared/ui" }"#,
            &KIT,
        )
        .is_err()
    );
}

#[test]
fn outside_is_every_source_file_but_the_kit_and_the_generated_client() {
    let code = "export const a = <button />;\n";
    let files = [
        ("app/page.tsx", code),
        ("src/pages/home/ui/home-page.test.tsx", code),
        ("src/shared/api/generated/form.tsx", code),
        ("src/shared/lib/draw.tsx", code),
        ("src/widgets/bar/ui/bar.stories.tsx", code),
    ];
    let outside = [
        row("element", "src/pages/home/ui/home-page.test.tsx", Some(1)),
        row("element", "src/shared/lib/draw.tsx", Some(1)),
        row("element", "src/widgets/bar/ui/bar.stories.tsx", Some(1)),
    ];
    for pack in [VITE, START] {
        assert_eq!(
            rows(&findings("native-controls", pack, "{}", &files)),
            outside,
            "{pack}"
        );
    }
    // The route files of Next.js lie beside src/.
    let mut next = vec![row("element", "app/page.tsx", Some(1))];
    next.extend(outside);
    assert_eq!(rows(&findings("native-controls", NEXT, "{}", &files)), next);
}

#[test]
fn a_library_holds_its_own_kit() {
    let files = [
        ("src/ui/button/button.tsx", "export const a = <button />;\n"),
        ("src/lib/draw.tsx", "export const a = <button />;\n"),
    ];
    let plugin = r#"{ "pack": "react-library", "kit": "src/ui" }"#;
    let found = run_raw("native-controls", "{}", plugin, &files).expect("the rule runs");
    assert_eq!(rows(&found), [row("element", "src/lib/draw.tsx", Some(1))]);
}

const PACKAGES: &str = r#"{ "packages": ["some-icons", "@sample/*"], "importers": ["src/shared/lib/classes/**", "src/app/routes/__root.tsx"] }"#;

const MANIFEST: (&str, &str) = (
    "package.json",
    r#"{ "dependencies": { "@sample/parts": "1.0.0" } }"#,
);

#[test]
fn kit_packages_keeps_the_kit_s_packages_in_the_kit() {
    let files = [
        MANIFEST,
        (
            "src/shared/ui/button/icon.tsx",
            "import { Star } from \"some-icons\";\nexport const a = Star;\n",
        ),
        (
            "src/shared/lib/classes/classes.ts",
            "import { merge } from \"@sample/merge\";\nexport const a = merge;\n",
        ),
        (
            "src/app/routes/__root.tsx",
            "import { Provider } from \"@sample/parts/provider\";\nexport const a = Provider;\n",
        ),
        (
            SCREEN,
            "import { Star } from \"some-icons\";\nimport type { Icon } from \"some-icons/types\";\nexport { Dialog } from \"@sample/parts/dialog\";\nexport const late = () => import(\"@sample/table\");\nimport { More } from \"some-icons-extra\";\nimport { Button } from \"@/shared/ui/button\";\n",
        ),
    ];
    for pack in [VITE, START] {
        let found = findings("kit-packages", pack, PACKAGES, &files);
        assert_eq!(
            rows(&found),
            [1, 2, 3, 4].map(|line| row("import", SCREEN, Some(line))),
            "{pack}"
        );
        assert_eq!(found[3].target, Some(format!("{SCREEN}#@sample/table")));
        assert_eq!(
            found[0].message,
            format!("{SCREEN} imports some-icons, a package of the kit src/shared/ui/")
        );
    }
}

#[test]
fn kit_packages_reports_an_option_that_names_nothing() {
    let importer = ("src/shared/lib/classes/classes.ts", "export const a = 1;\n");
    let options = r#"{ "packages": ["some-icons"], "importers": ["src/shared/lib/classes/**", "src/shared/lib/*.ts", "src/shared/ui/**"] }"#;
    let found = findings("kit-packages", VITE, options, &[MANIFEST, importer]);
    let mut missing: Vec<(&str, Option<&str>)> = found
        .iter()
        .map(|finding| (finding.aspect.as_str(), finding.target.as_deref()))
        .collect();
    missing.sort_unstable();
    assert_eq!(
        missing,
        [
            ("input", Some("packages")),
            ("input", Some("src/shared/lib/*.ts")),
            ("input", Some("src/shared/ui/**")),
        ]
    );

    // One package that is not there yet is no finding, and neither is a project without a manifest.
    let options = r#"{ "packages": ["some-icons", "@sample/parts"] }"#;
    assert_eq!(findings("kit-packages", VITE, options, &[MANIFEST]), vec![]);
    let options = r#"{ "packages": ["some-icons"] }"#;
    assert_eq!(findings("kit-packages", VITE, options, &[]), vec![]);
}

#[test]
fn kit_packages_refuses_options_it_cannot_read() {
    let plugin = r#"{ "pack": "react-vite", "kit": "src/shared/ui" }"#;
    for options in [
        "{}",
        r#"{ "packages": [] }"#,
        r#"{ "packages": ["some-*"] }"#,
        r#"{ "packages": ["./icons"] }"#,
        r#"{ "packages": ["some-icons", "some-icons"] }"#,
        r#"{ "packages": ["some-icons"], "importers": ["src/{"] }"#,
        r#"{ "packages": ["some-icons"], "importers": [""] }"#,
        r#"{ "packages": ["some-icons"], "importer": [] }"#,
    ] {
        assert!(
            run_raw("kit-packages", options, plugin, &KIT).is_err(),
            "{options}"
        );
    }
}

/// A screen that imports the part `Button` in every way and gives it `attributes`.
fn placed(attributes: &str) -> String {
    format!(
        "import {{ Button }} from \"@/shared/ui/button\";\nexport const a = <Button {attributes} />;\n"
    )
}

#[test]
fn kit_look_reports_a_look_and_lets_a_place_pass() {
    for class in [
        "bg-card",
        "text-main",
        "border",
        "rounded-full",
        "shadow",
        "ring-2",
        "font-strong",
        "blur-sm",
        "hover:bg-card/50",
        "!mt-2",
        "mt-2!",
        "[color:inherit]",
    ] {
        assert_eq!(
            targets(
                "kit-look",
                &placed(&format!("className=\"mt-2 {class} w-full\""))
            ),
            [format!("Button:{class}")],
            "{class}"
        );
    }
    assert_eq!(
        targets(
            "kit-look",
            &placed(
                "className=\"mt-2 -ml-1 w-full max-w-[27px] flex text-center border-spacing-2\""
            )
        ),
        Vec::<String>::new()
    );
    let code = placed("className=\"mt-2\n    bg-card\n    !mt-2\"");
    let found = findings("kit-look", VITE, "{}", &[(SCREEN, code.as_str())]);
    assert_eq!(
        found
            .iter()
            .map(|finding| finding.message.as_str())
            .collect::<Vec<_>>(),
        [
            format!("{SCREEN} gives the part Button the class bg-card, a look (ground)"),
            format!("{SCREEN} gives the part Button the class !mt-2, which is forced"),
        ]
    );
    assert_eq!(
        rows(&found),
        [3, 4].map(|line| row("class", SCREEN, Some(line)))
    );
}

#[test]
fn kit_look_reads_the_classes_an_expression_puts_together() {
    for (value, classes) in [
        ("cn(\"mt-2\", \"opacity-50\")", vec!["opacity-50"]),
        (
            "cn(open && \"bg-card\", { \"font-strong\": open })",
            vec!["bg-card", "font-strong"],
        ),
        ("cn([\"mt-2\", [\"shadow\"]])", vec!["shadow"]),
        ("[\"mt-2\", \"italic\"].join(\" \")", vec!["italic"]),
        ("open ? \"bg-card\" : \"mt-2\"", vec!["bg-card"]),
        ("given ?? \"bg-card\"", vec!["bg-card"]),
        ("given || \"bg-card\"", vec!["bg-card"]),
        ("`mt-2 bg-${tone}`", vec!["bg-"]),
        ("`${open ? \"bg-card\" : \"\"} mt-2`", vec!["bg-card"]),
        ("`mt-2 ${open ? \"bg-card\" : \"\"}`", vec!["bg-card"]),
        ("\"mt-2 \" + \"bg-card\"", vec!["bg-card"]),
        (
            "(state) => cn(\"mt-2\", state.open && \"bg-card\")",
            vec!["bg-card"],
        ),
        (
            "(state) => { if (state.open) { return \"bg-card\"; } return \"mt-2\"; }",
            vec!["bg-card"],
        ),
        ("look(\"bg-card\")({ size })", vec!["bg-card"]),
        // What decides, what cuts and what is computed is no class.
        ("size === \"border\" ? \"mt-2\" : \"mt-4\"", vec![]),
        ("cn(size === \"border\" && \"mt-2\")", vec![]),
        ("`${side}border mt-2`", vec![]),
        ("`mt-${open ? \"border\" : \"2\"}`", vec![]),
        ("styles[\"border\"]", vec![]),
        ("variants({ variant: \"outline\" })", vec![]),
        ("given", vec![]),
    ] {
        let expected: Vec<String> = classes
            .iter()
            .map(|class| format!("Button:{class}"))
            .collect();
        assert_eq!(
            targets("kit-look", &placed(&format!("className={{{value}}}"))),
            expected,
            "{value}"
        );
    }
}

#[test]
fn kit_look_knows_a_part_by_its_import() {
    for (code, tag) in [
        (
            "import Button from \"@/shared/ui/button\";\nexport const a = <Button className=\"bg-card\" />;\n",
            "Button",
        ),
        (
            "import { Button as Main } from \"../../../shared/ui/button\";\nexport const a = <Main className=\"bg-card\" />;\n",
            "Main",
        ),
        (
            "import * as Kit from \"@/shared/ui/button\";\nexport const a = <Kit.Button className=\"bg-card\" />;\n",
            "Kit.Button",
        ),
        (
            "import { Button } from \"@/shared/ui/button\";\nconst Main = Button;\nexport const a = <Main className=\"bg-card\" />;\n",
            "Main",
        ),
        (
            "import { Button } from \"@/shared/ui/button\";\nconst { Label } = Button;\nexport const a = <Label className=\"bg-card\" />;\n",
            "Label",
        ),
        (
            "import { Button } from \"@/shared/ui/button\";\nexport const a = createElement(Button, { className: \"bg-card\" });\n",
            "Button",
        ),
        (
            "import { Button } from \"@/shared/ui/button\";\nexport const a = <Button labelClassName=\"bg-card\" />;\n",
            "Button",
        ),
    ] {
        assert_eq!(
            targets("kit-look", code),
            [format!("{tag}:bg-card")],
            "{code}"
        );
    }
    for code in [
        "import { Link } from \"some-router\";\nexport const a = <Link className=\"bg-card\" />;\n",
        "import { Bar } from \"@/widgets/bar\";\nexport const a = <Bar className=\"bg-card\" />;\n",
        "const Button = () => null;\nexport const a = <Button className=\"bg-card\" />;\n",
        "export const a = <p className=\"bg-card\" />;\n",
        "import { Button } from \"@/shared/ui/button\";\nexport const a = <Button title=\"bg-card\" />;\n",
    ] {
        assert_eq!(targets("kit-look", code), Vec::<String>::new(), "{code}");
    }
}

#[test]
fn kit_look_reports_style_on_every_element() {
    for (code, tag) in [
        ("<div style={{ margin: 0 }} />", "div"),
        ("<Bar style={given} />", "Bar"),
        ("createElement(\"div\", { style: { margin: 0 } })", "div"),
    ] {
        assert_eq!(
            targets("kit-look", &format!("export const a = {code};\n")),
            [format!("{tag}:style")],
            "{code}"
        );
    }
    // In the kit, a part draws itself as it likes.
    let part = (
        "src/shared/ui/field/field.tsx",
        "import { Button } from \"../button\";\nexport const a = <Button className=\"bg-card\" style={{}} />;\n",
    );
    assert_eq!(findings("kit-look", VITE, "{}", &[part]), vec![]);
}

#[test]
fn kit_look_takes_the_looks_of_the_project() {
    let code = placed("className=\"headline glow-red bg-card mt-2\"");
    assert_eq!(targets("kit-look", &code), ["Button:bg-card"]);
    let mut found = targets_with("kit-look", r#"{ "looks": ["headline", "glow-*"] }"#, &code);
    found.sort_unstable();
    assert_eq!(
        found,
        ["Button:bg-card", "Button:glow-red", "Button:headline"]
    );
}

#[test]
fn kit_imports_lets_a_part_ask_nobody() {
    const PART: &str = "src/shared/ui/field/field.tsx";
    let reported = |pack: &str, options: &str, path: &str, specifier: &str| {
        let code = format!("import {{ x }} from \"{specifier}\";\nexport const a = x;\n");
        let words = ("src/shared/i18n/index.ts", "export const x = 1;\n");
        let found = findings(
            "kit-imports",
            pack,
            options,
            &[(path, code.as_str()), words],
        );
        assert!(
            found
                .iter()
                .all(|finding| finding.target == Some(format!("{path}#{specifier}"))),
            "{specifier}"
        );
        !found.is_empty()
    };
    let asked = |pack: &str, specifier: &str| reported(pack, "{}", PART, specifier);

    for pack in [VITE, START, LIBRARY] {
        for specifier in ["@tanstack/react-query", "@tanstack/react-router", "i18next"] {
            assert!(asked(pack, specifier), "{pack} {specifier}");
        }
    }
    for pack in [VITE, START] {
        for specifier in [
            "react-i18next",
            "@tanstack/react-start/server",
            "@/shared/i18n",
            "../../i18n",
            "../../i18n/messages/en.json",
        ] {
            assert!(asked(pack, specifier), "{pack} {specifier}");
        }
        for specifier in ["react", "some-icons", "../button", "@/shared/lib/join"] {
            assert!(!asked(pack, specifier), "{pack} {specifier}");
        }
        // A screen asks whom it likes.
        assert!(!reported(pack, "{}", SCREEN, "react-i18next"));
    }
    for specifier in ["next/link", "next/navigation", "next-intl"] {
        assert!(asked(NEXT, specifier), "{specifier}");
    }
    assert!(!asked(NEXT, "next/image"));

    let further = r#"{ "packages": ["some-client"] }"#;
    assert!(!asked(VITE, "some-client"));
    assert!(reported(VITE, further, PART, "some-client/hooks"));
    assert!(reported(VITE, further, PART, "react-i18next"));
}

#[test]
fn kit_imports_counts_a_type_and_a_story_and_leaves_the_client_to_its_rule() {
    let files = [
        (
            "src/shared/api/index.ts",
            "export const client = 1;\nexport type Answer = 1;\n",
        ),
        (
            "src/shared/ui/field/field.tsx",
            "import type { Words } from \"i18next\";\nimport type { Answer } from \"@/shared/api\";\nexport type Field = Words | Answer;\n",
        ),
        (
            "src/shared/ui/field/field.stories.tsx",
            "export const late = () => import(\"@tanstack/react-query\");\n",
        ),
    ];
    for pack in [VITE, START] {
        assert_eq!(
            rows(&findings("kit-imports", pack, "{}", &files)),
            [
                row("import", "src/shared/ui/field/field.stories.tsx", Some(1)),
                row("import", "src/shared/ui/field/field.tsx", Some(1)),
            ],
            "{pack}"
        );
        assert_eq!(
            check("api-boundary", pack, &files),
            [row(
                "client-import",
                "src/shared/ui/field/field.tsx",
                Some(2)
            )],
            "{pack}"
        );
    }
}
