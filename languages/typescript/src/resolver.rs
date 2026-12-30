//! Module specifier resolution with tsconfig `paths` over the tracked files of a source.
//!
//! The resolver sees the source as a virtual file system that mirrors the repository at
//! [`REPOSITORY`]: every tracked path of the project exists below the project's root, and so does
//! each tsconfig base the `extends` chain names, read through the source with its project-relative
//! path (`../../tsconfig.base.json`). Nothing else exists, and no real file is read.
//!
//! The configured tsconfig answers first. What it leaves open is asked of the tsconfigs its
//! `references` lead to ([`References`]), as a Vite app keeps its `paths` in `tsconfig.app.json`.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use oxc_resolver::{
    EnforceExtension, ExtendsField, FileMetadata, FileSystem, ResolveError, ResolveOptions,
    ResolverGeneric, TsConfig, TsconfigDiscovery, TsconfigOptions, TsconfigReferences,
};

use crate::source::has_extension;
use crate::{Error, Result, Source};

/// Where the virtual file system of the resolver mounts the repository. The project's tracked files
/// lie below it at the project's root, so a path that leaves the project names the repository path
/// the compiler reads: a base `../../tsconfig.base.json`, or a `paths` target of that base,
/// `apps/api/src/*`, that leads back into the project. Only the project's tracked files and the
/// bases of the `extends` chain exist, so a `..` that leaves the project for any other file
/// (`../../src/a` from `src/app.ts`, a `paths` target `../shared/*`) reaches nothing, as it reached
/// no tracked file of the project before. Error texts name paths relative to the project root.
const REPOSITORY: &str = "/gate/repository";

/// The solution file the resolver writes for itself, beside the repository: it owns no file and
/// references every tsconfig the configured one leads to, and that one last.
const SOLUTION: &str = "/gate/references/tsconfig.json";

/// The UTF-8 byte order mark a tsconfig may start with, which oxc reads as whitespace.
const BYTE_ORDER_MARK: &[u8] = &[0xEF, 0xBB, 0xBF];

/// The extensions a specifier without a TypeScript-known extension is tried with, in the order of
/// the TypeScript compiler's `tryAddingExtensions`.
const EXTENSIONS: [&str; 5] = [".ts", ".tsx", ".d.ts", ".js", ".jsx"];

/// For a specifier with a known extension, the files the compiler tries instead, in its order: the
/// extension is replaced, never loaded as written first.
const EXTENSION_ALIASES: [(&str, &[&str]); 9] = [
    (".cjs", &[".cts", ".d.cts", ".cjs"]),
    (".cts", &[".cts", ".d.cts", ".cjs"]),
    (".js", &[".ts", ".tsx", ".d.ts", ".js", ".jsx"]),
    (".json", &[".d.json.ts", ".json"]),
    (".jsx", &[".tsx", ".ts", ".d.ts", ".jsx", ".js"]),
    (".mjs", &[".mts", ".d.mts", ".mjs"]),
    (".mts", &[".mts", ".d.mts", ".mjs"]),
    (".ts", &[".ts", ".tsx", ".d.ts", ".js", ".jsx"]),
    (".tsx", &[".tsx", ".ts", ".d.ts", ".jsx", ".js"]),
];

/// A declaration extension of a specifier and the source extension whose files the compiler tries
/// instead: it drops `.d.ts`, `.d.mts` or `.d.cts` as it drops any extension it knows.
const DECLARATION_EXTENSIONS: [(&str, &str); 3] =
    [(".d.ts", ".ts"), (".d.mts", ".mts"), (".d.cts", ".cts")];

