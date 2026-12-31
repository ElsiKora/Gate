//! The rules that hold an app to its own UI kit, run natively through the SDK against synthetic
//! trees: the option that names the kit, controls drawn by hand, the kit's packages, the look of a
//! part, and what a part may ask for.

mod support;

use gate_sdk::{Finding, Location};
use support::{Row, check, row, run_configured, run_raw, run_skipping};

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

            // The finding is where the plugin's options stand, never at the rule's options file.
            for (from, place) in [
                ((None, "gate.toml"), "gate.toml"),
                ((Some("rule.json"), "gate.toml"), "gate.toml"),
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
            format!(
                "import {{ createElement as h }} from \"react\";\nexport const a = h(\"{control}\");\n"
            ),
            format!("export const a = createElement(open ? \"{control}\" : \"div\", {{}});\n"),
            format!("export const a = createElement(open ? \"div\" : \"{control}\", {{}});\n"),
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
        ("<div role={`tab ${rest}`} />", "tab"),
        ("<Card role=\"slider\" />", "slider"),
        ("createElement(\"div\", { role: \"button\" })", "button"),
        // A key takes one of the values that are written out.
        (
            "<div role={{ open: \"dialog\", shut: \"group\" }[state]} />",
            "dialog",
        ),
        (
            "<div role={({ shut: \"group\", open: \"dialog\" } as const)[state]} />",
            "dialog",
        ),
        ("<div role={[\"none\", \"tab\"][index]} />", "tab"),
        (
            "<div role={{ a: open ? \"menu\" : undefined, ...rest }[kind]} />",
            "menu",
        ),
        ("<div role={{ a: \"tree\" }[kind] ?? \"group\"} />", "tree"),
        ("<div role={open && { a: \"tree\" }[kind]} />", "tree"),
        (
            "createElement(\"div\", { role: { a: \"option\" }[kind] })",
            "option",
        ),
        // The role of a plain choice comes first, wherever it stands.
        (
            "<div role={open ? { a: \"tab\" }[kind] : \"dialog\"} />",
            "dialog",
        ),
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
        "<div role={`tab${rest}`} />",
        "<div role={`${start}tab`} />",
        "<div role={`${start}${open ? \"tab\" : \"menu\"}`} />",
        "<div role={{ button: \"group\" }[kind]} />",
        "<div role={roles[\"button\"]} />",
        "<div role={{ a: \"button\" }} />",
        "<div role={{ ...rest }[kind]} />",
        "<div role={`x-${{ a: \"button\" }[kind]}`} />",
        "<div role={`${{ a: \"button\" }[kind]}-x`} />",
        "<div role={{ a: read(\"button\") }[kind]} />",
        "createElement({ a: \"button\" }[kind])",
        "createElement(`button${rest}`)",
        "h(\"button\")",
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
fn native_controls_reads_a_role_in_a_call_when_the_project_wants_it() {
    let of = |options: &str, code: &str| {
        targets_with(
            "native-controls",
            options,
            &format!("export const a = {code};\n"),
        )
    };
    let on = r#"{ "roles-in-calls": true }"#;
    for (code, role) in [
        ("<div role={pick(\"button\")} />", "button"),
        ("<div role={pick?.(\"button\")} />", "button"),
        ("<div role={outer(inner(`tab`))} />", "tab"),
        (
            "<div role={pick(open ? \"dialog\" : \"group\")} />",
            "dialog",
        ),
        ("<div role={pick({ open: \"dialog\" })} />", "dialog"),
        ("<div role={pick({ open: \"dialog\" }[state])} />", "dialog"),
        ("<div role={{ open: pick(\"dialog\") }[state]} />", "dialog"),
        ("<div role={[\"tab\", rest].join(\" \")} />", "tab"),
        (
            "createElement(\"div\", { role: pick(\"button\") })",
            "button",
        ),
    ] {
        assert_eq!(of(on, code), [format!("role:{role}")], "{code}");
        assert_eq!(of("{}", code), Vec::<String>::new(), "{code}");
    }
    for code in [
        "<div role={known.includes(\"tab\") ? \"group\" : undefined} />",
        "<div role={pick(kind === \"tab\")} />",
        "<div role={pick({ tab: true })} />",
        "<div role={pick(() => \"tab\")} />",
        "<div role={pick(`tab${rest}`)} />",
        "<div role={pick(kind)} />",
        "<div title={pick(\"button\")} />",
        "pick(\"button\")",
    ] {
        assert_eq!(of(on, code), Vec::<String>::new(), "{code}");
    }
    // What is found without the option keeps its target with it.
    for (code, role) in [
        ("<div role={open ? pick(\"tab\") : \"dialog\"} />", "dialog"),
        (
            "<div role={open ? pick(\"tab\") : { a: \"menu\" }[kind]} />",
            "menu",
        ),
    ] {
        assert_eq!(of(on, code), [format!("role:{role}")], "{code}");
        assert_eq!(of("{}", code), [format!("role:{role}")], "{code}");
    }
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
    // A line break that is written out moves nothing on to another line of the file.
    let code = placed("className={cn(\"mt-2\\nbg-card\", `mt-2\\nitalic`)}");
    assert_eq!(
        rows(&findings(
            "kit-look",
            VITE,
            "{}",
            &[(SCREEN, code.as_str())]
        )),
        [2, 2].map(|line| row("class", SCREEN, Some(line)))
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
        ("\"mt-2 \" + \"w-full \" + \"bg-card\"", vec!["bg-card"]),
        (
            "\"mt-2 \" + (open ? \"flex \" : \"\") + \"bg-card\"",
            vec!["bg-card"],
        ),
        ("`mt-2 ${size(\"border\")}`", vec!["border"]),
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
        ("`mt-${size(\"border\")}`", vec![]),
        (
            "`mt-2 ${size}${cn(\" flex\", \"bg-card\")}`",
            vec!["bg-card"],
        ),
        (
            "`mt-${cn([\"border\", \"shadow\"], { italic: open })}`",
            vec!["italic", "shadow"],
        ),
        ("\"mt-2 \" + side + \"border\"", vec![]),
        ("\"mt-\" + \"border\"", vec![]),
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

#[test]
fn kit_look_knows_a_part_when_the_root_tsconfig_only_names_the_app_s() {
    // create-vite: the alias stands in tsconfig.app.json, which the root file references.
    let code = placed("className=\"mt-2 bg-card\"");
    let files = [
        (
            "tsconfig.json",
            "{ \"files\": [], \"references\": [{ \"path\": \"./tsconfig.app.json\" }] }",
        ),
        (
            "tsconfig.app.json",
            "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"] } }, \"include\": [\"src\"] }",
        ),
        (SCREEN, code.as_str()),
    ];
    for pack in [VITE, START] {
        assert_eq!(
            rows(&findings("kit-look", pack, "{}", &files)),
            [row("class", SCREEN, Some(2))],
            "{pack}"
        );
    }
}

