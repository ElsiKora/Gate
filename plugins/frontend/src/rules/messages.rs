//! `frontend/messages`: every locale has the same message keys, no message is empty, every literal
//! key the code passes to its translation function is a message of the base locale, and every file of
//! the messages folder is one the layout reads.

use std::collections::{BTreeMap, BTreeSet};

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::serde_json::Value;
use gate_sdk::{Rule, Run};
use gate_typescript::SourceFile;
use gate_typescript::binding::ImportBindings;
use gate_typescript::call::TypeScriptCall;
use gate_typescript::oxc_ast::AstKind;
use gate_typescript::oxc_ast::ast::{
    Argument, BindingPattern, CallExpression, Expression, ObjectExpression, ObjectPropertyKind,
};
use gate_typescript::oxc_span::GetSpan;
use gate_typescript::oxc_syntax::symbol::SymbolId;
use gate_typescript::value::{string_like, unwrap};

use crate::code::{Project, imports};
use crate::options::{PACK, Pack};
use crate::rules::{Found, report};
use crate::standard::{FileName, folder_of, name_of, within};

/// The rule.
#[derive(Debug, Default)]
pub struct Messages;

/// How the messages folder is laid out.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, JsonSchema, PartialEq)]
#[serde(crate = "gate_sdk::serde", rename_all = "kebab-case")]
#[schemars(crate = "gate_sdk::schemars")]
pub enum Layout {
    /// One file per locale: `<locale>.json`.
    #[default]
    LocaleFiles,
    /// One file per locale and area: `<locale>/<area>.json`.
    AreaFiles,
}

/// The options of `frontend/messages`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    default,
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// The locale whose messages every other locale and every key in the code is checked against.
    pub base_locale: String,
    /// The files of the messages folder: `locale-files`, one `<locale>.json` per locale, or
    /// `area-files`, one `<locale>/<area>.json` per locale and area.
    pub layout: Layout,
    /// The area of an i18next call that names none, i18next's `defaultNS`: `translation` when it is
    /// not set. Only with `area-files`.
    pub default_area: Option<String>,
    /// The areas i18next searches after the call's own, its `fallbackNS`: none when it is not set.
    /// Only with `area-files`.
    pub fallback_areas: Option<Vec<String>>,
    /// Whether the app must have messages: a base locale without a file or without a message is then
    /// reported even when no code imports the translation library.
    pub required: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            base_locale: "en".to_owned(),
            layout: Layout::LocaleFiles,
            default_area: None,
            fallback_areas: None,
            required: false,
        }
    }
}

/// i18next's own `defaultNS`.
const DEFAULT_AREA: &str = "translation";

impl Rule<TypeScriptCall> for Messages {
    type Options = Options;

    const NAME: &'static str = "messages";
    const TITLE: &'static str = "Every locale has the same messages, none empty, and the code uses only messages that exist";
    const ASPECTS: &'static [&'static str] =
        &["locale-keys", "empty", "unknown-key", "unread", "duplicate"];
    const LANGUAGES: &'static [&'static str] = &["typescript"];
    const NEEDS: &'static [gate_sdk::Need] = &[PACK];

    fn check(&self, run: &mut Run<'_, Options, TypeScriptCall>) -> gate_sdk::Result<()> {
        run.with_call(|run, shared| {
            let project = Project::new(run, shared)?;
            let found = check(&project, run.options())?;
            report(run, found);
            Ok(())
        })
    }
}

/// The messages folder as the options lay it out.
struct Shape<'o> {
    folder: &'static str,
    layout: Layout,
    base: &'o str,
    /// The option `required`.
    required: bool,
}

/// Where a file of the messages folder sits.
enum Place<'p> {
    /// Where the layout reads the messages of one locale and area; `locale-files` has one area, the
    /// empty name.
    Read { locale: &'p str, area: &'p str },
    /// A file, or a folder and all it holds, that the layout does not read.
    Unread { path: String, folder: bool },
}