/// Resolves module specifiers the way `ts.resolveModuleName` does for a tsconfig that sets
/// `moduleResolution` `bundler` with `module` `ESNext`: relative paths, then
/// the tsconfig `paths`, then the package's own
/// `imports` and self-referencing `exports` with the `import`, `types` and `default` conditions, then
/// `node_modules`. A specifier with a declaration extension stands first for its source extension
/// ([`DECLARATION_EXTENSIONS`]) and then for itself, a specifier with a known extension tries the
/// [`EXTENSION_ALIASES`] of that extension, and any specifier then tries [`EXTENSIONS`] appended and the directory
/// (`typings`, `types` or `main` of its `package.json`, then `index`); a file is never loaded
/// without one of those extensions.
///
/// Only tracked files exist for the resolver, so a specifier that the compiler would resolve into
/// an untracked `node_modules` package, outside the project or through a differently cased path
/// resolves to nothing; the compiler reports those as external or absent too, except for case. A
/// tracked file below a `node_modules` directory resolves to nothing as well, as rules treat
/// the compiler's external library imports.
///
/// Of the tsconfig only `paths`, `baseUrl`, `rootDirs`, `extends` and `references` are read: the
/// conditions and the extensions are those of bundler mode, so the resolver serves only the
/// configured tsconfig and its references. Of a reference `files`, `include` and `exclude` are read
/// too, which say whose importing files it answers for. oxc also differs from the compiler in cases
/// no tested source needs: an `exports` or `imports` target or folder mapping without a known
/// extension gains extensions or an `index`, an array target does not fall through to its next
/// entry, and `typesVersions` and versioned `types@` conditions are ignored.
///
/// A tsconfig base named by a relative path is read through the source with its path relative to
/// the project root, so a base outside the project is read when the source grants it. A base that
/// cannot be read that way, one named by an absolute path or by an empty string, and a `#` base
/// whose `package.json` `imports` target is a file the source cannot read, are dropped from the
/// `extends` the resolver reads and listed by [`Resolver::unreadable`]. A base from a package
/// (`@tsconfig/node22`), or a `#` base that maps to one, is dropped without being listed unless
/// the package is tracked, as an import of an untracked package resolves to nothing.
pub struct Resolver {
    root: PathBuf,
    /// The tsconfig in the virtual file system; `None` without one.
    config_file: Option<PathBuf>,
    inner: ResolverGeneric<SourceFileSystem>,
    /// `None` when the configured tsconfig has no reference that can be read.
    references: Option<References>,
    unreadable: Vec<UnreadableBase>,
}

/// The tsconfigs the `references` of the configured one lead to, through references of references.
struct References {
    /// A resolver of [`SOLUTION`], which tells the first of them whose `files`, `include` and
    /// `exclude` name a file. It holds the configuration files alone and resolves no import.
    solution: ResolverGeneric<SourceFileSystem>,
    /// The tsconfigs that answer for each importing file asked about so far.
    answering: RefCell<HashMap<String, Rc<[Arc<TsConfig>]>>>,
}

/// What the tsconfig maps a specifier to.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AliasTargets {
    /// The paths, relative to the project root; a file need not be there.
    pub paths: Vec<String>,
    /// Whether an entry of `paths` names the specifier, by its own text or by the text around its
    /// `*`. `false` when only the entry `*` or the `baseUrl` maps it, which map any specifier.
    pub named: bool,
}

/// A tsconfig base of the `extends` chain the resolver could not read through the source; it
/// was dropped from the `extends` the resolver reads, so the `paths` and `baseUrl` it sets were
/// not applied.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnreadableBase {
    /// The tsconfig whose `extends` names the base, relative to the project root (`..` above it).
    pub tsconfig: String,
    /// The `extends` entry as the tsconfig writes it.
    pub extends: String,
    /// The file the compiler would read for the base, relative to the project root (`..` above
    /// it); `None` for an absolute path, an empty entry or a `#` entry.
    pub path: Option<String>,
    /// The base relative to the repository root; `None` when it lies outside the repository.
    pub repository: Option<String>,
}

impl std::fmt::Debug for Resolver {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Resolver")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

impl Resolver {
    /// A resolver for the tracked files of `source`, the files of the project at `project`
    /// (relative to the repository; empty for the repository), with the tracked tsconfig at
    /// `tsconfig` (relative to the project root), or without `paths` when there is none.
    ///
    /// # Errors
    /// Fails when a configuration file cannot be read.
    pub(crate) fn new(source: &dyn Source, project: &str, tsconfig: Option<&str>) -> Result<Self> {
        let mut root = PathBuf::from(REPOSITORY);
        root.extend(
            project
                .split('/')
                .filter(|part| !part.is_empty() && *part != "."),
        );
        let mut file_system = SourceFileSystem::load(source, &root)?;
        let (linked, unreadable) = match tsconfig {
            Some(tsconfig) => {
                let linked = file_system.read_references(source, &root, tsconfig)?;
                let unreadable = file_system.read_chain(source, &root, tsconfig, &linked)?;
                (linked, unreadable)
            }
            None => (Vec::new(), Vec::new()),
        };
        let config_file = tsconfig.map(|path| normalize(&root.join(path)));
        let references = config_file
            .as_deref()
            .filter(|_| !linked.is_empty())
            .map(|config_file| References::new(&file_system, &root, &linked, config_file));
        let tsconfig = config_file.clone().map(|config_file| {
            TsconfigDiscovery::Manual(TsconfigOptions {
                config_file,
                references: TsconfigReferences::Disabled,
            })
        });
        let options = ResolveOptions {
            cwd: Some(root.clone()),
            tsconfig,
            condition_names: ["import", "types"].map(str::to_owned).to_vec(),
            enforce_extension: EnforceExtension::Enabled,
            extension_alias: EXTENSION_ALIASES
                .iter()
                .map(|(extension, aliases)| {
                    (
                        (*extension).to_owned(),
                        aliases.iter().map(|alias| (*alias).to_owned()).collect(),
                    )
                })
                .collect(),
            extensions: EXTENSIONS.map(str::to_owned).to_vec(),
            main_fields: ["typings", "types", "main"].map(str::to_owned).to_vec(),
            node_path: false,
            symlinks: false,
            ..ResolveOptions::default()
        };

        Ok(Self {
            inner: ResolverGeneric::new_with_file_system(file_system, options),
            root,
            config_file,
            references,
            unreadable,
        })
    }

