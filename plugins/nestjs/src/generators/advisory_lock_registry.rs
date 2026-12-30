//! `nestjs/advisory-lock-registry`: the family enum and the TypeScript registry of the database
//! advisory locks, written from the manifest `nestjs/advisory-lock-manifest` checks, in the form
//! Prettier gives them.
//!
//! The manifest is read for what the two files print and no more: a fault between its entries is the
//! rule's finding, and the files then say what the manifest says. A manifest one of the files cannot
//! print is a finding here, and neither file is written.

use std::cell::Cell;
use std::fmt::Write as _;

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::serde_json::{self, Value};
use gate_sdk::{Error, Generate, Generator, Location, Result};

use crate::layout::PluginOptions;
use crate::shared::paths::{self, Form};
use crate::shared::prettier::{
    self as doc, Doc, break_parent, broken_group, choice, concat, group, group_with_id, hardline,
    if_broken, indent, indent_if_broken, join, line, softline, text,
};

const FAMILY: &str = "EDatabaseAdvisoryLockFamily";
const OPERATION: &str = "EDatabaseAdvisoryLockOperation";
const DEFINITION: &str = "IDatabaseAdvisoryLockFamilyDefinition";
const KEY: &str = "IDatabaseAdvisoryLockKey";
const REGISTRY: &str = "DATABASE_ADVISORY_LOCK_REGISTRY_CONSTANT";
/// The integers a JavaScript number holds exactly.
const SAFE: f64 = 9_007_199_254_740_991.0;

/// The options of `nestjs/advisory-lock-registry`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    default,
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// The lock folder; `common/advisory-lock` below the source root when not set.
    pub folder: Option<String>,
    /// The registry manifest; `registry.manifest.json` in the lock folder when not set.
    pub manifest_path: Option<String>,
    /// Prettier's `printWidth`.
    #[schemars(range(min = 80, max = 1000))]
    pub print_width: usize,
    /// Prettier's `tabWidth`.
    #[schemars(range(min = 1, max = 8))]
    pub tab_width: usize,
    /// The lint rule disabled above a rank or resource id other than -1, 0 and 1; empty for none.
    pub magic_numbers_rule: String,
    /// The lint rule disabled above the exported constant; empty for none.
    pub typedef_rule: String,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            folder: None,
            manifest_path: None,
            print_width: 80,
            tab_width: 2,
            magic_numbers_rule: "@elsikora/typescript/no-magic-numbers".to_owned(),
            typedef_rule: "@elsikora/typescript/typedef".to_owned(),
        }
    }
}

impl Options {
    /// Checks the lint rule names: one line of a comment each, without a space.
    fn check_lint_rules(&self) -> Result<()> {
        for (option, name) in [
            ("magic-numbers-rule", &self.magic_numbers_rule),
            ("typedef-rule", &self.typedef_rule),
        ] {
            if !name.bytes().all(|byte| byte.is_ascii_graphic()) {
                return Err(Error::config(format!(
                    "option `{option}` is {name:?}, which is not the name of one lint rule; write the name without spaces, or \"\" for no directive"
                )));
            }
        }
        Ok(())
    }

    /// Checks the two widths against their ranges: core 0.3.8 and older do not check them.
    fn check_widths(&self) -> Result<()> {
        for (option, value, range, setting) in [
            ("print-width", self.print_width, 80..=1000, "printWidth"),
            ("tab-width", self.tab_width, 1..=8, "tabWidth"),
        ] {
            if !range.contains(&value) {
                return Err(Error::config(format!(
                    "option `{option}` is {value}, which is not from {} to {}; write the project's Prettier `{setting}` within that range",
                    range.start(),
                    range.end()
                )));
            }
        }
        Ok(())
    }
}

/// The generator.
#[derive(Debug, Default)]
pub struct AdvisoryLockRegistry;

impl Generator for AdvisoryLockRegistry {
    type Options = Options;