impl Shape<'_> {
    /// Where `path` sits; `None` outside the folder, and for a name that starts with `.`.
    fn place<'p>(&self, path: &'p str) -> Option<Place<'p>> {
        let rest = path.strip_prefix(self.folder)?.strip_prefix('/')?;
        let parts: Vec<&str> = rest.split('/').collect();
        if parts.iter().any(|part| part.starts_with('.')) {
            return None;
        }
        let unread_file = || Place::Unread {
            path: path.to_owned(),
            folder: false,
        };
        let unread_folder = |depth: usize| Place::Unread {
            path: format!("{}/{}", self.folder, parts[..depth].join("/")),
            folder: true,
        };

        Some(match (self.layout, parts.as_slice()) {
            (Layout::LocaleFiles, &[name]) => match json_stem(name) {
                Some(locale) => Place::Read { locale, area: "" },
                None => unread_file(),
            },
            (Layout::AreaFiles, &[locale, name]) => match json_stem(name) {
                Some(area) => Place::Read { locale, area },
                None => unread_file(),
            },
            (Layout::AreaFiles, &[_]) => unread_file(),
            (Layout::LocaleFiles, _) => unread_folder(1),
            (Layout::AreaFiles, _) => unread_folder(2),
        })
    }

    /// The paths the layout reads, for a message.
    fn form(&self) -> String {
        match self.layout {
            Layout::LocaleFiles => format!("{}/<locale>.json", self.folder),
            Layout::AreaFiles => format!("{}/<locale>/<area>.json", self.folder),
        }
    }

    /// What holds the messages of `locale`: its file, or its folder with a slash at the end.
    fn home(&self, locale: &str) -> String {
        format!("{}/{}", self.folder, self.home_name(locale))
    }

    /// The name of [`Shape::home`] in the messages folder.
    fn home_name(&self, locale: &str) -> String {
        match self.layout {
            Layout::LocaleFiles => format!("{locale}.json"),
            Layout::AreaFiles => format!("{locale}/"),
        }
    }

    /// Where the messages of the base locale are written, for a help text.
    fn base_place(&self) -> String {
        match self.layout {
            Layout::LocaleFiles => format!("{}/{}.json", self.folder, self.base),
            Layout::AreaFiles => format!("{}/{}/<area>.json", self.folder, self.base),
        }
    }

    /// The finding about `path`, which the layout does not read.
    fn unread(&self, path: &str, folder: bool) -> Found {
        let root = self.folder;
        let form = self.form();
        let name = name_of(path);
        let locale = json_stem(name).filter(|_| folder_of(path) == root);
        let help = match (self.layout, locale) {
            (Layout::LocaleFiles, _) if folder => format!(
                "write its messages in {form}, or set layout = \"area-files\" for one file per locale and area, {root}/<locale>/<area>.json"
            ),
            (Layout::AreaFiles, Some(locale)) => format!(
                "split its messages into {root}/{locale}/<area>.json, or set layout = \"locale-files\" for one file per locale"
            ),
            _ => format!("write its messages as JSON in {form}, or move it out of {root}/"),
        };
        let slash = if folder { "/" } else { "" };

        Found::at(
            "unread",
            path,
            format!("{path}{slash} is not read: messages are {form}"),
            help,
        )
    }
}

/// The name of a `.json` file without its extension; `None` for any other file.
fn json_stem(name: &str) -> Option<&str> {
    name.strip_suffix(".json")
}

/// One messages file the layout reads.
struct File<'p> {
    path: &'p str,
    locale: &'p str,
    area: &'p str,
    /// Its message keys, dotted; `None` when its JSON is not an object.
    keys: Option<BTreeSet<String>>,
    /// The keys of the object itself, in the file's order.
    top: Vec<String>,
}

/// The areas an i18next call reads, as the options name them.
struct Areas<'o> {
    default: &'o str,
    fallback: &'o [String],
}

fn check(project: &Project<'_, '_>, options: &Options) -> gate_sdk::Result<Vec<Found>> {
    let areas = areas(project.pack, options)?;
    let shape = Shape {
        folder: project.pack.messages_folder(),
        layout: options.layout,
        base: &options.base_locale,
        required: options.required,
    };
    let mut found = Vec::new();
    let mut files = Vec::new();
    let mut unread = BTreeMap::new();

    for path in project.paths.iter().copied() {
        match shape.place(path) {
            Some(Place::Read { locale, area }) => {
                files.extend(read(project, path, locale, area, &mut found)?);
            }
            Some(Place::Unread { path, folder }) => {
                unread.insert(path, folder);
            }
            None => {}
        }
    }
    found.extend(
        unread
            .iter()
            .map(|(path, folder)| shape.unread(path, *folder)),
    );

    let mut base = files.iter().filter(|file| file.locale == shape.base);
    if base.all(|file| file.keys.as_ref().is_some_and(BTreeSet::is_empty)) {
        let missing = missing_base(project, &shape, &files, &unread)?;
        if missing.is_some() || !files.iter().any(|file| file.locale == shape.base) {
            found.extend(missing);
            return Ok(found);
        }
    }

    compare(&shape, project.pack, &files, &mut found);
    if project.pack == Pack::Nextjs && shape.layout == Layout::AreaFiles {
        duplicates(&files, &mut found);
    }
    let base = Base::new(&shape, project.pack, &files, areas);
    unknown_keys(project, &base, &mut found)?;
    Ok(found)
}

