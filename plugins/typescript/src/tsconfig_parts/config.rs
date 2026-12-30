//! A tsconfig and its `extends` chain, read from the tracked files the way the TypeScript compiler
//! reads them: which patterns and which options settle its list of files.

use std::fmt;

use gate_sdk::Tree;
use gate_sdk::serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use gate_sdk::serde_json::{Map, Value, from_slice};

/// The UTF-8 byte order mark a tsconfig may start with.
const BYTE_ORDER_MARK: &[u8] = &[0xEF, 0xBB, 0xBF];

/// What a path may start with to mean the folder of the tsconfig that is run.
const CONFIG_FOLDER: &str = "${configDir}";

/// Why the list of a tsconfig is not known: a finding of the aspect `config`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Fault {
    /// The tracked file of the project to report at; `None` for the file the options came from.
    pub(super) site: Option<String>,
    /// The tsconfig, or the option's path, the fault is in.
    pub(super) target: String,
    pub(super) key: String,
    pub(super) message: String,
    pub(super) help: String,
}

/// The paths of a project's files, relative to the project and to the repository. A tsconfig may
/// name a path above the project's root, and a base above it names paths back into the project.
#[derive(Debug)]
pub(super) struct Paths<'p> {
    /// The project's root relative to the repository; empty for the repository.
    project: &'p str,
}

impl<'p> Paths<'p> {
    pub(super) fn new(project: &'p str) -> Self {
        Self { project }
    }

    /// The repository path of a path of the project.
    pub(super) fn in_repository(&self, path: &str) -> String {
        join(self.project, path).unwrap_or_default()
    }

    /// The path from the project's root to a path of the repository.
    pub(super) fn in_project(&self, path: &str) -> String {
        let mut root = self.project.split('/').filter(|name| !name.is_empty());
        let mut names = path.split('/').peekable();
        let mut above = 0;
        for name in root.by_ref() {
            if names.peek() == Some(&name) {
                names.next();
            } else {
                above = 1;
                break;
            }
        }
        above += if above == 0 { 0 } else { root.count() };
        std::iter::repeat_n("..", above)
            .chain(names)
            .collect::<Vec<_>>()
            .join("/")
    }

    /// Whether a path of the repository lies in the project.
    pub(super) fn holds(&self, path: &str) -> bool {
        self.project.is_empty()
            || path
                .strip_prefix(self.project)
                .is_some_and(|rest| rest.starts_with('/'))
    }
}

/// `target`, read from the folder `folder` of the repository, with `.` and `..` applied; `None` when
/// it leads above the repository.
fn join(folder: &str, target: &str) -> Option<String> {
    let (above, names) = walk(folder, target);
    (!above).then(|| names.join("/"))
}

/// Whether `target`, read from the folder `folder` of the repository, leads above the repository,
/// and the names below the highest folder it leads to.
fn walk<'t>(folder: &'t str, target: &'t str) -> (bool, Vec<&'t str>) {
    let mut above = false;
    let mut names = Vec::new();
    for name in folder.split('/').chain(target.split('/')) {
        match name {
            "" | "." => {}
            ".." => above |= names.pop().is_none(),
            name => names.push(name),
        }
    }
    (above, names)
}

/// The folder of `path`; empty for a file at the root.
pub(super) fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// Whether `path` starts at a file system's root.
fn is_absolute(path: &str) -> bool {
    path.starts_with('/') || path.as_bytes().get(1).is_some_and(|second| *second == b':')
}

/// One path or pattern a tsconfig holds.
#[derive(Clone, Debug)]
pub(super) struct Entry {
    /// The text as written, with `/` for `\`.
    pub(super) text: String,
    /// The repository path of the tsconfig that holds it.
    written_in: String,
    /// The tracked file of the project to report a fault in it at.
    site: String,
}

impl Entry {
    /// Whether the entry is an absolute path, which means nothing in another clone.
    pub(super) fn is_absolute(&self) -> bool {
        is_absolute(&self.text)
    }

    /// Whether the entry starts with `${configDir}` in other letters, which the compiler takes for
    /// the name and does not replace.
    pub(super) fn misspells_folder(&self) -> bool {
        self.text.get(..CONFIG_FOLDER.len()).is_some_and(|start| {
            start != CONFIG_FOLDER && start.eq_ignore_ascii_case(CONFIG_FOLDER)
        })
    }

    /// The repository path the entry names in the list of the tsconfig `run`; `None` when it is
    /// absolute or leads above the repository.
    pub(super) fn path(&self, run: &str) -> Option<String> {
        let (folder, text) = self.place(run);
        (!self.is_absolute()).then(|| join(folder, text)).flatten()
    }