    const NAME: &'static str = "advisory-lock-registry";
    const TITLE: &'static str =
        "The advisory-lock family enum and registry, written from the manifest";
    /// It writes only the two files it names.
    const OWNS: &'static [&'static str] = &[];

    fn generate(&self, run: &mut Generate<'_, Options>) -> Result<()> {
        let layout = PluginOptions::read_for_generator(run)?.layout;
        let options = run.options();
        options.check_widths()?;
        options.check_lint_rules()?;
        let folder = match &options.folder {
            Some(folder) => {
                paths::check("folder", folder, Form::Folder)?;
                folder.clone()
            }
            None => format!("{}common/advisory-lock", layout.source_prefix()),
        };
        let below = |name: &str| match folder.as_str() {
            "" => name.to_owned(),
            folder => format!("{folder}/{name}"),
        };
        let enum_path = below("enum/family.enum.ts");
        let registry_path = below("generated/registry.constant.ts");
        let manifest_path = match &options.manifest_path {
            Some(path) => {
                paths::check("manifest-path", path, Form::File)?;
                path.clone()
            }
            None => below("registry.manifest.json"),
        };
        if manifest_path == enum_path || manifest_path == registry_path {
            return Err(Error::config(format!(
                "option `manifest-path` is {manifest_path:?}, a file the generator writes; name the manifest"
            )));
        }

        let manifest = match run.tree().text(&manifest_path) {
            Some(source) => Manifest::read(&source),
            None => Err(
                "it is not tracked; track it, or set `manifest-path` to the manifest".to_owned(),
            ),
        };

        match manifest {
            Ok(manifest) => {
                let registry = Printer::new(options).registry(&manifest);
                let family_enum = family_enum(&manifest, options.tab_width);
                run.write(enum_path, family_enum);
                run.write(registry_path, registry);
            }
            Err(reason) => {
                run.report()
                    .finding(
                        "",
                        Location::file(manifest_path.clone()),
                        format!(
                            "The advisory-lock registry cannot be written from {manifest_path}: {reason}"
                        ),
                    )
                    .target(manifest_path)
                    .help("correct the manifest, then run gate sync; neither file is written until then");
            }
        }

        Ok(())
    }
}

/// What the two files print of the manifest, families and resources sorted by name.
#[derive(Debug)]
struct Manifest {
    schema_version: i64,
    resource_domain: String,
    families: Vec<Family>,
}

#[derive(Debug)]
struct Family {
    name: String,
    id: i64,
    production: bool,
    dynamic: bool,
    rank: Option<i64>,
    predecessors: Vec<String>,
    operations: Vec<String>,
    resources: Vec<Resource>,
}

#[derive(Debug)]
struct Resource {
    name: String,
    id: i64,
    operations: Vec<String>,
}

impl Manifest {
    /// The manifest of `source`, or the first thing the files cannot print.
    fn read(source: &str) -> std::result::Result<Self, String> {
        let value: Value =
            serde_json::from_str(source).map_err(|error| format!("it is not JSON: {error}"))?;
        let root = At {
            value: &value,
            path: String::new(),
        };
        let mut families = root.items("families", Family::read)?;
        families.sort_by_cached_key(|family| sort_key(&family.name));

        Ok(Self {
            schema_version: root.integer("schemaVersion", SAFE)?,
            resource_domain: root.string(
                "resourceDomain",
                "text of printable ASCII characters without a double quote or a backslash",
                |domain| {
                    domain
                        .bytes()
                        .all(|byte| matches!(byte, b' '..=b'~') && byte != b'"' && byte != b'\\')
                },
            )?,
            families,
        })
    }
}

impl Family {
    fn read(at: &At<'_>) -> std::result::Result<Self, String> {
        let mut resources = at.items("resources", Resource::read)?;
        resources.sort_by_cached_key(|resource| sort_key(&resource.name));

        Ok(Self {
            name: at.name("name")?,
            id: at.integer("familyId", f64::from(i32::MAX))?,
            production: at.one_of("scope", ["PRODUCTION", "NON_PRODUCTION"])?,
            dynamic: at.one_of("resourceKind", ["DYNAMIC", "STATIC"])?,
            rank: match at.value.get("rank") {
                Some(Value::Null) => None,
                _ => Some(at.integer("rank", SAFE)?),
            },
            predecessors: at.items("predecessors", |at| {
                at.text(REGISTRY_NAME, is_registry_name)
            })?,
            operations: at.operations()?,
            resources,
        })
    }
}

impl Resource {
    fn read(at: &At<'_>) -> std::result::Result<Self, String> {
        Ok(Self {
            name: at.name("name")?,
            id: at.integer("resourceId", f64::from(i32::MAX))?,
            operations: at.operations()?,
        })
    }
}

const REGISTRY_NAME: &str = "an upper-case name";