/// The areas of the options when the layout has areas and the pack translates with i18next, which
/// names them; `None` otherwise, where the two options about them have no meaning.
fn areas(pack: Pack, options: &Options) -> gate_sdk::Result<Option<Areas<'_>>> {
    if options.layout == Layout::AreaFiles && pack != Pack::Nextjs {
        let mut names = options
            .default_area
            .iter()
            .chain(options.fallback_areas.iter().flatten());
        if names.any(String::is_empty) {
            return Err(gate_sdk::Error::config(
                "option default-area or fallback-areas has an empty name; write the name of an area, home for home.json",
            ));
        }
        return Ok(Some(Areas {
            default: options.default_area.as_deref().unwrap_or(DEFAULT_AREA),
            fallback: options.fallback_areas.as_deref().unwrap_or_default(),
        }));
    }
    for (name, set) in [
        ("default-area", options.default_area.is_some()),
        ("fallback-areas", options.fallback_areas.is_some()),
    ] {
        if set {
            return Err(gate_sdk::Error::config(format!(
                "option {name} is read only with layout = \"area-files\" in a pack that translates with i18next (react-vite, tanstack-start, react-library); remove it, or set that layout"
            )));
        }
    }
    Ok(None)
}

/// The messages of `path`, with a finding for each empty one, or for a file that holds no object;
/// `None` when the file has no text to read.
///
/// # Errors
/// When the file cannot be read or is not JSON.
fn read<'p>(
    project: &Project<'_, '_>,
    path: &'p str,
    locale: &'p str,
    area: &'p str,
    found: &mut Vec<Found>,
) -> gate_sdk::Result<Option<File<'p>>> {
    let Some(text) = project.text(path)? else {
        return Ok(None);
    };
    let value: Value = gate_sdk::serde_json::from_str(&text).map_err(|error| {
        gate_sdk::Error::new(format!(
            "{path} is not JSON ({error}); fix the messages file, which frontend/messages reads"
        ))
    })?;
    let Value::Object(object) = &value else {
        found.push(Found::at(
            "unread",
            path,
            format!("{path} holds no messages: its JSON is not an object"),
            "write the messages as an object of keys and texts, or remove the file",
        ));
        return Ok(Some(File {
            path,
            locale,
            area,
            keys: None,
            top: Vec::new(),
        }));
    };
    let top = object.keys().cloned().collect();
    let mut keys = BTreeSet::new();
    leaves(&value, "", &mut |key, leaf| {
        if leaf.as_str().is_some_and(|text| text.trim().is_empty()) {
            found.push(
                Found::at(
                    "empty",
                    path,
                    format!("{path} has the empty message {key}"),
                    "write the message, or remove the key from every locale",
                )
                .named(key),
            );
        }
        keys.insert(key.to_owned());
    });

    Ok(Some(File {
        path,
        locale,
        area,
        keys: Some(keys),
        top,
    }))
}

/// The finding about a base locale without messages: it has no file, or only files that hold none.
/// Such a project may be an app without translations, so without a file of any locale a file the
/// layout does not read or an import of the pack's translation library has to say that messages are
/// expected, and beside empty files an import; the option `required` says it for both. A base locale
/// that is there in the other layout is not missing: the finding about the unread file or folder
/// names it.
fn missing_base(
    project: &Project<'_, '_>,
    shape: &Shape<'_>,
    files: &[File<'_>],
    unread: &BTreeMap<String, bool>,
) -> gate_sdk::Result<Option<Found>> {
    let (folder, base) = (shape.folder, shape.base);
    let empty = files.iter().any(|file| file.locale == base);
    let other_layout = match shape.layout {
        Layout::LocaleFiles => format!("{folder}/{base}"),
        Layout::AreaFiles => format!("{folder}/{base}.json"),
    };
    if !empty && unread.contains_key(&other_layout) {
        return Ok(None);
    }

    // Beside the files of other locales the base locale is expected, whoever imports the library.
    let alone = empty || files.is_empty();
    let required = alone && shape.required;
    let importer = if alone && !required {
        importer(project)?
    } else {
        None
    };
    let unexpected = empty || (files.is_empty() && unread.is_empty());
    if unexpected && !required && importer.is_none() {
        return Ok(None);
    }
    let message = if empty {
        format!("{} holds no message of the base locale", shape.home(base))
    } else {
        format!(
            "{folder}/ has no {}, the base locale",
            shape.home_name(base)
        )
    };
    let place = shape.base_place();
    let help = if required {
        format!(
            "option required is true: write the messages of {base} in {place}, set base-locale when the app is written in another language, or remove the option when the app needs no messages"
        )
    } else if let Some((path, specifier)) = importer {
        format!(
            "{path} imports {specifier}: write the messages of {base} in {place}, or turn the rule off when the messages are not in this repository"
        )
    } else {
        "add the base locale's messages, or set base-locale to the locale the app is written in"
            .to_owned()
    };

    Ok(Some(Found::at("locale-keys", folder, message, help)))
}

/// The packages the pack translates with. The import of one says that the app has messages.
fn libraries(pack: Pack) -> &'static [&'static str] {
    if pack == Pack::Nextjs {
        &["next-intl"]
    } else {
        &["react-i18next", "i18next"]
    }
}