    /// The bases that could not be read of the configured tsconfig's `extends` chain, in the order
    /// the chain names them, and then of each reference's.
    #[must_use]
    pub(crate) fn unreadable(&self) -> &[UnreadableBase] {
        &self.unreadable
    }

    /// `text` with every path of the virtual file system written relative to the project root:
    /// the root's own files without a prefix, a file above it with one `../` per level.
    fn relative_text(&self, text: &str) -> String {
        let mut text = text.replace(&format!("{}/", self.root.display()), "");
        let mut up = String::new();
        let mut directory = self.root.parent();
        while let Some(parent) = directory.filter(|parent| parent.starts_with(REPOSITORY)) {
            up.push_str("../");
            text = text.replace(&format!("{}/", parent.display()), &up);
            directory = parent.parent();
        }
        text
    }

    /// The tracked file `specifier` names when it is imported from the tracked file `importer`.
    ///
    /// # Errors
    /// Fails when the tsconfig or a `package.json` on the way cannot be read or parsed.
    pub(crate) fn resolve(&self, importer: &str, specifier: &str) -> Result<Option<String>> {
        let directory = self
            .root
            .join(importer)
            .parent()
            .map_or_else(|| self.root.clone(), Path::to_path_buf);
        match self.resolve_in(&directory, importer, specifier)? {
            Some(resolved) => Ok(Some(resolved)),
            None => self.resolve_referenced(importer, specifier),
        }
    }

    /// The tracked file `specifier` names in `directory` by the configured tsconfig.
    fn resolve_in(
        &self,
        directory: &Path,
        importer: &str,
        specifier: &str,
    ) -> Result<Option<String>> {
        // A declaration specifier names its source file first; an exact `paths`, `imports` or
        // `exports` key that ends in the declaration extension still matches as written.
        let source = DECLARATION_EXTENSIONS
            .iter()
            .find_map(|(declaration, source)| {
                specifier
                    .strip_suffix(declaration)
                    .map(|stem| format!("{stem}{source}"))
            });

        if let Some(source) = source
            && let Some(resolved) = self.resolve_from(directory, importer, &source)?
        {
            return Ok(Some(resolved));
        }

        self.resolve_from(directory, importer, specifier)
    }

    /// The tracked file the references map `specifier` to when `importer` imports it, by their
    /// `paths` and `baseUrl`. `None` for a relative or an absolute path, which no alias maps, and
    /// when the tsconfigs that answer for `importer` give different files.
    fn resolve_referenced(&self, importer: &str, specifier: &str) -> Result<Option<String>> {
        if specifier.starts_with(['.', '/']) {
            return Ok(None);
        }
        let mut answer: Option<String> = None;
        for config in self.answering(importer, specifier)?.iter() {
            let Some(target) = self.resolve_mapped(config, importer, specifier)? else {
                continue;
            };
            if answer.as_ref().is_some_and(|known| *known != target) {
                return Ok(None);
            }
            answer = Some(target);
        }
        Ok(answer)
    }

    /// The first tracked file among the paths `config` maps `specifier` to. Each is looked up as a
    /// relative import from its own folder, so the same extensions and folders are tried.
    fn resolve_mapped(
        &self,
        config: &TsConfig,
        importer: &str,
        specifier: &str,
    ) -> Result<Option<String>> {
        for path in config.resolve_path_alias_or_base_url(specifier) {
            let path = normalize(&path);
            let (Some(directory), Some(name)) =
                (path.parent(), path.file_name().and_then(OsStr::to_str))
            else {
                continue;
            };
            if let Some(target) = self.resolve_in(directory, importer, &format!("./{name}"))? {
                return Ok(Some(target));
            }
        }
        Ok(None)
    }