/// A value of the manifest and where it stands, such as `families[2].resources[0]`.
struct At<'v> {
    value: &'v Value,
    path: String,
}

impl At<'_> {
    /// The value's place, for a reason.
    fn place(&self) -> &str {
        if self.path.is_empty() {
            "the manifest"
        } else {
            &self.path
        }
    }

    /// The member `key`.
    fn member(&self, key: &str) -> std::result::Result<At<'_>, String> {
        let value = self
            .value
            .get(key)
            .ok_or_else(|| format!("{} has no `{key}`", self.place()))?;
        let path = if self.path.is_empty() {
            key.to_owned()
        } else {
            format!("{}.{key}", self.path)
        };
        Ok(At { value, path })
    }

    /// What `read` makes of each item of the list `key`.
    fn items<T>(
        &self,
        key: &str,
        read: impl Fn(&At<'_>) -> std::result::Result<T, String>,
    ) -> std::result::Result<Vec<T>, String> {
        let list = self.member(key)?;
        let items = list
            .value
            .as_array()
            .ok_or_else(|| format!("{} is not a list", list.path))?;
        items
            .iter()
            .enumerate()
            .map(|(index, value)| {
                read(&At {
                    value,
                    path: format!("{}[{index}]", list.path),
                })
            })
            .collect()
    }

    /// The value, a string `holds` admits.
    fn text(
        &self,
        what: &str,
        holds: impl Fn(&str) -> bool,
    ) -> std::result::Result<String, String> {
        self.value
            .as_str()
            .filter(|value| holds(value))
            .map(str::to_owned)
            .ok_or_else(|| format!("{} is not {what}", self.path))
    }

    fn string(
        &self,
        key: &str,
        what: &str,
        holds: impl Fn(&str) -> bool,
    ) -> std::result::Result<String, String> {
        self.member(key)?.text(what, holds)
    }

    fn name(&self, key: &str) -> std::result::Result<String, String> {
        self.string(key, REGISTRY_NAME, is_registry_name)
    }

    /// The operations: members of the operation enum, each an identifier in ASCII.
    fn operations(&self) -> std::result::Result<Vec<String>, String> {
        self.items("allowedOperations", |at| {
            at.text("a name of ASCII letters, digits and `_`", |name| {
                name.starts_with(|first: char| first.is_ascii_alphabetic() || first == '_')
                    && name
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            })
        })
    }

    /// Whether the member `key` is the first of the two `names`.
    fn one_of(&self, key: &str, names: [&str; 2]) -> std::result::Result<bool, String> {
        let [first, second] = names;
        let value = self.string(key, &format!("`{first}` or `{second}`"), |value| {
            value == first || value == second
        })?;
        Ok(value == first)
    }

    /// The integer `key`, from `-limit - 1` (`-limit` for [`SAFE`]) to `limit`, as JavaScript reads
    /// it: `1.0` is an integer.
    fn integer(&self, key: &str, limit: f64) -> std::result::Result<i64, String> {
        let at = self.member(key)?;
        let least = if limit < SAFE { -limit - 1.0 } else { -limit };
        at.value
            .as_f64()
            .filter(|number| number.fract() == 0.0 && (least..=limit).contains(number))
            .map(|number| {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "the value is an integer a double holds exactly"
                )]
                let number = number as i64;
                number
            })
            .ok_or_else(|| {
                let kind = if limit < SAFE {
                    "a signed int32"
                } else {
                    "an integer JavaScript holds exactly"
                };
                format!("{} is not {kind}", at.path)
            })
    }
}

fn is_registry_name(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_uppercase())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
}

/// The order of names in the files: the locale order of upper-case names, which is `_`, then the
/// digits, then the letters. In byte order `_` comes last.
fn sort_key(name: &str) -> Vec<u8> {
    name.bytes()
        .map(|byte| if byte == b'_' { 0 } else { byte })
        .collect()
}

/// A number with `_` between its thousands from five digits on.
fn number(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::from(if value < 0 { "-" } else { "" });

    for (index, digit) in digits.chars().enumerate() {
        if digits.len() >= 5 && index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push('_');
        }
        out.push(digit);
    }

    out
}