/// The first file in path order, tests and stories left out, that imports the pack's translation
/// library by value, and the specifier it imports.
fn importer(project: &Project<'_, '_>) -> gate_sdk::Result<Option<(String, String)>> {
    let mut code: Vec<&str> = project.all_code().collect();
    code.sort_unstable();

    for path in code {
        if FileName::new(name_of(path)).test_or_story() {
            continue;
        }
        let Some(file) = project.parse(path)? else {
            continue;
        };
        let library = imports(&file).into_iter().find(|import| {
            !import.type_only
                && !import.type_names
                && libraries(project.pack)
                    .iter()
                    .any(|library| within(&import.specifier, library))
        });
        if let Some(import) = library {
            return Ok(Some((path.to_owned(), import.specifier)));
        }
    }
    Ok(None)
}

/// Compares each locale with the base locale, file by file.
fn compare(shape: &Shape<'_>, pack: Pack, files: &[File<'_>], found: &mut Vec<Found>) {
    let mut locales: BTreeMap<&str, BTreeMap<&str, &File<'_>>> = BTreeMap::new();
    for file in files {
        locales
            .entry(file.locale)
            .or_default()
            .insert(file.area, file);
    }
    let Some(base) = locales.remove(shape.base) else {
        return;
    };
    let base_home = shape.home(shape.base);

    for (locale, areas) in &locales {
        for (area, file) in areas {
            match base.get(area) {
                Some(base) => compare_keys(pack, base, file, found),
                None => found.push(Found::at(
                    "locale-keys",
                    file.path,
                    format!("{} is an area that {base_home} lacks", file.path),
                    "add the area to every locale, or remove it from this one",
                )),
            }
        }
        for area in base.keys().filter(|area| !areas.contains_key(*area)) {
            let folder = format!("{}/{locale}", shape.folder);
            found.push(
                Found::at(
                    "locale-keys",
                    &folder,
                    format!("{folder}/ has no {area}.json, an area of {base_home}"),
                    "translate the area into this locale",
                )
                .named(&format!("{area}.json")),
            );
        }
    }
}

/// Reports every key one of the two files has and the other lacks, at the locale that differs.
fn compare_keys(pack: Pack, base: &File<'_>, locale: &File<'_>, found: &mut Vec<Found>) {
    let (Some(base_keys), Some(keys)) = (&base.keys, &locale.keys) else {
        return;
    };
    let plurals = pack != Pack::Nextjs;
    let other_forms = |key: &str, keys: &BTreeSet<String>| {
        plurals
            && plural_stem(key)
                .is_some_and(|stem| keys.iter().any(|known| plural_stem(known) == Some(stem)))
    };

    for key in keys.difference(base_keys) {
        if other_forms(key.as_str(), base_keys) {
            continue;
        }
        found.push(
            Found::at(
                "locale-keys",
                locale.path,
                format!(
                    "{} has the message {key}, which {} lacks",
                    locale.path, base.path
                ),
                "add the message to every locale, or remove it from this one",
            )
            .named(key),
        );
    }
    for key in base_keys.difference(keys) {
        if other_forms(key.as_str(), keys) {
            continue;
        }
        found.push(
            Found::at(
                "locale-keys",
                locale.path,
                format!("{} lacks the message {key} of {}", locale.path, base.path),
                "translate the message into this locale",
            )
            .named(key),
        );
    }
}