    /// The referenced tsconfigs that answer for `importer`: the first that names it, none when only
    /// the configured one does, and every one whose folder holds it when none names it (a test
    /// that `exclude` leaves out). The configured one is never among them: it is asked before.
    fn answering(&self, importer: &str, specifier: &str) -> Result<Rc<[Arc<TsConfig>]>> {
        let Some(references) = &self.references else {
            return Ok(Rc::from([]));
        };
        if let Some(known) = references.answering.borrow().get(importer) {
            return Ok(Rc::clone(known));
        }

        let file = self.root.join(importer);
        let failed = |error: ResolveError| self.failure(importer, specifier, &error);
        let found: Vec<Arc<TsConfig>> =
            match references.solution.find_tsconfig(&file).map_err(failed)? {
                None => Vec::new(),
                Some(config) if self.config_file.as_deref() == Some(config.path()) => Vec::new(),
                Some(config) if config.path() == Path::new(SOLUTION) => config
                    .references_resolved
                    .iter()
                    .filter(|reference| {
                        file.starts_with(reference.directory())
                            && self.config_file.as_deref() != Some(reference.path())
                    })
                    .cloned()
                    .collect(),
                Some(config) => vec![config],
            };
        let found: Rc<[Arc<TsConfig>]> = found.into();
        references
            .answering
            .borrow_mut()
            .insert(importer.to_owned(), Rc::clone(&found));
        Ok(found)
    }

    /// What the tsconfigs map `specifier` to when `importer` imports it, in the order an import asks
    /// them: the configured one, then what its references that answer for `importer` agree on. Only
    /// those that map it to a path of the project, whether or not a file is there.
    ///
    /// # Errors
    /// Fails when a tsconfig cannot be read or parsed.
    pub(crate) fn alias_targets(
        &self,
        importer: &str,
        specifier: &str,
    ) -> Result<Vec<AliasTargets>> {
        let Some(config_file) = &self.config_file else {
            return Ok(Vec::new());
        };
        let config = self
            .inner
            .resolve_tsconfig(config_file)
            .map_err(|error| self.failure(importer, specifier, &error))?;

        // An entry of `paths` names the specifier; a `baseUrl` maps any, and does not speak against
        // the entry.
        let (by_paths, by_base_url): (Vec<_>, Vec<_>) = self
            .answering(importer, specifier)?
            .iter()
            .map(|config| self.targets_of(config, specifier))
            .filter(|targets| !targets.paths.is_empty())
            .partition(|targets| targets.named);
        let mut agreed = if by_paths.is_empty() {
            by_base_url
        } else {
            by_paths
        };
        agreed.dedup();
        if agreed.len() > 1 {
            agreed.clear();
        }

        let own = self.targets_of(&config, specifier);
        if !own.paths.is_empty() {
            agreed.insert(0, own);
        }
        Ok(agreed)
    }

    /// What `config` maps `specifier` to.
    fn targets_of(&self, config: &TsConfig, specifier: &str) -> AliasTargets {
        let named = config
            .compiler_options
            .paths
            .iter()
            .flatten()
            .any(|(key, _)| {
                key.split_once('*')
                    .map_or(key == specifier, |(before, after)| {
                        !(before.is_empty() && after.is_empty())
                            && specifier.len() >= before.len() + after.len()
                            && specifier.starts_with(before)
                            && specifier.ends_with(after)
                    })
            });
        let paths = config
            .resolve_path_alias_or_base_url(specifier)
            .iter()
            .filter_map(|path| {
                normalize(path)
                    .strip_prefix(&self.root)
                    .ok()
                    .and_then(relative_path)
            })
            .collect();
        AliasTargets { paths, named }
    }

    /// The error about a configuration file that cannot be read while `specifier` is resolved.
    fn failure(&self, importer: &str, specifier: &str, error: &ResolveError) -> Error {
        Error::new(format!(
            "cannot resolve {specifier:?} from {importer}: {}",
            self.relative_text(&error.to_string())
        ))
    }