    /// Whether the entry, a folder, may hold the repository: it is one above it, or a wildcard above
    /// it.
    pub(super) fn may_hold_repository(&self, run: &str) -> bool {
        let (folder, text) = self.place(run);
        let (above, names) = walk(folder, text);
        above && (names.is_empty() || names.iter().any(|name| name.contains(['*', '?'])))
    }

    /// The folder the entry is read from in the list of the tsconfig `run`, and its text there.
    fn place<'e>(&'e self, run: &'e str) -> (&'e str, &'e str) {
        match self.text.strip_prefix(CONFIG_FOLDER) {
            Some(text) => (folder_of(run), text),
            None => (folder_of(&self.written_in), self.text.as_str()),
        }
    }
}

/// A boolean compiler option as a chain leaves it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum Setting {
    /// No file of the chain sets it.
    #[default]
    Unset,
    /// It is set.
    Set(bool),
    /// A package the chain extends, which the plugin does not read, may set it.
    Unknown,
}

/// A folder the compiler writes to, as a chain leaves it.
#[derive(Clone, Debug)]
enum Output {
    /// `null`, which takes back what the tsconfig extends.
    Nowhere,
    Folder(Entry),
}

/// What settles the list of files of a tsconfig. `None` is what the tsconfig does not say, so that
/// the file it extends does.
#[derive(Clone, Debug, Default)]
pub(super) struct Settled {
    pub(super) include: Option<Vec<Entry>>,
    pub(super) exclude: Option<Vec<Entry>>,
    pub(super) files: Option<Vec<Entry>>,
    out_dir: Option<Output>,
    declaration_dir: Option<Output>,
    allow_js: Option<Setting>,
    check_js: Option<Setting>,
    resolve_json_module: Option<Setting>,
    /// Whether the chain extends a package, which the plugin does not read.
    package: bool,
    /// Whether a package may have replaced the `include` of a base before it, and nothing sets it
    /// again.
    include_in_doubt: bool,
    /// The same of `files`.
    files_in_doubt: bool,
}

impl Settled {
    /// What a package, which the plugin does not read, settles: nothing but doubt.
    fn package() -> Self {
        Self {
            package: true,
            allow_js: Some(Setting::Unknown),
            check_js: Some(Setting::Unknown),
            resolve_json_module: Some(Setting::Unknown),
            ..Self::default()
        }
    }

    /// Replaces what `other` says.
    fn replace(&mut self, other: Self) {
        fn set<T>(place: &mut Option<T>, value: Option<T>) {
            if value.is_some() {
                *place = value;
            }
        }
        if other.package {
            // The package may replace the lists of the bases before it, or leave them.
            self.package = true;
            self.include_in_doubt |= self.include.take().is_some();
            self.files_in_doubt |= self.files.take().is_some();
        }
        self.include_in_doubt =
            other.include.is_none() && (self.include_in_doubt || other.include_in_doubt);
        self.files_in_doubt =
            other.files.is_none() && (self.files_in_doubt || other.files_in_doubt);
        set(&mut self.include, other.include);
        set(&mut self.exclude, other.exclude);
        set(&mut self.files, other.files);
        set(&mut self.out_dir, other.out_dir);
        set(&mut self.declaration_dir, other.declaration_dir);
        set(&mut self.allow_js, other.allow_js);
        set(&mut self.check_js, other.check_js);
        set(&mut self.resolve_json_module, other.resolve_json_module);
    }

    /// The options that name the folders the compiler writes to, which are excluded when no
    /// `exclude` is given, each with its folder.
    pub(super) fn outputs(&self) -> impl Iterator<Item = (&'static str, &Entry)> {
        [
            ("outDir", &self.out_dir),
            ("declarationDir", &self.declaration_dir),
        ]
        .into_iter()
        .filter_map(|(option, output)| match output {
            Some(Output::Folder(folder)) => Some((option, folder)),
            Some(Output::Nowhere) | None => None,
        })
    }