/// Reports every key two files of one locale have at the top: next-intl's files are spread into one
/// object, where the later value replaces the earlier one with all its messages.
fn duplicates(files: &[File<'_>], found: &mut Vec<Found>) {
    let mut first: BTreeMap<(&str, &str), &str> = BTreeMap::new();
    for file in files {
        for key in &file.top {
            let Some(other) = first.get(&(file.locale, key.as_str())) else {
                first.insert((file.locale, key.as_str()), file.path);
                continue;
            };
            found.push(
                Found::at(
                    "duplicate",
                    file.path,
                    format!("{} has the key {key}, which {other} has too", file.path),
                    "keep each top-level key in one file of a locale; spread into one object, one of the two replaces the other",
                )
                .named(key),
            );
        }
    }
}

/// The messages of the base locale as the code names them.
struct Base<'o> {
    /// The base locale's file, or its folder.
    home: String,
    /// The message keys by area; every key is in the empty area when a call names none.
    keys: BTreeMap<&'o str, BTreeSet<&'o str>>,
    /// The areas with a file that holds no object. That file is reported, not each key it may have.
    broken: BTreeSet<&'o str>,
    areas: Option<Areas<'o>>,
}

impl<'o> Base<'o> {
    fn new(shape: &Shape<'_>, pack: Pack, files: &'o [File<'_>], areas: Option<Areas<'o>>) -> Self {
        let mut keys: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        let mut broken = BTreeSet::new();
        for file in files.iter().filter(|file| file.locale == shape.base) {
            let area = if pack == Pack::Nextjs { "" } else { file.area };
            keys.entry(area)
                .or_default()
                .extend(file.keys.iter().flatten().map(String::as_str));
            if file.keys.is_none() {
                broken.insert(area);
            }
        }
        Self {
            home: shape.home(shape.base),
            keys,
            broken,
            areas,
        }
    }

    /// Whether the base locale has the message `used` asks for, in one of its areas or a fallback one,
    /// or one of these areas is broken.
    fn has(&self, used: &Used) -> bool {
        if let Some(written) = &used.open {
            return self.may_have(written);
        }
        let fallback = self.areas.iter().flat_map(|areas| areas.fallback);
        used.areas
            .iter()
            .chain(fallback)
            .map(String::as_str)
            .chain(used.areas.is_empty().then_some(""))
            .any(|area| {
                self.broken.contains(area)
                    || self
                        .keys
                        .get(area)
                        .is_some_and(|keys| used.form.satisfied(&used.key, keys))
            })
    }

    /// Whether a call that writes the key `written`, with options the rule does not see, may find a
    /// message. They may hold a prefix, an area, a count, a context or `returnObjects`, so any area
    /// counts, and any key that is `written`, ends with it after a dot, or goes on after it with a form
    /// or a key below it. What stands before a colon may be an area.
    fn may_have(&self, written: &str) -> bool {
        let below = written.split_once(':').map(|(_, key)| key);
        !self.broken.is_empty()
            || self.keys.values().flatten().any(|known| {
                std::iter::once(0)
                    .chain(known.match_indices('.').map(|(dot, _)| dot + 1))
                    .flat_map(|start| {
                        std::iter::once(written)
                            .chain(below)
                            .filter_map(move |key| known[start..].strip_prefix(key))
                    })
                    .any(|after| after.is_empty() || after.starts_with(['_', '.']))
            })
    }
}

/// Reports every literal key the code shows that `base` lacks.
fn unknown_keys(
    project: &Project<'_, '_>,
    base: &Base<'_>,
    found: &mut Vec<Found>,
) -> gate_sdk::Result<()> {
    for path in project.all_code() {
        let Some(file) = project.parse(path)? else {
            continue;
        };
        for used in used_keys(project.pack, base.areas.as_ref(), &file) {
            if base.has(&used) {
                continue;
            }
            let key = match used.areas.first() {
                Some(area) => format!("{area}:{}", used.key),
                None => used.key,
            };
            found.push(
                Found::at(
                    "unknown-key",
                    path,
                    format!("{path} shows the message {key}, which {} lacks", base.home),
                    "add the message to every locale, or correct the key",
                )
                .line(used.line)
                .named(&key),
            );
        }
    }
    Ok(())
}

/// The plural forms i18next appends to a key used with `count`: `key_one`, `key_other`, and the
/// ordinal forms `key_ordinal_one` and the like.
const PLURAL_FORMS: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

/// How the code passes a key to i18next's `t`: with `count` (a plural), with a literal `context`,
/// or with neither. next-intl writes plurals inside the message and reads no suffix.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct Form {
    plural: bool,
    context: Option<String>,
}

