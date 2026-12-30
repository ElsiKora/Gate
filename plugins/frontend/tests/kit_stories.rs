//! The rules about the stories of a UI kit's parts, run natively through the SDK against synthetic
//! trees: the stories file of each part, the row it has in the catalog, and the pictures.

mod support;

use gate_sdk::{Finding, Location};
use support::{Row, check, row, run_configured, run_raw, run_skipping, without};

const PACKS: [&str; 4] = ["react-vite", "tanstack-start", "nextjs", "react-library"];

const CATALOG: &str = "src/shared/ui/catalog.md";
const BUTTON: &str = "src/shared/ui/button/button.stories.tsx";
const PANEL: &str = "src/shared/ui/SidePanel/SidePanel.stories.tsx";

/// A kit of two parts, one of them in capitals and with a component a folder further down, two folders
/// that are no part, its catalog and its pictures.
const KIT: [(&str, &str); 15] = [
    (
        "src/shared/ui/button/button.tsx",
        "export const Button = 1;\n",
    ),
    (
        "src/shared/ui/button/index.ts",
        "export { Button } from \"./button\";\n",
    ),
    (
        BUTTON,
        "import { Button } from \"./button\";\ntype Story = object;\nexport type Look = string;\nexport default { component: Button };\nexport const Rest: Story = {};\nexport const FoundByName: Story = {};\n",
    ),
    (
        "src/shared/ui/SidePanel/SidePanel.tsx",
        "export const SidePanel = 1;\n",
    ),
    (
        "src/shared/ui/SidePanel/parts/Fold.tsx",
        "export const Fold = 1;\n",
    ),
    (
        PANEL,
        "const Open = {};\nexport { Open };\nexport const __namedExportsOrder = [\"Open\"];\n",
    ),
    ("src/shared/ui/fonts/text.woff2", ""),
    ("src/shared/ui/helpers/join.ts", "export const join = 1;\n"),
    (
        CATALOG,
        "# The parts\n\n| Part | For | Stories |\n| --- | --- | --- |\n| `button` | An act, `<button>`. | `FoundByName`, `Rest` |\n| `SidePanel` | Beside the page. | `Open` |\n",
    ),
    ("test/screens/dark/button/rest.png", ""),
    ("test/screens/dark/button/found-by-name.png", ""),
    ("test/screens/dark/SidePanel/open.png", ""),
    ("test/screens/light/button/rest.png", ""),
    ("test/screens/light/button/found-by-name.png", ""),
    ("test/screens/light/SidePanel/open.png", ""),
];

/// The rules, each with the options it needs.
const RULES: [(&str, &str); 3] = [
    ("kit-stories", "{}"),
    (
        "kit-catalog",
        r#"{ "catalog": "src/shared/ui/catalog.md" }"#,
    ),
    (
        "story-pictures",
        r#"{ "folder": "test/screens", "themes": ["light", "dark"] }"#,
    ),
];

/// The plugin's options with the pack `pack` and the kit of the fixtures.
fn plugin(pack: &str) -> String {
    format!(r#"{{ "pack": "{pack}", "kit": "src/shared/ui" }}"#)
}

/// The findings of `rule` over `files`, the same in every pack.
fn findings(rule: &str, files: &[(&str, &str)]) -> Vec<Finding> {
    let (_, options) = RULES
        .into_iter()
        .find(|(name, _)| *name == rule)
        .expect("a rule of the list");
    let mut each = PACKS
        .into_iter()
        .map(|pack| run_raw(rule, options, &plugin(pack), files).expect("the rule runs"));
    let first = each.next().expect("a pack");
    for other in each {
        assert_eq!(other, first, "{rule} in every pack");
    }
    first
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

/// The target and the message of each finding.
fn told(found: &[Finding]) -> Vec<(&str, &str)> {
    found
        .iter()
        .map(|finding| {
            (
                finding.target.as_deref().unwrap_or_default(),
                finding.message.as_str(),
            )
        })
        .collect()
}

/// The kit with more `files`.
fn with<'f>(files: &[(&'f str, &'f str)]) -> Vec<(&'f str, &'f str)> {
    KIT.iter().chain(files).copied().collect()
}

/// The kit with the file `path` holding `text`.
fn changed<'f>(path: &'f str, text: &'f str) -> Vec<(&'f str, &'f str)> {
    let mut files = without(&KIT, path);
    files.push((path, text));
    files
}