    fn resolve_from(
        &self,
        directory: &Path,
        importer: &str,
        specifier: &str,
    ) -> Result<Option<String>> {
        match self.inner.resolve(directory, specifier) {
            // A `paths` target keeps the `..` of its substitution, which the compiler normalizes.
            Ok(resolution) => Ok(normalize(resolution.path())
                .strip_prefix(&self.root)
                .ok()
                .and_then(relative_path)
                .filter(|path| !path.split('/').any(|segment| segment == "node_modules"))),
            Err(
                error @ (ResolveError::TsconfigNotFound(_)
                | ResolveError::TsconfigSelfReference(_)
                | ResolveError::TsconfigCircularExtend(_)
                | ResolveError::TsconfigLoadFailed { .. }
                | ResolveError::IOError(_)
                | ResolveError::Json(_)),
            ) => Err(self.failure(importer, specifier, &error)),
            Err(_) => Ok(None),
        }
    }
}

impl References {
    /// The references `referenced` of the tsconfig `config_file` (relative to the project root
    /// `root`), with their contents in `file_system`.
    fn new(
        file_system: &SourceFileSystem,
        root: &Path,
        referenced: &[String],
        config_file: &Path,
    ) -> Self {
        let paths: Vec<serde_json::Value> = referenced
            .iter()
            .map(|path| normalize(&root.join(path)))
            .chain([config_file.to_path_buf()])
            .map(|path| serde_json::json!({ "path": path }))
            .collect();
        let solution = serde_json::json!({ "files": [], "references": paths }).to_string();
        let mut file_system = file_system.configurations();
        file_system.add_contents(PathBuf::from(SOLUTION), solution.as_bytes());

        Self {
            solution: ResolverGeneric::new_with_file_system(
                file_system,
                ResolveOptions {
                    tsconfig: Some(TsconfigDiscovery::Manual(TsconfigOptions {
                        config_file: PathBuf::from(SOLUTION),
                        references: TsconfigReferences::Auto,
                    })),
                    symlinks: false,
                    ..ResolveOptions::default()
                },
            ),
            answering: RefCell::new(HashMap::new()),
        }
    }
}

/// A slash-separated relative path, when every component is a normal name.
fn relative_path(path: &Path) -> Option<String> {
    let mut parts = Vec::new();

    for component in path.components() {
        match component {
            Component::Normal(part) => parts.push(part.to_str()?),
            _ => return None,
        }
    }

    (!parts.is_empty()).then(|| parts.join("/"))
}

/// The tracked files of a source as the resolver sees them: every tracked path exists, every
/// ancestor directory of one exists, and the configuration files the resolver reads (each
/// `package.json`, `tsconfig*.json` and `jsconfig*.json`) have their tracked contents.
#[derive(Clone, Debug, Default)]
struct SourceFileSystem {
    files: HashSet<PathBuf>,
    directories: HashSet<PathBuf>,
    contents: HashMap<PathBuf, Vec<u8>>,
}

impl SourceFileSystem {
    fn load(source: &dyn Source, root: &Path) -> Result<Self> {
        let mut file_system = Self::default();
        file_system.directories.insert(root.to_path_buf());

        for path in source.paths() {
            // A granted path outside the project is listed with `..`; only the bases of the
            // `extends` chain exist outside the project.
            let full = normalize(&root.join(path));
            if !full.starts_with(root) {
                continue;
            }
            if is_configuration(path)
                && let Some(bytes) = source.bytes(path)?
            {
                file_system.contents.insert(full.clone(), bytes.to_vec());
            }
            file_system.add_file(full);
        }

        Ok(file_system)
    }

    /// Adds the file `full` and every directory above it.
    fn add_file(&mut self, full: PathBuf) {
        let mut directory = full.parent();
        while let Some(parent) = directory {
            if !self.directories.insert(parent.into()) {
                break;
            }
            directory = parent.parent();
        }
        self.files.insert(full);
    }

    /// Adds the file `full` with `contents`.
    fn add_contents(&mut self, full: PathBuf, contents: &[u8]) {
        self.contents.insert(full.clone(), contents.to_vec());
        self.add_file(full);
    }

    /// The configuration files alone, each with its lists of files settled ([`with_settled_lists`]):
    /// what a resolver needs that tells the files of a tsconfig and reads no import.
    fn configurations(&self) -> Self {
        let mut configurations = Self::default();
        for (full, contents) in &self.contents {
            match with_settled_lists(full, contents) {
                Some(settled) => configurations.add_contents(full.clone(), &settled),
                None => configurations.add_contents(full.clone(), contents),
            }
        }
        configurations
    }

    /// The tsconfig `config` (relative to the project root `root`), its contents loaded from
    /// `source`; `None` when it is not there or cannot be parsed, which is left to oxc to report.
    ///
    /// # Errors
    /// When the source cannot read a file it tracks.
    fn parsed(
        &mut self,
        source: &dyn Source,
        root: &Path,
        config: &str,
    ) -> Result<Option<TsConfig>> {
        let full = normalize(&root.join(config));
        // A configured tsconfig whose name is not one of a configuration file is not loaded.
        if !self.contents.contains_key(&full)
            && let Some(bytes) = source.bytes(config)?
        {
            self.add_contents(full.clone(), &bytes);
        }
        Ok(self
            .contents
            .get(&full)
            .and_then(|bytes| String::from_utf8(bytes.clone()).ok())
            .and_then(|text| TsConfig::parse(false, &full, &full, text).ok()))
    }