impl Form {
    /// Whether `keys` hold a message for `key` in this form: `key` itself; with a context `x`,
    /// `key_x`; with a count, `key_<form>` or `key_ordinal_<form>`, after the context when there
    /// is one.
    fn satisfied(&self, key: &str, keys: &BTreeSet<&str>) -> bool {
        let mut stems = vec![key.to_owned()];
        if let Some(context) = &self.context {
            stems.push(format!("{key}_{context}"));
        }
        stems.iter().any(|stem| {
            keys.contains(stem.as_str())
                || (self.plural
                    && PLURAL_FORMS.iter().any(|form| {
                        keys.contains(format!("{stem}_{form}").as_str())
                            || keys.contains(format!("{stem}_ordinal_{form}").as_str())
                    }))
        })
    }
}

/// The key a plural key is a form of: `items` for `items_one` or `items_ordinal_few`. Locales hold
/// the forms their language has, so a form one locale lacks is no missing message.
fn plural_stem(key: &str) -> Option<&str> {
    PLURAL_FORMS.iter().find_map(|form| {
        key.strip_suffix(form)
            .and_then(|rest| rest.strip_suffix('_'))
            .map(|rest| rest.strip_suffix("_ordinal").unwrap_or(rest))
    })
}

/// Calls `leaf` with the dotted key of every leaf of `value`.
fn leaves(value: &Value, prefix: &str, leaf: &mut dyn FnMut(&str, &Value)) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let dotted = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                leaves(child, &dotted, leaf);
            }
        }
        _ if !prefix.is_empty() => leaf(prefix, value),
        _ => {}
    }
}

/// One message the code asks for.
struct Used {
    /// The areas the call searches, the first being its own; none where the layout has no areas a
    /// call names.
    areas: Vec<String>,
    /// The key, with the namespace or key prefix of its function.
    key: String,
    line: u32,
    form: Form,
    /// The key as the call writes it, when the call's options are not written out.
    open: Option<String>,
}

/// A text a call may pass, as far as the source shows it.
#[derive(Clone, Debug, Eq, PartialEq)]
enum Text {
    /// None, or an empty one.
    Absent,
    /// A literal.
    Known(String),
    /// Something the rule cannot read without running the code, such as a variable.
    Unread,
}

/// A translation function `file` binds.
struct Bound {
    symbol: SymbolId,
    /// The area its hook names, for i18next.
    area: Text,
    /// Its namespace (next-intl) or key prefix (i18next); empty for none.
    prefix: String,
}

/// The literal keys `file` passes to its translation functions, as the pack binds them. A call whose
/// hook names an area that is not a literal is left out.
fn used_keys(pack: Pack, areas: Option<&Areas<'_>>, file: &SourceFile<'_>) -> Vec<Used> {
    let bound = bound_functions(pack, file);
    let semantic = file.semantic();
    let nodes = semantic.nodes();
    let mut keys = Vec::new();

    for function in bound {
        for reference in semantic.scoping().get_resolved_references(function.symbol) {
            let node = nodes.get_node(reference.node_id());
            let call = match nodes.parent_kind(node.id()) {
                AstKind::CallExpression(call) if call.callee.span() == node.span() => call,
                AstKind::StaticMemberExpression(member)
                    if matches!(member.property.name.as_str(), "rich" | "markup" | "raw") =>
                {
                    let member_id = nodes.parent_id(node.id());
                    match nodes.parent_kind(member_id) {
                        AstKind::CallExpression(call) if call.callee.span() == member.span => call,
                        _ => continue,
                    }
                }
                _ => continue,
            };
            let Some(key) = first_text(call) else {
                continue;
            };
            let options = if pack == Pack::Nextjs {
                Some(Asked::default())
            } else {
                asked(call)
            };
            // An `ns` that is not a literal matters only where a call names an area.
            let options = options.filter(|asked| areas.is_none() || asked.areas.is_some());
            let open = options.is_none().then(|| key.clone());
            let asked = options.unwrap_or_default();
            let prefix = asked.prefix.as_deref().unwrap_or(&function.prefix);
            let full = if prefix.is_empty() {
                key
            } else {
                format!("{prefix}.{key}")
            };
            let (areas, key) = match areas {
                None => (Vec::new(), full),
                Some(areas) => match addressed(
                    full,
                    asked.areas.unwrap_or_default(),
                    &function.area,
                    areas.default,
                ) {
                    Some(address) => address,
                    None => continue,
                },
            };
            keys.push(Used {
                areas,
                key,
                line: file.line(call.span.start),
                form: asked.form,
                open,
            });
        }
    }

    keys
}