#[test]
fn an_option_of_a_rule_is_reported_at_its_own_file() {
    let plugin = r#"{ "pack": "react-vite", "kit": "src/shared/ui" }"#;
    let files: Vec<(&str, &str)> = KIT.iter().chain([&MANIFEST]).copied().collect();
    let options = r#"{ "packages": ["some-icons"], "importers": ["src/none/**"] }"#;
    for (from, place) in [
        ((None, "gate.toml"), "gate.toml"),
        ((Some("rule.json"), "gate.toml"), "rule.json"),
    ] {
        let found = run_configured("kit-packages", options, plugin, &files, None, from)
            .expect("the rule runs");
        assert_eq!(
            rows(&found),
            [row("input", place, None), row("input", place, None)]
        );
    }
}

#[test]
fn kit_packages_reads_the_generated_client() {
    let client = "src/shared/api/generated/icons.ts";
    let files = [MANIFEST, (client, "export { Star } from \"some-icons\";\n")];
    let options = r#"{ "packages": ["some-icons", "@sample/*"] }"#;
    assert_eq!(
        rows(&findings("kit-packages", VITE, options, &files)),
        [row("import", client, Some(1))]
    );
}

#[test]
fn kit_imports_knows_the_packages_and_the_messages_module_of_each_pack() {
    let part = |folder: &str| format!("{folder}/field/field.tsx");
    let asked = |pack: &str, kit: &str, words: &str, specifier: &str| {
        let path = part(kit);
        let code = format!("import {{ x }} from \"{specifier}\";\nexport const a = x;\n");
        let files = [
            (path.as_str(), code.as_str()),
            (words, "export const x = 1;\n"),
        ];
        let plugin = format!(r#"{{ "pack": "{pack}", "kit": "{kit}" }}"#);
        let found = run_raw("kit-imports", "{}", &plugin, &files).expect("the rule runs");
        found.len() == 1
    };

    let app = ["src/shared/ui", "src/shared/i18n/index.ts"];
    let library = ["src/ui", "src/i18n/index.ts"];
    let client: &[&str] = &[
        "@tanstack/react-query",
        "@tanstack/react-router",
        "@tanstack/react-start",
        "@tanstack/router-core",
        "i18next",
        "react-i18next",
        "../../i18n",
        "@/shared/i18n",
    ];
    let next: &[&str] = &[
        "@tanstack/react-query",
        "next-intl",
        "next/headers",
        "next/link",
        "next/navigation",
        "next/router",
        "../../i18n",
        "@/shared/i18n",
    ];
    let shared: &[&str] = &[
        "@tanstack/react-query",
        "@tanstack/react-router",
        "@tanstack/router-core",
        "i18next",
        "react-i18next",
        "../../i18n",
    ];
    for (pack, [kit, words], specifiers) in [
        (VITE, app, client),
        (START, app, client),
        (NEXT, app, next),
        (LIBRARY, library, shared),
    ] {
        for specifier in specifiers {
            assert!(asked(pack, kit, words, specifier), "{pack} {specifier}");
        }
        assert!(!asked(pack, kit, words, "react"), "{pack}");
    }
}

#[test]
fn a_skipped_folder_is_not_read() {
    let code = "import { Star } from \"some-icons\";\nimport { Button } from \"@/shared/ui/button\";\nexport const a = [<input />, <Button className=\"bg-card\" />, Star];\n";
    let part = "import \"i18next\";\nexport const a = 1;\n";
    let files: Vec<(&str, &str)> = KIT
        .iter()
        .chain(&[
            ("src/legacy/old.tsx", code),
            ("src/shared/ui/legacy/old.tsx", part),
        ])
        .copied()
        .collect();
    let plugin = r#"{ "pack": "react-vite", "kit": "src/shared/ui" }"#;
    for rule in RULES {
        let all = run_raw(rule, required(rule), plugin, &files).expect("the rule runs");
        assert_eq!(all.len(), 1, "{rule}");
        let some =
            run_skipping(rule, required(rule), plugin, &files, &["legacy"]).expect("the rule runs");
        assert_eq!(some, vec![], "{rule}");
    }
}

#[test]
fn the_root_files_of_next_are_outside_the_kit() {
    let code = "import { Star } from \"some-icons\";\nexport const a = createElement(\"button\", { style: Star });\n";
    let files = [("middleware.ts", code), ("instrumentation.ts", code)];
    for (rule, line) in [("native-controls", 2), ("kit-packages", 1), ("kit-look", 2)] {
        let of = |pack: &str| rows(&findings(rule, pack, required(rule), &files));
        assert_eq!(
            of(NEXT)
                .iter()
                .map(|(_, path, at)| (path.as_str(), *at))
                .collect::<Vec<_>>(),
            [
                ("instrumentation.ts", Some(line)),
                ("middleware.ts", Some(line))
            ],
            "{rule}"
        );
        assert_eq!(of(VITE), vec![], "{rule}");
    }
}

/// `kit-look` with every component judged.
const EVERY: &str = r#"{ "every-component": true }"#;

#[test]
fn kit_look_judges_every_component_when_the_project_wants_it() {
    for (code, class) in [
        (
            "import { Link } from \"some-router\";\nexport const a = <Link className=\"mt-2 text-main\" />;\n",
            "Link:text-main",
        ),
        (
            "export const a = <Button className=\"bg-card\" />;\n",
            "Button:bg-card",
        ),
        (
            "import { Button } from \"@/shared/ui/button\";\nconst Part = b ? Button : Input;\nexport const a = <Part className=\"bg-card\" />;\n",
            "Part:bg-card",
        ),
        (
            "import { Button } from \"@/shared/ui/button\";\nconst Part = memo(Button);\nexport const a = <Part className=\"bg-card\" />;\n",
            "Part:bg-card",
        ),
        (
            "const Row = () => null;\nexport const a = <Row className=\"shadow\" />;\n",
            "Row:shadow",
        ),
        (
            "export const a = createElement(Link, { className: \"bg-card\" });\n",
            "Link:bg-card",
        ),
        (
            "export const a = <Card.Title titleClassName=\"italic\" />;\n",
            "Card.Title:italic",
        ),
    ] {
        assert_eq!(targets_with("kit-look", EVERY, code), [class], "{code}");
        assert_eq!(targets("kit-look", code), Vec::<String>::new(), "{code}");
    }
    for code in [
        "export const a = <Link className=\"mt-2 text-center\" />;\n",
        "export const a = <motion.div className=\"bg-card\" />;\n",
        "export const a = <p className=\"bg-card\" />;\n",
        "export const a = createElement(\"p\", { className: \"bg-card\" });\n",
        "export const a = createElement(tag, { className: \"bg-card\" });\n",
        "export const a = <Link title=\"bg-card\" />;\n",
    ] {
        assert_eq!(
            targets_with("kit-look", EVERY, code),
            Vec::<String>::new(),
            "{code}"
        );
    }
    // In the kit a part draws itself as it likes.
    let part = (
        "src/shared/ui/field/field.tsx",
        "export const a = <Label className=\"bg-card\" />;\n",
    );
    assert_eq!(findings("kit-look", VITE, EVERY, &[part]), vec![]);
}

#[test]
fn a_part_and_a_component_differ_in_the_word_alone() {
    let of = |from: &str| {
        let code = format!(
            "import {{ Button }} from \"{from}\";\nexport const a = <Button className=\"bg-card\" />;\n"
        );
        findings("kit-look", VITE, EVERY, &[(SCREEN, code.as_str())])
            .pop()
            .expect("a finding")
    };
    let (part, component) = (of("@/shared/ui/button"), of("@unknown/ui"));
    assert_eq!(
        part.message,
        format!("{SCREEN} gives the part Button the class bg-card, a look (ground)")
    );
    assert_eq!(
        component.message,
        format!("{SCREEN} gives the component Button the class bg-card, a look (ground)")
    );
    assert_eq!(
        component.help.as_deref(),
        Some(
            "give a component a place and a width from outside; for another look use a part of the kit, or give the component a property for it"
        )
    );
    assert_eq!(
        (&part.aspect, &part.target, &part.key),
        (&component.aspect, &component.target, &component.key)
    );
}

#[test]
fn kit_look_reads_a_tagged_template() {
    for (value, classes) in [
        ("tw`mt-2 bg-card`", vec!["bg-card"]),
        (
            "tw`mt-2 ${open ? \"italic\" : \"\"} shadow`",
            vec!["italic", "shadow"],
        ),
        ("styles.of`bg-${tone}`", vec!["bg-"]),
        ("cn(tw`mt-2`, tw`border`)", vec!["border"]),
        // CSS, whose words are no classes.
        ("css`box-sizing: border-box;`", vec![]),
        ("css`&:hover { border-box }`", vec![]),
        ("css`text-transform: uppercase`", vec![]),
        ("css`\n  box-sizing:\n    border-box`", vec![]),
        // A variant has no space behind it.
        ("tw`hover:border tablet:mt-2`", vec!["hover:border"]),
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
fn kit_look_reports_a_class_that_reaches_inside_when_the_project_wants_it() {
    let code = placed("className=\"mt-2 [&>svg]:mt-2 *:mt-1 [&_svg]:fill-current [&:hover]:mt-3\"");
    assert_eq!(targets("kit-look", &code), ["Button:[&_svg]:fill-current"]);
    let found = findings(
        "kit-look",
        VITE,
        r#"{ "reach-inside": true }"#,
        &[(SCREEN, code.as_str())],
    );
    assert_eq!(
        found
            .iter()
            .map(|finding| finding.message.as_str())
            .collect::<Vec<_>>(),
        [
            format!("{SCREEN} gives the part Button the class *:mt-1, which reaches inside it"),
            format!(
                "{SCREEN} gives the part Button the class [&>svg]:mt-2, which reaches inside it"
            ),
            format!(
                "{SCREEN} gives the part Button the class [&_svg]:fill-current, a look (ground)"
            ),
        ]
    );
    assert_eq!(
        found[0].help.as_deref(),
        Some("let the part place what is inside it, by a property when the screen has to choose")
    );
    // A tag gets the text as it is written: here `\_` is an underscore, and `_` a space.
    let strict = r#"{ "reach-inside": true }"#;
    assert_eq!(
        targets_with(
            "kit-look",
            strict,
            &placed("className={String.raw`[&.is\\_open]:mt-2`}")
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        targets_with(
            "kit-look",
            strict,
            &placed("className={String.raw`[&.is\\_open_svg]:mt-2`}")
        ),
        ["Button:[&.is\\_open_svg]:mt-2"]
    );
    // The two options are apart: this link is no part.
    let link = "export const a = <Link className=\"*:mt-1\" />;\n";
    assert_eq!(
        targets_with("kit-look", r#"{ "reach-inside": true }"#, link),
        Vec::<String>::new()
    );
    assert_eq!(
        targets_with(
            "kit-look",
            r#"{ "reach-inside": true, "every-component": true }"#,
            link
        ),
        ["Link:*:mt-1"]
    );
}

/// The options of `kit-packages` with these `importers`.
fn importers(list: &str) -> String {
    format!(r#"{{ "packages": ["some-icons", "@sample/*"], "importers": {list} }}"#)
}

/// The file the tables of `importers` are for.
const ROOT: &str = "src/app/routes/__root.tsx";

#[test]
fn an_entry_of_importers_names_its_packages_and_allows_no_late_import() {
    let root = "import { Provider } from \"@sample/parts/provider\";\nimport { Star } from \"some-icons\";\nexport const late = () => import(\"@sample/parts/dialog\");\nexport type Part = import(\"@sample/parts\").Part;\nexport const old = require(\"@sample/parts\");\nexport const both = () => import(\"some-icons/star\");\nexport const a = [Provider, Star];\n";
    let helper = (
        "src/shared/lib/classes/classes.ts",
        "export const late = () => import(\"some-icons\");\n",
    );
    let options = importers(&format!(
        r#"["src/shared/lib/classes/**", {{ "files": ["{ROOT}"], "packages": ["@sample/parts"], "late": false }}]"#
    ));
    for pack in [VITE, START] {
        let found = findings("kit-packages", pack, &options, &[(ROOT, root), helper]);
        assert_eq!(
            rows(&found),
            [2, 3, 5, 6].map(|line| row("import", ROOT, Some(line))),
            "{pack}"
        );
        assert_eq!(
            found
                .iter()
                .take(2)
                .map(|finding| finding.message.as_str())
                .collect::<Vec<_>>(),
            [
                format!(
                    "{ROOT} imports some-icons, a package of the kit src/shared/ui/ that importers does not give it"
                ),
                format!(
                    "{ROOT} imports @sample/parts/dialog late, and importers gives it no late import"
                ),
            ]
        );
        assert_eq!(
            found
                .iter()
                .take(2)
                .map(|finding| finding.help.as_deref())
                .collect::<Vec<_>>(),
            [
                Some("use a part of the kit, or add the package to the file's entry of importers"),
                Some("import it at the top of the file, or inside a part of the kit"),
            ]
        );
    }
}

#[test]
fn an_entry_of_importers_may_be_wider_than_the_packages() {
    let options = format!(
        r#"{{ "packages": ["@sample/parts"], "importers": [{{ "files": ["{ROOT}"], "packages": ["@sample/*"] }}] }}"#
    );
    let root = (
        ROOT,
        "import { Provider } from \"@sample/parts/provider\";\nexport const a = Provider;\n",
    );
    for pack in [VITE, START] {
        assert_eq!(
            findings("kit-packages", pack, &options, &[root]),
            vec![],
            "{pack}"
        );
    }
}

#[test]
fn one_entry_of_importers_that_allows_an_import_is_enough() {
    let root = "import { Star } from \"some-icons\";\nexport const icons = () => import(\"some-icons\");\nexport const parts = () => import(\"@sample/parts\");\nexport const a = Star;\n";
    let lines = |list: &str| -> Vec<Option<u32>> {
        rows(&findings(
            "kit-packages",
            VITE,
            &importers(list),
            &[(ROOT, root)],
        ))
        .into_iter()
        .map(|(_, _, line)| line)
        .collect()
    };
    let strict = format!(r#"{{ "files": ["{ROOT}"], "late": false }}"#);
    assert_eq!(lines(&format!("[{strict}]")), [Some(2), Some(3)]);
    // A glob for the same file keeps its whole permission.
    assert_eq!(lines(&format!(r#"["src/app/**", {strict}]"#)), vec![]);
    // Each table gives its own packages.
    assert_eq!(
        lines(&format!(
            r#"[{{ "files": ["{ROOT}"], "packages": ["some-icons"], "late": false }}, {{ "files": ["src/app/**"], "packages": ["@sample/*"] }}]"#
        )),
        [Some(2)]
    );
}

#[test]
fn a_table_of_importers_that_permits_nothing_is_told() {
    let found = findings(
        "kit-packages",
        VITE,
        &importers(r#"[{ "files": ["src/none/**"] }]"#),
        &[],
    );
    assert_eq!(rows(&found), [row("input", "", None)]);
    assert_eq!(found[0].target.as_deref(), Some("src/none/**"));

    let plugin = r#"{ "pack": "react-vite", "kit": "src/shared/ui" }"#;
    for wrong in [
        "[{}]",
        r#"[{ "files": [] }]"#,
        r#"[{ "files": ["src/a/**", "src/a/**"] }]"#,
        r#"[{ "files": ["src/{"] }]"#,
        r#"[{ "files": ["src/a/**"], "packages": [] }]"#,
        r#"[{ "files": ["src/a/**"], "packages": ["other"] }]"#,
        r#"[{ "files": ["src/a/**"], "packages": ["./icons"] }]"#,
        r#"[{ "files": ["src/a/**"], "late": "no" }]"#,
        r#"[{ "file": ["src/a/**"] }]"#,
    ] {
        assert!(
            run_raw("kit-packages", &importers(wrong), plugin, &KIT).is_err(),
            "{wrong}"
        );
    }
    let message = run_raw(
        "kit-packages",
        &importers(r#"["src/b/**", { "files": ["src/a/**"], "packages": ["other"] }]"#),
        plugin,
        &KIT,
    )
    .expect_err("the rule does not run")
    .message()
    .to_owned();
    assert!(
        message.contains("option importers[1].packages names \"other\"")
            && message.contains("none of the option packages"),
        "{message}"
    );
}
