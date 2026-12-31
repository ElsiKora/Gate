//! `frontend/colors`, run natively through the SDK against synthetic trees: literal colors in
//! stylesheets and in code, raw values, and the files that may hold them.

mod support;

use gate_sdk::{Finding, Location};
use support::{Row, row, run_configured, run_raw, run_skipping};

const PACKS: [&str; 4] = ["react-vite", "tanstack-start", "nextjs", "react-library"];

const PALETTE: (&str, &str) = (
    "src/shared/theme/palette.css",
    ":root { --raw-red-500: #ff0000; --raw-white: white; }\n",
);
const MEANINGS: (&str, &str) = (
    "src/shared/theme/meanings.css",
    ":root { --danger: light-dark(var(--raw-red-500), var(--raw-white)); }\n",
);
const SHEET: &str = "src/shared/ui/card/card.module.css";
const CODE: &str = "src/shared/ui/card/card.tsx";

const OPTIONS: &str = r#"{ "values": ["src/shared/theme/palette.css"], "meanings": ["src/shared/theme/meanings.css"], "raw-prefix": "--raw-" }"#;

/// The findings over the palette, the meanings and `files`, the same in every pack.
fn findings(files: &[(&str, &str)]) -> Vec<Finding> {
    let files: Vec<(&str, &str)> = [PALETTE, MEANINGS].iter().chain(files).copied().collect();
    let mut each = PACKS.into_iter().map(|pack| {
        run_raw(
            "colors",
            OPTIONS,
            &format!(r#"{{ "pack": "{pack}" }}"#),
            &files,
        )
        .expect("the rule runs")
    });
    let first = each.next().expect("a pack");
    for other in each {
        assert_eq!(other, first, "every pack");
    }
    first
}

/// The aspect of each finding and what it is about, over a file `path` with `text`.
fn told(path: &str, text: &str) -> Vec<(String, String)> {
    findings(&[(path, text)])
        .into_iter()
        .map(|finding| {
            let target = finding.target.unwrap_or_default();
            let name = target
                .strip_prefix(&format!("{path}#"))
                .unwrap_or(&target)
                .to_owned();
            (finding.aspect, name)
        })
        .collect()
}

/// The literal colors reported in `text` as the file `path`.
fn literal(path: &str, text: &str) -> Vec<String> {
    told(path, text)
        .into_iter()
        .map(|(aspect, name)| {
            assert_eq!(aspect, "literal", "{text}");
            name
        })
        .collect()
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
fn a_literal_color_in_a_stylesheet_is_reported() {
    for (text, color) in [
        ("a { color: #ff0000; }", "#ff0000"),
        ("a { color: tomato }", "tomato"),
        (
            "a { border: 1px solid rgb(0 0 0 / 50%); }",
            "rgb(0 0 0 / 50%)",
        ),
        (":root { --a: red; }", "red"),
        (
            "@theme { --color-a: oklch(0.7 0.1 20); }",
            "oklch(0.7 0.1 20)",
        ),
        ("a { @media print { &:hover { fill: black; } } }", "black"),
        ("a { @apply mt-2 bg-[#fff]; }", "#fff"),
        ("a { background: linear-gradient(var(--a), pink); }", "pink"),
        ("a { color: hsl(from red h s l); }", "hsl(from red h s l)"),
    ] {
        assert_eq!(literal(SHEET, text), [color], "{text}");
    }
    for (path, text) in [
        ("src/app/a.scss", "a { @include tone(#fff) { margin: 0; } }"),
        ("src/app/a.scss", "@mixin tone($c: #fff) { color: $c; }"),
        ("src/app/a.scss", "@use \"lib\" with ($primary: #fff);"),
        ("src/app/a.scss", "@forward \"lib\" with ($primary: #fff);"),
        (
            "src/app/a.scss",
            "@each $n in (a: #fff) { b { margin: 0; } }",
        ),
        ("src/app/a.scss", "@if $c == #fff { b { margin: 0; } }"),
        ("src/app/a.less", ".a { .tone(#fff); }"),
        ("src/app/a.less", ".tone(@c: #fff) { color: @c; }"),
        ("src/app/a.less", ".a { .tone(@c; #fff); }"),
        ("src/app/a.less", ".tone(@c; @d: #fff) { color: @c; }"),
        (SHEET, "a { @apply animate-[snow_2s] bg-[#fff]; }"),
        (SHEET, "@value main: #fff;"),
        (SHEET, "a { border: 1px solid#fff; }"),
        (SHEET, "a {\r\n  color: #fff;\r\n}\r\n"),
        (SHEET, "\u{feff}a { color: #fff; }"),
    ] {
        assert_eq!(literal(path, text), ["#fff"], "{text}");
    }
    // The name of a color, where an at-rule names mixins and classes too.
    for text in [
        "a { @include tone(red); }",
        "a { @apply mt-2 bg-[red]; }",
        "@function f() { @return red; }",
        "@value main: red;",
        ":root { --font-color: red; --animate-color: red; }",
    ] {
        let reported = literal("src/app/a.scss", text);
        assert!(
            !reported.is_empty() && reported.iter().all(|color| color == "red"),
            "{text}: {reported:?}"
        );
    }
    for path in ["src/app/a.scss", "src/app/a.less"] {
        assert_eq!(literal(path, "$a: #fff; // #000\n"), ["#fff"], "{path}");
    }
}

#[test]
fn what_is_no_literal_color_in_a_stylesheet_passes() {
    for text in [
        "a { color: var(--danger); }",
        "a { color: transparent; border-color: currentcolor; }",
        "a { color: hsl(var(--main) / 50%); }",
        "#fff { margin: 0; }",
        ".red:hover { margin: 0; }",
        "/* color: red; */",
        "a { content: \"#fff red\"; }",
        "a { mask: url(#fff); background: url(img/red.png); }",
        "a { animation: snow 2s; grid-area: linen; transition: color 1s; }",
        "a { -webkit-animation-name: gold; will-change: tan; }",
        "@theme { --animate-snow: snow 2s; --font-title: Linen; }",
        "@supports (color: rgb(0 0 0)) { a { margin: 0; } }",
        "a { @apply text-red red; }",
        "a { @apply animate-[snow_2s] font-[Linen] hover:grid-cols-[gold_1fr]; }",
        "a { @include red; }",
        "@value red, tan from \"./other.css\";",
        "a { container: snow / size; container-name: linen; }",
        "a { counter-reset: gold; counter-increment: gold; }",
        "a { composes: red from \"./other.css\"; }",
        "a { font: 1rem Linen; font-family: Snow; -moz-animation: snow 2s; }",
        "a { page: ivory; quotes: none; }",
        "@font-face { src: local(Linen); }",
        "a { anchor-name: gold; position-anchor: gold; }",
        "a { scroll-timeline: gold; view-timeline: tan; timeline-scope: gold; }",
        "a { view-transition-name: gold; }",
        ".a:not(#fff) { margin: 0; }",
        "a { content: \"x\\\r\n#fff\"; }",
        "a { content: \"#fff",
        "/* #fff",
    ] {
        assert_eq!(told(SHEET, text), vec![], "{text}");
    }
}

#[test]
fn a_literal_color_in_code_is_reported() {
    for (code, color) in [
        ("\"#ff0000\"", "#ff0000"),
        ("`1px solid ${side} #fff`", "#fff"),
        ("\"lab(50% 40 59)\"", "lab(50% 40 59)"),
        ("<p className=\"bg-[#fff] mt-2\" />", "#fff"),
        ("{ color: \"red\" }", "red"),
        ("{ backgroundColor: b ? \"red\" : c }", "red"),
        ("{ color: b ?? \"red\" }", "red"),
        (
            "{ background: \"linear-gradient(tomato, transparent)\" }",
            "tomato",
        ),
        ("{ \"stroke\": `black` }", "black"),
        ("<svg fill=\"red\" />", "red"),
        ("<svg stroke={b ? \"red\" : undefined} />", "red"),
        ("<stop stopColor={\"red\"} />", "red"),
        ("{ fontColour: \"red\" }", "red"),
        ("({ color = \"red\" }) => color", "red"),
        ("({ color: tone = b ? \"red\" : c }) => tone", "red"),
        ("(e) => { e.style.color = \"red\"; }", "red"),
        ("(e) => { e.style[\"color\"] = \"red\"; }", "red"),
        ("class { color = \"red\"; }", "red"),
        ("{ from: \"var(--a)\", to: \"#fff\" }", "#fff"),
        ("<Range from=\"0\" to=\"#fff\" />", "#fff"),
        ("{ href: \"rgb(0 0 0)\" }", "rgb(0 0 0)"),
        ("\"1px solid \" + \"#fff\"", "#fff"),
        ("\"color:\" + \"#fff\"", "#fff"),
        ("\"bg-[\" + \"#fff\" + \"]\"", "#fff"),
        ("\"1px \" + style + \" \" + \"#fff\"", "#fff"),
        ("path + \" \" + \"\" + \"#fff\"", "#fff"),
        ("`${width} solid ` + \"#fff\"", "#fff"),
        ("<Range from={start} to=\"#fff\" />", "#fff"),
    ] {
        assert_eq!(
            literal(CODE, &format!("export const a = {code};\n")),
            [color],
            "{code}"
        );
    }
}

#[test]
fn what_is_no_literal_color_in_code_passes() {
    for code in [
        "\"red\"",
        "{ name: \"red\" }",
        "{ color: \"inherit\" }",
        "{ color: \"danger\" }",
        "{ color: b === \"red\" ? main : other }",
        "{ color: pick(\"red\") }",
        "{ background: \"url(img/red.png)\" }",
        "<a href=\"#add\" id=\"#bad\" />",
        "<Link to={b ? \"#add\" : \"/\"} />",
        "{ href: \"#add\" }",
        "{ hash: \"#add\" }",
        "{ to: \"#add\" }",
        "<label htmlFor=\"#add\" />",
        "<use xlinkHref=\"#add\" />",
        "<use xlink:href=\"#add\" />",
        "() => { location.hash = \"#add\"; }",
        "`${path}#add`",
        "path + \"#add\"",
        "\"/page\" + \"#add\"",
        "\"/\" + \"#add\"",
        "path + \"\" + \"#add\"",
        "`/page/${name}` + \"#add\"",
        "<Link from=\"/a\" to=\"#add\" />",
        "{ from: \"/a\", to: \"#add\" }",
        "\"use rgb(...)\"",
        "({ name = \"red\" }) => name",
        "\"var(--danger)\"",
        "\"hsl(var(--main))\"",
        "\"/page#add\"",
        "\"url(#fade)\"",
        "<p>#fff</p>",
        "/#fff/u",
    ] {
        assert_eq!(
            told(CODE, &format!("export const a = {code};\n")),
            vec![],
            "{code}"
        );
    }
}

#[test]
fn a_raw_value_is_read_by_the_files_of_meanings_alone() {
    let raw = |name: &str| vec![("raw".to_owned(), name.to_owned())];
    assert_eq!(
        told(SHEET, "a { color: var(--raw-red-500); }"),
        raw("--raw-red-500")
    );
    assert_eq!(told(SHEET, "a { --raw-gap: 1px; }"), raw("--raw-gap"));
    assert_eq!(
        told(
            CODE,
            "export const a = <p className=\"bg-(--raw-red-500)\" />;\n"
        ),
        raw("--raw-red-500")
    );
    assert_eq!(
        told(CODE, "export const a = `var(--raw-${name})`;\n"),
        raw("--raw-")
    );
    for text in [
        "/* var(--raw-red-500) */",
        "a { color: var(--draw-red); }",
        "a { color: var(--a--raw-b); }",
    ] {
        assert_eq!(told(SHEET, text), vec![], "{text}");
    }
    // The meanings read raw values, and hold no literal color of their own.
    let mixed = (
        MEANINGS.0,
        ":root { --danger: light-dark(var(--raw-red-500), #000); }\n",
    );
    let found = run_raw(
        "colors",
        OPTIONS,
        r#"{ "pack": "nextjs" }"#,
        &[PALETTE, mixed],
    )
    .expect("the rule runs");
    assert_eq!(rows(&found), [row("literal", MEANINGS.0, Some(1))]);
}

#[test]
fn a_finding_names_the_line_and_the_files() {
    let found = findings(&[
        (SHEET, "a {\n  color: red;\n  fill: var(--raw-white);\n}\n"),
        (CODE, "export const a = `\n  #fff\n  var(--raw-white)`;\n"),
    ]);
    assert_eq!(
        rows(&found),
        [
            row("literal", SHEET, Some(2)),
            row("raw", SHEET, Some(3)),
            row("literal", CODE, Some(2)),
            row("raw", CODE, Some(3)),
        ]
    );
    assert_eq!(
        found[0].message,
        "src/shared/ui/card/card.module.css writes the color red; literal colors stand in src/shared/theme/palette.css"
    );
    assert_eq!(
        found[1].message,
        "src/shared/ui/card/card.module.css names the raw value --raw-white, which only src/shared/theme/meanings.css reads"
    );
}

#[test]
fn each_theme_has_its_file_of_values() {
    let files = [
        ("src/shared/themes/one/theme.css", ":root { --a: #111; }\n"),
        ("src/shared/themes/two/theme.css", ":root { --a: #222; }\n"),
        ("src/shared/themes/two/extra.css", ":root { --b: #333; }\n"),
        (
            "src/shared/api/generated/sample.ts",
            "export const a = \"#444444\";\n",
        ),
        ("src/app/colors.sass", "a\n  color: #555\n"),
        ("app/page.css", "a { color: #666; }\n"),
    ];
    let options = r#"{ "values": ["src/shared/themes/*/theme.css"] }"#;
    let of = |pack: &str| {
        let plugin = format!(r#"{{ "pack": "{pack}" }}"#);
        rows(&run_raw("colors", options, &plugin, &files).expect("the rule runs"))
    };
    let extra = row("literal", "src/shared/themes/two/extra.css", Some(1));
    assert_eq!(of("react-vite"), std::slice::from_ref(&extra));
    // The root app/ of Next.js is the app's too.
    assert_eq!(
        of("nextjs"),
        [row("literal", "app/page.css", Some(1)), extra]
    );
}

#[test]
fn a_glob_that_matches_nothing_is_reported() {
    let sheet = (SHEET, "a { color: red; }\n");
    let run = |options: &str| {
        run_configured(
            "colors",
            options,
            r#"{ "pack": "react-vite" }"#,
            &[PALETTE, sheet],
            None,
            (None, "gate.toml"),
        )
        .expect("the rule runs")
    };
    // Without a file of values nothing else is reported.
    let found = run(r#"{ "values": ["src/none.css"] }"#);
    assert_eq!(rows(&found), [row("input", "gate.toml", None)]);
    assert_eq!(
        found[0].message,
        "values names src/none.css, which matches no stylesheet or code file"
    );
    let found = run(
        r#"{ "values": ["src/shared/theme/palette.css"], "meanings": ["src/none.css"], "raw-prefix": "--raw-" }"#,
    );
    assert_eq!(
        rows(&found),
        [
            row("input", "gate.toml", None),
            row("literal", SHEET, Some(1))
        ]
    );
}

#[test]
fn options_that_cannot_be_read_are_refused() {
    for options in [
        "{}",
        r#"{ "values": [] }"#,
        r#"{ "values": ["a.css", "a.css"] }"#,
        r#"{ "values": ["src/{"] }"#,
        r#"{ "values": ["a.css"], "meanings": ["b.css"] }"#,
        r#"{ "values": ["a.css"], "raw-prefix": "--raw-" }"#,
        r#"{ "values": ["a.css"], "meanings": ["b.css"], "raw-prefix": "raw-" }"#,
        r#"{ "values": ["a.css"], "meanings": ["b.css"], "raw-prefix": "--" }"#,
        r#"{ "values": ["a.css"], "meanings": ["b.css"], "raw-prefix": "--raw *" }"#,
        r#"{ "value": ["a.css"] }"#,
    ] {
        assert!(
            run_raw("colors", options, r#"{ "pack": "react-vite" }"#, &[PALETTE]).is_err(),
            "{options}"
        );
    }
}

#[test]
fn a_line_break_that_is_written_out_moves_no_line() {
    let found = findings(&[(
        CODE,
        "export const a = \"one\\ntwo #fff\";\nexport const b = `one\\ntwo #000`;\n",
    )]);
    assert_eq!(
        rows(&found),
        [row("literal", CODE, Some(1)), row("literal", CODE, Some(2))]
    );
}

#[test]
fn a_skipped_folder_and_the_root_files_of_next_are_read_as_the_other_rules_read_them() {
    let files = [
        PALETTE,
        ("src/legacy/old.css", "a { color: #111; }\n"),
        ("src/legacy/old.ts", "export const a = \"#222\";\n"),
        ("middleware.ts", "export const a = \"#333\";\n"),
    ];
    let options = r#"{ "values": ["src/shared/theme/palette.css"] }"#;
    let of = |pack: &str, folders: &[&str]| {
        let plugin = format!(r#"{{ "pack": "{pack}" }}"#);
        rows(&run_skipping("colors", options, &plugin, &files, folders).expect("the rule runs"))
    };
    let root = row("literal", "middleware.ts", Some(1));
    let legacy = [
        row("literal", "src/legacy/old.css", Some(1)),
        row("literal", "src/legacy/old.ts", Some(1)),
    ];
    assert_eq!(of("react-vite", &[]), legacy);
    assert_eq!(of("react-vite", &["legacy"]), vec![]);
    assert_eq!(of("nextjs", &["legacy"]), [root]);
}

#[test]
fn a_file_of_values_and_meanings_may_hold_both() {
    let options = r#"{ "values": ["src/shared/theme/*.css"], "meanings": ["src/shared/theme/palette.css"], "raw-prefix": "--raw-" }"#;
    let files = [(
        "src/shared/theme/palette.css",
        ":root { --raw-a: #111; --b: var(--raw-a); }\n",
    )];
    let found =
        run_raw("colors", options, r#"{ "pack": "react-vite" }"#, &files).expect("the rule runs");
    assert_eq!(found, vec![]);
}

#[test]
fn a_dead_glob_beside_a_live_one_is_reported() {
    let options = r#"{ "values": ["src/shared/theme/palette.css", "src/none/*.css"] }"#;
    let sheet = (SHEET, "a { color: red; }\n");
    let found = run_raw(
        "colors",
        options,
        r#"{ "pack": "react-vite" }"#,
        &[PALETTE, sheet],
    )
    .expect("the rule runs");
    assert_eq!(
        rows(&found),
        [row("input", "", None), row("literal", SHEET, Some(1))]
    );
    assert_eq!(found[0].target.as_deref(), Some("src/none/*.css"));
}

/// [`OPTIONS`] with both stricter readings.
const STRICT: &str = r#"{ "values": ["src/shared/theme/palette.css"], "meanings": ["src/shared/theme/meanings.css"], "raw-prefix": "--raw-", "names-in-calls": true, "forbid-made-colors": true }"#;

/// The aspect of each finding with `options` in the file `path` with `text`, and what it is about.
fn told_with(options: &str, path: &str, text: &str) -> Vec<(String, String)> {
    let [vite, start] = ["react-vite", "tanstack-start"].map(|pack| {
        run_raw(
            "colors",
            options,
            &format!(r#"{{ "pack": "{pack}" }}"#),
            &[PALETTE, (path, text)],
        )
        .expect("the rule runs")
    });
    assert_eq!(vite, start, "both packs: {text}");
    vite.into_iter()
        .filter(|finding| finding.aspect != "input")
        .map(|finding| {
            let target = finding.target.unwrap_or_default();
            let name = target
                .strip_prefix(&format!("{path}#"))
                .unwrap_or(&target)
                .to_owned();
            (finding.aspect, name)
        })
        .collect()
}

#[test]
fn a_name_in_a_call_counts_when_the_project_wants_it() {
    for code in [
        "<svg fill={pick(\"red\")} />",
        "{ color: pick(`red`) }",
        "{ color: pick?.(\"red\") }",
        "{ color: outer(inner(\"red\")) }",
        "{ color: pick([\"red\"]) }",
        "{ color: pick({ on: \"red\" }) }",
        "{ color: [\"red\", main].at(0) }",
        "{ color: b ? pick(\"red\") : c }",
        "{ color: pick(b ? \"red\" : c) }",
    ] {
        let text = format!("export const a = {code};\n");
        assert_eq!(
            told_with(STRICT, CODE, &text),
            [("literal".to_owned(), "red".to_owned())],
            "{code}"
        );
        assert_eq!(told(CODE, &text), vec![], "{code}");
    }
    for code in [
        "{ color: pick({ red: true }) }",
        "{ color: pick(b === \"red\") }",
        "{ color: [\"red\"] }",
        "{ color: { on: \"red\" } }",
        "{ color: colors[\"red\"] }",
        "{ color: { on: \"red\" }[state] }",
        "{ color: pick({ on: \"red\" }[state]) }",
        "{ color: pick(\"url(/img/red/a.png)\") }",
        "{ name: pick(\"red\") }",
        "pick(\"red\")",
    ] {
        assert_eq!(
            told_with(STRICT, CODE, &format!("export const a = {code};\n")),
            vec![],
            "{code}"
        );
    }
}

#[test]
fn a_literal_color_in_a_call_is_reported_with_the_option_and_without() {
    for given in ["#fff", "'#fff'", "1px solid #fff"] {
        let text = format!("export const a = {{ color: pick(\"{given}\") }};\n");
        let expected = [("literal".to_owned(), "#fff".to_owned())];
        assert_eq!(told_with(OPTIONS, CODE, &text), expected, "{given}");
        assert_eq!(told_with(STRICT, CODE, &text), expected, "{given}");
    }
}

#[test]
fn a_color_made_from_another_is_reported_when_the_project_wants_it() {
    let made = |name: &str| ("made".to_owned(), name.to_owned());
    for (path, text, expected) in [
        (
            SHEET,
            "a { color: hsl(var(--accent)); }",
            vec![made("hsl(var(--accent))")],
        ),
        (
            SHEET,
            ":root { --a: rgb(from var(--b) r g b); }",
            vec![made("rgb(from var(--b) r g b)")],
        ),
        (
            "src/app/a.scss",
            "a { @include tone(rgba($main, 0.5)); }",
            vec![made("rgba($main, 0.5)")],
        ),
        (
            CODE,
            "export const a = \"hsl(var(--accent))\";\n",
            vec![made("hsl(var(--accent))")],
        ),
        (
            CODE,
            "export const a = <p className=\"mt-2 bg-[color-mix(in_oklab,var(--a)_50%,transparent)]\" />;\n",
            vec![made("color-mix(in_oklab,var(--a)_50%,transparent)")],
        ),
        (
            CODE,
            "export const a = `hsl(${hue} 50% 50%)`;\n",
            vec![made("hsl(…")],
        ),
        (
            CODE,
            "export const a = \"hsl(\" + hue + \" 50% 50%)\";\n",
            vec![made("hsl(…")],
        ),
        (
            CODE,
            "export const a = width + \"px solid hsl(\" + hue + \" 50% 50%)\";\n",
            vec![made("hsl(…")],
        ),
        (
            CODE,
            "export const a = (width + \"px solid hsl(\") + hue;\n",
            vec![made("hsl(…")],
        ),
        (
            CODE,
            "export const a = `${width}px solid hsl(` + hue + \" 50% 50%)\";\n",
            vec![made("hsl(…")],
        ),
        (
            CODE,
            "export const a = `hsl(-${turn}deg 50% 50%)`;\n",
            vec![made("hsl(-…")],
        ),
        (
            CODE,
            "export const a = \"hsl(-\" + turn + \"deg 50% 50%)\";\n",
            vec![made("hsl(-…")],
        ),
        (
            "src/app/a.scss",
            "a { color: hsl(-$turn, 50%, 50%); }",
            vec![made("hsl(-$turn, 50%, 50%)")],
        ),
        (
            "src/app/a.less",
            "a { color: hsl(-@turn, 50%, 50%); }",
            vec![made("hsl(-@turn, 50%, 50%)")],
        ),
        // The meanings hold no shade of their own.
        (
            MEANINGS.0,
            ":root { --soft: rgb(from var(--raw-red-500) r g b / 50%); }",
            vec![made("rgb(from var(--raw-red-500) r g b / 50%)")],
        ),
    ] {
        assert_eq!(told_with(STRICT, path, text), expected, "{text}");
        assert_eq!(told_with(OPTIONS, path, text), vec![], "{text}");
    }
}

#[test]
fn a_made_color_stands_beside_the_literal_one_in_it_and_names_the_values() {
    let literal = |name: &str| ("literal".to_owned(), name.to_owned());
    let made = |name: &str| ("made".to_owned(), name.to_owned());
    // A literal color inside keeps its own finding.
    assert_eq!(
        told_with(
            STRICT,
            SHEET,
            "a { color: color-mix(in srgb, #fff 10%, var(--a)); }"
        ),
        [
            literal("#fff"),
            made("color-mix(in srgb, #fff 10%, var(--a))"),
        ]
    );
    for (path, text) in [
        (SHEET, "a { color: var(--accent); }"),
        (SHEET, "a { color: light-dark(var(--a), var(--b)); }"),
        (SHEET, "a { width: calc(var(--a) + 1px); }"),
        (
            SHEET,
            "/* hsl(var(--a)) */ a { content: \"hsl(var(--a))\"; }",
        ),
        ("src/app/a.scss", "a { color: color($main); }"),
        (CODE, "export const a = \"a color(s)\";\n"),
        (CODE, "export const a = width + \" hsl(\";\n"),
        (CODE, "export const a = `${width} hsl(`;\n"),
        (PALETTE.0, ":root { --a: #111; --b: hsl(var(--a)); }"),
    ] {
        let found = run_raw(
            "colors",
            STRICT,
            r#"{ "pack": "react-vite" }"#,
            &if path == PALETTE.0 {
                vec![(path, text)]
            } else {
                vec![PALETTE, (path, text)]
            },
        )
        .expect("the rule runs");
        assert!(
            found.iter().all(|finding| finding.aspect == "input"),
            "{text}: {found:?}"
        );
    }
    let found = run_raw(
        "colors",
        STRICT,
        r#"{ "pack": "react-vite" }"#,
        &[
            PALETTE,
            MEANINGS,
            (SHEET, "a {\n  color: hsl(var(--a));\n}\n"),
        ],
    )
    .expect("the rule runs");
    assert_eq!(rows(&found), [row("made", SHEET, Some(2))]);
    assert_eq!(
        found[0].message,
        "src/shared/ui/card/card.module.css makes the color hsl(var(--a)) from another one; colors stand in src/shared/theme/palette.css"
    );
    assert_eq!(
        found[0].help.as_deref(),
        Some("give the shade a name in src/shared/theme/palette.css and use the name")
    );
}