/// The areas and the key an i18next call asks for, in i18next's order: the area `full` names before a
/// colon, the call's `own` areas, its hook's, then `default`. `None` when the hook's decides and is not
/// a literal.
fn addressed(
    full: String,
    own: Vec<String>,
    hook: &Text,
    default: &str,
) -> Option<(Vec<String>, String)> {
    if let Some((area, key)) = full.split_once(':')
        && !natural(&full)
    {
        return Some((vec![area.to_owned()], key.replace(':', ".")));
    }
    if !own.is_empty() {
        return Some((own, full));
    }
    match hook {
        Text::Absent => Some((vec![default.to_owned()], full)),
        Text::Known(area) => Some((vec![area.clone()], full)),
        Text::Unread => None,
    }
}

/// What the options of an i18next call say of its message.
struct Asked {
    /// `ns`, the areas in place of the hook's: empty when the call names none, `None` when they are
    /// not literals.
    areas: Option<Vec<String>>,
    /// `keyPrefix`, the prefix in place of the hook's; an empty one takes the hook's away.
    prefix: Option<String>,
    /// `count` and `context`.
    form: Form,
}

impl Default for Asked {
    fn default() -> Self {
        Self {
            areas: Some(Vec::new()),
            prefix: None,
            form: Form::default(),
        }
    }
}

/// What the options of the i18next call `call` say: the object after the key, or after the texts that
/// follow the key, which i18next takes for the default value and a description. `None` when the
/// options, or their `keyPrefix`, are not written out, such as a variable or a spread.
fn asked(call: &CallExpression<'_>) -> Option<Asked> {
    for argument in call.arguments.iter().skip(1) {
        let value = unwrap(argument.as_expression()?);
        if let Expression::ObjectExpression(options) = value {
            return asked_in(options);
        }
        // A text with values in it is a text all the same.
        if !matches!(value, Expression::TemplateLiteral(_)) && known(value) == Text::Unread {
            return None;
        }
    }
    Some(Asked::default())
}

/// [`asked`] of the options object.
fn asked_in(options: &ObjectExpression<'_>) -> Option<Asked> {
    if spread(options) {
        return None;
    }
    let prefix = match written(options, "keyPrefix") {
        None => None,
        Some(value) => match (string_like(unwrap(value)), known(value)) {
            (Some(prefix), _) => Some(prefix),
            // `undefined` and `null` leave the hook's.
            (None, Text::Absent) => None,
            (None, _) => return None,
        },
    };
    let context = match written(options, "context").map(known) {
        Some(Text::Known(context)) => Some(context),
        _ => None,
    };

    Some(Asked {
        areas: written(options, "ns").map_or_else(|| Some(Vec::new()), area_names),
        prefix,
        form: Form {
            plural: written(options, "count").is_some(),
            context,
        },
    })
}

/// The areas `value`, the `ns` of a call, names: one, or a list, of which i18next searches each.
/// `None` when one is not a literal.
fn area_names(value: &Expression<'_>) -> Option<Vec<String>> {
    if let Expression::ArrayExpression(list) = unwrap(value) {
        return list
            .elements
            .iter()
            .map(|element| match known(element.as_expression()?) {
                Text::Known(area) => Some(area),
                Text::Absent | Text::Unread => None,
            })
            .collect();
    }
    match known(value) {
        Text::Absent => Some(Vec::new()),
        Text::Known(area) => Some(vec![area]),
        Text::Unread => None,
    }
}

/// Whether i18next takes `key` for a text in a language, whose colon separates no area: it has a
/// space or a sign of a sentence before its first dot, or anywhere when it has no dot.
fn natural(key: &str) -> bool {
    let start = match key.find('.') {
        Some(at) if at > 0 => &key[..at],
        _ => key,
    };
    start.contains([' ', ',', '?', '!', ';'])
}