/// The family enum, by identifier. Prettier never breaks one of its lines.
fn family_enum(manifest: &Manifest, tab: usize) -> String {
    let mut families: Vec<&Family> = manifest.families.iter().collect();
    families.sort_by_key(|family| family.id);
    let mut out = format!("export enum {FAMILY} {{");

    for family in &families {
        let _ = write!(out, "\n{:tab$}{} = {},", "", family.name, number(family.id));
    }

    if !families.is_empty() {
        out.push('\n');
    }
    let _ = write!(out, "}}\n\nObject.freeze({FAMILY});\n");
    out
}

/// A value to the right of `:` or `=`, by how Prettier breaks a line before it.
enum Right {
    /// A literal: never on a line of its own.
    Literal(Doc),
    /// A member such as `Enum.NAME`, or a string: on the next line when it does not fit.
    Member(Doc),
    /// Anything else: on the next line when its first line does not fit.
    Other(Doc),
}

/// The single argument of an `Object.freeze` call.
struct Argument {
    doc: Doc,
    /// Whether its braces stay beside the parentheses: an object or array with entries.
    hugged: bool,
}

/// Builds the registry as Prettier's document of the same source, and prints it.
struct Printer<'o> {
    options: &'o Options,
    /// The next group identifier.
    next: Cell<doc::GroupId>,
}

impl<'o> Printer<'o> {
    fn new(options: &'o Options) -> Self {
        Self {
            options,
            next: Cell::new(0),
        }
    }

    /// The registry file.
    fn registry(&self, manifest: &Manifest) -> String {
        let statics = || manifest.families.iter().filter(|family| !family.dynamic);
        let mut statements = vec![
            import("import type", [DEFINITION, KEY], "../interface"),
            import("import", [FAMILY, OPERATION], "../enum"),
        ];

        for family in &manifest.families {
            statements.push(self.resources(family));
            statements.push(self.definition(family));
        }
        statements.extend(statics().map(|family| self.static_keys(family)));

        let definitions = manifest.families.iter().map(|family| {
            self.property(
                &format!("[{FAMILY}.{}]", family.name),
                Right::Other(text(format!("{}_DEFINITION", family.name))),
            )
        });
        let keys = statics().map(|family| {
            self.property(
                &family.name,
                Right::Other(text(format!("{}_STATIC_KEYS", family.name))),
            )
        });
        let bag = object(
            vec![
                self.property(
                    "FAMILY_DEFINITIONS",
                    Right::Other(freeze(&object(definitions.collect(), false))),
                ),
                self.property(
                    "RESOURCE_DOMAIN",
                    Right::Member(text(format!("\"{}\"", manifest.resource_domain))),
                ),
                self.property(
                    "SCHEMA_VERSION",
                    Right::Literal(text(manifest.schema_version.to_string())),
                ),
                self.property(
                    "STATIC_KEYS",
                    Right::Other(freeze(&object(keys.collect(), false))),
                ),
            ],
            true,
        );
        let bag = Argument {
            doc: group(concat(vec![
                bag.doc,
                text(" as const satisfies "),
                registry_type(),
            ])),
            hugged: true,
        };
        statements.push(concat(vec![
            directive(
                &self.options.typedef_rule,
                "Generated constant preserves manifest-derived literal key types.",
            ),
            text("export "),
            self.constant(text(REGISTRY), &bag),
        ]));

        let blank = concat(vec![hardline(), hardline()]);
        let file = concat(vec![join(&blank, statements), hardline()]);
        doc::print(&file, self.options.print_width, self.options.tab_width)
    }

    /// `const <FAMILY>_RESOURCES`: each resource with its operations and identifier.
    fn resources(&self, family: &Family) -> Doc {
        let resources = family.resources.iter().map(|resource| {
            let entry = object(
                vec![
                    self.operations(&resource.operations),
                    self.integer("resourceId", resource.id, "resource ABI"),
                ],
                true,
            );
            self.property(&resource.name, Right::Other(freeze(&entry)))
        });
        let name = format!("{}_RESOURCES: {DEFINITION}[\"resources\"]", family.name);
        self.constant(text(name), &object(resources.collect(), false))
    }

