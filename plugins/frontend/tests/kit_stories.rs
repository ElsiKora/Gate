//! The rules about the stories of a UI kit's parts, run natively through the SDK against synthetic
//! trees: the stories file of each part, the row it has in the catalog, and the pictures.

mod support;

use gate_sdk::{Finding, Location};
use support::{Row, row, run_configured, run_raw, without};

const PACKS: [&str; 4] = ["react-vite", "tanstack-start", "nextjs", "react-library"];

const CATALOG: &str = "src/shared/ui/catalog.md";
const BUTTON: &str = "src/shared/ui/button/button.stories.tsx";
const PANEL: &str = "src/shared/ui/SidePanel/SidePanel.stories.tsx";

/// A kit of two parts, one of them in capitals and with a component a folder further down, a folder
/// that is no part, its catalog and its pictures.
const KIT: [(&str, &str); 14] = [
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
        "src/shared/ui/SidePanel/ui/SidePanel.tsx",
        "export const SidePanel = 1;\n",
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
        let found = findings(rule, &KIT[5..]);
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

    let found = findings("story-pictures", &KIT[..8]);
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
        &KIT[..8],
        None,
        (None, "gate.toml"),
    )
    .expect("the rule runs");
    assert_eq!(rows(&found), [row("input", "gate.toml", None)]);
}

#[test]
fn options_that_cannot_be_read_are_refused() {
    for (rule, options) in [
        ("kit-catalog", "{}"),
        ("kit-catalog", r#"{ "catalogue": "a.md" }"#),
        ("story-pictures", "{}"),
        ("story-pictures", r#"{ "folder": "test/screens" }"#),
        (
            "story-pictures",
            r#"{ "folder": "test/screens", "themes": [] }"#,
        ),
        (
            "story-pictures",
            r#"{ "folder": "test/screens", "themes": ["a", "a"] }"#,
        ),
        (
            "story-pictures",
            r#"{ "folder": "test/screens", "themes": ["a/b"] }"#,
        ),
        (
            "story-pictures",
            r#"{ "folder": "test/screens/", "themes": ["a"] }"#,
        ),
        (
            "story-pictures",
            r#"{ "folder": "../pictures", "themes": ["a"] }"#,
        ),
        ("story-pictures", r#"{ "folder": "", "themes": ["a"] }"#),
    ] {
        assert!(
            run_raw(rule, options, &plugin("react-vite"), &KIT).is_err(),
            "{rule} {options}"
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
    let inner = "src/shared/ui/SidePanel/ui/Fold.stories.tsx";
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
            "move the stories of src/shared/ui/SidePanel/ui/Fold.stories.tsx to src/shared/ui/SidePanel/SidePanel.stories.tsx"
        )
    );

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
            "| Part | Stories |\n| --- | --- |\n| `button` | `Rest`, `FoundByName` |\n| `carousel` | `Rest` |\n| `button` | `Rest` |\n",
        ),
    );
    assert_eq!(
        rows(&found),
        [
            row("part", "src/shared/ui/SidePanel", None),
            row("part", CATALOG, Some(4)),
            row("part", CATALOG, Some(5)),
        ]
    );
    assert_eq!(
        told(&found),
        [
            (
                "src/shared/ui/SidePanel",
                "src/shared/ui/SidePanel has no row in src/shared/ui/catalog.md"
            ),
            (
                "src/shared/ui/catalog.md#carousel",
                "src/shared/ui/catalog.md has a row for carousel, which is no part of src/shared/ui/"
            ),
            (
                "src/shared/ui/catalog.md#button",
                "src/shared/ui/catalog.md has a second row for button"
            ),
        ]
    );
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
        [
            row("story", BUTTON, Some(6)),
            row("story", CATALOG, Some(3))
        ]
    );
    assert_eq!(
        told(&found),
        [
            (
                "src/shared/ui/button/button.stories.tsx#FoundByName",
                "src/shared/ui/button/button.stories.tsx exports the story FoundByName, which the row of button in src/shared/ui/catalog.md does not name"
            ),
            (
                "src/shared/ui/catalog.md#button:Old",
                "src/shared/ui/catalog.md names the story Old of button, which src/shared/ui/button/button.stories.tsx does not export"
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