    /// The tsconfigs the `references` of `tsconfig` (relative to the project root `root`) lead to,
    /// references of references included, each once and without `tsconfig` itself. One outside the
    /// project is left out, granted or not, since it names none of the project's files; so is one
    /// that is missing.
    ///
    /// # Errors
    /// When the source cannot read a file it tracks.
    fn read_references(
        &mut self,
        source: &dyn Source,
        root: &Path,
        tsconfig: &str,
    ) -> Result<Vec<String>> {
        let mut found = vec![join_relative("", tsconfig)];
        let mut next = 0;

        while let Some(config) = found.get(next).cloned() {
            next += 1;
            let directory = config
                .rsplit_once('/')
                .map_or("", |(directory, _)| directory);
            let references = self
                .parsed(source, root, &config)?
                .map(|parsed| parsed.references)
                .unwrap_or_default();
            for reference in &references {
                let full = normalize(&root.join(directory).join(&reference.path));
                let Ok(below) = full.strip_prefix(root) else {
                    continue;
                };
                // The project's root itself, `..` from a folder of it, is its `tsconfig.json`.
                let target = relative_path(below).unwrap_or_else(|| "tsconfig.json".to_owned());
                if let Some(file) = self.read_base(source, root, &target)?
                    && !found.contains(&file)
                {
                    found.push(file);
                }
            }
        }

        found.remove(0);
        Ok(found)
    }

    /// Reads the `extends` chain of the tsconfig `tsconfig` (relative to the project root `root`),
    /// and then that of each of its references `referenced`, through `source`: each base a relative
    /// path names is read with its path relative to the project root, and a `#` or package base is
    /// kept when it resolves to a file the resolver holds. A base that cannot be read is dropped
    /// from the `extends` the resolver reads, so resolution goes on without it, and is answered,
    /// except a base from a package that is not tracked, which is dropped without an answer.
    ///
    /// # Errors
    /// When the source cannot read a base it tracks.
    fn read_chain(
        &mut self,
        source: &dyn Source,
        root: &Path,
        tsconfig: &str,
        referenced: &[String],
    ) -> Result<Vec<UnreadableBase>> {
        let mut unreadable = Vec::new();
        let mut seen = HashSet::new();
        // The queue is a stack: the configured tsconfig and its chain are read first.
        let mut queue: Vec<String> = referenced.iter().rev().cloned().collect();
        queue.push(tsconfig.to_owned());
        let mut packages: Option<ResolverGeneric<Self>> = None;

        while let Some(config) = queue.pop() {
            if !seen.insert(config.clone()) {
                continue;
            }
            let full = normalize(&root.join(&config));
            let Some(extends) = self
                .parsed(source, root, &config)?
                .and_then(|parsed| parsed.extends)
            else {
                continue;
            };
            let entries = match extends {
                ExtendsField::Single(entry) => vec![entry],
                ExtendsField::Multiple(entries) => entries,
            };
            let directory = config
                .rsplit_once('/')
                .map_or("", |(directory, _)| directory);
            let parent = full
                .parent()
                .map_or_else(|| root.to_path_buf(), Path::to_path_buf);
            let mut bases = Vec::new();
            let mut kept = Vec::new();

            for entry in &entries {
                let base = match entry.as_bytes().first() {
                    Some(b'.') => {
                        let target = join_relative(directory, entry);
                        self.read_base(source, root, &target)?.ok_or_else(|| {
                            let file = self.expected_file(root, &target);
                            UnreadableBase {
                                repository: repository_path(root, &file),
                                tsconfig: config.clone(),
                                extends: entry.clone(),
                                path: Some(file),
                            }
                        })
                    }
                    Some(b'#' | b'@' | b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_') => {
                        let resolver = packages.get_or_insert_with(|| {
                            ResolverGeneric::new_with_file_system(self.clone(), extends_options())
                        });
                        match self.read_resolved(source, root, resolver, &parent, entry)? {
                            Some(base) => Ok(base),
                            // An untracked package, or a `#` entry that maps to one, is skipped as
                            // an import of an untracked package resolves to nothing.
                            None if !entry.starts_with('#')
                                || self.imports_package(&parent, entry) =>
                            {
                                continue;
                            }
                            None => Err(UnreadableBase {
                                tsconfig: config.clone(),
                                extends: entry.clone(),
                                path: None,
                                repository: None,
                            }),
                        }
                    }
                    // An empty entry, or an absolute path, which the plugin never reads.
                    _ => Err(UnreadableBase {
                        tsconfig: config.clone(),
                        extends: entry.clone(),
                        path: None,
                        repository: None,
                    }),
                };
                match base {
                    Ok(base) => {
                        bases.push(base);
                        kept.push(entry.clone());
                    }
                    Err(base) => unreadable.push(base),
                }
            }
            if kept.len() < entries.len() {
                self.drop_bases(&full, &kept);
            }
            // The chain's first base is read first.
            queue.extend(bases.into_iter().rev());
        }

        Ok(unreadable)
    }