#[test]
fn a_kit_in_order_passes() {
    for (rule, _) in RULES {
        assert_eq!(findings(rule, &KIT), vec![], "{rule}");
    }
}

#[test]
fn a_rule_without_its_input_says_so() {
    for (rule, options) in RULES {
        assert!(
            run_raw(rule, options, r#"{ "pack": "react-vite" }"#, &KIT)
                .expect_err("the rule does not run without a kit")
                .message()
                .contains("options has no kit"),
            "{rule}"
        );
        // A kit without a part.
        let found = findings(rule, &KIT[6..]);
        assert_eq!(rows(&found), [row("input", "", None)], "{rule}");
        assert_eq!(found[0].target.as_deref(), Some("src/shared/ui"), "{rule}");
    }

    let found = findings("kit-catalog", &without(&KIT, CATALOG));
    assert_eq!(
        told(&found),
        [(
            CATALOG,
            "catalog names src/shared/ui/catalog.md, which is not tracked"
        )]
    );
    let found = findings(
        "kit-catalog",
        &changed(CATALOG, "# The parts\n\n- `button`\n"),
    );
    assert_eq!(rows(&found), [row("input", "", None)]);

    let found = findings("story-pictures", &KIT[..9]);
    assert_eq!(
        told(&found),
        [(
            "test/screens",
            "folder names test/screens, which holds no .png file"
        )]
    );
    let (_, options) = RULES[2];
    let found = run_configured(
        "story-pictures",
        options,
        &plugin("react-vite"),
        &KIT[..9],
        None,
        (None, "gate.toml"),
    )
    .expect("the rule runs");
    assert_eq!(rows(&found), [row("input", "gate.toml", None)]);
    // What a rule's own options name is reported at its options file, when it has one.
    for (rule, options) in [
        ("story-pictures", options),
        ("kit-catalog", r#"{ "catalog": "docs/none.md" }"#),
    ] {
        let found = run_configured(
            rule,
            options,
            &plugin("react-vite"),
            &KIT[..9],
            None,
            (Some("rule.json"), "gate.toml"),
        )
        .expect("the rule runs");
        assert_eq!(rows(&found), [row("input", "rule.json", None)], "{rule}");
    }
}

#[test]
fn options_that_cannot_be_read_are_refused_with_what_to_write() {
    let refused = |rule: &str, options: &str| {
        run_raw(rule, options, &plugin("react-vite"), &KIT)
            .expect_err("the rule does not run")
            .message()
            .to_owned()
    };
    for (rule, options, key) in [
        ("kit-catalog", "{}", "catalog"),
        ("kit-catalog", r#"{ "catalogue": "a.md" }"#, "catalogue"),
        ("story-pictures", r#"{ "themes": ["a"] }"#, "folder"),
        (
            "story-pictures",
            r#"{ "folder": "test/screens" }"#,
            "themes",
        ),
    ] {
        let message = refused(rule, options);
        assert!(message.contains(key), "{options}: {message}");
    }
    for folder in ["test/screens/", "../pictures", "", "./test", "test/*"] {
        assert_eq!(
            refused(
                "story-pictures",
                &format!(r#"{{ "folder": "{folder}", "themes": ["a"] }}"#)
            ),
            format!(
                "rule story-pictures: option folder is {folder:?}; write one folder relative to the project root and without a slash at the end, such as \"test/screens\""
            )
        );
    }
    for (themes, message) in [
        (
            "[]",
            "option themes lists nothing; name each theme the stories have pictures in, such as \"light\"",
        ),
        (
            r#"["a", "a"]"#,
            "option themes holds \"a\" twice; write it once",
        ),
        (
            r#"["a/b"]"#,
            "option themes holds \"a/b\"; write the name of one folder, such as \"light\"",
        ),
    ] {
        assert_eq!(
            refused(
                "story-pictures",
                &format!(r#"{{ "folder": "test/screens", "themes": {themes} }}"#)
            ),
            format!("rule story-pictures: {message}")
        );
    }
}

#[test]
fn a_part_needs_its_stories_file_with_a_story() {
    let found = findings("kit-stories", &without(&KIT, BUTTON));
    assert_eq!(rows(&found), [row("missing", "src/shared/ui/button", None)]);
    assert_eq!(
        told(&found),
        [(
            "src/shared/ui/button",
            "src/shared/ui/button has no button.stories.tsx"
        )]
    );

    for none in [
        "export default {};\n",
        "export default {};\nexport type Look = string;\n",
        "const Rest = {};\n",
        "export class Rest {}\n",
        "export enum Rest { One }\n",
        "export const { Rest } = made;\n",
        "export const [Rest] = made;\n",
        "export * from \"./other\";\n",
        "export * as Rest from \"./other\";\n",
        "type Rest = 1;\nexport { Rest };\n",
        "type Rest = 1;\nexport type { Rest };\n",
        "import type { Rest } from \"./other\";\nexport { Rest };\n",
        "import { type Rest } from \"./other\";\nexport { Rest };\n",
        "",
    ] {
        let found = findings("kit-stories", &changed(BUTTON, none));
        assert_eq!(rows(&found), [row("empty", BUTTON, None)], "{none}");
    }

    // A file that does not parse is for `typescript/parse`.
    for (rule, _) in RULES {
        let found = findings(rule, &changed(BUTTON, "export const = ;\n"));
        assert_eq!(found, vec![], "{rule}");
    }
}

#[test]
fn a_part_keeps_its_stories_in_one_file() {
    let inner = "src/shared/ui/SidePanel/parts/Fold.stories.tsx";
    let found = findings(
        "kit-stories",
        &with(&[(inner, "export const Rest = {};\n")]),
    );
    assert_eq!(rows(&found), [row("place", inner, None)]);

    // Without its own file the part has one finding, which names the other file.
    let mut files = without(&KIT, PANEL);
    files.push((inner, "export const Rest = {};\n"));
    let found = findings("kit-stories", &files);
    assert_eq!(
        rows(&found),
        [row("missing", "src/shared/ui/SidePanel", None)]
    );
    assert_eq!(
        found[0].help.as_deref(),
        Some(
            "move the stories of src/shared/ui/SidePanel/parts/Fold.stories.tsx to src/shared/ui/SidePanel/SidePanel.stories.tsx"
        )
    );

    let second = "src/shared/ui/button/button.mobile.stories.tsx";
    let found = findings(
        "kit-stories",
        &with(&[(second, "export const Rest = {};\n")]),
    );
    assert_eq!(rows(&found), [row("place", second, None)]);

    let outside = "src/shared/ui/helpers/join.stories.tsx";
    let found = findings(
        "kit-stories",
        &with(&[(outside, "export const Rest = {};\n")]),
    );
    assert_eq!(rows(&found), [row("place", outside, None)]);
    // The stories of a widget are not the kit's.
    let widget = "src/widgets/bar/ui/bar.stories.tsx";
    assert_eq!(
        findings(
            "kit-stories",
            &with(&[(widget, "export const Rest = {};\n")])
        ),
        vec![]
    );
}

#[test]
fn a_component_directly_in_the_kit_is_reported() {
    let files = with(&[
        ("src/shared/ui/portal.tsx", "export const Portal = 1;\n"),
        (
            "src/shared/ui/portal.stories.tsx",
            "export const Rest = {};\n",
        ),
        ("src/shared/ui/portal.test.tsx", ""),
        ("src/shared/ui/index.ts", ""),
    ]);
    let found = findings("kit-stories", &files);
    assert_eq!(
        rows(&found),
        [row("loose", "src/shared/ui/portal.tsx", None)]
    );
    assert_eq!(
        found[0].help.as_deref(),
        Some("give it a folder of its own: src/shared/ui/portal/portal.tsx")
    );
}

#[test]
fn the_catalog_has_a_row_for_each_part() {
    let found = findings(
        "kit-catalog",
        &changed(
            CATALOG,
            "| Part | Stories |\n| --- | --- |\n| `button` | `Rest`, `FoundByName` |\n| `carousel` | `Rest` |\n| `button` | `Rest` |\n| `carousel` | |\n| `button` | |\n",
        ),
    );
    // Each stands in the kit: a finding at a catalog of another project would be dropped.
    assert_eq!(
        rows(&found),
        [
            row("part", "src/shared/ui", None),
            row("part", "src/shared/ui/SidePanel", None),
            row("part", "src/shared/ui/button", None),
        ]
    );
    assert_eq!(
        told(&found),
        [
            (
                "src/shared/ui/catalog.md#carousel",
                "src/shared/ui/catalog.md has a row for carousel, which is no part of src/shared/ui/: lines 4, 6"
            ),
            (
                "src/shared/ui/SidePanel",
                "src/shared/ui/SidePanel has no row in src/shared/ui/catalog.md"
            ),
            (
                "src/shared/ui/catalog.md#button",
                "src/shared/ui/catalog.md has more than one row for button: lines 3, 5, 7"
            ),
        ]
    );
    // The part's folder is also where a missing row is reported: the two are not one for a baseline.
    let missing = findings(
        "kit-catalog",
        &changed(CATALOG, "| `icon` |\n| --- |\n| `icon` |\n"),
    );
    let key = |found: &[Finding], path: &str| -> Vec<Option<String>> {
        found
            .iter()
            .filter(|finding| {
                matches!(&finding.location, Some(Location::File(file)) if file.path == path)
            })
            .map(|finding| finding.key.clone())
            .collect()
    };
    let button = "src/shared/ui/button";
    assert_eq!(key(&missing, button), [Some("button".to_owned())]);
    assert_eq!(key(&found, button), [Some("row:button".to_owned())]);
}

#[test]
fn a_row_names_the_stories_of_its_part() {
    let found = findings(
        "kit-catalog",
        &changed(
            CATALOG,
            "| Part | Stories |\n| --- | --- |\n| `button` | `Rest`, `Old` |\n| `SidePanel` | `Open` |\n",
        ),
    );
    assert_eq!(
        rows(&found),
        [row("story", BUTTON, None), row("story", BUTTON, Some(6))]
    );
    assert_eq!(
        told(&found),
        [
            (
                "src/shared/ui/catalog.md#button:Old",
                "src/shared/ui/catalog.md:3 names the story Old of button, which src/shared/ui/button/button.stories.tsx does not export"
            ),
            (
                "src/shared/ui/button/button.stories.tsx#FoundByName",
                "src/shared/ui/button/button.stories.tsx exports the story FoundByName, which the row of button in src/shared/ui/catalog.md does not name"
            ),
        ]
    );
}

#[test]
fn a_story_has_a_picture_in_each_theme() {
    let picture = "test/screens/light/button/found-by-name.png";
    let found = findings("story-pictures", &without(&KIT, picture));
    assert_eq!(rows(&found), [row("missing", BUTTON, Some(6))]);
    assert_eq!(
        told(&found),
        [(
            picture,
            "the story FoundByName of button has no picture test/screens/light/button/found-by-name.png"
        )]
    );
}

#[test]
fn a_picture_belongs_to_a_story() {
    let files = with(&[
        ("test/screens/dark/button/old.png", ""),
        ("test/screens/dark/carousel/rest.png", ""),
        ("test/screens/sepia/button/rest.png", ""),
        ("test/screens/dark/rest.png", ""),
        // No pictures.
        ("test/screens/README.md", ""),
        ("test/screens/compare.ts", ""),
        ("test/screens/dark/button/rest.json", ""),
        ("test/screens-old/dark/button/old.png", ""),
    ]);
    let found = findings("story-pictures", &files);
    // Each is reported in the kit: a finding at a file of another project would be dropped.
    assert_eq!(
        rows(&found),
        [
            row("unknown", "src/shared/ui", None),
            row("unknown", "src/shared/ui", None),
            row("unknown", "src/shared/ui", None),
            row("unknown", BUTTON, None),
        ]
    );
    assert_eq!(
        told(&found),
        [
            (
                "test/screens/dark/carousel/rest.png",
                "test/screens/dark/carousel/rest.png shows no story: src/shared/ui/ has no part carousel"
            ),
            (
                "test/screens/dark/rest.png",
                "test/screens/dark/rest.png shows no story: a picture is test/screens/<theme>/<part>/<story>.png"
            ),
            (
                "test/screens/sepia/button/rest.png",
                "test/screens/sepia/button/rest.png shows no story: sepia is no theme of the option themes"
            ),
            (
                "test/screens/dark/button/old.png",
                "test/screens/dark/button/old.png shows no story: button has no story old"
            ),
        ]
    );
}

#[test]
fn a_story_is_a_variable_a_function_or_a_name_of_an_export() {
    for (text, line) in [
        ("export const Rest = {};\n", 1),
        ("export let Rest = {}, FoundByName = {};\n", 1),
        ("export function Rest() {}\n", 1),
        ("const a = {};\n\nexport { a as Rest };\n", 3),
        ("export { Rest } from \"./other\";\n", 1),
        ("import { Rest } from \"./other\";\nexport { Rest };\n", 2),
        // One name for the type and for the story.
        (
            "type Rest = object;\nconst Rest: Rest = {};\nexport { Rest };\n",
            3,
        ),
    ] {
        let both = format!("{text}export const FoundByName = {{}};\n");
        let text = if text.contains("FoundByName") {
            text
        } else {
            both.as_str()
        };
        let files = changed(BUTTON, text);
        for (rule, _) in RULES {
            assert_eq!(findings(rule, &files), vec![], "{rule}: {text}");
        }
        // The line of a missing picture is that of the export.
        let picture = "test/screens/dark/button/rest.png";
        assert_eq!(
            rows(&findings("story-pictures", &without(&files, picture))),
            [row("missing", BUTTON, Some(line))],
            "{text}"
        );
    }
}

#[test]
fn following_the_help_of_a_missing_file_satisfies_colocated_files_too() {
    // The part's one component has a folder of its own, further down.
    let deep = "src/shared/ui/fold/parts/fold.tsx";
    let mut files = with(&[(deep, "export const Fold = 1;\n")]);
    let found = findings("kit-stories", &files);
    assert_eq!(rows(&found), [row("missing", "src/shared/ui/fold", None)]);
    assert_eq!(
        found[0].help.as_deref(),
        Some(
            "add src/shared/ui/fold/fold.stories.tsx with one exported story for each state of the part, beside a src/shared/ui/fold/fold.tsx, the component it is about"
        )
    );

    let stories = (
        "src/shared/ui/fold/fold.stories.tsx",
        "export const Rest = {};\n",
    );
    files.push(stories);
    assert_eq!(findings("kit-stories", &files), vec![]);
    assert_eq!(
        check("colocated-files", "react-vite", &files),
        [row("", stories.0, None)]
    );
    files.push(("src/shared/ui/fold/fold.tsx", "export const Fold = 1;\n"));
    assert_eq!(findings("kit-stories", &files), vec![]);
    assert_eq!(check("colocated-files", "react-vite", &files), vec![]);
}

#[test]
fn a_test_of_the_stories_is_no_stories_file() {
    let files = with(&[(
        "src/shared/ui/button/button.stories.test.tsx",
        "export const Rest = {};\n",
    )]);
    assert_eq!(findings("kit-stories", &files), vec![]);
}

#[test]
fn a_part_without_its_stories_file_is_one_finding_of_each_rule() {
    let files = without(&KIT, BUTTON);
    let found = findings("kit-catalog", &files);
    assert_eq!(
        told(&found),
        [(
            "src/shared/ui/catalog.md#button",
            "src/shared/ui/catalog.md:5 names stories of button, which has no button.stories.tsx"
        )]
    );
    assert_eq!(rows(&found), [row("story", "src/shared/ui/button", None)]);

    let one = [
        "test/screens/dark/button/found-by-name.png",
        "test/screens/light/button/rest.png",
        "test/screens/light/button/found-by-name.png",
    ]
    .iter()
    .fold(files, |files, picture| without(&files, picture));
    assert_eq!(
        told(&findings("story-pictures", &one)),
        [(
            "test/screens/dark/button/rest.png",
            "test/screens/dark/button/rest.png shows no story: button has no stories"
        )]
    );
}

#[test]
fn the_pictures_may_lie_in_a_skipped_folder() {
    let (rule, options) = RULES[2];
    let run = |files: &[(&str, &str)]| {
        run_skipping(rule, options, &plugin("react-vite"), files, &["/test"])
            .expect("the rule runs")
    };
    assert_eq!(run(&KIT), vec![]);
    let picture = "test/screens/dark/button/rest.png";
    assert_eq!(
        rows(&run(&without(&KIT, picture))),
        [row("missing", BUTTON, Some(5))]
    );
}

/// The findings of `kit-stories` with the `other-folders` `list` over `files`.
fn folders(list: &str, files: &[(&str, &str)]) -> Vec<Finding> {
    let options = format!(r#"{{ "other-folders": {list} }}"#);
    let [vite, start] = ["react-vite", "tanstack-start"]
        .map(|pack| run_raw("kit-stories", &options, &plugin(pack), files).expect("the rule runs"));
    assert_eq!(vite, start, "both packs");
    vite
}

#[test]
fn a_folder_without_a_component_is_named_or_reported() {
    assert_eq!(findings("kit-stories", &KIT), vec![]);
    let found = folders("[]", &KIT);
    assert_eq!(
        rows(&found),
        [
            row("folder", "src/shared/ui/fonts", None),
            row("folder", "src/shared/ui/helpers", None),
        ]
    );
    assert_eq!(
        told(&found)[0],
        (
            "src/shared/ui/fonts",
            "src/shared/ui/fonts holds no component, so no rule asks for its stories"
        )
    );
    assert_eq!(
        found[0].help.as_deref(),
        Some("add its component, delete the folder, or name it in the option other-folders")
    );
    assert_eq!(
        rows(&folders(r#"["fonts"]"#, &KIT)),
        [row("folder", "src/shared/ui/helpers", None)]
    );
    // Files further down belong to the folder of the kit they are in, a component too.
    let files = with(&[
        ("src/shared/ui/deep/a/b/one.ts", ""),
        ("src/shared/ui/deep/c/two.ts", ""),
        ("src/shared/ui/fold/parts/fold.tsx", ""),
        (
            "src/shared/ui/fold/fold.stories.tsx",
            "export const Rest = {};\n",
        ),
    ]);
    assert_eq!(
        rows(&folders(r#"["fonts", "helpers"]"#, &files)),
        [row("folder", "src/shared/ui/deep", None)]
    );
    assert_eq!(folders(r#"["fonts", "helpers"]"#, &KIT), vec![]);

    // A stories file outside a part has its finding, and the folder no second one.
    let stories = "src/shared/ui/empty/empty.stories.tsx";
    let files = with(&[(stories, "export const Rest = {};\n")]);
    assert_eq!(
        rows(&folders(r#"["fonts", "helpers"]"#, &files)),
        [row("place", stories, None)]
    );
}

#[test]
fn a_name_of_other_folders_is_a_folder_and_no_part() {
    let found = folders(r#"["fonts", "helpers", "gone", "button"]"#, &KIT);
    assert_eq!(
        told(&found),
        [
            (
                "button",
                "other-folders names button, which is a part of the kit"
            ),
            (
                "gone",
                "other-folders names gone, which is no folder of src/shared/ui/"
            ),
        ]
    );
    assert_eq!(
        found
            .iter()
            .map(|finding| finding.help.as_deref())
            .collect::<Vec<_>>(),
        [
            Some("take it out of the list: a part has its stories"),
            Some("write the name of the folder as it is, or take it out of the list"),
        ]
    );
    // The part is asked for its stories all the same.
    assert_eq!(
        rows(&folders(
            r#"["fonts", "helpers", "button"]"#,
            &without(&KIT, BUTTON)
        )),
        [
            row("input", "", None),
            row("missing", "src/shared/ui/button", None)
        ]
    );
    for wrong in [
        r#"["a/b"]"#,
        r#"[""]"#,
        r#"[".."]"#,
        r#"["a", "a"]"#,
        r#""a""#,
    ] {
        let options = format!(r#"{{ "other-folders": {wrong} }}"#);
        assert!(
            run_raw("kit-stories", &options, &plugin("react-vite"), &KIT).is_err(),
            "{wrong}"
        );
    }
}