    /// The list that a package the chain extends may give or replace, when nothing after it says
    /// which files are meant.
    pub(super) fn open(&self) -> Option<&'static str> {
        let neither = self.package && self.include.is_none() && self.files.is_none();
        if self.files_in_doubt {
            Some("files")
        } else if self.include_in_doubt || neither {
            Some("include")
        } else {
            None
        }
    }

    /// Whether JavaScript files are in the list; `None` when the chain does not settle it.
    pub(super) fn javascript(&self) -> Option<bool> {
        match self.allow_js.unwrap_or_default() {
            Setting::Set(allowed) => Some(allowed),
            Setting::Unknown => None,
            Setting::Unset => match self.check_js.unwrap_or_default() {
                Setting::Set(checked) => Some(checked),
                Setting::Unset => Some(false),
                Setting::Unknown => None,
            },
        }
    }

    /// Whether `include` finds JSON files; `None` when the chain does not settle it, because the
    /// option's default depends on the compiler's version.
    pub(super) fn json(&self) -> Option<bool> {
        match self.resolve_json_module.unwrap_or_default() {
            Setting::Set(resolved) => Some(resolved),
            Setting::Unset | Setting::Unknown => None,
        }
    }
}

/// What one entry of `extends` names.
#[derive(Debug)]
enum Base {
    /// A tracked file, by its repository path.
    File(String),
    /// A package, which the plugin does not read.
    Package,
}

/// One tsconfig as written, without what it extends.
#[derive(Debug)]
pub(super) struct Config {
    /// The repository path.
    pub(super) path: String,
    /// The tracked file of the project to report a fault in it at.
    site: String,
    /// The names of its top-level keys.
    pub(super) keys: Vec<String>,
    /// The entries of `extends`.
    pub(super) extends: Vec<String>,
    /// What the compiler refuses in a tsconfig it runs, and not in a base.
    pub(super) refused: Option<Fault>,
    own: Settled,
}

/// Reads the tsconfigs of one project.
#[derive(Debug)]
pub(super) struct Reader<'r> {
    pub(super) tree: Tree<'r>,
    pub(super) paths: Paths<'r>,
}

impl Reader<'_> {
    /// The tracked tsconfig at the project path `path`, without what it extends.
    pub(super) fn read(&self, path: &str) -> Result<Config, Fault> {
        self.read_at(&self.paths.in_repository(path), path)
    }

    /// The tsconfig at the repository path `path`, whose faults are reported at `site`.
    fn read_at(&self, path: &str, site: &str) -> Result<Config, Fault> {
        let mut source = Source {
            shown: self.paths.in_project(path),
            path,
            site,
            object: Map::new(),
        };
        let Some(bytes) = self.tree.bytes(&source.shown) else {
            return Err(source.fault(
                "read",
                "cannot be read",
                "check that the file is tracked and present",
            ));
        };
        source.object = object(bytes).map_err(|error| {
            source.fault(
                "json",
                &format!("is no JSON object with comments: {error}"),
                "write the tsconfig as one JSON object; comments and trailing commas are allowed",
            )
        })?;
        source.config()
    }

    /// Whether the entry `extends` of `config` names the project path `path`, tracked or not.
    pub(super) fn names(&self, config: &Config, extends: &str, path: &str) -> bool {
        let wanted = self.paths.in_repository(path);
        is_relative(extends)
            && join(folder_of(&config.path), extends)
                .is_some_and(|found| found == wanted || format!("{found}.json") == wanted)
    }

    /// What settles the list of files of `config`, over its whole chain.
    pub(super) fn settle(&self, config: &Config) -> Result<Settled, Fault> {
        self.settle_in(config, &mut vec![config.path.clone()])
    }

    /// [`Self::settle`] below the tsconfigs `above`, whose last is `config` itself.
    fn settle_in(&self, config: &Config, above: &mut Vec<String>) -> Result<Settled, Fault> {
        let mut settled = Settled::default();
        for extends in &config.extends {
            let path = match self.base(config, extends)? {
                Base::Package => {
                    settled.replace(Settled::package());
                    continue;
                }
                Base::File(path) => path,
            };
            if above.contains(&path) {
                return Err(self.unread(
                    config,
                    extends,
                    "which leads back to a tsconfig that extends it",
                    "break the circle: a base extends no file that extends it",
                ));
            }
            // A base outside the project is not a place for a finding of the project.
            let shown = self.paths.in_project(&path);
            let site = if self.paths.holds(&path) {
                &shown
            } else {
                &config.site
            };
            let base = self.read_at(&path, site)?;
            above.push(path);
            settled.replace(self.settle_in(&base, above)?);
            above.pop();
        }
        settled.replace(config.own.clone());
        Ok(settled)
    }

    /// What the entry `extends` of `config` names.
    fn base(&self, config: &Config, extends: &str) -> Result<Base, Fault> {
        if !is_relative(extends) {
            let (what, help) = if extends.is_empty() {
                ("which names nothing", "name the base, or remove the entry")
            } else if is_absolute(extends) {
                (
                    "an absolute path, which the plugin never reads",
                    "name the base by a path relative to the tsconfig",
                )
            } else if extends.starts_with(['#', '.']) {
                (
                    "which the rule does not follow",
                    "name the base by its file, relative to the tsconfig",
                )
            } else {
                return Ok(Base::Package);
            };
            return Err(self.unread(config, extends, what, help));
        }

        let Some(path) = join(folder_of(&config.path), extends) else {
            return Err(self.unread(
                config,
                extends,
                "which lies outside the repository",
                "extend a tracked file inside the repository",
            ));
        };
        let tracked = |path: &str| self.tree.contains(&self.paths.in_project(path));
        if tracked(&path) {
            return Ok(Base::File(path));
        }
        let path = if has_extension(&path, "json") {
            path
        } else {
            format!("{path}.json")
        };
        if tracked(&path) {
            return Ok(Base::File(path));
        }
        let help = if self.paths.holds(&path) {
            format!(
                "track {}, or correct the path",
                self.paths.in_project(&path)
            )
        } else {
            format!(
                "the plugin reads a file outside its project only when it is tracked and granted: \
                 track {path} and add it to the plugin's entry in gate.toml, reads = [\"{path}\"]"
            )
        };
        Err(self.unread(
            config,
            extends,
            "which is no file the plugin can read",
            &help,
        ))
    }

    /// The fault that the entry `extends` of `config` cannot be followed.
    fn unread(&self, config: &Config, extends: &str, what: &str, help: &str) -> Fault {
        let shown = self.paths.in_project(&config.path);
        Fault {
            site: Some(config.site.clone()),
            key: format!("extends:{extends}"),
            message: format!("{shown} extends {extends:?}, {what}"),
            target: shown,
            help: help.to_owned(),
        }
    }

    /// The fault that the list `name` holds `entry`.
    pub(super) fn refused(&self, name: &str, entry: &Entry, what: &str, help: &str) -> Fault {
        let shown = self.paths.in_project(&entry.written_in);
        Fault {
            site: Some(entry.site.clone()),
            key: format!("{name}:{}", entry.text),
            message: format!("{shown} holds {:?} in {name}, {what}", entry.text),
            target: shown,
            help: help.to_owned(),
        }
    }
}