    /// The base the `#` or package `extends` entry `entry` of a tsconfig in the directory `parent`
    /// names, as oxc resolves it with `resolver`, relative to the project root `root`, with its
    /// contents loaded; `None` when it resolves to no file the resolver holds.
    ///
    /// # Errors
    /// When the source cannot read a file it tracks.
    fn read_resolved(
        &mut self,
        source: &dyn Source,
        root: &Path,
        resolver: &ResolverGeneric<Self>,
        parent: &Path,
        entry: &str,
    ) -> Result<Option<String>> {
        let Ok(resolution) = resolver.resolve(parent, entry) else {
            return Ok(None);
        };
        let full = normalize(resolution.path());
        let Some(relative) = full.strip_prefix(root).ok().and_then(relative_path) else {
            return Ok(None);
        };
        if !self.contents.contains_key(&full) {
            match source.bytes(&relative)? {
                Some(bytes) => self.add_contents(full, &bytes),
                None => return Ok(None),
            }
        }
        Ok(Some(relative))
    }

    /// Whether the `#` entry `entry` maps, in the `imports` of the nearest `package.json` above the
    /// directory `parent`, only to packages: no target is a relative path.
    fn imports_package(&self, parent: &Path, entry: &str) -> bool {
        let Some(manifest) = parent
            .ancestors()
            .find_map(|directory| self.contents.get(&directory.join("package.json")))
        else {
            return false;
        };
        let Some(target) = serde_json::from_slice::<serde_json::Value>(manifest)
            .ok()
            .and_then(|manifest| manifest.get("imports")?.get(entry).cloned())
        else {
            return false;
        };
        let mut targets = Vec::new();
        strings(&target, &mut targets);
        !targets.is_empty() && targets.iter().all(|target| !target.starts_with('.'))
    }

    /// The file the compiler reads for the relative `extends` target `target` (relative to the
    /// project root `root`), as a path from the project root: `target` when it ends in `.json`,
    /// `target/tsconfig.json` when it is a directory, else `target.json`.
    fn expected_file(&self, root: &Path, target: &str) -> String {
        if Path::new(target)
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            target.to_owned()
        } else if self.directories.contains(&normalize(&root.join(target))) {
            format!("{target}/tsconfig.json")
        } else {
            format!("{target}.json")
        }
    }

    /// Rewrites the tsconfig at `full` so that its `extends` names only `kept`, the bases that
    /// can be read; the rest of it stays as written. A tsconfig that cannot be rewritten stays as
    /// it is, and oxc reports what it cannot read.
    fn drop_bases(&mut self, full: &Path, kept: &[String]) {
        let Some(mut tsconfig) = self.contents.get(full).and_then(|bytes| object(bytes)) else {
            return;
        };
        if kept.is_empty() {
            tsconfig.remove("extends");
        } else {
            tsconfig.insert(
                "extends".to_owned(),
                serde_json::Value::Array(
                    kept.iter()
                        .cloned()
                        .map(serde_json::Value::String)
                        .collect(),
                ),
            );
        }
        if let Ok(rewritten) = serde_json::to_vec(&tsconfig) {
            self.contents.insert(full.to_path_buf(), rewritten);
        }
    }

    /// The tsconfig the relative `extends` or `references` target `target` (relative to the project
    /// root `root`) names, as oxc picks it: the file `target`, else `target/tsconfig.json` when
    /// `target` is a directory, else `target.json`. Its contents are loaded from `source`; `None`
    /// when none of those can be read.
    ///
    /// # Errors
    /// When the source cannot read a file it tracks.
    fn read_base(
        &mut self,
        source: &dyn Source,
        root: &Path,
        target: &str,
    ) -> Result<Option<String>> {
        let full = normalize(&root.join(target));
        let candidates = if self.files.contains(&full) {
            vec![target.to_owned()]
        } else if self.directories.contains(&full) {
            vec![format!("{target}/tsconfig.json")]
        } else {
            vec![
                target.to_owned(),
                format!("{target}/tsconfig.json"),
                format!("{target}.json"),
            ]
        };

        for candidate in candidates {
            let full = normalize(&root.join(&candidate));
            if self.contents.contains_key(&full) {
                return Ok(Some(candidate));
            }
            if let Some(bytes) = source.bytes(&candidate)? {
                self.add_contents(full, &bytes);
                return Ok(Some(candidate));
            }
        }

        Ok(None)
    }

    fn metadata_of(&self, path: &Path) -> io::Result<FileMetadata> {
        let path = normalize(path);

        if self.files.contains(&path) {
            Ok(FileMetadata::new(true, false, false))
        } else if self.directories.contains(&path) {
            Ok(FileMetadata::new(false, true, false))
        } else {
            Err(io::ErrorKind::NotFound.into())
        }
    }
}

