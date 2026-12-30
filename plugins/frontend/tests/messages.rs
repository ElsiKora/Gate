//! `frontend/messages` against synthetic trees: what it says when it reads no message, its two
//! layouts, how a call names an area, and the files a layout does not read. The comparison of
//! locales and keys in the layout of one file per locale is tested in `code.rs`.

mod support;

use gate_sdk::Finding;

use support::{run_on_change, run_raw};

const NEXT: &str = "nextjs";
const VITE: &str = "react-vite";
const START: &str = "tanstack-start";
const LIBRARY: &str = "react-library";

/// The option that chooses one file per locale and area.
const AREAS: &str = r#"{ "layout": "area-files" }"#;

/// A component, the file most trees here call their translation function in.
const HOME: &str = "src/widgets/home/ui/home.tsx";

/// The findings of the rule, in the order it reports them.
fn found(pack: &str, options: &str, files: &[(&str, &str)]) -> Vec<Finding> {
    run_raw(
        "messages",
        options,
        &format!(r#"{{ "pack": "{pack}" }}"#),
        files,
    )
    .expect("the rule runs")
}

/// The messages of the findings, sorted.
fn texts(pack: &str, options: &str, files: &[(&str, &str)]) -> Vec<String> {
    let mut texts: Vec<String> = found(pack, options, files)
        .into_iter()
        .map(|finding| finding.message)
        .collect();
    texts.sort();
    texts
}

/// The aspect, target, message and help of the one finding.
fn only(pack: &str, options: &str, files: &[(&str, &str)]) -> [String; 4] {
    let mut findings = found(pack, options, files);
    assert_eq!(findings.len(), 1, "{findings:?}");
    let finding = findings.remove(0);
    [
        finding.aspect,
        finding.target.unwrap_or_default(),
        finding.message,
        finding.help.unwrap_or_default(),
    ]
}

/// A component that runs `body` with react-i18next's hook in scope.
fn home(body: &str) -> String {
    format!(
        "import {{ useTranslation }} from \"react-i18next\";\nexport function Home({{ name, rest }}: Props) {{\n{body}\n  return null;\n}}\n"
    )
}

#[test]
fn an_app_without_translations_has_no_finding() {
    for (pack, types) in [
        (VITE, "import type { i18n } from \"i18next\";\n"),
        (START, "import { type TFunction } from \"i18next\";\n"),
        (NEXT, "import type { Locale } from \"next-intl\";\n"),
        (LIBRARY, "export type { TFunction } from \"i18next\";\n"),
    ] {
        let library = if pack == NEXT { "next-intl" } else { "i18next" };
        let test = format!("import {{ createInstance }} from \"{library}\";\n");
        let files = [
            ("src/shared/lib/plain.ts", "export const plain = 1;\n"),
            ("src/shared/lib/types.ts", types),
            ("src/shared/lib/plain.test.ts", test.as_str()),
            ("src/shared/lib/plain.stories.tsx", test.as_str()),
            // Another package whose name starts the same way.
            (
                "src/shared/lib/other.ts",
                "import other from \"i18next-something\";\nimport more from \"next-intl-something\";\n",
            ),
        ];
        assert_eq!(texts(pack, "{}", &files), Vec::<String>::new(), "{pack}");
        assert_eq!(texts(pack, AREAS, &files), Vec::<String>::new(), "{pack}");
    }
}

#[test]
fn an_app_that_imports_the_library_and_has_no_messages_is_reported() {
    let i18n = "src/shared/i18n/i18n.ts";
    let create =
        "import { createInstance } from \"i18next\";\nexport const words = createInstance();\n";
    for pack in [VITE, START] {
        assert_eq!(
            only(pack, "{}", &[(i18n, create)]),
            [
                "locale-keys",
                "src/shared/i18n/messages",
                "src/shared/i18n/messages/ has no en.json, the base locale",
                "src/shared/i18n/i18n.ts imports i18next: write the messages of en in src/shared/i18n/messages/en.json, or turn the rule off when the messages are not in this repository",
            ]
        );
    }
    assert_eq!(
        only(VITE, AREAS, &[(i18n, create)]),
        [
            "locale-keys",
            "src/shared/i18n/messages",
            "src/shared/i18n/messages/ has no en/, the base locale",
            "src/shared/i18n/i18n.ts imports i18next: write the messages of en in src/shared/i18n/messages/en/<area>.json, or turn the rule off when the messages are not in this repository",
        ]
    );
    // Messages in a place the standard does not know are not read.
    let public = [(i18n, create), ("public/locales/en/home.json", "{}")];
    assert_eq!(
        texts(VITE, "{}", &public),
        ["src/shared/i18n/messages/ has no en.json, the base locale"]
    );
    let card = home("");
    assert_eq!(
        texts(
            LIBRARY,
            r#"{ "base-locale": "de" }"#,
            &[("src/ui/card.tsx", card.as_str())]
        ),
        ["src/i18n/messages/ has no de.json, the base locale"]
    );
}

#[test]
fn the_help_names_the_first_importer_in_path_order() {
    // The rule reads src/ before app/ and the root files; the help follows the paths.
    let widget = (
        HOME,
        "import { useTranslations } from \"next-intl\";\nexport const use = useTranslations;\n",
    );
    let page = (
        "app/page.tsx",
        "import { getTranslations } from \"next-intl/server\";\nexport const get = getTranslations;\n",
    );
    for files in [[widget, page], [page, widget]] {
        let [_, _, _, help] = only(NEXT, "{}", &files);
        assert!(
            help.starts_with("app/page.tsx imports next-intl/server: "),
            "{help}"
        );
    }
    let [_, _, _, help] = only(NEXT, "{}", &[widget]);
    assert!(
        help.starts_with(&format!("{HOME} imports next-intl: ")),
        "{help}"
    );
}

#[test]
fn a_run_on_a_change_reports_what_a_run_on_the_whole_tree_does() {
    let code = home("  const { t } = useTranslation();\n  t(\"gone\");");
    let missing = [(HOME, code.as_str()), ("README.md", "")];
    let unknown = [
        (HOME, code.as_str()),
        ("README.md", ""),
        (
            "src/shared/i18n/messages/en.json",
            r#"{ "title": "Title" }"#,
        ),
    ];
    let on = |files: &[(&str, &str)], changed: Option<&[&str]>| {
        run_on_change(
            "messages",
            "{}",
            r#"{ "pack": "react-vite" }"#,
            files,
            changed,
        )
        .expect("the rule runs")
    };
    for files in [&missing[..], &unknown[..]] {
        let whole = on(files, None);
        assert_eq!(whole.len(), 1, "{whole:?}");
        assert_eq!(on(files, Some(&["README.md"])), whole);
        assert_eq!(on(files, Some(&[])), whole);
    }
}

#[test]
fn locale_files_reports_what_it_does_not_read() {
    let code = home("");
    // The base locale is there in the other layout: one finding says it, not two.
    let areas = [
        (HOME, code.as_str()),
        (
            "src/shared/i18n/messages/en/home.json",
            r#"{ "title": "Home" }"#,
        ),
        (
            "src/shared/i18n/messages/en/common.json",
            r#"{ "save": "Save" }"#,
        ),
        (
            "src/shared/i18n/messages/de/home.json",
            r#"{ "title": "Start" }"#,
        ),
    ];
    assert_eq!(
        texts(VITE, "{}", &areas),
        [
            "src/shared/i18n/messages/de/ is not read: messages are src/shared/i18n/messages/<locale>.json",
            "src/shared/i18n/messages/en/ is not read: messages are src/shared/i18n/messages/<locale>.json",
        ]
    );
    assert_eq!(
        only(VITE, "{}", &areas[..3])[..],
        [
            "unread",
            "src/shared/i18n/messages/en",
            "src/shared/i18n/messages/en/ is not read: messages are src/shared/i18n/messages/<locale>.json",
            "write its messages in src/shared/i18n/messages/<locale>.json, or set layout = \"area-files\" for one file per locale and area, src/shared/i18n/messages/<locale>/<area>.json",
        ]
    );

    let missing = "src/shared/i18n/messages/ has no en.json, the base locale";
    let readme = "src/shared/i18n/messages/README.md is not read: messages are src/shared/i18n/messages/<locale>.json";
    // Any file of the folder says that messages are expected, with or without an importer.
    for files in [
        &[
            ("src/shared/i18n/messages/README.md", ""),
            (HOME, code.as_str()),
        ][..],
        &[("src/shared/i18n/messages/README.md", "")][..],
    ] {
        assert_eq!(texts(VITE, "{}", files), [missing, readme]);
    }
    // A name that starts with a dot is a tool's, not a file of the folder.
    let kept = ("src/shared/i18n/messages/.gitkeep", "");
    assert_eq!(texts(VITE, "{}", &[kept]), Vec::<String>::new());
    assert_eq!(texts(VITE, "{}", &[kept, (HOME, code.as_str())]), [missing]);

    let beside = [
        ("src/shared/i18n/messages/en.json", "{}"),
        ("src/shared/i18n/messages/index.ts", "export {};\n"),
    ];
    assert_eq!(
        only(VITE, "{}", &beside),
        [
            "unread",
            "src/shared/i18n/messages/index.ts",
            "src/shared/i18n/messages/index.ts is not read: messages are src/shared/i18n/messages/<locale>.json",
            "write its messages as JSON in src/shared/i18n/messages/<locale>.json, or move it out of src/shared/i18n/messages/",
        ]
    );
}

#[test]
fn a_missing_base_beside_other_locales_keeps_its_finding() {
    let help =
        "add the base locale's messages, or set base-locale to the locale the app is written in";
    assert_eq!(
        only(VITE, "{}", &[("src/shared/i18n/messages/de.json", "{}")]),
        [
            "locale-keys",
            "src/shared/i18n/messages",
            "src/shared/i18n/messages/ has no en.json, the base locale",
            help,
        ]
    );
    assert_eq!(
        only(
            VITE,
            AREAS,
            &[("src/shared/i18n/messages/de/home.json", "{}")]
        ),
        [
            "locale-keys",
            "src/shared/i18n/messages",
            "src/shared/i18n/messages/ has no en/, the base locale",
            help,
        ]
    );
}

#[test]
fn an_unread_file_below_the_base_locale_does_not_hide_that_it_is_missing() {
    let missing = "src/shared/i18n/messages/ has no en/, the base locale";
    let form = "is not read: messages are src/shared/i18n/messages/<locale>/<area>.json";
    let de = (
        "src/shared/i18n/messages/de/home.json",
        r#"{ "title": "Start" }"#,
    );
    for (path, named) in [
        ("src/shared/i18n/messages/en/README.md", "en/README.md"),
        ("src/shared/i18n/messages/en/home.ts", "en/home.ts"),
        ("src/shared/i18n/messages/en/user/form.json", "en/user/"),
    ] {
        assert_eq!(
            texts(VITE, AREAS, &[de, (path, "")]),
            [
                missing.to_owned(),
                format!("src/shared/i18n/messages/{named} {form}"),
            ]
        );
    }
}

#[test]
fn a_base_locale_without_a_message_is_missing_when_the_code_translates() {
    let code = home("  const { t } = useTranslation();\n  t(\"title\");");
    let importer = (HOME, code.as_str());
    let de = (
        "src/shared/i18n/messages/de.json",
        r#"{ "title": "Titel" }"#,
    );
    let help = "src/widgets/home/ui/home.tsx imports react-i18next: write the messages of en in src/shared/i18n/messages/en.json, or turn the rule off when the messages are not in this repository";
    for empty in ["{}", r#"{ "home": {} }"#] {
        let en = ("src/shared/i18n/messages/en.json", empty);
        // One finding for the locale, none for each message it lacks.
        assert_eq!(
            only(VITE, "{}", &[importer, en, de]),
            [
                "locale-keys",
                "src/shared/i18n/messages",
                "src/shared/i18n/messages/en.json holds no message of the base locale",
                help,
            ]
        );
        assert_eq!(texts(VITE, "{}", &[en]), Vec::<String>::new());
        assert_eq!(
            texts(VITE, "{}", &[en, de]),
            [
                "src/shared/i18n/messages/de.json has the message title, which src/shared/i18n/messages/en.json lacks"
            ]
        );
    }

    let home_area = ("src/shared/i18n/messages/en/home.json", "{}");
    let common = ("src/shared/i18n/messages/en/common.json", "{}");
    let plain = home("");
    let importer = (HOME, plain.as_str());
    assert_eq!(
        texts(VITE, AREAS, &[importer, home_area, common]),
        ["src/shared/i18n/messages/en/ holds no message of the base locale"]
    );
    // One area with a message is enough.
    let common = (common.0, r#"{ "save": "Save" }"#);
    assert_eq!(
        texts(VITE, AREAS, &[importer, home_area, common]),
        Vec::<String>::new()
    );
}

/// The messages of the i18next trees below, one file per area.
const I18NEXT: [(&str, &str); 3] = [
    (
        "src/shared/i18n/messages/en/common.json",
        r#"{ "save": "Save" }"#,
    ),
    (
        "src/shared/i18n/messages/en/home.json",
        r#"{ "title": "Home", "item_one": "Item", "item_other": "Items", "form": { "name": "Name" } }"#,
    ),
    (
        "src/shared/i18n/messages/en/translation.json",
        r#"{ "app": "App", "Save it: now": "Save it" }"#,
    ),
];

/// The keys the rule does not find, of a component that runs `body` over [`I18NEXT`].
fn unknown(options: &str, body: &str) -> Vec<String> {
    let code = home(body);
    let mut files = I18NEXT.to_vec();
    files.push((HOME, code.as_str()));
    let start = format!("{HOME} shows the message ");
    texts(VITE, options, &files)
        .iter()
        .map(|text| {
            text.strip_prefix(&start)
                .and_then(|rest| rest.strip_suffix(", which src/shared/i18n/messages/en/ lacks"))
                .unwrap_or(text)
                .to_owned()
        })
        .collect()
}

#[test]
fn area_files_finds_the_area_an_i18next_call_names() {
    let none = Vec::<String>::new();
    for body in [
        "  const { t } = useTranslation(\"home\");\n  t(\"title\");\n  t(\"form.name\");\n  t(\"item\", { count: 2 });",
        "  const { t } = useTranslation(\"home\");\n  t(\"common:save\");\n  t(\"save\", { ns: \"common\" });",
        "  const { t } = useTranslation([\"common\", \"home\"]);\n  t(\"save\");\n  t(\"home:title\");",
        "  const { t } = useTranslation(\"home\", { keyPrefix: \"form\" });\n  t(\"name\");",
        "  const { t } = useTranslation();\n  t(\"app\");\n  t(\"Save it: now\");",
        "  const { t } = useTranslation(undefined);\n  t(\"app\");",
        "  const { t } = useTranslation(null);\n  t(\"app\");",
        "  const { t } = useTranslation([]);\n  t(\"app\");",
        // A call's own prefix replaces the hook's, and an empty one takes it away.
        "  const { t } = useTranslation(\"home\", { keyPrefix: \"form\" });\n  t(\"common:save\", { keyPrefix: \"\" });\n  t(\"title\", { keyPrefix: \"\" });",
        "  const { t } = useTranslation(\"home\", { keyPrefix: \"other\" });\n  t(\"name\", { keyPrefix: \"form\" });",
        "  const { t } = useTranslation(\"home\", { keyPrefix: \"form\" });\n  t(\"name\", { keyPrefix: undefined });",
        // i18next searches each area of a list, and takes the options after a default text too.
        "  const { t } = useTranslation();\n  t(\"title\", { ns: [\"common\", \"home\"] });",
        "  const { t } = useTranslation(\"home\");\n  t(\"save\", \"Save\", { ns: \"common\" });\n  t(\"item\", `${name} items`, { count: 2 });",
        "  const { t } = useTranslation(\"home\");\n  t(\"save\", ({ ns: \"common\" } as const));",
    ] {
        assert_eq!(unknown(AREAS, body), none, "{body}");
    }

    for (body, key) in [
        (
            "  const { t } = useTranslation(\"home\");\n  t(\"gone\");",
            "home:gone",
        ),
        (
            "  const { t } = useTranslation(\"home\");\n  t(\"save\");",
            "home:save",
        ),
        (
            "  const { t } = useTranslation(\"home\");\n  t(\"gone:save\");",
            "gone:save",
        ),
        (
            "  const { t } = useTranslation(\"home\");\n  t(\"title\", { ns: \"common\" });",
            "common:title",
        ),
        (
            "  const { t } = useTranslation();\n  t(\"gone\", { ns: [\"home\", \"common\"] });",
            "home:gone",
        ),
        (
            "  const { t } = useTranslation(\"home\");\n  t(\"name\", { keyPrefix: \"other\" });",
            "home:other.name",
        ),
        (
            "  const { t } = useTranslation(\"home\");\n  t(\"gone\", \"Gone\");",
            "home:gone",
        ),
        // react-i18next searches the first of a list alone.
        (
            "  const { t } = useTranslation([\"common\", \"home\"]);\n  t(\"title\");",
            "common:title",
        ),
        // i18next puts the prefix before the area, so the message is not found.
        (
            "  const { t } = useTranslation(\"home\", { keyPrefix: \"form\" });\n  t(\"home:title\");",
            "form.home:title",
        ),
        (
            "  const { t } = useTranslation();\n  t(\"title\");",
            "translation:title",
        ),
        (
            "  const { t } = useTranslation();\n  t(\"Well, no: really\");",
            "translation:Well, no: really",
        ),
    ] {
        assert_eq!(unknown(AREAS, body), [key], "{body}");
    }
}

#[test]
fn area_files_reads_the_default_and_the_fallback_areas_of_the_options() {
    let save = "  const { t } = useTranslation(\"home\");\n  t(\"save\");\n  t(\"gone\");";
    let fallback = r#"{ "layout": "area-files", "fallback-areas": ["common"] }"#;
    assert_eq!(unknown(fallback, save), ["home:gone"]);

    let plain = "  const { t } = useTranslation();\n  t(\"save\");\n  t(\"app\");";
    let default = r#"{ "layout": "area-files", "default-area": "common" }"#;
    assert_eq!(unknown(default, plain), ["common:app"]);
}

#[test]
fn a_call_whose_namespace_or_prefix_is_no_literal_is_not_read() {
    let none = Vec::<String>::new();
    for body in [
        "  const { t } = useTranslation(name);\n  t(\"gone\");",
        "  const { t } = useTranslation([name]);\n  t(\"gone\");",
        "  const { t } = useTranslation(\"home\", { keyPrefix: name });\n  t(\"gone\");",
        "  const { t } = useTranslation(\"home\", { ...rest });\n  t(\"gone\");",
        "  const { t } = useTranslation(\"home\", rest);\n  t(\"gone\");",
    ] {
        assert_eq!(unknown(AREAS, body), none, "{body}");
    }
    // The key itself names its area.
    let named = "  const { t } = useTranslation(name);\n  t(\"common:gone\");";
    assert_eq!(unknown(AREAS, named), ["common:gone"]);

    // One file per locale is one area: only the prefix decides there, and `undefined` is none.
    let code =
        home("  const { t } = useTranslation(undefined, { keyPrefix: name });\n  t(\"gone\");");
    let read =
        home("  const { t } = useTranslation(name, { keyPrefix: undefined });\n  t(\"lost\");");
    let files = [
        (
            "src/shared/i18n/messages/en.json",
            r#"{ "title": "Title" }"#,
        ),
        (HOME, code.as_str()),
        ("src/widgets/other/ui/other.tsx", read.as_str()),
    ];
    assert_eq!(
        texts(VITE, "{}", &files),
        [
            "src/widgets/other/ui/other.tsx shows the message lost, which src/shared/i18n/messages/en.json lacks"
        ]
    );

    // A call's own prefix counts in one file per locale too.
    let own = home(
        "  const { t } = useTranslation(undefined, { keyPrefix: \"form\" });\n  t(\"title\", { keyPrefix: \"\" });\n  t(\"title\");\n  t(\"gone\", rest);",
    );
    let files = [
        (
            "src/shared/i18n/messages/en.json",
            r#"{ "title": "Title" }"#,
        ),
        (HOME, own.as_str()),
    ];
    assert_eq!(
        texts(VITE, "{}", &files),
        [
            "src/widgets/home/ui/home.tsx shows the message form.gone, which src/shared/i18n/messages/en.json lacks",
            "src/widgets/home/ui/home.tsx shows the message form.title, which src/shared/i18n/messages/en.json lacks",
        ]
    );

    let next = [
        (
            "src/shared/i18n/messages/en.json",
            r#"{ "Home": { "title": "Title" } }"#,
        ),
        (
            HOME,
            "import { useTranslations } from \"next-intl\";\nexport function Home({ name }: Props) {\n  const t = useTranslations(name);\n  const all = useTranslations();\n  all(\"Home.lost\", name);\n  return t(\"gone\");\n}\n",
        ),
        (
            "app/page.tsx",
            "import { getTranslations } from \"next-intl/server\";\nexport default async function Page({ locale, namespace }: Props) {\n  const t = await getTranslations({ locale, namespace });\n  const plain = await getTranslations({ locale });\n  plain(\"lost\");\n  const whole = await getTranslations(namespace);\n  whole(\"gone\");\n  return t(\"gone\");\n}\n",
        ),
    ];
    assert_eq!(
        texts(NEXT, "{}", &next),
        [
            "app/page.tsx shows the message lost, which src/shared/i18n/messages/en.json lacks",
            "src/widgets/home/ui/home.tsx shows the message Home.lost, which src/shared/i18n/messages/en.json lacks",
        ]
    );
}

/// The forms of call options the rule does not see, over a `t` of the area `home`.
const OPEN: [&str; 6] = [
    "rest",
    "{ ...rest }",
    "\"Text\", rest",
    "{ keyPrefix: name }",
    "{ ns: name }",
    "{ ns: [\"common\", name] }",
];

#[test]
fn a_call_with_options_the_rule_does_not_see_is_reported_only_for_a_key_no_message_has() {
    let call = |key: &str, options: &str| {
        format!("  const {{ t }} = useTranslation(\"home\");\n  t(\"{key}\", {options});")
    };
    for options in OPEN {
        // In its area, in another, a plural, below a prefix, an object of messages, with an area.
        for key in [
            "title",
            "save",
            "item",
            "name",
            "form",
            "gone:title",
            "Save it: now",
        ] {
            assert_eq!(
                unknown(AREAS, &call(key, options)),
                Vec::<String>::new(),
                "{key} {options}"
            );
        }
        // No message has it: a part of a word is no key.
        for (key, reported) in [
            ("titel", "home:titel"),
            ("ame", "home:ame"),
            ("nam", "home:nam"),
            ("form.title", "home:form.title"),
            ("common:gone", "common:gone"),
        ] {
            assert_eq!(
                unknown(AREAS, &call(key, options)),
                [reported],
                "{key} {options}"
            );
        }
    }

    let code = home(
        "  const { t } = useTranslation();\n  t(\"title\", rest);\n  t(\"gift\", { ...rest });\n  t(\"titel\", rest);\n  t(\"titel\", { ns: name });",
    );
    let files = [
        (
            "src/shared/i18n/messages/en.json",
            r#"{ "home": { "title": "Home" }, "gift_male": "His gift" }"#,
        ),
        (HOME, code.as_str()),
    ];
    assert_eq!(
        texts(VITE, "{}", &files),
        ["src/widgets/home/ui/home.tsx shows the message titel, which src/shared/i18n/messages/en.json lacks";
            2]
    );
}

#[test]
fn area_files_compares_each_area_with_the_base_locale() {
    let files = [
        (
            "src/shared/i18n/messages/en/common.json",
            r#"{ "save": "Save" }"#,
        ),
        (
            "src/shared/i18n/messages/en/home.json",
            r#"{ "title": "Home", "lead": "Welcome", "item_one": "Item", "item_other": "Items" }"#,
        ),
        (
            "src/shared/i18n/messages/pl/extra.json",
            r#"{ "a": "a", "b": "b" }"#,
        ),
        (
            "src/shared/i18n/messages/pl/home.json",
            r#"{ "title": " ", "more": "x", "item_one": "x", "item_few": "x", "item_many": "x" }"#,
        ),
    ];
    let mut rows: Vec<(String, String, String)> = found(VITE, AREAS, &files)
        .into_iter()
        .map(|finding| {
            (
                finding.aspect,
                finding.target.unwrap_or_default(),
                finding.message,
            )
        })
        .collect();
    rows.sort();
    let rows: Vec<(&str, &str, &str)> = rows
        .iter()
        .map(|(aspect, target, text)| (aspect.as_str(), target.as_str(), text.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            (
                "empty",
                "src/shared/i18n/messages/pl/home.json#title",
                "src/shared/i18n/messages/pl/home.json has the empty message title",
            ),
            (
                "locale-keys",
                "src/shared/i18n/messages/pl#common.json",
                "src/shared/i18n/messages/pl/ has no common.json, an area of src/shared/i18n/messages/en/",
            ),
            (
                "locale-keys",
                "src/shared/i18n/messages/pl/extra.json",
                "src/shared/i18n/messages/pl/extra.json is an area that src/shared/i18n/messages/en/ lacks",
            ),
            (
                "locale-keys",
                "src/shared/i18n/messages/pl/home.json#lead",
                "src/shared/i18n/messages/pl/home.json lacks the message lead of src/shared/i18n/messages/en/home.json",
            ),
            (
                "locale-keys",
                "src/shared/i18n/messages/pl/home.json#more",
                "src/shared/i18n/messages/pl/home.json has the message more, which src/shared/i18n/messages/en/home.json lacks",
            ),
        ]
    );
}

#[test]
fn area_files_spreads_next_intl_s_files_into_one_object() {
    let code = "import { useTranslations } from \"next-intl\";\nexport function Home() {\n  const t = useTranslations(\"Home\");\n  const login = useTranslations(\"Login\");\n  login(\"title\");\n  login(\"gone\");\n  return t(\"title\");\n}\n";
    let files = [
        (HOME, code),
        (
            "src/shared/i18n/messages/en/login.json",
            r#"{ "Login": { "title": "Log in" } }"#,
        ),
        (
            "src/shared/i18n/messages/en/start.json",
            r#"{ "Home": { "title": "Home" } }"#,
        ),
    ];
    assert_eq!(
        texts(NEXT, AREAS, &files),
        [
            "src/widgets/home/ui/home.tsx shows the message Login.gone, which src/shared/i18n/messages/en/ lacks"
        ]
    );

    let twice = [
        (
            "src/shared/i18n/messages/en/login.json",
            r#"{ "Shared": { "save": "Save" } }"#,
        ),
        (
            "src/shared/i18n/messages/en/start.json",
            r#"{ "Shared": { "close": "Close" } }"#,
        ),
    ];
    assert_eq!(
        only(NEXT, AREAS, &twice)[..3],
        [
            "duplicate",
            "src/shared/i18n/messages/en/start.json#Shared",
            "src/shared/i18n/messages/en/start.json has the key Shared, which src/shared/i18n/messages/en/login.json has too",
        ]
    );
    let mut thrice = twice.to_vec();
    thrice.push((
        "src/shared/i18n/messages/en/user.json",
        r#"{ "Shared": { "open": "Open" } }"#,
    ));
    assert_eq!(
        texts(NEXT, AREAS, &thrice),
        [
            "src/shared/i18n/messages/en/start.json has the key Shared, which src/shared/i18n/messages/en/login.json has too",
            "src/shared/i18n/messages/en/user.json has the key Shared, which src/shared/i18n/messages/en/login.json has too",
        ]
    );
    // Each locale is an object of its own.
    let other = [
        (
            "src/shared/i18n/messages/de/a.json",
            r#"{ "One": { "x": "x" } }"#,
        ),
        (
            "src/shared/i18n/messages/de/b.json",
            r#"{ "One": { "y": "y" } }"#,
        ),
        (
            "src/shared/i18n/messages/en/a.json",
            r#"{ "One": { "x": "x" } }"#,
        ),
        (
            "src/shared/i18n/messages/en/b.json",
            r#"{ "Two": { "y": "y" } }"#,
        ),
    ];
    let duplicates: Vec<String> = found(NEXT, AREAS, &other)
        .into_iter()
        .filter(|finding| finding.aspect == "duplicate")
        .map(|finding| finding.message)
        .collect();
    assert_eq!(
        duplicates,
        [
            "src/shared/i18n/messages/de/b.json has the key One, which src/shared/i18n/messages/de/a.json has too"
        ]
    );
    // An i18next area is a namespace of its own.
    assert_eq!(texts(VITE, AREAS, &twice), Vec::<String>::new());
}

#[test]
fn area_files_reports_what_it_does_not_read() {
    let form = "is not read: messages are src/shared/i18n/messages/<locale>/<area>.json";
    let files = [
        ("src/shared/i18n/messages/README.md", ""),
        ("src/shared/i18n/messages/de.json", "{}"),
        ("src/shared/i18n/messages/en/home.json", "{}"),
        ("src/shared/i18n/messages/en/home.ts", "export {};\n"),
        ("src/shared/i18n/messages/en/user/form.json", "{}"),
        ("src/shared/i18n/messages/en/user/list/row.json", "{}"),
    ];
    assert_eq!(
        texts(VITE, AREAS, &files),
        [
            format!("src/shared/i18n/messages/README.md {form}"),
            format!("src/shared/i18n/messages/de.json {form}"),
            format!("src/shared/i18n/messages/en/home.ts {form}"),
            format!("src/shared/i18n/messages/en/user/ {form}"),
        ]
    );

    // The base locale is there in the other layout: one finding says it.
    let code = home("");
    let flat = [
        (HOME, code.as_str()),
        ("src/shared/i18n/messages/en.json", "{}"),
    ];
    assert_eq!(
        only(VITE, AREAS, &flat),
        [
            "unread".to_owned(),
            "src/shared/i18n/messages/en.json".to_owned(),
            format!("src/shared/i18n/messages/en.json {form}"),
            "split its messages into src/shared/i18n/messages/en/<area>.json, or set layout = \"locale-files\" for one file per locale".to_owned(),
        ]
    );
}

#[test]
fn a_messages_file_that_is_no_object_is_reported() {
    let flat = [
        ("src/shared/i18n/messages/en.json", "[]"),
        ("src/shared/i18n/messages/de.json", r#"{ "a": "a" }"#),
    ];
    assert_eq!(
        only(VITE, "{}", &flat)[..3],
        [
            "unread",
            "src/shared/i18n/messages/en.json",
            "src/shared/i18n/messages/en.json holds no messages: its JSON is not an object",
        ]
    );
    // The file is the fault, not each message the code asks of it.
    let code = home("  const { t } = useTranslation();\n  t(\"title\");\n  t(\"lead\");");
    assert_eq!(
        texts(VITE, "{}", &[flat[0], (HOME, code.as_str())]),
        ["src/shared/i18n/messages/en.json holds no messages: its JSON is not an object"]
    );
    let code =
        home("  const { t } = useTranslation(\"home\");\n  t(\"title\");\n  t(\"common:gone\");");
    let broken = [
        (
            "src/shared/i18n/messages/en/common.json",
            r#"{ "save": "Save" }"#,
        ),
        ("src/shared/i18n/messages/en/home.json", "[]"),
        (HOME, code.as_str()),
    ];
    assert_eq!(
        texts(VITE, AREAS, &broken),
        [
            "src/shared/i18n/messages/en/home.json holds no messages: its JSON is not an object",
            "src/widgets/home/ui/home.tsx shows the message common:gone, which src/shared/i18n/messages/en/ lacks",
        ]
    );
    let areas = [
        ("src/shared/i18n/messages/en/home.json", r#"{ "a": "a" }"#),
        ("src/shared/i18n/messages/de/home.json", r#""a""#),
    ];
    assert_eq!(
        texts(VITE, AREAS, &areas),
        ["src/shared/i18n/messages/de/home.json holds no messages: its JSON is not an object"]
    );
}

#[test]
fn the_options_about_areas_need_a_layout_and_a_pack_that_read_them() {
    let error = |pack: &str, options: &str| {
        run_raw(
            "messages",
            options,
            &format!(r#"{{ "pack": "{pack}" }}"#),
            &[],
        )
        .expect_err("the options contradict each other")
    };
    for (pack, options, name) in [
        (VITE, r#"{ "default-area": "common" }"#, "default-area"),
        (
            NEXT,
            r#"{ "layout": "area-files", "fallback-areas": [] }"#,
            "fallback-areas",
        ),
    ] {
        let error = error(pack, options);
        assert!(error.is_config(), "{}", error.message());
        assert!(
            error.message().contains(&format!(
                "option {name} is read only with layout = \"area-files\" in a pack that translates with i18next"
            )),
            "{}",
            error.message()
        );
    }
    for options in [
        r#"{ "layout": "area-files", "default-area": "" }"#,
        r#"{ "layout": "area-files", "fallback-areas": ["common", ""] }"#,
    ] {
        let error = error(VITE, options);
        assert!(error.is_config(), "{}", error.message());
        assert!(
            error.message().contains("has an empty name"),
            "{}",
            error.message()
        );
    }
    let layout = error(VITE, r#"{ "layout": "areas" }"#);
    assert!(layout.is_config(), "{}", layout.message());
    assert!(
        layout.message().contains("area-files"),
        "{}",
        layout.message()
    );
}

#[test]
fn an_app_that_must_have_messages_is_reported_without_an_importer() {
    let help = |folder: &str, place: &str| {
        format!(
            "option required is true: write the messages of en in {folder}/{place}, set base-locale when the app is written in another language, or remove the option when the app needs no messages"
        )
    };
    let code = home("  const { t } = useTranslation();\n  t(\"title\");");
    let importer = (HOME, code.as_str());
    let app = "src/shared/i18n/messages";
    for (pack, folder) in [
        (VITE, app),
        (START, app),
        (NEXT, app),
        (LIBRARY, "src/i18n/messages"),
    ] {
        for (options, base, place, file) in [
            (r#"{ "required": true }"#, "en.json", "en.json", "en.json"),
            (
                r#"{ "required": true, "layout": "area-files" }"#,
                "en/",
                "en/<area>.json",
                "en/home.json",
            ),
        ] {
            let missing = format!("{folder}/ has no {base}, the base locale");
            let empty = format!("{folder}/{base} holds no message of the base locale");
            let kept = format!("{folder}/.gitkeep");
            let file = format!("{folder}/{file}");
            for (tree, message) in [
                (vec![], &missing),
                (vec![(kept.as_str(), "")], &missing),
                (vec![(file.as_str(), "{}")], &empty),
                (vec![(file.as_str(), r#"{ "home": {} }"#)], &empty),
            ] {
                let expected = [
                    "locale-keys".to_owned(),
                    folder.to_owned(),
                    message.clone(),
                    help(folder, place),
                ];
                assert_eq!(only(pack, options, &tree), expected, "{pack}");
                // An importer changes nothing: one finding, the same.
                let mut translated = tree;
                translated.push(importer);
                assert_eq!(only(pack, options, &translated), expected, "{pack}");
            }
            // One message is enough.
            let written = [(file.as_str(), r#"{ "title": "Home" }"#)];
            assert_eq!(texts(pack, options, &written), Vec::<String>::new());
        }
    }
}

#[test]
fn required_leaves_what_is_reported_without_it() {
    let trees: [&[(&str, &str)]; 4] = [
        // The base file holds no object; it is there in the other layout; other locales alone; a
        // message that one locale lacks.
        &[("src/shared/i18n/messages/en.json", "[]")],
        &[(
            "src/shared/i18n/messages/en/home.json",
            r#"{ "title": "Home" }"#,
        )],
        &[(
            "src/shared/i18n/messages/de.json",
            r#"{ "title": "Start" }"#,
        )],
        &[
            ("src/shared/i18n/messages/en.json", r#"{ "title": "Home" }"#),
            ("src/shared/i18n/messages/de.json", "{}"),
        ],
    ];
    for files in trees {
        let findings = found(VITE, r#"{ "required": true }"#, files);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings, found(VITE, "{}", files));
    }
    // An app that needs no messages says nothing.
    assert_eq!(
        texts(VITE, r#"{ "required": false }"#, &[]),
        Vec::<String>::new()
    );
}