/// The text of one tsconfig while it is read.
struct Source<'s> {
    /// The repository path.
    path: &'s str,
    /// The path as a message shows it, relative to the project.
    shown: String,
    site: &'s str,
    object: Map<String, Value>,
}

impl Source<'_> {
    /// The tsconfig, or the fault of the first value the compiler would not take.
    fn config(&self) -> Result<Config, Fault> {
        let empty = Map::new();
        let options = match given(&self.object, "compilerOptions") {
            None => &empty,
            Some(Value::Object(options)) => options,
            Some(_) => return Err(self.mistyped("compilerOptions", "an object")),
        };
        let own = Settled {
            include: self.list("include")?,
            exclude: self.list("exclude")?,
            files: self.list("files")?,
            out_dir: self.output(options, "outDir")?,
            declaration_dir: self.output(options, "declarationDir")?,
            // The compiler turns `allowJs` on for a file of this name.
            allow_js: self.switch(options, "allowJs")?.or_else(|| {
                (self.path.rsplit('/').next() == Some("jsconfig.json"))
                    .then_some(Setting::Set(true))
            }),
            check_js: self.switch(options, "checkJs")?,
            resolve_json_module: self.switch(options, "resolveJsonModule")?,
            ..Settled::default()
        };

        let solution = given(&self.object, "references")
            .and_then(Value::as_array)
            .is_some_and(|references| !references.is_empty());
        let empty_files = own.files.as_ref().is_some_and(Vec::is_empty)
            && !solution
            && !self.object.contains_key("extends");
        Ok(Config {
            path: self.path.to_owned(),
            site: self.site.to_owned(),
            keys: self.object.keys().cloned().collect(),
            extends: self.extends()?,
            refused: empty_files.then(|| {
                self.fault(
                    "files",
                    "holds an empty files, which tsc refuses",
                    "name the files, or remove the key",
                )
            }),
            own,
        })
    }

    /// The entries of `extends`; none without the key.
    fn extends(&self) -> Result<Vec<String>, Fault> {
        let name = |base: &str| base.replace('\\', "/");
        match self.object.get("extends") {
            None => Some(Vec::new()),
            Some(Value::String(base)) => Some(vec![name(base)]),
            Some(Value::Array(bases)) => bases.iter().map(|base| base.as_str().map(name)).collect(),
            Some(_) => None,
        }
        .ok_or_else(|| self.mistyped("extends", "a string or a list of strings"))
    }

    /// The entries of the list `name`; `None` without the key. `null` is a fault: TypeScript 6
    /// inherits the list of the base for it, and TypeScript 7 does not.
    fn list(&self, name: &str) -> Result<Option<Vec<Entry>>, Fault> {
        let Some(value) = self.object.get(name) else {
            return Ok(None);
        };
        let entries: Option<Vec<Entry>> = value.as_array().and_then(|items| {
            items
                .iter()
                .map(|item| item.as_str().map(|text| self.entry(text)))
                .collect()
        });
        entries
            .map(Some)
            .ok_or_else(|| self.mistyped(name, "a list of strings"))
    }

    /// The boolean option `name` of `options`; `None` when it is not there.
    fn switch(&self, options: &Map<String, Value>, name: &str) -> Result<Option<Setting>, Fault> {
        match options.get(name) {
            None => Ok(None),
            // `null` takes back what the tsconfig extends.
            Some(Value::Null) => Ok(Some(Setting::Unset)),
            Some(Value::Bool(value)) => Ok(Some(Setting::Set(*value))),
            Some(_) => Err(self.mistyped(name, "true or false")),
        }
    }

    /// The folder option `name` of `options`; `None` when it is not there.
    fn output(&self, options: &Map<String, Value>, name: &str) -> Result<Option<Output>, Fault> {
        match options.get(name) {
            None => Ok(None),
            Some(Value::Null) => Ok(Some(Output::Nowhere)),
            Some(Value::String(folder)) => Ok(Some(Output::Folder(self.entry(folder)))),
            Some(_) => Err(self.mistyped(name, "a string")),
        }
    }

    fn entry(&self, text: &str) -> Entry {
        Entry {
            text: text.replace('\\', "/"),
            written_in: self.path.to_owned(),
            site: self.site.to_owned(),
        }
    }

    fn mistyped(&self, name: &str, wanted: &str) -> Fault {
        self.fault(
            name,
            &format!("holds {name}, which is not {wanted}"),
            "write the value as the TypeScript compiler reads it",
        )
    }

    fn fault(&self, key: &str, what: &str, help: &str) -> Fault {
        Fault {
            site: Some(self.site.to_owned()),
            target: self.shown.clone(),
            key: key.to_owned(),
            message: format!("{} {what}", self.shown),
            help: help.to_owned(),
        }
    }
}