/// The object a configuration file holds, read as oxc reads it: with comments, trailing commas and a
/// byte order mark. `None` when it holds none.
fn object(contents: &[u8]) -> Option<serde_json::Map<String, serde_json::Value>> {
    let mut bytes = contents.to_vec();
    if bytes.starts_with(BYTE_ORDER_MARK) {
        bytes[..BYTE_ORDER_MARK.len()].fill(b' ');
    }
    json_strip_comments::strip_slice(&mut bytes).ok()?;
    match serde_json::from_slice(&bytes) {
        Ok(serde_json::Value::Object(object)) => Some(object),
        _ => None,
    }
}

/// The tsconfig at `full` with its `files`, `include` and `exclude` as the compiler reads them where
/// oxc does not; `None` when it has none of the three. An entry is a path from the folder of the
/// file that writes it, also for a tsconfig that inherits the list, so it becomes an absolute path.
/// One from `${configDir}` stays: it is a path from the folder of the tsconfig that inherits it. An
/// `exclude` also leaves out all that lies below what it matches.
fn with_settled_lists(full: &Path, contents: &[u8]) -> Option<Vec<u8>> {
    let mut tsconfig = object(contents)?;
    let directory = full.parent()?;
    let mut settled = false;

    for name in ["files", "include", "exclude"] {
        let Some(serde_json::Value::Array(entries)) = tsconfig.get_mut(name) else {
            continue;
        };
        settled = true;
        let mut below = Vec::new();
        for entry in entries.iter_mut() {
            let Some(text) = entry.as_str() else {
                continue;
            };
            let path = if text.starts_with("${configDir}") {
                text.trim_end_matches('/').to_owned()
            } else {
                normalize(&directory.join(text)).to_str()?.to_owned()
            };
            if name == "exclude" {
                below.push(serde_json::Value::String(format!("{path}/**/*")));
            }
            *entry = serde_json::Value::String(path);
        }
        entries.append(&mut below);
    }

    if !settled {
        return None;
    }
    serde_json::to_vec(&tsconfig).ok()
}

/// The options oxc resolves a `#` or package `extends` entry with: the conditions `node` and
/// `import`, the extension `.json`, and `tsconfig` as a directory's main file.
fn extends_options() -> ResolveOptions {
    ResolveOptions {
        condition_names: ["node", "import"].map(str::to_owned).to_vec(),
        extensions: vec![".json".to_owned()],
        main_files: vec!["tsconfig".to_owned()],
        symlinks: false,
        ..ResolveOptions::default()
    }
}

/// Every string in `value`, at any depth, into `strings_found`.
fn strings(value: &serde_json::Value, strings_found: &mut Vec<String>) {
    match value {
        serde_json::Value::String(text) => strings_found.push(text.clone()),
        serde_json::Value::Array(items) => {
            for item in items {
                strings(item, strings_found);
            }
        }
        serde_json::Value::Object(entries) => {
            for item in entries.values() {
                strings(item, strings_found);
            }
        }
        _ => {}
    }
}

/// `target` relative to the directory `directory` (both relative to the project root, slash
/// separated), with `.` removed and `..` applied; a `..` above the project root stays.
fn join_relative(directory: &str, target: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();

    for part in directory.split('/').chain(target.split('/')) {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }

    parts.join("/")
}

/// The repository path of `target` (relative to the project root `root`); `None` when it leaves
/// the repository.
fn repository_path(root: &Path, target: &str) -> Option<String> {
    normalize(&root.join(target))
        .strip_prefix(REPOSITORY)
        .ok()
        .and_then(relative_path)
}

/// Whether the resolver reads `path`: a `package.json`, `tsconfig*.json` or `jsconfig*.json`.
fn is_configuration(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);

    name == "package.json"
        || ((name.starts_with("tsconfig") || name.starts_with("jsconfig"))
            && has_extension(name, &["json"]))
}

/// `path` with `.` removed and `..` applied, without touching the file system.
fn normalize(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();

    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other),
        }
    }

    normalized
}

impl FileSystem for SourceFileSystem {
    fn new() -> Self {
        Self::default()
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        let path = normalize(path);

        self.contents.get(&path).cloned().ok_or_else(|| {
            if self.files.contains(&path) {
                io::Error::other(format!(
                    "{} is tracked but is not a configuration file the resolver reads",
                    path.display()
                ))
            } else {
                io::ErrorKind::NotFound.into()
            }
        })
    }

    fn read_to_string(&self, path: &Path) -> io::Result<String> {
        String::from_utf8(self.read(path)?)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    }

    fn metadata(&self, path: &Path) -> io::Result<FileMetadata> {
        self.metadata_of(path)
    }

    fn symlink_metadata(&self, path: &Path) -> io::Result<FileMetadata> {
        self.metadata_of(path)
    }

    fn read_link(&self, path: &Path) -> std::result::Result<PathBuf, ResolveError> {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{} is not a symbolic link", path.display()),
        )
        .into())
    }

    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        self.metadata_of(path).map(|_| normalize(path))
    }
}
