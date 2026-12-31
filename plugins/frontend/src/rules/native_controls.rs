//! `frontend/native-controls`: outside the UI kit nobody draws a control by hand, neither as an
//! element of the browser nor by giving another element a control's role.

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Rule, Run};
use gate_typescript::call::TypeScriptCall;

use crate::code::Project;
use crate::elements::{Attribute, Element, Reach, Tag, Text, elements, texts};
use crate::kit::{INPUT, Kit, distinct};
use crate::options::{KIT, PACK};
use crate::rules::{Found, report};

/// The rule.
#[derive(Debug, Default)]
pub struct NativeControls;

/// The elements of the browser a kit draws in place of a screen.
const CONTROLS: [&str; 12] = [
    "button", "details", "dialog", "input", "label", "meter", "progress", "select", "style",
    "summary", "table", "textarea",
];

/// The roles of the controls above and of the widgets made of them.
const ROLES: [&str; 28] = [
    "alertdialog",
    "button",
    "checkbox",
    "combobox",
    "dialog",
    "grid",
    "listbox",
    "menu",
    "menubar",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "meter",
    "option",
    "progressbar",
    "radio",
    "radiogroup",
    "searchbox",
    "slider",
    "spinbutton",
    "switch",
    "tab",
    "table",
    "tablist",
    "textbox",
    "tree",
    "treegrid",
    "treeitem",
];

/// The options of `frontend/native-controls`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    default,
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// The roles only the kit gives an element, in place of the default ones.
    #[schemars(length(min = 1), extend("uniqueItems" = true))]
    pub roles: Vec<String>,
    /// Whether a role counts in what a call gets too that stands in the place of a role:
    /// `role={pick("button")}`.
    pub roles_in_calls: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            roles: ROLES.map(str::to_owned).to_vec(),
            roles_in_calls: false,
        }
    }
}

impl Rule<TypeScriptCall> for NativeControls {
    type Options = Options;

    const NAME: &'static str = "native-controls";
    const TITLE: &'static str = "Outside the UI kit nobody draws a control by hand";
    const ASPECTS: &'static [&'static str] = &["element", "role", INPUT];
    const LANGUAGES: &'static [&'static str] = &["typescript"];
    const NEEDS: &'static [gate_sdk::Need] = &[PACK, KIT];

    fn check(&self, run: &mut Run<'_, Options, TypeScriptCall>) -> gate_sdk::Result<()> {
        distinct("roles", &run.options().roles)?;
        run.with_call(|run, shared| {
            let project = Project::new(run, shared)?;
            let found = match Kit::read(run, &project)? {
                Ok(kit) => check(&project, &kit, run.options())?,
                Err(input) => vec![*input],
            };
            report(run, found);
            Ok(())
        })
    }
}

fn check(project: &Project<'_, '_>, kit: &Kit, options: &Options) -> gate_sdk::Result<Vec<Found>> {
    let help = format!(
        "use the part of the kit that draws it, or add one to {}/",
        kit.folder
    );
    let mut found = Vec::new();

    for path in kit.outside(project, false) {
        let Some(file) = project.parse(path)? else {
            continue;
        };
        for element in elements(&file) {
            let (aspect, message, name, start) = if let Some(control) = control(&element.tag) {
                (
                    "element",
                    format!(
                        "{path} draws a native {control} outside the kit {}/",
                        kit.folder
                    ),
                    control.to_owned(),
                    element.start,
                )
            } else if let Some((role, attribute)) = role(&element, options) {
                (
                    "role",
                    format!(
                        "{path} gives an element the role {role} outside the kit {}/",
                        kit.folder
                    ),
                    format!("role:{role}"),
                    attribute.start,
                )
            } else {
                continue;
            };
            found.push(
                Found::at(aspect, path, message, help.clone())
                    .line(file.line(start))
                    .named(&name),
            );
        }
    }

    Ok(found)
}

/// The control `tag` draws: a native element, one of a choice, or a member of a library
/// (`motion.button`).
fn control(tag: &Tag<'_>) -> Option<&'static str> {
    CONTROLS.into_iter().find(|control| match tag {
        Tag::Native(names) => names.iter().any(|name| name == control),
        Tag::Component { name, .. } => name
            .rsplit_once('.')
            .is_some_and(|(_, member)| member == *control),
    })
}

/// The first of the roles of `options` an attribute `role` of `element` may give it, and that
/// attribute. What is no plain choice is asked only after it, so that a wider reach adds findings and
/// changes none.
fn role<'e, 'a>(
    element: &'e Element<'a>,
    options: &Options,
) -> Option<(String, &'e Attribute<'a>)> {
    let attribute = element
        .attributes
        .iter()
        .find(|attribute| attribute.name == "role")?;
    let first = |reach| {
        texts(attribute.value, reach)
            .iter()
            .flat_map(Text::whole)
            .find(|role| options.roles.iter().any(|known| known == role))
            .map(str::to_owned)
    };
    first(Reach::Choice)
        .or_else(|| first(Reach::Keyed))
        .or_else(|| {
            options
                .roles_in_calls
                .then(|| first(Reach::KeyedCalls))
                .flatten()
        })
        .map(|role| (role, attribute))
}