/// Whether an entry of `extends` is a path from the tsconfig's folder.
fn is_relative(extends: &str) -> bool {
    extends.starts_with("./") || extends.starts_with("../")
}

/// Whether `path` ends in `.extension`, compared with regard to case, as the compiler does.
fn has_extension(path: &str, extension: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .is_some_and(|found| found == extension)
}

/// The value of `name`; `None` when it is absent or `null`, which the compiler takes for absent.
fn given<'o>(object: &'o Map<String, Value>, name: &str) -> Option<&'o Value> {
    object.get(name).filter(|value| !value.is_null())
}

/// The object a tsconfig holds. An empty file is an empty object, as it is to the compiler.
fn object(mut bytes: Vec<u8>) -> Result<Map<String, Value>, String> {
    if bytes.starts_with(BYTE_ORDER_MARK) {
        bytes.drain(..BYTE_ORDER_MARK.len());
    }
    json_strip_comments::strip_slice(&mut bytes).map_err(|error| error.to_string())?;
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Ok(Map::new());
    }
    from_slice(&bytes)
        .map(|TopLevel(object)| object)
        .map_err(|error| error.to_string())
}

/// The top-level object of a tsconfig. The compiler sets the options of every `compilerOptions` it
/// meets, one after the other; of any other key that is written twice, the last one stays.
struct TopLevel(Map<String, Value>);

impl<'de> Deserialize<'de> for TopLevel {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(Keys)
    }
}

/// Reads a [`TopLevel`].
struct Keys;

impl<'de> Visitor<'de> for Keys {
    type Value = TopLevel;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<TopLevel, A::Error> {
        let mut object = Map::new();
        while let Some((key, value)) = entries.next_entry::<String, Value>()? {
            let again = key == "compilerOptions" && object.get(&key).is_some_and(Value::is_object);
            match value {
                Value::Null if again => {}
                Value::Object(more) if again => {
                    if let Some(Value::Object(options)) = object.get_mut(&key) {
                        options.extend(more);
                    }
                }
                value => {
                    object.insert(key, value);
                }
            }
        }
        Ok(TopLevel(object))
    }
}