    /// `const <FAMILY>_DEFINITION`.
    fn definition(&self, family: &Family) -> Doc {
        let predecessors = family.predecessors.iter();
        let entries = vec![
            self.operations(&family.operations),
            self.property("familyId", family_member(&family.name)),
            self.property("isDynamic", boolean(family.dynamic)),
            self.property("isProduction", boolean(family.production)),
            self.property(
                "predecessorFamilies",
                Right::Other(freeze(&array(
                    predecessors.map(|name| format!("{FAMILY}.{name}")),
                ))),
            ),
            match family.rank {
                None => self.property("rank", Right::Literal(text("null"))),
                Some(rank) => self.integer("rank", rank, "lock-order rank"),
            },
            self.property(
                "resources",
                Right::Other(text(format!("{}_RESOURCES", family.name))),
            ),
        ];
        let name = format!("{}_DEFINITION: {DEFINITION}", family.name);
        self.constant(text(name), &object(entries, true))
    }

    /// `const <FAMILY>_STATIC_KEYS`: the key of each resource.
    fn static_keys(&self, family: &Family) -> Doc {
        let keys = family.resources.iter().map(|resource| {
            let key = object(
                vec![
                    self.property("family", family_member(&family.name)),
                    self.property("familyId", family_member(&family.name)),
                    self.integer("resourceKey", resource.id, "resource ABI"),
                ],
                true,
            );
            self.property(
                &resource.name,
                Right::Other(concat(vec![
                    freeze(&key),
                    text(format!(" as unknown as Readonly<{KEY}>")),
                ])),
            )
        });
        let names: Vec<String> = family
            .resources
            .iter()
            .map(|resource| format!("\"{}\"", resource.name))
            .collect();
        let names = match names.as_slice() {
            // A static family without resources, which the manifest rule reports, has no key.
            [] => text("never"),
            [name] => text(name),
            names => {
                let bar = concat(vec![line(), text("| ")]);
                group(concat(vec![
                    if_broken("| "),
                    join(&bar, names.iter().map(text).collect()),
                ]))
            }
        };
        let left = concat(vec![
            text(format!("{}_STATIC_KEYS: Readonly", family.name)),
            type_arguments(vec![record(names, text(format!("Readonly<{KEY}>")))]),
        ]);
        self.constant(left, &object(keys.collect(), false))
    }

    fn operations(&self, operations: &[String]) -> Doc {
        self.property(
            "allowedOperations",
            Right::Other(freeze(&array(
                operations.iter().map(|name| format!("{OPERATION}.{name}")),
            ))),
        )
    }

    /// `key: value`, below the directive that admits its number.
    fn integer(&self, key: &str, value: i64, owns: &str) -> Doc {
        let property = self.property(key, Right::Literal(text(number(value))));

        if (-1..=1).contains(&value) {
            return property;
        }

        concat(vec![
            directive(
                &self.options.magic_numbers_rule,
                &format!("Generated manifest owns the frozen {owns}."),
            ),
            property,
        ])
    }

    /// `key: value` of an object literal.
    fn property(&self, key: &str, value: Right) -> Doc {
        // Prettier keeps a value beside a key so short that a line of its own would gain nothing.
        let short = key.len() < self.options.tab_width + 3;
        let key = text(format!("{key}:"));

        group(match value {
            Right::Literal(value) => concat(vec![key, text(" "), value]),
            Right::Member(value) | Right::Other(value) if short => {
                concat(vec![key, text(" "), value])
            }
            Right::Member(value) => concat(vec![key, group(indent(concat(vec![line(), value])))]),
            Right::Other(value) => self.below(key, value),
        })
    }

    /// `const <left> = Object.freeze(<argument>);`.
    fn constant(&self, left: Doc, argument: &Argument) -> Doc {
        let left = concat(vec![group(left), text(" =")]);

        group(concat(vec![
            text("const "),
            group(self.below(left, freeze(argument))),
            text(";"),
        ]))
    }

    /// `left value`, with `value` indented on the next line when its first line does not fit.
    fn below(&self, left: Doc, value: Doc) -> Doc {
        let id = self.next.get();
        self.next.set(id + 1);

        concat(vec![
            left,
            group_with_id(indent(line()), id),
            indent_if_broken(value, id),
        ])
    }
}

fn boolean(value: bool) -> Right {
    Right::Literal(text(if value { "true" } else { "false" }))
}

fn family_member(name: &str) -> Right {
    Right::Member(text(format!("{FAMILY}.{name}")))
}

/// The directive that disables the lint rule `rule` on the next line, and that line's break; empty
/// for no rule.
fn directive(rule: &str, reason: &str) -> Doc {
    if rule.is_empty() {
        return text("");
    }

    concat(vec![
        text(format!("// eslint-disable-next-line {rule} -- {reason}")),
        hardline(),
    ])
}