/// The translation functions `file` binds, each with its area and its namespace or key prefix:
/// next-intl's `useTranslations(ns)` and `getTranslations(ns)` in Next.js, react-i18next's
/// `const { t } = useTranslation(ns, { keyPrefix })` elsewhere. One whose namespace (next-intl) or
/// key prefix is not a literal is left out, since its keys cannot be read.
fn bound_functions(pack: Pack, file: &SourceFile<'_>) -> Vec<Bound> {
    let factories: &[(&str, &str)] = if pack == Pack::Nextjs {
        &[
            ("next-intl", "useTranslations"),
            ("next-intl/server", "getTranslations"),
        ]
    } else {
        &[("react-i18next", "useTranslation")]
    };
    let mut bound = Vec::new();

    for (package, export) in factories {
        let Some(bindings) = ImportBindings::new(file, package, false) else {
            continue;
        };
        for node in file.semantic().nodes().iter() {
            let AstKind::VariableDeclarator(declarator) = node.kind() else {
                continue;
            };
            let Some(init) = &declarator.init else {
                continue;
            };
            let init = match init {
                Expression::AwaitExpression(awaited) => &awaited.argument,
                other => other,
            };
            let Expression::CallExpression(call) = init else {
                continue;
            };
            if bindings
                .resolve(&call.callee)
                .is_none_or(|names| names != [*export])
            {
                continue;
            }

            let (area, prefix) = if pack == Pack::Nextjs {
                (Text::Absent, namespace(call))
            } else {
                (hook_area(call), key_prefix(call))
            };
            let prefix = match prefix {
                Text::Absent => String::new(),
                Text::Known(prefix) => prefix,
                Text::Unread => continue,
            };
            let symbol = match &declarator.id {
                BindingPattern::BindingIdentifier(identifier) if pack == Pack::Nextjs => {
                    identifier.symbol_id.get()
                }
                BindingPattern::ObjectPattern(object) if pack != Pack::Nextjs => {
                    object.properties.iter().find_map(|property| {
                        match (property.key.static_name().as_deref(), &property.value) {
                            (Some("t"), BindingPattern::BindingIdentifier(identifier)) => {
                                identifier.symbol_id.get()
                            }
                            _ => None,
                        }
                    })
                }
                _ => None,
            };
            if let Some(symbol) = symbol {
                bound.push(Bound {
                    symbol,
                    area,
                    prefix,
                });
            }
        }
    }

    bound
}

/// The first argument of `call` as text, when it is a literal.
fn first_text(call: &CallExpression<'_>) -> Option<String> {
    call.arguments
        .first()
        .and_then(Argument::as_expression)
        .and_then(string_like)
}

/// next-intl's namespace: the first argument, or its `namespace` property.
fn namespace(call: &CallExpression<'_>) -> Text {
    argument(call, 0, |value| match value {
        Expression::ObjectExpression(object) => hook_property(object, "namespace"),
        _ => known(value),
    })
}

/// react-i18next's area: the first argument, or the first of a list, the one `t` searches.
fn hook_area(call: &CallExpression<'_>) -> Text {
    argument(call, 0, |value| match value {
        Expression::ArrayExpression(list) => match list.elements.first() {
            None => Text::Absent,
            Some(first) => first.as_expression().map_or(Text::Unread, known),
        },
        _ => known(value),
    })
}

/// react-i18next's key prefix: the `keyPrefix` of the second argument.
fn key_prefix(call: &CallExpression<'_>) -> Text {
    argument(call, 1, |value| match value {
        Expression::ObjectExpression(object) => hook_property(object, "keyPrefix"),
        // Not an object that is written out: `undefined`, or a variable.
        _ => known(value),
    })
}

/// What `read` makes of the argument of `call` at `index`; a spread is unread.
fn argument(
    call: &CallExpression<'_>,
    index: usize,
    read: impl FnOnce(&Expression<'_>) -> Text,
) -> Text {
    match call.arguments.get(index) {
        None => Text::Absent,
        Some(argument) => argument
            .as_expression()
            .map_or(Text::Unread, |value| read(unwrap(value))),
    }
}

/// The text of `expression`; `undefined`, `null` and the empty text are none.
fn known(expression: &Expression<'_>) -> Text {
    let value = unwrap(expression);
    match value {
        Expression::NullLiteral(_) => Text::Absent,
        Expression::Identifier(identifier) if identifier.name == "undefined" => Text::Absent,
        _ => match string_like(value) {
            Some(text) if text.is_empty() => Text::Absent,
            Some(text) => Text::Known(text),
            None => Text::Unread,
        },
    }
}

/// The text of the property `name` of a hook's options; unread when a spread may hold it.
fn hook_property(options: &ObjectExpression<'_>, name: &str) -> Text {
    match written(options, name) {
        Some(value) => known(value),
        None if spread(options) => Text::Unread,
        None => Text::Absent,
    }
}

/// Whether `object` has a spread, which may hold any property.
fn spread(object: &ObjectExpression<'_>) -> bool {
    object
        .properties
        .iter()
        .any(|property| matches!(property, ObjectPropertyKind::SpreadProperty(_)))
}

/// The value of the property `name` that `object` writes.
fn written<'o, 'a>(object: &'o ObjectExpression<'a>, name: &str) -> Option<&'o Expression<'a>> {
    object
        .properties
        .iter()
        .find_map(|property| match property {
            ObjectPropertyKind::ObjectProperty(property)
                if property.key.static_name().as_deref() == Some(name) =>
            {
                Some(&property.value)
            }
            _ => None,
        })
}