/// `<keyword> { <names> } from "<module>";`.
fn import(keyword: &str, names: [&str; 2], module: &str) -> Doc {
    concat(vec![
        text(format!("{keyword} ")),
        braces(names.map(text).into(), false),
        text(format!(" from \"{module}\";")),
    ])
}

/// `{ <entries> }`, with a comma after each entry when broken.
fn braces(entries: Vec<Doc>, broken: bool) -> Doc {
    let comma = concat(vec![text(","), line()]);
    let contents = concat(vec![
        text("{"),
        indent(concat(vec![line(), join(&comma, entries)])),
        if_broken(","),
        line(),
        text("}"),
    ]);

    if broken {
        broken_group(contents)
    } else {
        group(contents)
    }
}

/// An object literal; `broken` when its source starts a new line after the brace, which Prettier
/// keeps.
fn object(entries: Vec<Doc>, broken: bool) -> Argument {
    let hugged = !entries.is_empty();

    Argument {
        doc: if hugged {
            braces(entries, broken)
        } else {
            text("{}")
        },
        hugged,
    }
}

/// An array literal of members.
fn array(items: impl Iterator<Item = String>) -> Argument {
    let items: Vec<Doc> = items.map(text).collect();
    let hugged = !items.is_empty();
    let comma = concat(vec![text(","), line()]);

    Argument {
        doc: if hugged {
            group(concat(vec![
                text("["),
                indent(concat(vec![
                    softline(),
                    join(&comma, items),
                    if_broken(","),
                ])),
                softline(),
                text("]"),
            ]))
        } else {
            text("[]")
        },
        hugged,
    }
}

/// `Object.freeze(<argument>)`. Prettier tries the argument beside the parentheses, then the same
/// with the argument broken, then the argument on lines of its own.
fn freeze(argument: &Argument) -> Doc {
    let Argument { doc, hugged } = argument;
    let beside = |doc| concat(vec![text("("), doc, text(")")]);

    let arguments = if *hugged {
        let own_lines = broken_group(concat(vec![
            text("("),
            indent(concat(vec![line(), doc.clone()])),
            text(","),
            line(),
            text(")"),
        ]));

        if doc::is_broken(doc) {
            concat(vec![
                break_parent(),
                choice(vec![beside(broken_group(doc.clone())), own_lines]),
            ])
        } else {
            choice(vec![
                beside(doc.clone()),
                beside(broken_group(doc.clone())),
                own_lines,
            ])
        }
    } else {
        group(concat(vec![
            text("("),
            indent(concat(vec![softline(), doc.clone()])),
            if_broken(","),
            softline(),
            text(")"),
        ]))
    };

    group(concat(vec![text("Object.freeze"), arguments]))
}

/// `<A, B>`.
fn type_arguments(arguments: Vec<Doc>) -> Doc {
    let comma = concat(vec![text(","), line()]);

    group(concat(vec![
        text("<"),
        indent(concat(vec![softline(), join(&comma, arguments)])),
        softline(),
        text(">"),
    ]))
}

fn record(key: Doc, value: Doc) -> Doc {
    concat(vec![text("Record"), type_arguments(vec![key, value])])
}

fn readonly(of: Doc) -> Doc {
    concat(vec![text("Readonly"), type_arguments(vec![of])])
}

/// The type the exported constant satisfies.
fn registry_type() -> Doc {
    let entry = |name: &str, of: Doc| group(concat(vec![text(format!("readonly {name}: ")), of]));
    let semicolon = concat(vec![text(";"), line()]);
    let keys = record(text("string"), text(format!("Readonly<{KEY}>")));

    broken_group(concat(vec![
        text("{"),
        indent(concat(vec![
            line(),
            join(
                &semicolon,
                vec![
                    entry(
                        "FAMILY_DEFINITIONS",
                        readonly(record(text(FAMILY), text(DEFINITION))),
                    ),
                    entry("RESOURCE_DOMAIN", text("string")),
                    entry("SCHEMA_VERSION", text("number")),
                    entry(
                        "STATIC_KEYS",
                        readonly(record(text("string"), readonly(keys))),
                    ),
                ],
            ),
            if_broken(";"),
        ])),
        line(),
        text("}"),
    ]))
}
