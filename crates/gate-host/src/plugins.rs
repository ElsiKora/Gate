//! The plugins of a run: loading them, checking the configuration against what they declare, and
//! running their rules over the snapshot through the plugin runtime.
//!
//! A plugin's paths are relative to its grant root; the runtime hands back findings and read sets
//! with repository paths, so everything here (reporting, exceptions, the read-set record) sees
//! repository paths only.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write as _;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use gate_runtime::{
    Blob, Call, CallOutcome, CallTime, Grant, History, HostError, Invocation, LoadTime, Plugin,
    ReadSet, Runtime, Size, Tree,
};
use gate_sdk::{Commit, CommitRange, Judged, PluginInfo, RuleInfo, RuleRun, Scope, SyncState};
use jsonschema::ValidationError;
use jsonschema::error::ValidationErrorKind;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::cache::answers::{Answer, Answers, Question};
use crate::cache::{Cache, Sha256Sum, results};
use crate::changes::{ChangeSet, Selection};
use crate::config::{
    Config, LevelSetting, PluginItem, PluginName, PluginSource, RuleId, RuleKey, SchemaValidator,
    Setting, SettingOrigin, Settings, Sourced,
};
use crate::error::{Error, Result};
use crate::fetch::{FetchConfig, Fetcher};
use crate::findings::{Finding, Findings, Level, Location, RuleFilter, RulesRan, Span};
use crate::git::{Git, Merges, Objects};
use crate::lock::{Lock, Wanted};
use crate::projects::Project;
use crate::snapshot::{Snapshot, Source};
use crate::sync::{self, GeneratedFile as SyncFile, Generators};
use crate::workspace::{PresetOptions, RuleDeclaration, RuleScope, Workspace};

pub(crate) mod declarations;

/// The local builds `--plugin` gives, by plugin name: the path and the bytes read once.
pub(crate) type Overrides = BTreeMap<PluginName, (PathBuf, Vec<u8>)>;

/// The plugins a run runs, loaded into one runtime, and what every declared plugin declares.
pub struct Loaded {
    runtime: Runtime,
    /// The plugins this command runs that are loaded: up front, because the cache holds no
    /// declaration of them.
    plugins: BTreeMap<PluginName, Plugin>,
    /// The plugins this command runs whose declaration came from the cache: each is read,
    /// verified and loaded only when a call of it misses the result cache, so a run whose every
    /// call is answered from the cache loads none of them.
    on_call: BTreeMap<PluginName, OnCall>,
    /// The run's pins, which an on-call plugin is fetched by; already checked against the
    /// configuration.
    lock: Option<Lock>,
    /// How the plugins loaded so far.
    loads: Mutex<LoadsSoFar>,
    /// What each declared plugin declares: those this command runs, and the others, from the
    /// cache or loaded for it. The configuration is checked against all of them. A plugin is
    /// missing only when it does not load under this core for good (`commit_plugins`).
    declarations: BTreeMap<PluginName, Declaration>,
    /// The run's `--plugin` builds, which `git.sync-state` loads again at other commits.
    overrides: Arc<Overrides>,
}

/// A plugin a command runs, declared from the cache and loaded the first time a call of it runs.
struct OnCall {
    declared: Declared,
    plugin: OnceLock<Plugin>,
}

/// How a check's plugins loaded: the `--timings` lines, and the compile time the budget leaves out.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Loads {
    /// Each plugin loaded, by name, with where its load time went, in the order they loaded.
    pub loaded: Vec<(String, LoadTime)>,
    /// The plugins the run needed whose every call came from the result cache: neither read nor
    /// loaded.
    pub not_loaded: Vec<String>,
    /// The time spent reading the loaded plugins from the cache and checking their sha256.
    pub fetch: Duration,
    /// How many modules came from the module cache.
    pub from_cache: usize,
    /// How many modules were compiled: none was in the module cache for this core.
    pub compiled: usize,
    /// The wall time of the loads that compiled a module, which the budget does not count.
    pub compiling: Duration,
    /// How many of those modules, from the cache or compiled, were loaded to answer
    /// `git.sync-state`: the plugins other commits pin, and generators the run itself left out.
    pub for_sync_state: usize,
}

impl Loads {
    /// Counts the modules `other` loaded to answer `git.sync-state`, and their compile time.
    fn add_for_sync_state(&mut self, other: &Self) {
        self.from_cache += other.from_cache;
        self.compiled += other.compiled;
        self.compiling += other.compiling;
        self.for_sync_state += other.from_cache + other.compiled;
    }
}

/// The loads of a run so far.
#[derive(Debug, Default)]
struct LoadsSoFar {
    loaded: Vec<(String, LoadTime)>,
    fetch: Duration,
    compiling: Duration,
}

/// What a plugin declares when it describes itself, with its options schemas parsed: what the
/// configuration is checked against.
#[derive(Debug)]
struct Declaration {
    info: PluginInfo,
    /// The schema of the plugin's `[plugins.<name>] options`.
    options: Value,
    /// Each rule's options schema, by rule name.
    rules: BTreeMap<String, Value>,
    /// Each generator's options schema, by generator name.
    generators: BTreeMap<String, Value>,
}

impl Declaration {
    /// What plugin `name` declares, with each options schema checked to be a JSON Schema.
    ///
    /// # Errors
    /// Fails, for good, when the plugin, a rule or a generator declares an options schema that is
    /// not one.
    fn of(name: &PluginName, info: PluginInfo) -> std::result::Result<Self, LoadFailure> {
        let options = schema(name, "the plugin", &info.options_schema)?;
        let mut rules = BTreeMap::new();
        for rule in &info.rules {
            let schema = schema(name, &format!("rule {}", rule.name), &rule.options_schema)?;
            rules.insert(rule.name.clone(), schema);
        }
        let mut generators = BTreeMap::new();
        for generator in &info.generators {
            let what = format!("generator {}", generator.name);
            let schema = schema(name, &what, &generator.options_schema)?;
            generators.insert(generator.name.clone(), schema);
        }
        Ok(Self {
            info,
            options,
            rules,
            generators,
        })
    }

    fn rule(&self, rule: &str) -> Option<&RuleInfo> {
        self.info.rules.iter().find(|info| info.name == rule)
    }
}

/// Which of the declared plugins a command runs. Every other declared plugin gives what it
/// declares from the cache, or is loaded for it when the cache holds none.
#[derive(Clone, Debug)]
pub(crate) enum Needed {
    /// Every declared plugin: `gate sync`, which every clone runs before its first hook, so each
    /// plugin is compiled into the module cache, and its declaration stored, before a hook needs
    /// it.
    Every,
    /// Only these.
    Only(BTreeSet<PluginName>),
}

impl Needed {
    fn wants(&self, name: &PluginName) -> bool {
        match self {
            Self::Every => true,
            Self::Only(names) => names.contains(name),
        }
    }
}

/// The plugins a check runs: those declared in a scope `selection` runs that `filter` allows.
pub(crate) fn needed(workspace: &Workspace, selection: &Selection, filter: &RuleFilter) -> Needed {
    let mut names = BTreeSet::new();
    for (project, settings) in scopes(workspace) {
        let runs = match project {
            None => selection.history,
            Some(name) => selection.runs(name),
        };
        if !runs {
            continue;
        }
        names.extend(
            settings
                .plugins
                .keys()
                .filter(|name| filter.allows_plugin(name.as_str()))
                .cloned(),
        );
    }
    Needed::Only(names)
}

impl std::fmt::Debug for Loaded {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Loaded")
            .field("plugins", &self.plugins.keys().collect::<Vec<_>>())
            .field("on_call", &self.on_call.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

/// What one plugin call read, for the read-set record of the result cache.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PluginReads {
    /// The project the call ran for; `None` for the repository scope.
    pub project: Option<String>,
    /// The plugin.
    pub plugin: String,
    /// The paths listed and read (repository paths, with blob ids) and the git queries.
    pub read_set: ReadSet,
    /// Whether the result came from the result cache, the call not run.
    pub from_cache: bool,
    /// For a call that ran although a result of it was stored: the first input it recorded that
    /// answers differently now.
    pub stale: Option<String>,
    /// Where the call's time went; for a result from the cache, the time spent loading it and
    /// checking that every input it recorded answers as it did.
    pub time: CallTime,
    /// The fuel the call used; zero for a result from the cache.
    pub fuel_used: u64,
    /// The call's invocations, each with its rules, time and fuel; none for a result from the
    /// cache.
    pub invocations: Vec<Invocation>,
}

/// A call's outcome, and whether it came from the result cache or why it ran again.
struct Looked {
    outcome: gate_runtime::Result<CallOutcome>,
    from_cache: bool,
    stale: Option<String>,
}

/// A file at `commit` that its tree names and git cannot read, for `why`: a partial clone could
/// not fetch it. No answer is stored, so a later run with the remote reachable reads it.
fn unfetched(commit: &str, path: &str, why: &str) -> HostError {
    HostError::new(format!(
        "git cannot read {path:?} at commit {commit}, though its tree names the file ({why}): a \
         partial clone could not fetch it; run git fetch, or run gate where the remote is \
         reachable"
    ))
}

/// An answer [`GitHistory::remembered`] may keep.
fn kept(answer: Answer) -> (Answer, bool) {
    (answer, true)
}

/// What the plugins of a run reported.
#[derive(Debug, Default)]
pub(crate) struct Ran {
    pub(crate) rules: usize,
    pub(crate) per_scope: RulesRan,
    pub(crate) reads: Vec<PluginReads>,
    pub(crate) sync_states: SyncStates,
    pub(crate) git_answers: GitAnswers,
    pub(crate) generated: Generated,
    /// What the first cache write that failed said, when one did.
    pub(crate) cache_warning: Option<String>,
    /// How the plugins loaded.
    pub(crate) loads: Loads,
    /// The enabled rules `--skip-rule` left out, by id, sorted.
    pub(crate) skipped: Vec<String>,
}

impl Ran {
    /// The run with `skipped`, the rules `--skip-rule` left out, for the summary.
    fn skipping(mut self, skipped: Vec<String>) -> Self {
        self.skipped = skipped;
        self
    }
}

/// The first cache write of a run that failed. A write is best effort: the findings do not depend
/// on it, so its failure is one warning, not a failed check, as a bad entry read is a miss.
#[derive(Debug, Default)]
struct CacheWrites(Mutex<Option<String>>);

impl CacheWrites {
    /// Notes `written`'s failure, when it failed.
    fn note(&self, written: Result<()>) {
        if let Err(error) = written {
            self.0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get_or_insert_with(|| {
                    format!(
                        "cannot write to the cache ({error}); the findings are complete, but the \
                         next run cannot reuse this run's work: free space, or set GATE_CACHE_DIR \
                         to a writable directory"
                    )
                });
        }
    }

    fn take(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// The generator runs of a command: how many ran, how many the result cache answered, and the
/// cache writes that failed.
#[derive(Debug, Default)]
struct Generations {
    ran: AtomicUsize,
    stored: AtomicUsize,
    writes: CacheWrites,
}

impl Generations {
    fn read(&self) -> Generated {
        Generated {
            ran: self.ran.load(Ordering::Relaxed),
            stored: self.stored.load(Ordering::Relaxed),
        }
    }
}

/// The generator runs of a command: how many ran, and how many the result cache answered.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Generated {
    pub ran: usize,
    pub stored: usize,
}

/// The `sync-state` answers of a run: how many it computed, and how many it read from the cache.
/// Each commit counts once, however many calls and rules ask for it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SyncStates {
    pub computed: usize,
    pub stored: usize,
}

/// The git questions of a run about full commit ids (`tree`, `changed-paths`, `merge-tree`,
/// `is-ancestor`): how many it asked git, and how many an earlier run's stored answers answered.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GitAnswers {
    pub asked: usize,
    pub stored: usize,
}

/// Loads the plugins `needed` names: the local build of each `--plugin` entry for this run
/// (`overrides`, read once), else the download `gate.lock` pins, from the cache or fetched. The
/// bytes that load are the bytes that were hashed. Every other declared plugin gives what it
/// declares from the cache, without being fetched or compiled; one the cache holds nothing for is
/// loaded for it. `None` when no configuration declares a plugin.
///
/// # Errors
/// Fails when a plugin is declared with two sources, `gate.lock` pins no download of one, a
/// pinned download cannot be fetched or does not hash to its pin, a build is not a valid plugin
/// or is another plugin than its name says, or the plugin, a rule or a generator declares an
/// options schema that is not a JSON Schema.
pub(crate) fn load(
    workspace: &Workspace,
    lock: Option<&Lock>,
    overrides: &Overrides,
    needed: &Needed,
    when: Loading,
) -> Result<Option<Loaded>> {
    let Some(declared) = declared(workspace, lock, overrides)? else {
        return Ok(None);
    };
    let cache = Cache::from_env()?;
    let mut stored = BTreeMap::new();
    let mut on_call = BTreeMap::new();
    let mut loading = Vec::new();
    for plugin in declared {
        // The declaration is stored by the pinned sha256 under this core and plugin interface:
        // after an upgrade of either there is none, and the plugin loads up front.
        let from_cache = usable_declaration(&cache, &plugin);
        let wanted = needed.wants(&plugin.name);
        match from_cache {
            Some(declaration) if !wanted => {
                stored.insert(plugin.name, declaration);
            }
            Some(declaration) if when == Loading::OnCall => {
                stored.insert(plugin.name.clone(), declaration);
                on_call.insert(
                    plugin.name.clone(),
                    OnCall {
                        declared: plugin,
                        plugin: OnceLock::new(),
                    },
                );
            }
            Some(_) | None => loading.push(plugin),
        }
    }
    let started = Instant::now();
    let fetched = fetch_components(loading, lock, overrides)?;
    let fetch = started.elapsed();
    let (mut loaded, _) = instantiate(fetched, overrides, true)?;
    loaded.plugins.retain(|name, _| needed.wants(name));
    loaded.declarations.extend(stored);
    loaded.on_call = on_call;
    loaded.lock = lock.cloned();
    loaded
        .loads
        .get_mut()
        .unwrap_or_else(PoisonError::into_inner)
        .fetch += fetch;
    Ok(Some(loaded))
}

/// What the cache stores for `plugin` when [`load`] can use it instead of loading the plugin: an
/// entry of that plugin that makes a valid declaration. `None` otherwise, and [`load`] then loads
/// the plugin, from the cache or fetched.
fn usable_declaration(cache: &Cache, plugin: &Declared) -> Option<Declaration> {
    declarations::read(cache, &plugin.sha256)
        .filter(|info| info.name == plugin.source.plugin)
        .and_then(|info| Declaration::of(&plugin.name, info).ok())
}

/// When the plugins a command runs are loaded.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Loading {
    /// All of them up front: `gate sync`, and the generators a `sync-state` answer runs.
    UpFront,
    /// Up front only those the cache holds no declaration of; each other one when a call of it
    /// misses the result cache: `gate check`.
    OnCall,
}

/// A declared plugin: its one source and the sha256 of the bytes that load for it.
#[derive(Clone)]
struct Declared {
    name: PluginName,
    source: PluginSource,
    sha256: Sha256Sum,
}

/// The plugin, by its name in its source, that some scope of `workspace` declares as `name`.
fn declared_as<'w>(workspace: &'w Workspace, name: &PluginName) -> Option<&'w str> {
    scopes(workspace)
        .find_map(|(_, settings)| settings.plugins.get(name))
        .map(|declared| declared.value.source.plugin.as_str())
}

/// Every plugin the configuration declares, each checked before any is left out of a run: one
/// source, and the bytes that load for it (its `--plugin` build, else a download `gate.lock`
/// pins). `None` when no configuration declares a plugin.
///
/// # Errors
/// Fails when a plugin is declared with two sources, or `gate.lock` pins no download of one.
fn declared(
    workspace: &Workspace,
    lock: Option<&Lock>,
    overrides: &Overrides,
) -> Result<Option<Vec<Declared>>> {
    let wanted = Wanted::of(workspace);
    let mut names: BTreeSet<&PluginName> = BTreeSet::new();
    for settings in scopes(workspace).map(|(_, settings)| settings) {
        names.extend(settings.plugins.keys());
    }
    if names.is_empty() {
        return Ok(None);
    }
    let mut declared = Vec::new();
    for name in names {
        let source = wanted.source_of(name)?;
        let sha256 = if let Some((_, bytes)) = overrides.get(name) {
            Sha256Sum::from_digest(&Sha256::digest(bytes))
        } else {
            lock.and_then(|lock| lock.plugins.get(source))
                .map(|pin| pin.sha256.clone())
                .ok_or_else(|| {
                    Error::config(format!(
                        "gate.lock pins no download of {source}; run gate lock and commit gate.lock"
                    ))
                })?
        };
        declared.push(Declared {
            name: name.clone(),
            source: source.clone(),
            sha256,
        });
    }
    Ok(Some(declared))
}

/// A declared plugin's component: fetched and verified against its pin, or read from `--plugin`.
struct Fetched {
    name: PluginName,
    source: PluginSource,
    /// The sha256 of `bytes`.
    sha256: Sha256Sum,
    /// Where the bytes came from, for messages.
    from: String,
    bytes: Vec<u8>,
}

/// The components of `plugins`.
///
/// # Errors
/// Fails when a pinned download cannot be fetched or does not hash to its pin.
fn fetch_components(
    plugins: Vec<Declared>,
    lock: Option<&Lock>,
    overrides: &Overrides,
) -> Result<Vec<Fetched>> {
    let mut fetcher = None;
    plugins
        .into_iter()
        .map(|plugin| fetch_component(plugin, lock, overrides, &mut fetcher))
        .collect()
}

/// The component of `plugin`. `fetcher` is made for the first download and serves the next ones.
///
/// # Errors
/// As [`fetch_components`].
fn fetch_component(
    plugin: Declared,
    lock: Option<&Lock>,
    overrides: &Overrides,
    fetcher: &mut Option<Fetcher>,
) -> Result<Fetched> {
    let Declared {
        name,
        source,
        sha256,
    } = plugin;
    let (from, bytes) = if let Some((path, bytes)) = overrides.get(&name) {
        (format!("--plugin {name}={}", path.display()), bytes.clone())
    } else {
        let pin = lock
            .and_then(|lock| lock.plugins.get(&source))
            .ok_or_else(|| {
                Error::config(format!(
                    "gate.lock pins no download of {source}; run gate lock and commit gate.lock"
                ))
            })?;
        if fetcher.is_none() {
            *fetcher = Some(Fetcher::new(FetchConfig::from_env()?, Cache::from_env()?));
        }
        let fetcher = fetcher
            .as_ref()
            .ok_or_else(|| Error::environment("the plugin fetcher is unavailable"))?;
        let unpublished = format!(
            "if the asset is not published yet, publish it, or admit the build on this machine with gate lock --set {name}={} --file <the built .wasm>",
            pin.url
        );
        let path = fetcher
            .fetch_advised(&source.asset(), pin, &unpublished)
            .map_err(|error| {
                let message = format!("plugin {name} = {source}: {}", error.message());
                match error.kind() {
                    crate::error::ErrorKind::Config => Error::config(message),
                    crate::error::ErrorKind::Environment => Error::environment(message),
                }
            })?;
        let bytes = std::fs::read(&path).map_err(|error| {
            Error::environment(format!("cannot read {}: {error}", path.display()))
        })?;
        let actual = Sha256Sum::from_digest(&Sha256::digest(&bytes));
        if actual != pin.sha256 {
            return Err(Error::environment(format!(
                "{} changed after it was verified: gate.lock pins sha256 {}, the file now has sha256 {actual}; run gate again, and check what else writes to the cache",
                path.display(),
                pin.sha256
            )));
        }
        (source.to_string(), bytes)
    };
    Ok(Fetched {
        name,
        source,
        sha256,
        from,
        bytes,
    })
}

/// Why a fetched component did not load.
#[derive(Debug)]
struct LoadFailure {
    error: Error,
    next_run: NextRun,
}

/// What the next run meets after a component did not load, which decides whether an answer without
/// it may be stored and what its error advises.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum NextRun {
    /// The same failure under this core, every time: the component is not one this core loads (the
    /// runtime's `Load` or `Plugin` error), uses up the core's fuel or memory while it starts or
    /// describes itself, is another plugin than its name says, or declares an options schema that
    /// is not a JSON Schema. The plugin is unloadable, and an answer without it is stored.
    Same,
    /// The same failure, as far as the core can tell: the plugin trapped while it started or
    /// described itself, and neither has anything that differs between two runs. A machine without
    /// memory makes a plugin trap too, and the error does not tell them apart, so nothing is stored.
    SameUnlessNoMemory,
    /// Perhaps none: the runtime's setup, memory this machine did not give the component for its
    /// code or its instance, the deadline while the plugin described itself, or a panic of the
    /// thread that loaded it.
    MayPass,
}

/// Compiles and checks the fetched components, and stores what each declares. A component that
/// does not load is left out of the result and its failure returned by name; with `strict`, the
/// first such failure fails the call instead.
///
/// # Errors
/// Fails when the runtime cannot start, or with `strict` as above.
fn instantiate(
    fetched: Vec<Fetched>,
    overrides: &Overrides,
    strict: bool,
) -> Result<(Loaded, BTreeMap<PluginName, LoadFailure>)> {
    let cache = Cache::from_env()?;
    let runtime = Runtime::new(gate_runtime::Config {
        module_cache: Some(cache.modules()),
        ..gate_runtime::Config::default()
    })
    .map_err(|error| Error::environment(error.to_string()))?;
    let mut plugins = BTreeMap::new();
    let mut declarations = BTreeMap::new();
    let mut unloadable = BTreeMap::new();
    let mut loads = LoadsSoFar::default();

    let compiled = compile_all(&runtime, &fetched, &mut loads);
    for (component, compiled) in fetched.into_iter().zip(compiled) {
        match compiled {
            Ok((plugin, declaration)) => {
                // Written once: a stored declaration is the same for the same bytes and core. One
                // that does not parse, or differs, is written again.
                if declarations::read(&cache, &component.sha256).as_ref() != Some(&declaration.info)
                {
                    declarations::write(&cache, &component.sha256, &declaration.info);
                }
                loads
                    .loaded
                    .push((component.name.to_string(), plugin.load_time()));
                declarations.insert(component.name.clone(), declaration);
                plugins.insert(component.name, plugin);
            }
            Err(failure) if strict => return Err(failure.error),
            Err(failure) => {
                unloadable.insert(component.name, failure);
            }
        }
    }

    Ok((
        Loaded {
            runtime,
            plugins,
            on_call: BTreeMap::new(),
            lock: None,
            loads: Mutex::new(loads),
            declarations,
            overrides: Arc::new(overrides.clone()),
        },
        unloadable,
    ))
}

/// Compiles (or takes from the module cache) and checks each of `fetched` on a thread of its own:
/// the slowest plugin bounds the wall time. When a module was compiled, that wall time is added to
/// what `loads` says was spent compiling.
fn compile_all(
    runtime: &Runtime,
    fetched: &[Fetched],
    loads: &mut LoadsSoFar,
) -> Vec<std::result::Result<Compiled, LoadFailure>> {
    let (_, misses) = runtime.cache_counts();
    let started = Instant::now();
    let compiled = std::thread::scope(|scope| {
        let handles: Vec<_> = fetched
            .iter()
            .map(|component| scope.spawn(move || compile(runtime, component)))
            .collect();
        handles
            .into_iter()
            .map(|handle| {
                handle.join().unwrap_or_else(|_| {
                    Err(LoadFailure {
                        error: Error::environment(
                            "a thread loading a plugin panicked; run gate again, and report it if it recurs",
                        ),
                        next_run: NextRun::MayPass,
                    })
                })
            })
            .collect()
    });
    if runtime.cache_counts().1 > misses {
        loads.compiling += started.elapsed();
    }
    compiled
}

/// A component compiled under this core, and what it declares.
type Compiled = (Plugin, Declaration);

/// One component compiled under this core, and what it declares.
///
/// # Errors
/// Fails when it is not a valid plugin, is another plugin than its name says, or the plugin, a rule
/// or a generator declares an options schema that is not a JSON Schema.
fn compile(runtime: &Runtime, component: &Fetched) -> std::result::Result<Compiled, LoadFailure> {
    let Fetched {
        name,
        source,
        sha256: _,
        from,
        bytes,
    } = component;
    let plugin = runtime
        .load(name.as_str(), bytes)
        .map_err(|error| LoadFailure {
            next_run: after_load_failure(error.kind()),
            error: Error::environment(format!("{from}: {error}")),
        })?;
    if plugin.info().name != source.plugin {
        return Err(LoadFailure {
            error: Error::config(format!(
                "{from}: the file is plugin {}, not {}; give the build of {}",
                plugin.info().name,
                source.plugin,
                source.plugin
            )),
            next_run: NextRun::Same,
        });
    }
    let declaration = Declaration::of(name, plugin.info().clone())?;
    Ok((plugin, declaration))
}

/// An options schema `what` of plugin `name` declares, checked to compile as JSON Schema.
///
/// # Errors
/// Fails, for good, when it is empty, not JSON, or not a JSON Schema: the plugin is broken.
fn schema(name: &PluginName, what: &str, text: &str) -> std::result::Result<Value, LoadFailure> {
    let broken = |problem: String| LoadFailure {
        error: Error::environment(format!(
            "plugin {name}: {what} declares an options schema that {problem}; the plugin is broken, report it to its authors"
        )),
        next_run: NextRun::Same,
    };
    let schema: Value =
        serde_json::from_str(text).map_err(|error| broken(format!("is not JSON ({error})")))?;
    jsonschema::validator_for(&schema)
        .map_err(|error| broken(format!("is not a valid JSON Schema ({error})")))?;
    Ok(schema)
}

/// What the next run meets after this runtime error while loading a component. It is the same when
/// the component does not compile, link or declare itself validly (`Load`), breaks the interface
/// (`Plugin`), or uses up the fuel or memory the core gives it to start and describe itself (the
/// limits are the core's and `describe` has no input, so it does the same on every run). A trap is
/// the plugin's own fault too, but one the core cannot tell from a machine without memory. Anything
/// else while loading (the deadline, a machine that gives no memory) may pass.
fn after_load_failure(kind: gate_runtime::ErrorKind) -> NextRun {
    use gate_runtime::ErrorKind as Kind;
    match kind {
        Kind::Load | Kind::Plugin | Kind::OutOfFuel | Kind::OutOfMemory => NextRun::Same,
        Kind::Trap => NextRun::SameUnlessNoMemory,
        Kind::Setup | Kind::Request | Kind::Deadline | Kind::Reported | Kind::Configuration => {
            NextRun::MayPass
        }
    }
}

/// The failure that keeps a commit's plugins from answering, if any: a trap first, since running
/// again does not get past it, then one that may pass. The plugins that never load under this core
/// do not keep the others from answering.
fn blocking(failures: &BTreeMap<PluginName, LoadFailure>) -> Option<(&PluginName, &LoadFailure)> {
    [NextRun::SameUnlessNoMemory, NextRun::MayPass]
        .into_iter()
        .find_map(|next_run| {
            failures
                .iter()
                .find(|(_, failure)| failure.next_run == next_run)
        })
}

impl Loaded {
    /// Checks the configuration and the `--rule` and `--skip-rule` keys of `filter` against what
    /// the loaded plugins declare.
    ///
    /// # Errors
    /// Fails on the first configuration error, naming the file, line and section, the first key
    /// that names no configured rule, or a skip that leaves nothing out.
    pub(crate) fn validate(&self, workspace: &Workspace, filter: &RuleFilter) -> Result<()> {
        self.validate_except(workspace, filter, &BTreeSet::new())
    }

    /// Every rule the configuration turns on, by scope (the repository's, then each project's in
    /// name order) and by the scope's declared plugins in name order: what `gate check` runs
    /// before `--rule`, `--skip-rule`, a commit-message run and the change selection narrow it.
    /// A plugin with nothing on in a scope has no entry.
    ///
    /// # Errors
    /// As [`enabled_rules`].
    fn enabled<'w>(&self, workspace: &'w Workspace) -> Result<Vec<ScopeRules<'w>>> {
        let mut enabled = Vec::new();
        for (project, settings) in scopes(workspace) {
            for plugin in settings.plugins.keys() {
                let Some(declared) = self.declarations.get(plugin) else {
                    continue;
                };
                let rules = enabled_rules(&declared.info, plugin, settings, workspace, project)?;
                if !rules.is_empty() {
                    enabled.push(ScopeRules {
                        project,
                        settings,
                        plugin,
                        rules,
                    });
                }
            }
        }
        Ok(enabled)
    }

    /// [`Loaded::validate`] without the rules and exceptions of the plugins in `skipped`, which a
    /// commit pins and which do not load under this core: what they declare is unknown. The
    /// checks that need no plugin still cover them.
    ///
    /// # Errors
    /// As [`Loaded::validate`].
    fn validate_except(
        &self,
        workspace: &Workspace,
        filter: &RuleFilter,
        skipped: &BTreeSet<PluginName>,
    ) -> Result<()> {
        let declaration = |name: &PluginName, _: &PluginSource, rule: &str| {
            let declared = self.declarations.get(name)?;
            let info = declared.rule(rule)?;
            Some(RuleDeclaration {
                scope: match info.scope {
                    Scope::Project => RuleScope::Project,
                    Scope::Repository => RuleScope::Repository,
                },
                aspects: info.aspects.clone(),
                options_schema: declared
                    .rules
                    .get(rule)
                    .cloned()
                    .unwrap_or(Value::Bool(true)),
            })
        };
        workspace.validate_plugin_options(
            &|name: &PluginName| {
                self.declarations
                    .get(name)
                    .map(|declared| declared.options.clone())
            },
            &JsonSchemaValidator,
        )?;
        // The options the scope's presets give a rule, which the run uses when `[rules]` gives none.
        let preset_options =
            |settings: &Settings, rule: &RuleId| -> Result<Option<PresetOptions>> {
                let Some((name, declared)) = self.declarations.get_key_value(rule.plugin()) else {
                    return Ok(None);
                };
                Ok(presets(&declared.info, name, settings)?
                    .remove(rule.rule())
                    .and_then(|preset| {
                        preset.options.map(|options| PresetOptions {
                            options,
                            preset: preset.extended,
                        })
                    }))
            };
        workspace.validate_except(&declaration, &preset_options, &JsonSchemaValidator, skipped)?;
        self.check_presets(workspace)?;
        self.check_repository_rules(workspace)?;
        self.check_needs(workspace, filter)?;
        self.check_decisions(workspace)?;
        self.check_generators(workspace)?;
        workspace.check_rule_filter(filter, &declaration)?;
        self.skipped_rules(workspace, filter).map(drop)
    }

    /// Checks that every `extends` entry of every scope names a preset its plugin declares, that
    /// each such preset reads, and that each entry turns on a rule of some scope it reaches, for
    /// every declared plugin whether or not the run runs it.
    ///
    /// # Errors
    /// Fails on the first preset the plugin does not declare, naming the entry; on the first entry
    /// whose preset names no rule of any scope the entry applies to, naming the entry and where it
    /// goes instead; or, as a broken plugin, on a preset that is not a JSON object of rules.
    fn check_presets(&self, workspace: &Workspace) -> Result<()> {
        let mut reach: Vec<Reach<'_>> = Vec::new();
        for (project, settings) in scopes(workspace) {
            let scope = if project.is_none() {
                Scope::Repository
            } else {
                Scope::Project
            };
            for (name, declared) in &self.declarations {
                if !settings.plugins.contains_key(name) {
                    continue;
                }
                presets(&declared.info, name, settings)?;
                for item in settings
                    .extends
                    .iter()
                    .filter(|item| item.value.plugin() == name.as_str())
                {
                    let turns_on = preset_turns_on(&declared.info, item.value.name(), scope);
                    if let Some(seen) = reach.iter_mut().find(|seen| {
                        seen.item.value == item.value && seen.item.origin == item.origin
                    }) {
                        seen.repository |= project.is_none();
                        seen.project |= project.is_some();
                        seen.turns_on |= turns_on;
                    } else {
                        reach.push(Reach {
                            item,
                            repository: project.is_none(),
                            project: project.is_some(),
                            turns_on,
                        });
                    }
                }
            }
        }
        if let Some(seen) = reach.iter().find(|seen| !seen.turns_on) {
            return Err(Error::config(seen.message(workspace.root_is_project())));
        }
        Ok(())
    }

    /// Checks that the root's configuration names every repository-scope rule a project's scope
    /// turns on (a preset, a family or a `[rules]` entry): the repository call is the only one
    /// that runs it, so a rule the root never names would never run. A root `[rules]` entry, a
    /// root family or a root preset that names the rule decides it, at any level, `off` included.
    ///
    /// # Errors
    /// Fails on the first such rule, naming the rule, the project and where its scope turns it
    /// on, and what to write in the root `gate.toml` instead.
    fn check_repository_rules(&self, workspace: &Workspace) -> Result<()> {
        let repository = workspace.repository();
        let declares = |name: &PluginName| repository.plugins.contains_key(name);
        for (project, settings) in scopes(workspace) {
            let Some(project) = project else { continue };
            for (name, declared) in &self.declarations {
                if !settings.plugins.contains_key(name) {
                    continue;
                }
                let own = presets(&declared.info, name, settings)?;
                let root = if declares(name) {
                    presets(&declared.info, name, repository)?
                } else {
                    BTreeMap::new()
                };
                for info in declared
                    .info
                    .rules
                    .iter()
                    .filter(|info| info.scope == Scope::Repository)
                {
                    let id = rule_id(name, &info.name)?;
                    let preset = own.get(info.name.as_str());
                    let decided = declares(name)
                        && (repository.rules.contains_key(&id)
                            || repository.families.contains_key(name.as_str())
                            || root.contains_key(info.name.as_str()));
                    if decided || !turned_on(settings, &id, preset) {
                        continue;
                    }
                    return Err(Error::config(format!(
                        "{} turns on the repository-scope rule \"{id}\" for project {project}, but the root's configuration does not name it, and only the repository call runs it; declare plugin {name} in the root gate.toml and turn the rule on or set its level there",
                        turned_on_at(settings, &id, preset)
                    )));
                }
            }
        }
        Ok(())
    }

    /// Checks that, where a `[decision-policy]` requires it, every level configuration sets below
    /// its default names a decision. The default of a level a rule entry writes is the level the
    /// scope resolves to without the entry, in the level order: the rule's family, else what the
    /// rule's presets give the aspect, else the rule, else `error`. A family's own level is met
    /// with the presets' default only, so a rule or aspect no preset sets a level for has the
    /// default `error` there. Where no family sets a level, a whole-rule level (an entry's
    /// `level`, or a family's) is compared with the rule's default and with each preset aspect
    /// level it overrides.
    ///
    /// # Errors
    /// Fails on the first level below its default with no decision, naming where it is written,
    /// the default and where that comes from, and the policy that requires the decision.
    fn check_decisions(&self, workspace: &Workspace) -> Result<()> {
        for (project, settings) in scopes(workspace) {
            let scope = if project.is_none() {
                Scope::Repository
            } else {
                Scope::Project
            };
            for (name, declared) in &self.declarations {
                if !settings.plugins.contains_key(name) {
                    continue;
                }
                let presets = presets(&declared.info, name, settings)?;
                for info in declared
                    .info
                    .rules
                    .iter()
                    .filter(|info| info.scope == scope)
                {
                    let id = rule_id(name, &info.name)?;
                    let preset = presets.get(info.name.as_str());
                    let entry = settings.rules.get(&id);
                    let named =
                        |aspect: &str| entry.is_some_and(|entry| entry.levels.contains_key(aspect));
                    // A level an entry writes has the default the scope resolves to without the
                    // entry: the family's level, else the presets', else `error`. A family's own
                    // level is met with the presets' default only.
                    let family = settings.families.get(name.as_str());
                    let whole = match entry.and_then(|entry| entry.level.as_ref()) {
                        Some(level) => Some((level, Written::Rule(&id), family)),
                        None => family.map(|level| (level, Written::Family(name), None)),
                    };
                    if let Some((level, written, over)) = whole {
                        let defaults = match over {
                            Some(family) => vec![Floor::family(&id, None, family.value, name)],
                            None => preset_defaults(&id, preset, &named),
                        };
                        for default in defaults {
                            decided(workspace, &written, level, &default)?;
                        }
                    }
                    for (aspect, level) in entry.into_iter().flat_map(|entry| &entry.levels) {
                        let default = match family {
                            Some(family) => Floor::family(&id, Some(aspect), family.value, name),
                            None => Floor::of(&id, Some(aspect), preset),
                        };
                        decided(workspace, &Written::Aspect(&id, aspect), level, &default)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Checks that in every scope the `[plugins.<name>] options` hold each key that an enabled rule
    /// the run allows declares it reads (`gate_sdk::Rule::NEEDS`), so a missing key fails as
    /// configuration before anything runs, naming the rule, and not when the rule runs.
    ///
    /// # Errors
    /// Fails on the first missing key, naming the plugin's entry, the key and the rule; or, as a
    /// broken plugin, on a rule whose declared needs are not a list of `{ key, when, why }`.
    fn check_needs(&self, workspace: &Workspace, filter: &RuleFilter) -> Result<()> {
        let empty = Value::Object(serde_json::Map::new());
        for scope in self.enabled(workspace)? {
            let name = scope.plugin;
            let (Some(entry), Some(declared)) = (
                scope.settings.plugins.get(name),
                self.declarations.get(name),
            ) else {
                continue;
            };
            if !filter.allows_plugin(name.as_str()) {
                continue;
            }
            let options = scope.settings.plugin_options(name).unwrap_or(&empty);
            for rule in &scope.rules {
                if !filter.allows(&rule.id.to_string()) {
                    continue;
                }
                let Some(schema) = declared.rules.get(&rule.run.name) else {
                    continue;
                };
                for need in needs(name, &rule.run.name, schema)? {
                    if options.get(&need.key).is_some()
                        || need
                            .when
                            .as_ref()
                            .is_some_and(|when| !when.is_valid(options))
                    {
                        continue;
                    }
                    return Err(Error::config(format!(
                        "{}: [plugins.{name}] options has no {}, which \"{}\" reads: {}",
                        entry.origin, need.key, rule.id, need.why
                    )));
                }
            }
        }
        Ok(())
    }

    /// The rules `--skip-rule` leaves out of the run, by id, sorted: the rules enabled in some
    /// scope of the configuration, whatever the change selection runs, that `--rule` allows and a
    /// skip key matches. Checks that each skip key leaves out at least one of them, and that no
    /// `--rule` key is left with none of its enabled rules to run.
    ///
    /// # Errors
    /// Fails on the first `--skip-rule` key that matches no enabled rule, or none `--rule` leaves
    /// to run, and on the first `--rule` key whose every enabled rule a skip removes; each error
    /// says what to remove or turn on.
    fn skipped_rules(&self, workspace: &Workspace, filter: &RuleFilter) -> Result<Vec<String>> {
        if filter.skip_keys().is_empty() {
            return Ok(Vec::new());
        }
        let enabled: BTreeSet<String> = self
            .enabled(workspace)?
            .iter()
            .flat_map(|scope| scope.rules.iter().map(|rule| rule.id.to_string()))
            .collect();
        for key in filter.skip_keys() {
            let matched: Vec<&String> = enabled
                .iter()
                .filter(|rule| RuleFilter::matches(key, rule))
                .collect();
            if matched.is_empty() {
                let (what, fix) = match key {
                    RuleKey::Family(plugin) => (
                        format!("no rule of plugin {plugin} is enabled in any scope"),
                        "turn one of its rules on",
                    ),
                    RuleKey::Rule(_) => ("it is off in every scope".to_owned(), "turn the rule on"),
                };
                return Err(Error::config(format!(
                    "--skip-rule {key} matches no enabled rule: {what}, so it leaves nothing out; remove --skip-rule {key}, or {fix}"
                )));
            }
            if !matched.iter().any(|rule| filter.narrowed_to(rule)) {
                let named = filter
                    .keys()
                    .iter()
                    .map(|key| format!("--rule {key}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                return Err(Error::config(format!(
                    "--skip-rule {key} matches no rule {named} leaves to run, so it leaves nothing out; remove --skip-rule {key}, or name its rules with --rule"
                )));
            }
        }
        for key in filter.keys() {
            let mut matched = enabled
                .iter()
                .filter(|rule| RuleFilter::matches(key, rule))
                .peekable();
            if matched.peek().is_some() && !matched.any(|rule| filter.allows(rule)) {
                return Err(Error::config(format!(
                    "--rule {key}: --skip-rule leaves none of its rules to run, so the run checks nothing it names; remove --rule {key}, or the --skip-rule that matches it"
                )));
            }
        }
        Ok(enabled
            .into_iter()
            .filter(|rule| filter.narrowed_to(rule) && !filter.allows(rule))
            .collect())
    }

    /// Checks that every `[generate]` key names a generator its plugin declares, and its options
    /// (`{}` when the entry has none) against the schema the generator declares. A key whose plugin
    /// no gate.toml declares fails earlier, when the configuration loads.
    ///
    /// # Errors
    /// Fails on the first key that names no generator of its plugin, naming the key and the
    /// generators the plugin declares, or on the first entry whose options break the schema,
    /// naming the entry, the file its options came from and each violation.
    fn check_generators(&self, workspace: &Workspace) -> Result<()> {
        let empty = Value::Object(serde_json::Map::new());
        for entry in sync::generator_entries(workspace) {
            let item = entry.generator;
            let Some(plugin) = self
                .declarations
                .iter()
                .find(|(name, _)| name.as_str() == item.plugin())
                .map(|(_, declared)| declared)
            else {
                continue;
            };
            if let Some(schema) = plugin.generators.get(item.name()) {
                let violations =
                    JsonSchemaValidator.validate(schema, entry.options.unwrap_or(&empty));
                if violations.is_empty() {
                    continue;
                }
                let from = entry
                    .options_file
                    .map(|file| format!(" (from {file})"))
                    .unwrap_or_default();
                return Err(Error::config(format!(
                    "{}: \"{item}\" options{from}: {}",
                    entry.origin,
                    violations.join("; ")
                )));
            }
            let declared = &plugin.info.generators;
            let hint = if declared.is_empty() {
                format!(
                    "plugin {} declares no generator; remove the entry",
                    item.plugin()
                )
            } else {
                let names: Vec<String> = declared
                    .iter()
                    .map(|generator| format!("{}/{}", item.plugin(), generator.name))
                    .collect();
                format!("its generators are {}", names.join(", "))
            };
            return Err(Error::config(format!(
                "{}: \"{item}\": plugin {} has no generator {}; {hint}",
                entry.origin,
                item.plugin(),
                item.name()
            )));
        }
        Ok(())
    }

    /// These plugins with every plugin that a `[generate]` entry of `workspace` names: `self` when
    /// those are loaded already, else loaded again with them, once, the first time a `sync-state`
    /// answer falls back to the run's configuration.
    ///
    /// # Errors
    /// Fails like [`load`].
    fn with_generators(self: &Arc<Self>, workspace: &Workspace) -> Result<Arc<Self>> {
        let generators: BTreeSet<&PluginName> = sync::generator_entries(workspace)
            .iter()
            .filter_map(|entry| {
                self.declarations
                    .keys()
                    .find(|name| name.as_str() == entry.generator.plugin())
            })
            .collect();
        // A generator the run declared from the cache loads on the run's runtime, as a call of it
        // would: the other plugins are not loaded again for it.
        self.load_on_call(&generators)?;
        let missing: BTreeSet<PluginName> = generators
            .into_iter()
            .filter(|name| self.loaded(name).is_none())
            .cloned()
            .collect();
        if missing.is_empty() {
            return Ok(Arc::clone(self));
        }
        let lock = crate::lock::verify_with(workspace, &self.overrides.keys().cloned().collect())?;
        // The run's plugins load again with the missing ones: a `Loaded` holds one runtime, and a
        // plugin is instantiated by the runtime that compiled it. Their modules come from the cache.
        let mut names: BTreeSet<PluginName> = self.plugins.keys().cloned().collect();
        names.extend(self.on_call.keys().cloned());
        names.extend(missing);
        let loaded = load(
            workspace,
            lock.as_ref(),
            &self.overrides,
            &Needed::Only(names),
            Loading::UpFront,
        )?
        .ok_or_else(|| {
            Error::environment(
                "the run's configuration declares no plugin although a [generate] entry names one; run gate again, and report it if it recurs",
            )
        })?;
        Ok(Arc::new(loaded))
    }

    fn rule(&self, plugin: &PluginName, rule: &str) -> Option<&RuleInfo> {
        self.declarations.get(plugin)?.rule(rule)
    }

    /// Whether the rule `rule` of `plugin` declares that it reads the commit message.
    fn reads_message(&self, plugin: &PluginName, rule: &str) -> bool {
        self.rule(plugin, rule)
            .is_some_and(|info| info.reads_message)
    }

    /// Whether the rule `rule` of `plugin` declares that it reads history.
    fn reads_history(&self, plugin: &PluginName, rule: &str) -> bool {
        self.rule(plugin, rule)
            .is_some_and(|info| info.reads_history)
    }

    /// Runs every enabled rule `filter` allows in every scope `selection` runs, one plugin call per
    /// scope and plugin, and pushes the findings with their levels and norms from configuration.
    /// When a commit range changes no path, the repository scope runs only its history rules.
    ///
    /// # Errors
    /// Fails when a call fails: a trap, a limit, an environment failure the plugin reports.
    pub(crate) fn run(
        self: &Arc<Self>,
        workspace: &Workspace,
        selection: &Selection,
        changes: Option<&ChangeSet>,
        run_git: RunGit,
        filter: &RuleFilter,
        findings: &mut Findings,
    ) -> Result<Ran> {
        // A run with the commit message being written checks only that message: the rules that
        // declare reads-message. The tree is the other hooks' and CI's to check.
        let message_run = run_git.message.is_some();
        let snapshot = workspace.shared_snapshot();
        let tree_paths: Vec<String> = snapshot.paths().map(str::to_owned).collect();
        let changed_paths: Option<Vec<String>> = changes
            .filter(|set| !set.everything)
            .map(|set| set.paths.iter().cloned().collect());
        let tree: Arc<dyn Tree> = Arc::new(SnapshotTree::new(
            Arc::clone(&snapshot),
            tree_paths.clone(),
            changed_paths.clone(),
        ));
        let git_history = Arc::new(GitHistory::new(
            &snapshot,
            workspace,
            run_git,
            filter,
            Arc::clone(self),
        ));
        let history: Arc<dyn History> = Arc::clone(&git_history) as Arc<dyn History>;

        let mut planned = Vec::new();
        for ScopeRules {
            project,
            settings,
            plugin: name,
            mut rules,
        } in self.enabled(workspace)?
        {
            let runs = match project {
                None => selection.history,
                Some(name) => selection.runs(name),
            };
            let only_history = project.is_none() && selection.only_history();
            let Some(sha256) = self.sha256_of(name).filter(|_| runs) else {
                continue;
            };
            rules.retain(|rule| {
                filter.allows(&rule.id.to_string())
                    && (!message_run || self.reads_message(name, &rule.run.name))
                    && (!only_history || self.reads_history(name, &rule.run.name))
            });
            if rules.is_empty() {
                continue;
            }
            let root = project
                .and_then(|name| workspace.projects().get(name))
                .map(|project| project.root.clone());
            let options_files: Vec<&str> = rules
                .iter()
                .filter_map(|rule| rule.run.options_file.as_deref())
                .collect();
            let grant = grant(root.as_deref(), settings, name, &options_files);
            let request = check_request(workspace, project, settings, name, &rules);
            planned.push((project, settings, name, rules, sha256, request, grant));
        }

        let blob = |path: &str| snapshot.blob_id(path).map(|id| id.as_str().to_owned());
        let size = |path: &str| snapshot.size(path);
        let inputs = results::Inputs {
            paths: &tree_paths,
            blob: &blob,
            size: &size,
            changed: changed_paths.as_deref(),
        };
        let calls: Vec<_> = planned
            .iter()
            .map(|(_, _, name, _, sha256, request, grant)| (*name, *sha256, request, grant))
            .collect();
        let outcomes = self.calls(&calls, &tree, &history, &inputs, &git_history.writes)?;

        let mut ran = Ran::default();
        for ((project, settings, name, rules, _, _, _), looked) in planned.iter().zip(outcomes) {
            let outcome = looked.outcome.map_err(|error| {
                call_failed(
                    &error,
                    project.and_then(|name| workspace.projects().get(name)),
                )
            })?;
            for finding in own_findings(workspace, *project, rules, outcome.findings) {
                if let Some(finding) = reported(name, settings, rules, *project, finding)? {
                    findings.push(finding);
                }
            }
            for rule in rules {
                ran.per_scope.insert(*project, &rule.id.to_string());
            }
            record_judged(&mut ran.per_scope, *project, name, outcome.judged);
            ran.rules += rules.len();
            ran.reads.push(PluginReads {
                project: project.map(str::to_owned),
                plugin: name.to_string(),
                read_set: outcome.read_set,
                from_cache: looked.from_cache,
                stale: looked.stale,
                time: outcome.time,
                fuel_used: outcome.fuel_used,
                invocations: outcome.invocations,
            });
        }
        git_history.finish(&mut ran, &planned.iter().map(|call| call.2).collect());
        Ok(ran.skipping(self.skipped_rules(workspace, filter)?))
    }

    /// The sha256 of the plugin `name` this command runs, loaded or on call; `None` when the
    /// command does not run it.
    fn sha256_of(&self, name: &PluginName) -> Option<&str> {
        self.plugins.get(name).map(Plugin::sha256).or_else(|| {
            self.on_call
                .get(name)
                .map(|on_call| on_call.declared.sha256.as_str())
        })
    }

    /// The loaded plugin `name`, up front or on call.
    fn loaded(&self, name: &PluginName) -> Option<&Plugin> {
        self.plugins.get(name).or_else(|| {
            self.on_call
                .get(name)
                .and_then(|on_call| on_call.plugin.get())
        })
    }

    /// Reads, verifies and loads the on-call plugins among `names` not loaded yet, in parallel.
    ///
    /// # Errors
    /// Fails like loading them up front: a pin that cannot be fetched or verified, a component
    /// that does not load.
    fn load_on_call(&self, names: &BTreeSet<&PluginName>) -> Result<()> {
        let wanted: Vec<Declared> = names
            .iter()
            .filter_map(|name| self.on_call.get(*name))
            .filter(|on_call| on_call.plugin.get().is_none())
            .map(|on_call| on_call.declared.clone())
            .collect();
        if wanted.is_empty() {
            return Ok(());
        }
        let started = Instant::now();
        let fetched = fetch_components(wanted, self.lock.as_ref(), &self.overrides)?;
        let mut loads = self.loads.lock().unwrap_or_else(PoisonError::into_inner);
        loads.fetch += started.elapsed();
        let compiled = compile_all(&self.runtime, &fetched, &mut loads);
        for (component, compiled) in fetched.into_iter().zip(compiled) {
            let (plugin, _) = compiled.map_err(|failure| failure.error)?;
            loads
                .loaded
                .push((component.name.to_string(), plugin.load_time()));
            if let Some(on_call) = self.on_call.get(&component.name) {
                // Only this thread loads on call; a plugin already set is the same one.
                drop(on_call.plugin.set(plugin));
            }
        }
        Ok(())
    }

    /// How the plugins loaded so far. The plugins not loaded are those of `called`, the plugins
    /// with a call planned, that were not loaded: every call of them came from the cache.
    fn loads(&self, called: &BTreeSet<&PluginName>) -> Loads {
        let so_far = self.loads.lock().unwrap_or_else(PoisonError::into_inner);
        let (from_cache, compiled) = self.runtime.cache_counts();
        Loads {
            loaded: so_far.loaded.clone(),
            not_loaded: self
                .on_call
                .iter()
                .filter(|(name, on_call)| called.contains(name) && on_call.plugin.get().is_none())
                .map(|(name, _)| name.to_string())
                .collect(),
            fetch: so_far.fetch,
            from_cache,
            compiled,
            compiling: so_far.compiling,
            for_sync_state: 0,
        }
    }

    /// Runs each of `calls` (plugin name, its sha256, request, grant): from the result cache when
    /// every input it recorded answers as it did, else on the worker pool, and stores what a run
    /// call answers. A plugin is loaded only for a call that runs. The outcomes are in the order
    /// of `calls`, each with whether it came from the cache. A result that cannot be stored is
    /// noted in `writes`.
    ///
    /// # Errors
    /// Fails when a plugin a call runs cannot be loaded.
    fn calls(
        &self,
        calls: &[(&PluginName, &str, &gate_sdk::CheckRequest, &Grant)],
        tree: &Arc<dyn Tree>,
        history: &Arc<dyn History>,
        inputs: &results::Inputs<'_>,
        writes: &CacheWrites,
    ) -> Result<Vec<Looked>> {
        let cache = Cache::from_env().ok();
        let keys: Vec<Sha256Sum> = calls
            .iter()
            .map(|(_, sha256, request, grant)| results::key(sha256, request, grant))
            .collect();
        // Why each call that had a stored result runs again.
        let mut stale: Vec<Option<String>> = vec![None; calls.len()];
        let mut outcomes: Vec<Option<Looked>> = keys
            .iter()
            .zip(&mut stale)
            .enumerate()
            .map(|(index, (key, stale))| {
                let started = Instant::now();
                let stored = results::load(cache.as_ref()?, calls[index].1, key)?;
                if let Some(changed) = stored.changed_input(inputs, Some(history.as_ref())) {
                    *stale = Some(changed);
                    return None;
                }
                let checked = started.elapsed();
                let outcome = CallOutcome {
                    findings: stored.findings,
                    judged: stored.judged,
                    read_set: stored.read_set,
                    log: Vec::new(),
                    time: CallTime {
                        elapsed: checked,
                        ..CallTime::default()
                    },
                    fuel_used: 0,
                    invocations: Vec::new(),
                };
                Some(Looked {
                    outcome: Ok(outcome),
                    from_cache: true,
                    stale: None,
                })
            })
            .collect();
        let missed: Vec<usize> = (0..calls.len())
            .filter(|index| outcomes[*index].is_none())
            .collect();
        self.load_on_call(&missed.iter().map(|index| calls[*index].0).collect())?;
        let mut run: Vec<Call<'_>> = Vec::new();
        for index in &missed {
            let (name, _, request, grant) = calls[*index];
            let plugin = self.loaded(name).ok_or_else(|| {
                Error::environment(format!(
                    "plugin {name} did not load for its call; run gate again, and report it if it recurs"
                ))
            })?;
            run.push(Call {
                plugin,
                request: request.clone(),
                tree: Arc::clone(tree),
                history: Some(Arc::clone(history)),
                grant: grant.clone(),
            });
        }
        for (index, outcome) in missed.iter().zip(self.runtime.check_all(&run)) {
            if let (Some(cache), Ok(outcome)) = (cache.as_ref(), outcome.as_ref()) {
                let stored = results::Stored::new(
                    outcome.findings.clone(),
                    outcome.read_set.clone(),
                    inputs,
                )
                .with_judged(outcome.judged.clone());
                writes.note(results::store(
                    cache,
                    calls[*index].1,
                    &keys[*index],
                    &stored,
                ));
            }
            outcomes[*index] = Some(Looked {
                outcome,
                from_cache: false,
                stale: stale[*index].take(),
            });
        }
        Ok(outcomes.into_iter().flatten().collect())
    }
}

/// A plugin's finding as the report holds it, with its level and norm from `settings`; `None` when
/// configuration turns its rule or aspect off. The runtime has already refused a finding of a rule
/// the call did not run or of an undeclared aspect.
fn reported(
    name: &PluginName,
    settings: &Settings,
    rules: &[Enabled],
    project: Option<&str>,
    finding: gate_sdk::Finding,
) -> Result<Option<Finding>> {
    let id = rule_id(name, &finding.rule)?;
    let preset = rules
        .iter()
        .find(|rule| rule.id == id)
        .and_then(|rule| rule.preset.as_ref());
    let level = match level(settings, &id, &finding.aspect, preset) {
        Some(Setting::Off) => return Ok(None),
        Some(Setting::On(level)) => level,
        None => Level::Error,
    };
    Ok(Some(Finding {
        norm: settings.norm(&id, &finding.aspect).map(str::to_owned),
        rule: id.to_string(),
        aspect: finding.aspect,
        level,
        message: finding.message,
        target: finding.target.or_else(|| match &finding.location {
            Some(gate_sdk::Location::Commit(commit)) => Some(commit.clone()),
            _ => None,
        }),
        location: finding.location.map(location),
        help: finding.help,
        project: project.map(str::to_owned),
        key: finding.key,
    }))
}

/// The findings of one call for `project` (`None`: the repository) that are the call's to report:
/// all but those on a file that a project nested in the call's project owns
/// ([`in_nested_project`]).
fn own_findings(
    workspace: &Workspace,
    project: Option<&str>,
    rules: &[Enabled],
    found: Vec<gate_sdk::Finding>,
) -> Vec<gate_sdk::Finding> {
    let call_project = project.and_then(|project| workspace.projects().get(project));
    found
        .into_iter()
        .filter(|finding| !in_nested_project(workspace, call_project, rules, finding))
        .collect()
}

/// Whether a finding of a project's call lies in a file that a project nested in it owns: inside
/// the call's project root, in a path whose owner (the project with the longest root that holds it)
/// is another project. Such a file is that project's, judged by its own rules or by none, so the
/// call's finding on it is not reported. The call still lists and reads the nested project's
/// files, so a rule can follow an import into them; only its findings stop at the boundary. A
/// finding outside the root (a granted read, a root profile's option file), at an option file of
/// one of the call's rules, on a commit or without a location is the call's own; so is every
/// finding of the repository's call (`project` is `None`).
fn in_nested_project(
    workspace: &Workspace,
    project: Option<&Project>,
    rules: &[Enabled],
    finding: &gate_sdk::Finding,
) -> bool {
    let (Some(project), Some(gate_sdk::Location::File(file))) = (project, &finding.location) else {
        return false;
    };
    project.contains(&file.path)
        && workspace
            .projects()
            .owner(&file.path)
            .is_some_and(|owner| owner.name != project.name)
        && !rules
            .iter()
            .any(|rule| rule.run.options_file.as_deref() == Some(file.path.as_str()))
}

/// A failed call of a plugin as the user reads it: a configuration error when the plugin answered
/// that its options or settings cannot be used, otherwise an environment error. A call for a
/// project addresses every path relative to the project's root, and so does the plugin's own error
/// text, which the core cannot rewrite (it cannot tell a path in it); so the error names the
/// project and says its paths are relative to the project's root. A call for the repository, or
/// for a project at the repository's root, addresses repository paths and is named as the runtime
/// names it.
fn call_failed(error: &gate_runtime::Error, project: Option<&Project>) -> Error {
    let message = match project {
        Some(project) if !project.root.is_empty() && !error.plugin().is_empty() => {
            format!(
                "plugin {} in project {} (its paths are relative to {}): {}",
                error.plugin(),
                project.name,
                project.root,
                error.message()
            )
        }
        _ => error.to_string(),
    };
    if error.kind() == gate_runtime::ErrorKind::Configuration {
        Error::config(message)
    } else {
        Error::environment(message)
    }
}

/// What `plugin`'s calls in a scope may read: the project's `root` (`None`: the repository), the
/// extra paths the scope's declaration of the plugin reads, and `options_files`, the repository
/// paths of the option files of the rules the call runs: each file alone, not its directory, so a
/// rule can read the file its options came from wherever it lies (a root profile's, outside the
/// project).
fn grant(
    root: Option<&str>,
    settings: &Settings,
    plugin: &PluginName,
    options_files: &[&str],
) -> Grant {
    let Some(root) = root else {
        return Grant::repository();
    };
    let mut reads: Vec<String> = settings
        .plugins
        .get(plugin)
        .map(|declared| {
            declared
                .value
                .reads
                .iter()
                .map(|path| path.as_str().to_owned())
                .collect()
        })
        .unwrap_or_default();
    reads.extend(options_files.iter().map(|file| (*file).to_owned()));
    Grant::new(root, &reads)
}

/// What a call of a generator depends on beside its plugin's bytes and the tree it reads.
struct GeneratorCall {
    /// The generator's options, JSON.
    options: String,
    /// The plugin's `[plugins.<name>] options`, JSON; empty when there are none.
    plugin_options: String,
    grant: Grant,
}

impl GeneratorCall {
    /// The call of a generator of plugin `name` for the project named `project` (`None`: the
    /// repository) in `workspace`, with the entry's `options`.
    fn of(
        workspace: &Workspace,
        project: Option<&str>,
        name: &PluginName,
        options: Option<&Value>,
    ) -> Self {
        Self {
            options: options.map_or_else(|| "{}".to_owned(), Value::to_string),
            plugin_options: scope_settings(workspace, project)
                .plugin_options(name)
                .map(Value::to_string)
                .unwrap_or_default(),
            grant: generator_grant(workspace, project, name),
        }
    }

    /// The key of the call's stored output, for the generator named `generator` of the plugin whose
    /// bytes hash to `sha256`.
    fn key(&self, sha256: &str, generator: &str) -> Sha256Sum {
        results::generate_key(
            sha256,
            generator,
            &self.options,
            &self.plugin_options,
            &self.grant,
        )
    }
}

/// The settings of the project named `project` (`None`: the repository).
fn scope_settings<'w>(workspace: &'w Workspace, project: Option<&str>) -> &'w Settings {
    project
        .and_then(|project| workspace.settings(project))
        .unwrap_or_else(|| workspace.repository())
}

/// The grant of a generator call of plugin `name` for the project named `project` (`None`: the
/// repository).
fn generator_grant(workspace: &Workspace, project: Option<&str>, name: &PluginName) -> Grant {
    let root = project
        .and_then(|project| workspace.projects().get(project))
        .map(|project| project.root.as_str());
    grant(root, scope_settings(workspace, project), name, &[])
}

/// The plugins' generators and rule declarations as `gate sync` asks for them: generators run over
/// the workspace's snapshot with their project's grant.
pub struct PluginGenerators<'w> {
    workspace: &'w Workspace,
    loaded: Option<Arc<Loaded>>,
    /// One line per `--plugin` build: name, path and sha256.
    overrides: Vec<String>,
    /// Whether a generator call failed in a way that may pass by the next call (the plugin
    /// reported an environment failure, trapped, or the runtime could not start). A call failure
    /// reaches the user as in `gate check`: a configuration error when the plugin reported its
    /// options or settings unusable, an environment error otherwise; sync-state reads this to
    /// decide whether an answer may be stored.
    passing: std::sync::atomic::AtomicBool,
    /// What the generators reported while they ran, as `gate/sync#<plugin>/<generator>`
    /// findings.
    findings: Mutex<Vec<Finding>>,
    /// How many generators ran and how many the result cache answered.
    generations: Arc<Generations>,
}

impl std::fmt::Debug for PluginGenerators<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PluginGenerators")
            .field("loaded", &self.loaded.is_some())
            .finish_non_exhaustive()
    }
}

impl<'w> PluginGenerators<'w> {
    /// Loads every plugin the configuration declares, generators or not: the local build of each
    /// `overrides` entry for this run, else its `gate.lock` pin, whose lock check skips the
    /// plugins an override covers. So every plugin is compiled into the module cache before a hook
    /// needs it. Then checks the whole configuration against what they declare.
    ///
    /// # Errors
    /// Fails like `gate check` loading its plugins.
    pub fn load(workspace: &'w Workspace, overrides: &[crate::PluginOverride]) -> Result<Self> {
        let (lines, files) = crate::resolve_overrides(workspace, overrides)?;
        let lock = crate::lock::verify_with(workspace, &files.keys().cloned().collect())?;
        let loaded = load(
            workspace,
            lock.as_ref(),
            &files,
            &Needed::Every,
            Loading::UpFront,
        )?;
        if let Some(loaded) = &loaded {
            loaded.validate(workspace, &RuleFilter::new(Vec::new()))?;
        }
        Ok(Self {
            workspace,
            loaded: loaded.map(Arc::new),
            overrides: lines,
            passing: std::sync::atomic::AtomicBool::new(false),
            findings: Mutex::new(Vec::new()),
            generations: Arc::default(),
        })
    }

    /// The generators of `workspace` from plugins already loaded and checked against it, counted
    /// in `generations`.
    fn with_loaded(
        workspace: &'w Workspace,
        loaded: Option<Arc<Loaded>>,
        generations: Arc<Generations>,
    ) -> Self {
        Self {
            workspace,
            loaded,
            overrides: Vec::new(),
            passing: std::sync::atomic::AtomicBool::new(false),
            findings: Mutex::new(Vec::new()),
            generations,
        }
    }

    /// How many generators ran so far, and how many the result cache answered.
    #[must_use]
    pub fn generated(&self) -> Generated {
        self.generations.read()
    }

    /// What the first cache write that failed said, when one did: the outputs are complete, but
    /// the next run cannot reuse them.
    #[must_use]
    pub fn cache_warning(&self) -> Option<String> {
        self.generations.writes.take()
    }

    /// One line per `--plugin` build this run uses: name, path and sha256.
    #[must_use]
    pub fn overrides(&self) -> &[String] {
        &self.overrides
    }

    /// A generator call's failure for `project` (`None`: the repository) as the user sees it,
    /// naming the scope, as in `gate check` (see [`call_failed`]): a configuration error when the
    /// plugin reported a configuration error, an environment error otherwise. One that may pass by
    /// the next call is noted for [`PluginGenerators::had_passing_failure`].
    fn failed(&self, project: Option<&str>, error: &gate_runtime::Error) -> Error {
        if passing_call_failure(error.kind()) {
            self.passing.store(true, Ordering::Relaxed);
        }
        call_failed(
            error,
            project.and_then(|name| self.workspace.projects().get(name)),
        )
    }

    /// What the generators that ran so far reported, as `gate/sync#<plugin>/<generator>` findings at
    /// level error, sorted; taken, so a second call answers only what ran since.
    #[must_use]
    pub fn take_findings(&self) -> Vec<Finding> {
        let mut findings =
            std::mem::take(&mut *self.findings.lock().unwrap_or_else(PoisonError::into_inner));
        findings.sort();
        findings
    }

    /// Whether a generator call failed in a way that may pass by the next call.
    fn had_passing_failure(&self) -> bool {
        self.passing.load(Ordering::Relaxed)
    }

    /// The loaded plugin of `item`, with its name.
    fn plugin(&self, item: &PluginItem) -> Result<(&PluginName, &Plugin, &Loaded)> {
        let loaded = self.loaded.as_deref().ok_or_else(|| {
            Error::config(format!(
                "[generate] {item}: no gate.toml declares plugin {}; declare it in [plugins]",
                item.plugin()
            ))
        })?;
        let (name, plugin) = loaded
            .declarations
            .keys()
            .find(|name| name.as_str() == item.plugin())
            .and_then(|name| Some((name, loaded.loaded(name)?)))
            .ok_or_else(|| {
                Error::config(format!(
                    "[generate] {item}: no gate.toml declares plugin {}; declare it in [plugins]",
                    item.plugin()
                ))
            })?;
        Ok((name, plugin, loaded))
    }
}

impl Generators for PluginGenerators<'_> {
    fn generate(
        &self,
        project: Option<&str>,
        generator: &PluginItem,
        options: Option<&Value>,
    ) -> Result<Vec<SyncFile>> {
        let (name, plugin, loaded) = self.plugin(generator)?;
        let snapshot = self.workspace.shared_snapshot();
        let tree = Arc::new(SnapshotTree::new(
            Arc::clone(&snapshot),
            snapshot.paths().map(str::to_owned).collect(),
            None,
        ));
        let call = GeneratorCall::of(self.workspace, project, name, options);
        let blob = |path: &str| snapshot.blob_id(path).map(|id| id.as_str().to_owned());
        let size = |path: &str| snapshot.size(path);
        let inputs = results::Inputs {
            paths: &tree.paths,
            blob: &blob,
            size: &size,
            changed: None,
        };
        let cache = Cache::from_env().ok();
        let key = call.key(plugin.sha256(), generator.name());
        let stored = cache
            .as_ref()
            .and_then(|cache| results::load(cache, plugin.sha256(), &key))
            .filter(|stored| stored.changed_input(&inputs, None).is_none());
        let (files, findings) = if let Some(stored) = stored {
            self.generations.stored.fetch_add(1, Ordering::Relaxed);
            (stored.files, stored.findings)
        } else {
            let (output, read_set, _) = loaded
                .runtime
                .generate(
                    plugin,
                    Arc::clone(&tree) as Arc<dyn Tree>,
                    &call.grant,
                    generator.name(),
                    &call.options,
                    &call.plugin_options,
                )
                .map_err(|error| self.failed(project, &error))?;
            self.generations.ran.fetch_add(1, Ordering::Relaxed);
            if let Some(cache) = &cache {
                let stored =
                    results::Stored::generated(output.files, output.findings, read_set, &inputs);
                self.generations
                    .writes
                    .note(results::store(cache, plugin.sha256(), &key, &stored));
                (stored.files, stored.findings)
            } else {
                (output.files, output.findings)
            }
        };
        let reported = findings.into_iter().map(|finding| Finding {
            rule: sync::SYNC_RULE.to_owned(),
            aspect: generator.to_string(),
            level: Level::Error,
            message: finding.message,
            target: finding.target.or_else(|| match &finding.location {
                Some(gate_sdk::Location::Commit(commit)) => Some(commit.clone()),
                _ => None,
            }),
            location: finding.location.map(location),
            help: finding.help,
            norm: None,
            project: project.map(str::to_owned),
            key: finding.key,
        });
        self.findings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(reported);
        Ok(files
            .into_iter()
            .map(|file| SyncFile {
                path: file.path,
                contents: file.contents,
                seed: file.seed,
            })
            .collect())
    }

    fn owns(&self, project: Option<&str>, generator: &PluginItem) -> Result<Vec<String>> {
        let (name, plugin, _) = self.plugin(generator)?;
        plugin
            .owned(
                generator.name(),
                &generator_grant(self.workspace, project, name),
            )
            .map_err(|error| self.failed(project, &error))?
            .ok_or_else(|| {
                Error::config(format!(
                    "[generate] {generator}: plugin {name} declares no generator {}",
                    generator.name()
                ))
            })
    }

    fn reads_history(&self, filter: &RuleFilter) -> bool {
        let Some(loaded) = self.loaded.as_deref() else {
            return false;
        };
        scopes(self.workspace).any(|(project, settings)| {
            settings.plugins.keys().any(|name| {
                let Some(declared) = loaded.declarations.get(name) else {
                    return false;
                };
                enabled_rules(&declared.info, name, settings, self.workspace, project)
                    .unwrap_or_default()
                    .iter()
                    .any(|rule| {
                        filter.allows(&rule.id.to_string())
                            && loaded.reads_history(name, rule.id.rule())
                    })
            })
        })
    }
}

/// One setting a preset gives a scope: what `gate list` and `gate explain` show beside what the
/// `gate.toml` files write.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PresetSetting {
    /// `<plugin>/<rule>`, or `<plugin>/<rule>#<aspect>` for an aspect's level.
    pub key: String,
    /// `level <level>` or `options`.
    pub value: String,
    /// The preset, `<plugin>/<preset>`.
    pub preset: String,
    /// The `extends` entry that brought the preset in.
    pub origin: SettingOrigin,
    /// No `[rules]` entry or family level of the scope overrides it, so the rule, its aspect or
    /// its options run with what the preset gives: `gate list` shows these, `gate explain` all.
    pub effective: bool,
}

/// The settings the presets of each scope give the rules of that scope, later presets over
/// earlier, by key: the repository's under `None`, each project's under its name. A preset that
/// sets a rule `off` has its row too. A `[rules]` entry or a family level of the scope wins over
/// them, as in a run; a row it overrides is not [`PresetSetting::effective`].
pub type PresetSettings = BTreeMap<Option<String>, Vec<PresetSetting>>;

/// What the presets every scope extends set, read from what each declared plugin declares: its
/// stored declaration, else the plugin from the cache, loaded without running. Nothing is
/// downloaded. `overrides` are the `--plugin` builds to read instead of their pins.
///
/// # Errors
/// Fails on no or a stale `gate.lock`, a pinned plugin the cache holds nothing for (run `gate
/// sync` once), an override that cannot be read, a plugin that does not load, or an `extends`
/// entry naming a preset its plugin does not declare.
pub fn preset_settings(
    workspace: &Workspace,
    overrides: &[crate::PluginOverride],
) -> Result<PresetSettings> {
    let mut settings_of = PresetSettings::new();
    if scopes(workspace).all(|(_, settings)| settings.extends.is_empty()) {
        return Ok(settings_of);
    }
    let (_, files) = crate::resolve_overrides(workspace, overrides)?;
    let lock = crate::lock::verify_with(workspace, &files.keys().cloned().collect())?;
    // Never a download: a command that only prints the configuration works offline.
    let cache = Cache::from_env()?;
    for plugin in declared(workspace, lock.as_ref(), &files)?.unwrap_or_default() {
        // The test load makes: a stored declaration it would not use is not held.
        let held = files.contains_key(&plugin.name)
            || usable_declaration(&cache, &plugin).is_some()
            || cache.get(&plugin.sha256)?.is_some();
        if !held {
            return Err(Error::environment(format!(
                "plugin {} = {} is not in the cache; run gate sync once to fetch it, or pass --plugin {}=<file.wasm>",
                plugin.name, plugin.source, plugin.name
            )));
        }
    }
    let Some(loaded) = load(
        workspace,
        lock.as_ref(),
        &files,
        &Needed::Only(BTreeSet::new()),
        Loading::UpFront,
    )?
    else {
        return Ok(settings_of);
    };
    for (project, settings) in scopes(workspace) {
        let scope = if project.is_none() {
            Scope::Repository
        } else {
            Scope::Project
        };
        let mut rows = Vec::new();
        for (name, declaration) in &loaded.declarations {
            for (rule, preset) in presets(&declaration.info, name, settings)? {
                if declaration
                    .rule(&rule)
                    .is_none_or(|info| info.scope != scope)
                {
                    continue;
                }
                let id = rule_id(name, &rule)?;
                // What `[rules]` and the family say win over a preset, as in a run ([`level`]).
                let mut push = |key: String, value: String, effective: bool| {
                    rows.push(PresetSetting {
                        key,
                        value,
                        preset: preset.preset.clone(),
                        origin: preset.extended.origin.clone(),
                        effective,
                    });
                };
                if let Some(level) = preset.level {
                    push(
                        id.to_string(),
                        format!("level {level}"),
                        settings.setting(&id, "").is_none(),
                    );
                }
                if preset.options.is_some() {
                    push(
                        id.to_string(),
                        "options".to_owned(),
                        settings.options(&id).is_none(),
                    );
                }
                for (aspect, level) in &preset.levels {
                    push(
                        format!("{id}#{aspect}"),
                        format!("level {level}"),
                        settings.setting(&id, aspect).is_none(),
                    );
                }
            }
        }
        settings_of.insert(project.map(ToOwned::to_owned), rows);
    }
    Ok(settings_of)
}

/// The repository scope, then each project with settings, in name order.
fn scopes(workspace: &Workspace) -> impl Iterator<Item = (Option<&str>, &Settings)> {
    std::iter::once((None, workspace.repository())).chain(workspace.projects().iter().filter_map(
        |project| {
            workspace
                .settings(&project.name)
                .map(|settings| (Some(project.name.as_str()), settings))
        },
    ))
}

fn rule_id(plugin: &PluginName, rule: &str) -> Result<RuleId> {
    RuleId::parse(&format!("{plugin}/{rule}")).map_err(|error| {
        Error::environment(format!(
            "plugin {plugin} reported a finding of rule {rule:?}: {error}; the plugin is broken, report it to its authors"
        ))
    })
}

/// A key of the plugin's options a rule reads, as its options schema declares it.
struct Need {
    key: String,
    /// The plugin's options read it when they match this; always when `None`.
    when: Option<jsonschema::Validator>,
    why: String,
}

/// The needs rule `rule` of `plugin` declares under `gate_sdk::NEEDS_KEYWORD` of its options
/// schema.
///
/// # Errors
/// Fails, as a broken plugin, when they are not a list of `{ "key", "when", "why" }` with a string
/// key and reason and a JSON Schema or `null` for `when`.
fn needs(plugin: &PluginName, rule: &str, schema: &Value) -> Result<Vec<Need>> {
    let Some(list) = schema.get(gate_sdk::NEEDS_KEYWORD) else {
        return Ok(Vec::new());
    };
    let broken = |what: String| {
        Error::environment(format!(
            "plugin {plugin} declares the options rule {rule} reads ({}) {what}; the plugin is broken, report it to its authors",
            gate_sdk::NEEDS_KEYWORD
        ))
    };
    let Some(list) = list.as_array() else {
        return Err(broken("as something other than a list".to_owned()));
    };
    list.iter()
        .map(|need| -> Result<Need> {
            let text = |field: &str| {
                need.get(field)
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .ok_or_else(|| broken(format!("with an entry whose {field} is not a string")))
            };
            let when = match need.get("when") {
                None | Some(Value::Null) => None,
                Some(when) => Some(jsonschema::validator_for(when).map_err(|error| {
                    broken(format!(
                        "with a when that is not valid JSON Schema ({error})"
                    ))
                })?),
            };
            Ok(Need {
                key: text("key")?,
                when,
                why: text("why")?,
            })
        })
        .collect()
}

/// The rules one plugin runs in one scope, from [`Loaded::enabled`].
struct ScopeRules<'w> {
    /// The project; `None` for the repository.
    project: Option<&'w str>,
    settings: &'w Settings,
    plugin: &'w PluginName,
    rules: Vec<Enabled>,
}

/// A rule that runs in a call.
struct Enabled {
    id: RuleId,
    run: RuleRun,
    /// What the last preset that names it gives it and its aspects; `None` when no preset does.
    preset: Option<PresetRule>,
}

/// The level of `aspect` of rule `id`, first found: the `[rules]` entry's level of the aspect, the
/// entry's level of the whole rule, the family's, then the presets' level of the aspect and of the
/// rule. The project's own configuration wins over a preset: a level `[rules]` gives the whole rule
/// (`off` included) applies to every aspect, and a preset's aspect level applies only where
/// `[rules]` sets none. `None` leaves the default, `error`.
fn level(
    settings: &Settings,
    id: &RuleId,
    aspect: &str,
    preset: Option<&PresetRule>,
) -> Option<Setting> {
    let own = settings
        .rules
        .get(id)
        .and_then(|entry| entry.levels.get(aspect))
        .map(|level| level.value);
    // The entry's level, else the family's: what `[rules]` says of the whole rule.
    own.or_else(|| settings.setting(id, ""))
        .or_else(|| preset.and_then(|preset| preset.levels.get(aspect).copied().or(preset.level)))
}

/// Records in `ran` what each rule of `plugin`'s call for `project` narrowed its view to: the
/// targets it judged in full and those it re-judged for its exceptions only.
fn record_judged(
    ran: &mut RulesRan,
    project: Option<&str>,
    plugin: &impl std::fmt::Display,
    judged: Vec<Judged>,
) {
    for judged in judged {
        let rule = format!("{plugin}/{}", judged.rule);
        ran.narrow(project, &rule, judged.targets);
        ran.rejudge(project, &rule, judged.rejudged);
    }
}

/// The rules of `plugin` that run in this scope, with what their call carries: those whose scope
/// matches and that configuration enables (a `[rules]` entry, a family level or a preset), unless
/// everything about them is `off`.
fn enabled_rules(
    info: &PluginInfo,
    name: &PluginName,
    settings: &Settings,
    workspace: &Workspace,
    project: Option<&str>,
) -> Result<Vec<Enabled>> {
    let scope = if project.is_none() {
        Scope::Repository
    } else {
        Scope::Project
    };
    let presets = presets(info, name, settings)?;
    let mut rules = Vec::new();

    for info in info.rules.iter().filter(|info| info.scope == scope) {
        let id = rule_id(name, &info.name)?;
        let preset = presets.get(info.name.as_str());
        let entry = settings.rules.get(&id);
        if !turned_on(settings, &id, preset) {
            continue;
        }
        let options = settings
            .options(&id)
            .or_else(|| preset.and_then(|preset| preset.options.as_ref()));
        // The root's file also accepts repository-scope findings (as `Findings::finish` applies
        // it), so a repository-scope call gets its exceptions too when the top is a project.
        let exceptions = workspace
            .exceptions()
            .iter()
            .filter(|exception| {
                (exception.project.as_deref() == project
                    || (project.is_none() && exception.is_root()))
                    && exception.rule.rule == id
            })
            .map(|exception| exception.target.clone())
            .collect();
        rules.push(Enabled {
            id,
            run: RuleRun {
                name: info.name.clone(),
                options: options.map(Value::to_string).unwrap_or_default(),
                options_file: entry
                    .and_then(|entry| entry.options.as_ref())
                    .and_then(|options| options.value.file.clone()),
                exceptions,
            },
            preset: preset.cloned(),
        });
    }
    Ok(rules)
}

/// Whether `settings` turn rule `id` on: a `[rules]` entry, a family level or a preset (`preset`)
/// names it, and not everything about it is `off`.
fn turned_on(settings: &Settings, id: &RuleId, preset: Option<&PresetRule>) -> bool {
    let entry = settings.rules.get(id);
    if entry.is_none() && preset.is_none() && !settings.families.contains_key(id.plugin()) {
        return false;
    }
    let whole = settings.setting(id, "");
    let level = whole.or_else(|| preset.and_then(|preset| preset.level));
    // An aspect a preset turns on keeps the rule running, unless `[rules]` turns it off.
    let any_aspect_on = entry.is_some_and(|entry| {
        entry
            .levels
            .values()
            .any(|level| matches!(level.value, Setting::On(_)))
    }) || (whole != Some(Setting::Off)
        && preset.is_some_and(|preset| {
            preset
                .levels
                .values()
                .any(|level| matches!(level, Setting::On(_)))
        }));
    level != Some(Setting::Off) || any_aspect_on
}

/// Where `settings` turn rule `id` on, as [`turned_on`] finds it: the `[rules]` entry, else the
/// family, else the preset's `extends` entry.
fn turned_on_at(settings: &Settings, id: &RuleId, preset: Option<&PresetRule>) -> String {
    if let Some(origin) = settings
        .rules
        .get(id)
        .and_then(|entry| entry.origins().next())
    {
        return format!("{origin}: \"{id}\"");
    }
    if let Some(family) = settings.families.get(id.plugin()) {
        return format!("{}: \"{}/*\"", family.origin, id.plugin());
    }
    preset.map_or_else(String::new, |preset| {
        format!("{}: \"{}\"", preset.extended.origin, preset.extended.value)
    })
}

/// One `extends` entry, the scopes it reached and whether its preset names a rule of any of them.
struct Reach<'a> {
    item: &'a Sourced<PluginItem>,
    repository: bool,
    project: bool,
    turns_on: bool,
}

impl Reach<'_> {
    /// Why the entry turns on nothing, and where it goes instead: the root's `[project] extends`
    /// when the root is a project, else its `[workspace] extends`.
    fn message(&self, root_is_project: bool) -> String {
        let entry = format!("{}: \"{}\"", self.item.origin, self.item.value);
        let root = if root_is_project {
            "the root gate.toml's [project] extends"
        } else {
            "the root's [workspace] extends"
        };
        match (self.repository, self.project) {
            (true, false) => format!(
                "{entry} turns on no repository-scope rule, and the root runs only those; extend it in a [[profiles]] entry for the projects"
            ),
            (false, true) => {
                format!("{entry} turns on no project-scope rule; extend it in {root}")
            }
            _ => format!("{entry} turns on no rule; remove it"),
        }
    }
}

/// Whether the preset `preset` of the plugin names a rule of `scope`; a rule it sets `off` counts,
/// as the preset says something about it. A preset that is missing or does not read names none:
/// [`presets`] reports those first.
fn preset_turns_on(info: &PluginInfo, preset: &str, scope: Scope) -> bool {
    let Some(preset) = info.presets.iter().find(|known| known.name == preset) else {
        return false;
    };
    let Ok(table) = serde_json::from_str::<BTreeMap<String, Value>>(&preset.rules) else {
        return false;
    };
    table.keys().any(|rule| {
        info.rules
            .iter()
            .any(|known| known.name == *rule && known.scope == scope)
    })
}

/// One rule of a preset: `{ "level": .., "levels": { <aspect>: .. }, "options": .. }`.
#[derive(Clone, Debug)]
struct PresetRule {
    /// The preset that set the rule, `<plugin>/<preset>`.
    preset: String,
    level: Option<Setting>,
    levels: BTreeMap<String, Setting>,
    options: Option<Value>,
    /// The `extends` entry of the preset that set the rule.
    extended: Sourced<PluginItem>,
}

/// How strict a level is: `off` below `note` below `warning` below `error`.
fn strictness(setting: Setting) -> u8 {
    match setting {
        Setting::Off => 0,
        Setting::On(Level::Note) => 1,
        Setting::On(Level::Warning) => 2,
        Setting::On(Level::Error) => 3,
    }
}

/// Where a level is written, as the user wrote its key.
enum Written<'a> {
    /// The level of a rule entry: `"<plugin>/<rule>" = "<level>"` or `{ level = ... }`.
    Rule(&'a RuleId),
    /// The level of a family wildcard: `"<plugin>/*"`.
    Family(&'a PluginName),
    /// A level in a rule entry's `levels`.
    Aspect(&'a RuleId, &'a str),
}

/// The level a rule or one of its aspects has without the entry, and where it comes from.
struct Floor {
    /// What the level applies to: `<rule>` or `<rule>#<aspect>`.
    subject: String,
    /// The level.
    level: Setting,
    /// Where the level comes from: `the preset p/q sets <rule>[#<aspect>] to <level>`, or that no
    /// preset sets one.
    source: String,
}

impl Floor {
    /// The default of `aspect` of `id` (`None`: the whole rule) given `preset`, the presets' rule
    /// (`None` when no preset names it): the preset's level of the aspect, else of the rule, else
    /// `error`.
    fn of(id: &RuleId, aspect: Option<&str>, preset: Option<&PresetRule>) -> Self {
        let Some(found) = preset else {
            return Self::unset(id, aspect, None);
        };
        match (
            aspect.and_then(|aspect| found.levels.get(aspect).map(|level| (aspect, level))),
            found.level,
        ) {
            (Some((aspect, level)), _) => Self::aspect(id, aspect, *level, found),
            (None, Some(level)) => Self::rule(id, aspect, level, found),
            (None, None) => Self::unset(id, aspect, preset),
        }
    }

    /// The default of `aspect` of `id` (`None`: the whole rule) that the family `"<plugin>/*"`
    /// gives.
    fn family(id: &RuleId, aspect: Option<&str>, level: Setting, plugin: &PluginName) -> Self {
        let subject = aspect.map_or_else(|| id.to_string(), |aspect| format!("{id}#{aspect}"));
        Self {
            source: format!("the family \"{plugin}/*\" sets {subject} to {level}"),
            subject,
            level,
        }
    }

    /// The default `error` of `aspect` of `id` (`None`: the whole rule) that no preset sets a
    /// level for; `preset` is the presets' rule, `None` when no preset names the rule at all.
    fn unset(id: &RuleId, aspect: Option<&str>, preset: Option<&PresetRule>) -> Self {
        let subject = aspect.map_or_else(|| id.to_string(), |aspect| format!("{id}#{aspect}"));
        let source = match preset {
            None => format!("no preset the scope extends names {id}"),
            Some(_) => format!("no preset the scope extends sets a level for {subject}"),
        };
        Self {
            subject,
            level: Setting::On(Level::Error),
            source,
        }
    }

    /// The default of `aspect` of `id` (`None`: the whole rule) that the preset's rule level
    /// gives.
    fn rule(id: &RuleId, aspect: Option<&str>, level: Setting, preset: &PresetRule) -> Self {
        Self {
            subject: aspect.map_or_else(|| id.to_string(), |aspect| format!("{id}#{aspect}")),
            level,
            source: format!("the preset {} sets {id} to {level}", preset.preset),
        }
    }

    /// The default of `aspect` of `id` that the preset's level of that aspect gives.
    fn aspect(id: &RuleId, aspect: &str, level: Setting, preset: &PresetRule) -> Self {
        Self {
            subject: format!("{id}#{aspect}"),
            level,
            source: format!("the preset {} sets {id}#{aspect} to {level}", preset.preset),
        }
    }
}

/// The defaults a whole-rule level of `id` meets where no family sets one: the presets' level of
/// the rule (`preset`, `None` when no preset names it), else `error`, and each preset aspect level
/// the entry's `levels` does not name (`named`). A level a preset sets comes first; the `error` no
/// preset sets, after the preset's aspect levels.
fn preset_defaults(
    id: &RuleId,
    preset: Option<&PresetRule>,
    named: &dyn Fn(&str) -> bool,
) -> Vec<Floor> {
    let mut defaults: Vec<Floor> = preset
        .iter()
        .flat_map(|preset| {
            preset
                .levels
                .iter()
                .filter(|(aspect, _)| !named(aspect))
                .map(|(aspect, aspect_level)| Floor::aspect(id, aspect, *aspect_level, preset))
        })
        .collect();
    let rule = Floor::of(id, None, preset);
    if preset.is_some_and(|preset| preset.level.is_some()) {
        defaults.insert(0, rule);
    } else {
        defaults.push(rule);
    }
    defaults
}

/// Checks that `level`, written at `written`, names a decision when it is below its `default` and
/// a `[decision-policy]` covering the file that wrote it requires one.
///
/// # Errors
/// A configuration error naming the key as written, the level, the default and where it comes
/// from, the policy, and the form that adds the decision.
fn decided(
    workspace: &Workspace,
    written: &Written<'_>,
    level: &LevelSetting,
    default: &Floor,
) -> Result<()> {
    if level.decision.is_some() || strictness(level.value) >= strictness(default.level) {
        return Ok(());
    }
    let Some(policy) = workspace.decision_policy(&level.origin.file) else {
        return Ok(());
    };
    let value = level.value;
    let (key, advice) = match written {
        Written::Rule(id) => (
            format!("\"{id}\" (level \"{value}\")"),
            format!(
                "write it as \"{id}\" = {{ level = \"{value}\", decision = \"<record>\" }}, or add decision = \"<record>\" to its table"
            ),
        ),
        Written::Family(plugin) => (
            format!("\"{plugin}/*\" (level \"{value}\")"),
            format!(
                "write it as \"{plugin}/*\" = {{ level = \"{value}\", decision = \"<record>\" }}"
            ),
        ),
        Written::Aspect(id, aspect) => (
            format!("\"{id}\" (levels.{aspect} \"{value}\")"),
            format!("add decision = \"<record>\" to the \"{id}\" table"),
        ),
    };
    Err(Error::config(format!(
        "{}: {key} sets {} below its default {} ({}), and {policy} [decision-policy] requires a decision for that; {advice}",
        level.origin, default.subject, default.level, default.source
    )))
}

/// The rules of the presets these settings extend from `plugin`, later presets over earlier.
fn presets(
    info: &PluginInfo,
    name: &PluginName,
    settings: &Settings,
) -> Result<BTreeMap<String, PresetRule>> {
    let mut rules = BTreeMap::new();
    for item in settings
        .extends
        .iter()
        .filter(|item| item.value.plugin() == name.as_str())
    {
        let Some(preset) = info
            .presets
            .iter()
            .find(|preset| preset.name == item.value.name())
        else {
            let mut known: Vec<String> = info
                .presets
                .iter()
                .map(|preset| format!("{name}/{}", preset.name))
                .collect();
            known.sort();
            let known = match known.as_slice() {
                [] => "it declares none".to_owned(),
                [one] => format!("its preset is {one}"),
                [rest @ .., last] => format!("its presets are {} and {last}", rest.join(", ")),
            };
            return Err(Error::config(format!(
                "{}: plugin {name} has no preset {}; {known}",
                item.origin,
                item.value.name()
            )));
        };
        let broken = |problem: String| {
            Error::environment(format!(
                "plugin {name}: preset {} {problem}; the plugin is broken, report it to its authors",
                preset.name
            ))
        };
        let table: BTreeMap<String, Value> = serde_json::from_str(&preset.rules)
            .map_err(|error| broken(format!("is not a JSON object of rules: {error}")))?;
        for (rule, value) in table {
            let level = match value.get("level") {
                None => None,
                Some(Value::String(level)) => Some(
                    Setting::parse(level)
                        .map_err(|error| broken(format!("sets rule {rule}: {error}")))?,
                ),
                Some(other) => {
                    return Err(broken(format!(
                        "sets rule {rule} to the level {other}, which is not a string"
                    )));
                }
            };
            let mut levels = BTreeMap::new();
            match value.get("levels") {
                None => {}
                Some(Value::Object(table)) => {
                    let declared = info
                        .rules
                        .iter()
                        .find(|info| info.name == rule)
                        .map(|info| info.aspects.as_slice())
                        .unwrap_or_default();
                    for (aspect, level) in table {
                        if !declared.contains(aspect) {
                            return Err(broken(format!(
                                "sets aspect {aspect} of rule {rule}, which the rule does not declare"
                            )));
                        }
                        let Value::String(level) = level else {
                            return Err(broken(format!(
                                "sets aspect {aspect} of rule {rule} to the level {level}, which is not a string"
                            )));
                        };
                        let level = Setting::parse(level).map_err(|error| {
                            broken(format!("sets aspect {aspect} of rule {rule}: {error}"))
                        })?;
                        levels.insert(aspect.clone(), level);
                    }
                }
                Some(other) => {
                    return Err(broken(format!(
                        "sets the levels of rule {rule} to {other}, which is not a table of aspects"
                    )));
                }
            }
            rules.insert(
                rule,
                PresetRule {
                    preset: format!("{name}/{}", preset.name),
                    level,
                    levels,
                    options: value.get("options").cloned(),
                    extended: item.clone(),
                },
            );
        }
    }
    Ok(rules)
}

/// The `check` call of `name` on `project` (the repository when `None`), for `rules`, with the
/// scope's own `gate.toml` and the written decisions it carries: every one of the workspace in
/// the repository call, none in a project's.
fn check_request(
    workspace: &Workspace,
    project: Option<&str>,
    settings: &Settings,
    name: &PluginName,
    rules: &[Enabled],
) -> gate_sdk::CheckRequest {
    let root = project
        .and_then(|name| workspace.projects().get(name))
        .map(|project| project.root.as_str());
    let own = own_config(workspace, project);
    gate_sdk::CheckRequest {
        project: root.unwrap_or_default().to_owned(),
        norms: norms(settings),
        rule_decisions: if project.is_none() {
            written_decisions(workspace)
        } else {
            Vec::new()
        },
        config_file: own.map_or_else(String::new, |config| config.path().to_owned()),
        rules: rules.iter().map(|rule| rule.run.clone()).collect(),
        plugin_options: settings
            .plugin_options(name)
            .map(Value::to_string)
            .unwrap_or_default(),
        languages: languages(settings),
    }
}

/// Every norm the configuration of this scope maps, without repeats: of every configured rule,
/// of every plugin and the core's, whatever its level, as `check-request.norms` promises.
fn norms(settings: &Settings) -> Vec<String> {
    let mut norms = BTreeSet::new();
    for entry in settings.rules.values() {
        norms.extend(entry.norm.iter().map(|norm| norm.value.clone()));
        norms.extend(entry.norms.values().map(|norm| norm.value.clone()));
    }
    norms.into_iter().collect()
}

/// The scope's own `gate.toml`, as `check-request.config-file` promises: a project's own file
/// (the root file for the root project), and the root file for the repository call when the root
/// is not a project. `None` for a project without a file of its own, and for the repository call
/// under a root project, whose root file is that project's. A project's call never carries the
/// root file, which a path relative to the project's root could not name.
fn own_config<'w>(workspace: &'w Workspace, project: Option<&str>) -> Option<&'w Config> {
    match project {
        Some(name) => workspace.project_config(name),
        None if workspace.root_is_project() => None,
        None => Some(workspace.root_config()),
    }
}

/// Every decision the workspace's configuration writes ([`Workspace::written_decisions`]), as
/// `check-request.rule-decisions` promises the repository call. Their paths are repository paths;
/// the repository call's grant leaves them so.
fn written_decisions(workspace: &Workspace) -> Vec<gate_sdk::RuleDecision> {
    workspace
        .written_decisions()
        .into_iter()
        .map(|written| gate_sdk::RuleDecision {
            key: written.key,
            decision: written.decision,
            at: gate_sdk::FileLocation {
                path: written.path,
                span: Some(gate_sdk::Span::line(written.line)),
            },
        })
        .collect()
}

/// The `[languages.<id>]` settings as one JSON object by id; empty when there are none.
fn languages(settings: &Settings) -> String {
    if settings.languages.is_empty() {
        return String::new();
    }
    let languages: serde_json::Map<String, Value> = settings
        .languages
        .iter()
        .map(|(id, language)| (id.clone(), language.value.clone()))
        .collect();
    Value::Object(languages).to_string()
}

/// JSON Schema validation of rule options.
///
/// Each way the options break the schema is one line: the option path (left out for the options
/// table itself), then what is wrong in the words of `gate.toml`, naming the forms the schema
/// allows and what was given. The combining keywords (`oneOf`, `anyOf`, `not`, `if`), `const`,
/// `enum`, `type`, `required`, `additionalProperties`, a `false` schema and `contains` are written
/// here; the other keywords keep the validator's own words, which already say what is wrong. Two
/// errors that say the same are one line.
#[derive(Clone, Copy, Debug, Default)]
pub struct JsonSchemaValidator;

impl SchemaValidator for JsonSchemaValidator {
    fn validate(&self, schema: &Value, value: &Value) -> Vec<String> {
        match jsonschema::validator_for(schema) {
            Err(error) => vec![format!(
                "the plugin declares an options schema that is not valid JSON Schema ({error}); report it to its authors"
            )],
            Ok(validator) => {
                let mut lines: Vec<String> = Vec::new();
                for error in validator.iter_errors(value) {
                    for line in explain(schema, value, &error, 0) {
                        if !lines.contains(&line) {
                            lines.push(line);
                        }
                    }
                }
                lines
            }
        }
    }
}

/// How many schema nodes the naming of one error may visit; past it, the generic message.
const VISITS: usize = 256;

/// What is left of [`VISITS`] for one error: every schema node a form is read from and every
/// `$ref` followed spends one, so a deep or recursive union costs at most this much.
struct Budget(usize);

impl Budget {
    /// One more visit; `None` when the budget is spent.
    fn spend(&mut self) -> Option<()> {
        self.0 = self.0.checked_sub(1)?;
        Some(())
    }
}

/// The lines that say what `error` finds wrong. A `oneOf` or `anyOf` whose value has the shape of
/// one or more of its branches is the nearest such branch's own errors, at their own paths: the
/// value is meant as that form, and what is wrong is inside it.
fn explain(
    schema: &Value,
    value: &Value,
    error: &ValidationError<'_>,
    depth: usize,
) -> Vec<String> {
    let path = error.instance_path().as_str();
    if depth < 16
        && let ValidationErrorKind::OneOfNotValid { context }
        | ValidationErrorKind::AnyOf { context } = error.kind()
        && let Some(branch) = nearest(context, path)
    {
        return branch
            .iter()
            .flat_map(|inner| explain(schema, value, inner, depth + 1))
            .collect();
    }
    let mut budget = Budget(VISITS);
    let mut text = message(schema, value, error, &mut budget);
    if let Some(condition) = condition(schema, value, error, &mut budget) {
        text.push_str(&condition);
    }
    vec![if path.is_empty() {
        text
    } else {
        format!("{path}: {text}")
    }]
}

/// Of the branches (each its errors) that have the shape of the value at `path`, the one with the
/// fewest errors, the first on a tie; `None` when none has it.
fn nearest<'e>(
    branches: &'e [Vec<ValidationError<'static>>],
    path: &str,
) -> Option<&'e [ValidationError<'static>]> {
    let mut nearest: Option<&[ValidationError<'static>]> = None;
    for branch in branches {
        if !branch.is_empty()
            && has_shape(branch, path)
            && nearest.is_none_or(|best| branch.len() < best.len())
        {
            nearest = Some(branch);
        }
    }
    nearest
}

/// Whether a branch whose errors are `errors` fits the value at `path` in shape: none of them is a
/// `type`, `const`, `enum`, `not`, `false` or `required` error at the value itself, or a `const`
/// error at one of its keys (a tag).
fn has_shape(errors: &[ValidationError<'_>], path: &str) -> bool {
    !errors.iter().any(|error| {
        let at = error.instance_path().as_str();
        match error.kind() {
            ValidationErrorKind::Type { .. }
            | ValidationErrorKind::Enum { .. }
            | ValidationErrorKind::Not { .. }
            | ValidationErrorKind::FalseSchema
            | ValidationErrorKind::Required { .. } => at == path,
            ValidationErrorKind::Constant { .. } => {
                at == path
                    || at
                        .rsplit_once('/')
                        .is_some_and(|(parent, _)| parent == path)
            }
            _ => false,
        }
    })
}

/// What `error` finds wrong in `value` (all the options), without its path.
fn message(
    schema: &Value,
    value: &Value,
    error: &ValidationError<'_>,
    budget: &mut Budget,
) -> String {
    let given = shown(error.instance());
    let keyword = error.schema_path().as_str();
    let steps = steps(schema, keyword);
    let last = steps.last();
    let node = last.map(|step| step.node);
    match error.kind() {
        ValidationErrorKind::OneOfNotValid { .. }
        | ValidationErrorKind::AnyOf { .. }
        | ValidationErrorKind::OneOfMultipleValid { .. } => combined(schema, error, &given, budget),
        ValidationErrorKind::Not { schema: negated } => negation(schema, negated, &given, budget),
        ValidationErrorKind::Constant { expected_value } => {
            format!("{given} is not {expected_value}, the only value allowed here")
        }
        ValidationErrorKind::Enum { options } => {
            let forms: Vec<Form> = options
                .as_array()
                .into_iter()
                .flatten()
                .filter(|value| !value.is_null())
                .map(|value| Form::Constant(value.clone()))
                .collect();
            if forms.is_empty() {
                format!("{given} is not null, the only value allowed here")
            } else {
                not_any(&given, &forms)
            }
        }
        ValidationErrorKind::Type { .. } => {
            let forms = node
                .and_then(|node| node.get("type"))
                .and_then(type_forms)
                .unwrap_or_default();
            if forms.is_empty() {
                format!("{given} is not of a type this option allows")
            } else {
                not_any(&given, &forms)
            }
        }
        ValidationErrorKind::Required { property } => {
            format!("{} is required; set it", key_name(property))
        }
        ValidationErrorKind::AdditionalProperties { unexpected } => unknown_keys(node, unexpected),
        // `additionalProperties: false` beside no `properties` or `patternProperties` is reported
        // as a `false` schema at the table, with the value of its first key: the keys are the
        // table's.
        ValidationErrorKind::FalseSchema
            if last.is_some_and(|step| {
                step.keyword == "additionalProperties" && step.argument.is_none()
            }) =>
        {
            let keys: Vec<String> = value
                .pointer(error.instance_path().as_str())
                .and_then(Value::as_object)
                .map(|table| table.keys().cloned().collect())
                .unwrap_or_default();
            unknown_keys(node, &keys)
        }
        ValidationErrorKind::FalseSchema => format!("{given} is not allowed here"),
        ValidationErrorKind::Contains => match schema
            .pointer(keyword)
            .and_then(|item| forms(schema, item, budget))
        {
            Some(forms) if !forms.is_empty() => {
                format!("{given} holds no item that is {}", names(&forms))
            }
            _ => format!("{given} holds no item of the form this option needs"),
        },
        _ => error.to_string(),
    }
}

/// What a `oneOf` or `anyOf` `error` finds wrong: the keys to set when each branch only requires
/// one, else the forms the branches allow that the value does not have.
fn combined(
    schema: &Value,
    error: &ValidationError<'_>,
    given: &str,
    budget: &mut Budget,
) -> String {
    let instance = error.instance();
    let branches = schema
        .pointer(error.schema_path().as_str())
        .and_then(Value::as_array);
    let keys = branches
        .and_then(|branches| key_choice(schema, branches, budget))
        .map(|mut keys| {
            let mut seen = BTreeSet::new();
            keys.retain(|key| seen.insert(key.clone()));
            keys
        });
    if let ValidationErrorKind::OneOfMultipleValid { .. } = error.kind() {
        // Branches that only require keys all pass for a value that is not a table.
        if let Some(keys) = keys {
            let set: Vec<String> = keys
                .iter()
                .filter(|key| instance.get(key.as_str()).is_some())
                .cloned()
                .collect();
            if set.len() >= 2 {
                return format!(
                    "sets {}; set exactly one of {}",
                    and_list(&set),
                    or_list(&keys)
                );
            }
            if !instance.is_object() {
                return format!("{given} is not a table");
            }
        } else if let Some(forms) =
            branches.and_then(|branches| branch_forms(schema, branches, budget))
        {
            return format!(
                "{given} fits more than one of the forms {}; change it so it fits exactly one",
                names(&forms)
            );
        }
        return format!(
            "{given} fits more than one of the forms this option allows; it must fit exactly one"
        );
    }
    if let Some(keys) = keys {
        let how = if matches!(error.kind(), ValidationErrorKind::OneOfNotValid { .. }) {
            "exactly one"
        } else {
            "at least one"
        };
        return format!("sets none of {}; set {how} of them", or_list(&keys));
    }
    let lacking: Vec<Form> = branches
        .and_then(|branches| branch_forms(schema, branches, budget))
        .unwrap_or_default()
        .into_iter()
        .filter(|form| !form.held_by(instance))
        .collect();
    not_any(given, &lacking)
}

/// What a `not` of `negated` finds wrong.
fn negation(schema: &Value, negated: &Value, given: &str, budget: &mut Budget) -> String {
    if let Some(keys) = only_required(schema, negated, budget) {
        return match keys.as_slice() {
            [key] => format!("sets {key}, which is not allowed here; remove it"),
            _ => format!(
                "sets {} together, which is not allowed here; remove one of them",
                and_list(&keys)
            ),
        };
    }
    match forms(schema, negated, budget) {
        Some(forms) if !forms.is_empty() => format!("{given} must not be {}", names(&forms)),
        _ => format!("{given} is not allowed here"),
    }
}

/// The keys `unexpected` that the table schema `node` does not take, and the keys it does: its
/// `properties`, and its `patternProperties` as `keys matching <pattern>`. The validator leaves a
/// key a pattern matches out of `unexpected`.
fn unknown_keys(node: Option<&Value>, unexpected: &[String]) -> String {
    let noun = if unexpected.len() == 1 { "key" } else { "keys" };
    let named = |keyword: &str| -> Vec<String> {
        node.and_then(|node| node.get(keyword))
            .and_then(Value::as_object)
            .map(|table| table.keys().cloned().collect())
            .unwrap_or_default()
    };
    let mut known = named("properties");
    let patterns = named("patternProperties");
    if !patterns.is_empty() {
        known.push(format!("keys matching {}", or_list(&patterns)));
    }
    if known.is_empty() {
        format!(
            "unknown {noun} {}; this table takes no keys",
            and_list(unexpected)
        )
    } else {
        format!(
            "unknown {noun} {}; the keys are {}",
            and_list(unexpected),
            and_list(&known)
        )
    }
}

/// The forms, written `a, b or c`.
fn names(forms: &[Form]) -> String {
    or_list(&forms.iter().map(Form::to_string).collect::<Vec<_>>())
}

/// `{given} is not one of …` when every form is a constant, else `{given} is not a, b or c`; the
/// generic message when there is no form.
fn not_any(given: &str, forms: &[Form]) -> String {
    match forms {
        [] => format!("{given} fits none of the forms this option allows"),
        [_, _, ..] if forms.iter().all(|form| matches!(form, Form::Constant(_))) => {
            format!("{given} is not one of {}", names(forms))
        }
        _ => format!("{given} is not {}", names(forms)),
    }
}

/// One keyword on the way from the schema's root to an error's keyword, read by position: the
/// schema object it is in, its name, and for a keyword that takes one, the property name or index
/// after it.
struct Step<'s> {
    node: &'s Value,
    keyword: String,
    argument: Option<String>,
}

/// The keywords on the way to `pointer` (an error's canonical schema location) from the root of
/// `schema`. A segment is a keyword only where the walk is at a schema object, so a property
/// named `then` or `additionalProperties` is the argument of `properties`, never a keyword.
fn steps<'s>(schema: &'s Value, pointer: &str) -> Vec<Step<'s>> {
    let mut segments = pointer
        .split('/')
        .skip(1)
        .map(|segment| segment.replace("~1", "/").replace("~0", "~"));
    let mut node = schema;
    let mut steps = Vec::new();
    while let Some(keyword) = segments.next() {
        if !node.is_object() {
            break;
        }
        let value = node.get(&keyword);
        let takes_argument = matches!(
            keyword.as_str(),
            "properties"
                | "patternProperties"
                | "dependentSchemas"
                | "$defs"
                | "definitions"
                | "allOf"
                | "anyOf"
                | "oneOf"
                | "prefixItems"
        ) || (keyword == "items" && value.is_some_and(Value::is_array));
        let is_schema = matches!(
            keyword.as_str(),
            "not"
                | "if"
                | "then"
                | "else"
                | "items"
                | "contains"
                | "additionalProperties"
                | "additionalItems"
                | "unevaluatedProperties"
                | "unevaluatedItems"
                | "propertyNames"
        );
        let argument = if takes_argument {
            segments.next()
        } else {
            None
        };
        let next = match (&argument, value) {
            (Some(argument), Some(Value::Object(table))) => table.get(argument),
            (Some(argument), Some(Value::Array(items))) => argument
                .parse::<usize>()
                .ok()
                .and_then(|index| items.get(index)),
            (None, next) if is_schema => next,
            _ => None,
        };
        steps.push(Step {
            node,
            keyword,
            argument,
        });
        match next {
            Some(next) => node = next,
            None => break,
        }
    }
    steps
}

/// For an error inside the `then` or `else` of an `if`, `, because <where> is <form>` (`is not`
/// for `else`), when the `if` can be named and the value it tests has (or lacks) that form; `None`
/// otherwise. An `if` that tests the `const` of a key names a table form only when the key is
/// required, in the `if` or beside it: otherwise the `if` also holds when the key is absent. An
/// error the canonical location reaches through a `$ref` out of the `then` does not show the `then`,
/// and gets no clause.
fn condition(
    schema: &Value,
    value: &Value,
    error: &ValidationError<'_>,
    budget: &mut Budget,
) -> Option<String> {
    let steps = steps(schema, error.schema_path().as_str());
    let at = steps.iter().rposition(|step| {
        step.argument.is_none() && matches!(step.keyword.as_str(), "then" | "else")
    })?;
    let owner = steps[at].node;
    let negated = steps[at].keyword == "else";
    let test = owner.get("if")?;
    // The value the `if` tests: the error's path less the keys the schema stepped into after it.
    let descended = steps[at + 1..]
        .iter()
        .filter(|step| {
            matches!(
                step.keyword.as_str(),
                "properties"
                    | "patternProperties"
                    | "prefixItems"
                    | "items"
                    | "additionalProperties"
                    | "additionalItems"
                    | "unevaluatedProperties"
                    | "unevaluatedItems"
            )
        })
        .count();
    let mut tested = error.instance_path().as_str();
    for _ in 0..descended {
        tested = tested.rsplit_once('/').map_or("", |(parent, _)| parent);
    }
    let instance = value.pointer(tested)?;
    if let Some(keys) = only_required(schema, test, budget) {
        let table = instance.as_object()?;
        let all = keys.iter().all(|key| table.contains_key(key));
        if all == negated {
            return None;
        }
        let place = if tested.is_empty() {
            String::new()
        } else {
            format!(" at {tested}")
        };
        return Some(if negated {
            format!(", because {} is not set{place}", or_list(&keys))
        } else {
            format!(", because {} is set{place}", and_list(&keys))
        });
    }
    let test = resolved(schema, test, budget)?;
    let forms = forms(schema, test, budget).filter(|forms| !forms.is_empty())?;
    if forms.iter().any(|form| matches!(form, Form::Table { .. })) {
        // A table `if` is named only when it is one tag test: the `const` of keys, each required
        // in the `if` or beside it, and nothing else; then a table passes it exactly when it has
        // those values, and fails it exactly when it lacks one.
        if forms.len() != 1 || !tag_test(test) || !tags_required(test, owner) {
            return None;
        }
        if !negated && !instance.is_object() {
            return None;
        }
    } else if forms.iter().any(|form| form.held_by(instance)) == negated {
        return None;
    }
    let place = if tested.is_empty() {
        "the options table"
    } else {
        tested
    };
    let is = if negated { "is not" } else { "is" };
    Some(format!(", because {place} {is} {}", names(&forms)))
}

/// Whether the `if` schema `test` only tests the `const` of keys: `properties` of constants,
/// `required`, a `type` of `object`, and words.
fn tag_test(test: &Value) -> bool {
    let words = |key: &str| matches!(key, "description" | "title" | "$comment");
    let Some(object) = test.as_object() else {
        return false;
    };
    object.iter().all(|(key, value)| match key.as_str() {
        "properties" => value.as_object().is_some_and(|properties| {
            properties.values().all(|property| {
                property.get("const").is_some()
                    && property.as_object().is_some_and(|property| {
                        property.keys().all(|key| key == "const" || words(key))
                    })
            })
        }),
        "required" => value.is_array(),
        "type" => value.as_str() == Some("object"),
        other => words(other),
    })
}

/// Whether every key whose `const` the `if` schema `test` tests is required, in `test` or in
/// `owner`, the schema that holds the `if`: otherwise the `if` also holds when the key is absent.
fn tags_required(test: &Value, owner: &Value) -> bool {
    let required = |node: &Value, key: &str| {
        node.get("required")
            .and_then(Value::as_array)
            .is_some_and(|keys| keys.iter().any(|required| required.as_str() == Some(key)))
    };
    test.get("properties")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(_, property)| property.get("const").is_some())
        .all(|(key, _)| required(test, key) || required(owner, key))
}

/// The keys of a `oneOf` or `anyOf` whose every branch only requires one key, such as
/// `[{ "required": ["template"] }, { "required": ["pattern"] }]`; `None` otherwise.
fn key_choice(schema: &Value, branches: &[Value], budget: &mut Budget) -> Option<Vec<String>> {
    branches
        .iter()
        .map(
            |branch| match only_required(schema, branch, budget)?.as_slice() {
                [key] => Some(key.clone()),
                _ => None,
            },
        )
        .collect()
}

/// The keys `node` requires when requiring them is all it does (a `description` or `title` aside),
/// through a local `$ref`; `None` otherwise.
fn only_required(schema: &Value, node: &Value, budget: &mut Budget) -> Option<Vec<String>> {
    let object = resolved(schema, node, budget)?.as_object()?;
    if !object.keys().all(|key| {
        matches!(
            key.as_str(),
            "required" | "description" | "title" | "$comment"
        )
    }) {
        return None;
    }
    let keys: Vec<String> = object
        .get("required")?
        .as_array()?
        .iter()
        .map(|key| key.as_str().map(str::to_owned))
        .collect::<Option<_>>()?;
    (!keys.is_empty()).then_some(keys)
}

/// `node` with its local `$ref`s followed, each spending one visit.
fn resolved<'s>(schema: &'s Value, mut node: &'s Value, budget: &mut Budget) -> Option<&'s Value> {
    while let Some(reference) = node.get("$ref").and_then(Value::as_str) {
        budget.spend()?;
        node = schema.pointer(reference.strip_prefix('#')?)?;
    }
    Some(node)
}

/// A form a schema allows, as `gate.toml` writes it.
#[derive(Clone, Debug, PartialEq)]
enum Form {
    /// One value: a `const`, or a value of an `enum`.
    Constant(Value),
    /// A type other than a table: `a string`, `an integer`.
    Type(&'static str),
    /// A table, with the `const` of its tagged keys and the other keys it requires.
    Table {
        tags: Vec<(String, Value)>,
        keys: Vec<String>,
    },
}

impl Form {
    /// Whether `value` has this form.
    fn held_by(&self, value: &Value) -> bool {
        match self {
            Self::Constant(constant) => constant == value,
            Self::Type(name) => match *name {
                "a string" => value.is_string(),
                "an integer" => {
                    value.is_i64()
                        || value.is_u64()
                        || value.as_f64().is_some_and(|number| number.fract() == 0.0)
                }
                "a number" => value.is_number(),
                "true or false" => value.is_boolean(),
                "an array" => value.is_array(),
                _ => false,
            },
            Self::Table { tags, keys } => value.as_object().is_some_and(|table| {
                tags.iter()
                    .all(|(key, constant)| table.get(key) == Some(constant))
                    && keys.iter().all(|key| table.contains_key(key))
            }),
        }
    }
}

impl std::fmt::Display for Form {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Constant(value) => write!(formatter, "{value}"),
            Self::Type(name) => formatter.write_str(name),
            Self::Table { tags, keys } => {
                let parts: Vec<String> = tags
                    .iter()
                    .map(|(key, value)| format!("{key} = {value}"))
                    .chain(keys.iter().cloned())
                    .collect();
                if parts.is_empty() {
                    formatter.write_str("a table")
                } else {
                    write!(formatter, "a table with {}", and_list(&parts))
                }
            }
        }
    }
}

/// The forms of the branches of a `oneOf` or `anyOf`, in order, each once; `None` when a branch
/// cannot be named, or none allows anything `gate.toml` can write.
fn branch_forms(schema: &Value, branches: &[Value], budget: &mut Budget) -> Option<Vec<Form>> {
    let mut all: Vec<Form> = Vec::new();
    for branch in branches {
        for form in forms(schema, branch, budget)? {
            if !all.contains(&form) {
                all.push(form);
            }
        }
    }
    (!all.is_empty()).then_some(all)
}

/// The forms `node` allows, `null` left out (`gate.toml` cannot write it); `None` when it cannot be
/// named, or naming it would spend more than the budget.
fn forms(schema: &Value, node: &Value, budget: &mut Budget) -> Option<Vec<Form>> {
    budget.spend()?;
    let node = resolved(schema, node, budget)?;
    if let Some(value) = node.get("const") {
        return Some(
            (!value.is_null())
                .then(|| Form::Constant(value.clone()))
                .into_iter()
                .collect(),
        );
    }
    if let Some(Value::Array(values)) = node.get("enum") {
        return Some(
            values
                .iter()
                .filter(|value| !value.is_null())
                .map(|value| Form::Constant(value.clone()))
                .collect(),
        );
    }
    let Some(types) = node.get("type") else {
        for keyword in ["oneOf", "anyOf"] {
            if let Some(Value::Array(branches)) = node.get(keyword) {
                let mut all = Vec::new();
                for branch in branches {
                    all.extend(forms(schema, branch, budget)?);
                }
                return Some(all);
            }
        }
        if node.get("required").is_some() || node.get("properties").is_some() {
            return Some(vec![table(node)]);
        }
        return None;
    };
    let mut all = Vec::new();
    for name in type_names(types)? {
        match name {
            "null" => {}
            "object" => all.push(table(node)),
            other => all.push(Form::Type(type_name(other)?)),
        }
    }
    Some(all)
}

/// The names in a `type` keyword's value; `None` when it is not a string or strings.
fn type_names(types: &Value) -> Option<Vec<&str>> {
    match types {
        Value::String(name) => Some(vec![name.as_str()]),
        Value::Array(names) => names.iter().map(Value::as_str).collect(),
        _ => None,
    }
}

/// The forms of a `type` keyword's value, `null` left out; `None` when it names an unknown type.
fn type_forms(types: &Value) -> Option<Vec<Form>> {
    type_names(types)?
        .into_iter()
        .filter(|name| *name != "null")
        .map(|name| match name {
            "object" => Some(Form::Table {
                tags: Vec::new(),
                keys: Vec::new(),
            }),
            other => type_name(other).map(Form::Type),
        })
        .collect()
}

/// A JSON Schema type other than `object` and `null`, as `gate.toml` speaks of it.
fn type_name(name: &str) -> Option<&'static str> {
    Some(match name {
        "string" => "a string",
        "integer" => "an integer",
        "number" => "a number",
        "boolean" => "true or false",
        "array" => "an array",
        _ => return None,
    })
}

/// A table schema as a form: the `const` of its properties and the other keys it requires.
fn table(node: &Value) -> Form {
    let tags: Vec<(String, Value)> = node
        .get("properties")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(key, property)| Some((key.clone(), property.get("const")?.clone())))
        .collect();
    let keys = node
        .get("required")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|key| !tags.iter().any(|(tag, _)| tag == key))
        .map(str::to_owned)
        .collect();
    Form::Table { tags, keys }
}

/// A value as the message shows it: its JSON, or for a table or an array longer than 60
/// characters, `a table of a, b and c` or `an array of 4 items`.
fn shown(value: &Value) -> String {
    let json = value.to_string();
    if json.len() <= 60 {
        return json;
    }
    match value {
        Value::Object(table) => {
            let keys: Vec<String> = table.keys().cloned().collect();
            format!("a table of {}", and_list(&keys))
        }
        Value::Array(items) => format!("an array of {} items", items.len()),
        _ => json,
    }
}

/// A key as `gate.toml` writes it: a string without its quotes.
fn key_name(key: &Value) -> String {
    key.as_str().map_or_else(|| key.to_string(), str::to_owned)
}

/// `a`, `a or b`, `a, b or c`.
fn or_list(items: &[String]) -> String {
    joined(items, "or")
}

/// `a`, `a and b`, `a, b and c`.
fn and_list(items: &[String]) -> String {
    joined(items, "and")
}

fn joined(items: &[String], last: &str) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., final_item] => format!("{} {last} {final_item}", rest.join(", ")),
    }
}

/// The snapshot as the plugin runtime reads it.
struct SnapshotTree {
    snapshot: Arc<Snapshot>,
    paths: Vec<String>,
    changed: Option<Vec<String>>,
}

impl SnapshotTree {
    /// The tree over `snapshot`, with its tracked `paths` in byte order, each once, as
    /// [`Tree::paths`] promises.
    fn new(snapshot: Arc<Snapshot>, paths: Vec<String>, changed: Option<Vec<String>>) -> Self {
        debug_assert!(
            paths.windows(2).all(|pair| pair[0] < pair[1]),
            "the tracked paths are sorted by byte order, each once"
        );
        Self {
            snapshot,
            paths,
            changed,
        }
    }
}

impl Tree for SnapshotTree {
    fn paths(&self) -> &[String] {
        &self.paths
    }

    fn read(&self, path: &str) -> std::result::Result<Option<Blob>, HostError> {
        let Some(bytes) = self.snapshot.read(path).map_err(host)? else {
            return Ok(None);
        };
        let id = self
            .snapshot
            .blob_id(path)
            .map(|id| id.as_str().to_owned())
            .unwrap_or_default();
        Ok(Some(Blob {
            id,
            bytes: bytes.to_vec(),
        }))
    }

    fn size(&self, path: &str) -> std::result::Result<Option<Size>, HostError> {
        let Some(bytes) = self.snapshot.size(path).map_err(host)? else {
            return Ok(None);
        };
        let id = self
            .snapshot
            .blob_id(path)
            .map(|id| id.as_str().to_owned())
            .unwrap_or_default();
        Ok(Some(Size { id, bytes }))
    }

    fn changed(&self) -> Option<&[String]> {
        self.changed.as_deref()
    }
}

/// A finding's location in a report: a repository path, or a commit's full id.
fn location(location: gate_sdk::Location) -> Location {
    match location {
        gate_sdk::Location::Commit(commit) => Location::Commit { commit },
        gate_sdk::Location::File(file) => Location::File {
            path: file.path,
            span: file.span.map(|span| Span {
                line: span.line,
                column: span.column,
                end_line: span.end_line,
                end_column: span.end_column,
            }),
        },
    }
}

/// The repository's history as the plugin runtime reads it.
/// What a run's git interface answers about the run itself, beyond its snapshot: the range of
/// `--rev` or `--push`, the message of `--commit-message` and whether a hook started it.
#[derive(Clone, Debug, Default)]
pub(crate) struct RunGit {
    /// The run's range under `--rev` or `--push`.
    pub(crate) range: Option<CommitRange>,
    /// The commit message under review.
    pub(crate) message: Option<String>,
    /// A git hook started the run.
    pub(crate) hook: bool,
}

struct GitHistory {
    git: Git,
    /// The commit of the run's snapshot: the `--rev` commit, or `HEAD`.
    head: Option<String>,
    /// The run's range under `--rev` or `--push`.
    range: Option<CommitRange>,
    /// The commit message under review (`--commit-message`).
    message: Option<String>,
    /// A git hook started the run (`--hook`).
    hook: bool,
    /// The run's `--plugin` builds, used again for the generators at another commit.
    overrides: Arc<Overrides>,
    /// The run's plugins, which also answer `sync-state` under the run's configuration.
    run_loaded: Arc<Loaded>,
    /// The run's `--rule` filter: the run's configuration is checked with it again when it
    /// answers `sync-state`, as when the run started.
    filter: RuleFilter,
    /// Each `--plugin` build's name and sha256, as every `sync-state` key holds them; hashed once.
    builds: OnceLock<String>,
    /// The run's workspace: its configuration answers `sync-state` at a commit whose own
    /// configuration this core does not read.
    run_workspace: Workspace,
    /// What `sync-state` needs of the run's configuration, computed once on first use.
    run: OnceLock<std::result::Result<RunContext, Error>>,
    /// [`configuration_hash`] of the run, computed once on first use: a stored answer needs it, and
    /// loads no plugin for it.
    configuration: OnceLock<std::result::Result<Sha256Sum, Error>>,
    /// The plugins loaded for commits' own configurations, by what they were loaded from.
    commit_plugins: Mutex<BTreeMap<Sha256Sum, CommitPlugins>>,
    /// Every load for a commit's own configuration, also one that another call made at the same time
    /// for the same pins: what each compiled counts.
    loaded_at_commits: Mutex<Vec<Arc<Loaded>>>,
    /// The `sync-state` answers of this run, by commit id, each computed once.
    states: Mutex<BTreeMap<String, Arc<StateSlot>>>,
    /// How many `sync-state` answers this run computed, and how many it read from the cache.
    counted: SyncStateCount,
    /// The stored answers to questions about full commit ids, read on first use; `None` inside
    /// when the cache is not available.
    answers: OnceLock<Option<Mutex<Answers>>>,
    /// What the answers depend on beyond the commits: git's version, and whether the clone is
    /// shallow.
    facts: OnceLock<std::result::Result<Facts, HostError>>,
    /// The one `git cat-file --batch` reader that answers `tree`, `changed-paths`, `read-at` and
    /// `is-ancestor`, started on first use.
    objects: Mutex<Option<Objects>>,
    /// The one `git merge-tree --stdin` that answers `merge-tree`, started on first use when git
    /// is new enough.
    merges: Mutex<Batch<Merges>>,
    /// The run's cache writes that failed.
    writes: CacheWrites,
    /// What the snapshots of the commits `sync-state` reads share: listings, blob contents, a
    /// reader.
    snapshots: Arc<crate::snapshot::Shared>,
    /// The content of each blob `read-at` read from git this run, by id, stored at its end.
    blobs: Mutex<BTreeMap<String, Vec<u8>>>,
    /// The generators `sync-state` ran, and those the result cache answered.
    generations: Arc<Generations>,
}

/// A long-lived git process of a run.
#[derive(Debug, Default)]
enum Batch<T> {
    /// Not asked yet.
    #[default]
    Unstarted,
    /// Running.
    Running(T),
    /// This git cannot run it: it is too old, or it failed where a git process per question
    /// answered.
    Unusable,
}

/// The `sync-state` answer of one commit in a run.
type StateSlot = OnceLock<std::result::Result<SyncState, HostError>>;

/// How many `sync-state` answers a run computed and how many it read from the cache.
#[derive(Debug, Default)]
struct SyncStateCount {
    computed: AtomicUsize,
    stored: AtomicUsize,
    /// Questions about full commit ids asked of git, and answered by stored answers.
    asked: AtomicUsize,
    answered: AtomicUsize,
}

impl SyncStateCount {
    fn read(&self) -> (SyncStates, GitAnswers) {
        (
            SyncStates {
                computed: self.computed.load(Ordering::Relaxed),
                stored: self.stored.load(Ordering::Relaxed),
            },
            GitAnswers {
                asked: self.asked.load(Ordering::Relaxed),
                stored: self.answered.load(Ordering::Relaxed),
            },
        )
    }
}

/// The run's configuration as `sync-state` uses it, computed once per run.
struct RunContext {
    /// The run's plugins, loaded and checked against its configuration.
    loaded: Option<Arc<Loaded>>,
    /// The paths each generator writes under the run's configuration, by project and generator,
    /// computed on first use.
    outputs: OnceLock<RunOutputs>,
    /// The hash of [`GitHistory::configuration_hash`] and of `outputs`, computed on first use.
    outputs_hash: OnceLock<Sha256Sum>,
}

/// The paths each generator writes under the run's configuration, on the run's tree.
struct RunOutputs {
    by_entry: BTreeMap<EntryKey, BTreeSet<String>>,
    /// Whether a generator failed with an environment error, so these outputs may differ next run.
    transient: bool,
}

/// The variable CI sets to the branch under test: a pull request's checkout is a detached `HEAD`,
/// which names no branch.
pub const BRANCH_VARIABLE: &str = "GATE_BRANCH";

/// The branch under test: `branch_variable` (the value of [`BRANCH_VARIABLE`]) when it is set and
/// not empty, else the branch `HEAD` is on.
fn current_branch(branch_variable: Option<String>, git: &Git) -> Result<Option<String>> {
    match branch_variable
        .map(|branch| branch.trim().to_owned())
        .filter(|branch| !branch.is_empty())
    {
        Some(branch) => Ok(Some(branch)),
        None => git.branch(),
    }
}

/// The plugins a commit's configuration declares, as this core loads them.
#[derive(Clone)]
struct CommitPlugins {
    loaded: Option<Arc<Loaded>>,
    /// The plugins whose component fetched and matched its pin but does not load under this core:
    /// it does not compile, link or declare itself validly, or breaks the interface.
    unloadable: BTreeSet<PluginName>,
}

/// A `[generate]` entry: its project (`None`: the repository) and `<plugin>/<generator>`.
type EntryKey = (Option<String>, String);

/// The fields of one `git log -z` record: id, parents, raw message, author date.
const LOG_FIELDS: usize = 4;

impl History for GitHistory {
    fn head(&self) -> std::result::Result<Option<String>, HostError> {
        Ok(self.head.clone())
    }

    fn branch(&self) -> std::result::Result<Option<String>, HostError> {
        current_branch(std::env::var(BRANCH_VARIABLE).ok(), &self.git).map_err(host)
    }

    fn range(&self) -> std::result::Result<Option<CommitRange>, HostError> {
        Ok(self.range.clone())
    }

    fn message(&self) -> std::result::Result<Option<String>, HostError> {
        Ok(self.message.clone())
    }

    fn hook(&self) -> std::result::Result<bool, HostError> {
        Ok(self.hook)
    }

    fn resolve(&self, rev: &str) -> std::result::Result<Option<String>, HostError> {
        self.git.resolve_commit(rev).map_err(host)
    }

    fn tree(&self, commit: &str) -> std::result::Result<String, HostError> {
        let answer = self.remembered("tree", &[commit], true, || {
            Ok(kept(Answer::Tree(Some(
                self.objects(|objects| objects.tree(commit))?
                    .ok_or_else(|| {
                        HostError::new(format!("{commit:?} names no commit, so it has no tree"))
                    })?,
            ))))
        })?;
        match answer {
            Answer::Tree(Some(tree)) => Ok(tree),
            _ => Err(HostError::new(format!(
                "{commit:?} names no commit, so it has no tree"
            ))),
        }
    }

    fn merge_tree(
        &self,
        first: &str,
        second: &str,
    ) -> std::result::Result<Option<String>, HostError> {
        // git's merge may differ between versions: the version is part of the question. A
        // shallow clone may lack the merge base: its answers are not kept for another clone.
        let facts = self.facts()?;
        let version = facts.version.clone();
        let lasting = !facts.shallow;
        let answer = self.remembered("merge-tree", &[first, second, &version], lasting, || {
            Ok(kept(Answer::Tree(self.merge(first, second)?)))
        })?;
        match answer {
            Answer::Tree(tree) => Ok(tree),
            _ => Err(HostError::new("a stored merge-tree answer is not a tree")),
        }
    }

    fn revisions(&self, range: &str) -> std::result::Result<Vec<String>, HostError> {
        let output = self
            .git
            .output(&["rev-parse", "--revs-only", "--end-of-options", range])
            .map_err(host)?;
        Ok(String::from_utf8_lossy(&output)
            .split_whitespace()
            .map(str::to_owned)
            .collect())
    }

    fn log(&self, range: &str) -> std::result::Result<Vec<Commit>, HostError> {
        // `-z` ends each record with NUL and the format separates fields with NUL, which a commit
        // message cannot hold: any other byte of a message is safe.
        let output = self
            .git
            .output(&[
                "log",
                "-z",
                "--format=%H%x00%P%x00%B%x00%aI",
                "--end-of-options",
                range,
                "--",
            ])
            .map_err(host)?;
        let text = String::from_utf8_lossy(&output);
        let mut fields: Vec<&str> = text.split('\0').collect();
        if fields.last() == Some(&"") {
            fields.pop();
        }
        let (records, rest) = fields.as_chunks::<LOG_FIELDS>();
        if !rest.is_empty() {
            return Err(HostError::new(format!(
                "git log {range} printed {} NUL-separated fields, not records of {LOG_FIELDS}; check the git version",
                fields.len()
            )));
        }
        Ok(records
            .iter()
            .map(|[id, parents, message, author_date]| Commit {
                id: (*id).to_owned(),
                parents: parents.split_whitespace().map(str::to_owned).collect(),
                message: (*message).to_owned(),
                author_date: (*author_date).to_owned(),
            })
            .collect())
    }

    fn changed_paths(
        &self,
        parent: &str,
        commit: &str,
    ) -> std::result::Result<Vec<String>, HostError> {
        let answer = self.remembered("changed-paths", &[parent, commit], true, || {
            Ok(kept(Answer::Paths(self.objects(|objects| {
                objects.changed_paths(parent, commit)
            })?)))
        })?;
        match answer {
            Answer::Paths(paths) => Ok(paths),
            _ => Err(HostError::new(
                "a stored changed-paths answer is not a path list",
            )),
        }
    }

    fn read_at(&self, commit: &str, path: &str) -> std::result::Result<Option<Vec<u8>>, HostError> {
        let mut read = None;
        let answer = self.remembered("read-at", &[commit, path], true, || {
            let found = self
                .objects(|objects| objects.read_at(commit, path))
                .map_err(|error| self.unread(commit, path, error))?;
            if let Some((blob, content)) = found {
                read = Some(content);
                return Ok(kept(Answer::Blob(Some(blob))));
            }
            // A commit the clone lacks may come with a fetch: no file, not kept.
            if !self.objects(|objects| objects.has_commit(commit))? {
                return Ok((Answer::Blob(None), false));
            }
            // No file only when the commit's tree names none: a partial clone that cannot fetch
            // the file has not answered.
            if !self.objects(|objects| objects.names_a_file(commit, path))? {
                return Ok(kept(Answer::Blob(None)));
            }
            Err(unfetched(commit, path, "git reads it as missing"))
        })?;
        let Answer::Blob(blob) = answer else {
            return Err(HostError::new("a stored read-at answer is not a blob id"));
        };
        let Some(blob) = blob else {
            return Ok(None);
        };
        if let Some(content) = read {
            self.blobs
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(blob, content.clone());
            return Ok(Some(content));
        }
        // A stored answer: the content an earlier run stored, else git's by its id. When neither
        // has it (`gate cache prune` removed the stored content, and a partial clone lacks the
        // file), the question is asked of git again, as if no answer were stored.
        if let Some(content) = Cache::from_env()
            .ok()
            .and_then(|cache| crate::cache::answers::blob(&cache, &blob))
        {
            return Ok(Some(content));
        }
        let content = match self.objects(|objects| objects.blob(&blob)) {
            Ok(Some(content)) => content,
            _ => match self
                .objects(|objects| objects.read_at(commit, path))
                .map_err(|error| self.unread(commit, path, error))?
            {
                Some((_, content)) => content,
                None => return Err(unfetched(commit, path, "git reads it as missing")),
            },
        };
        self.blobs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(blob, content.clone());
        Ok(Some(content))
    }

    fn is_ancestor(
        &self,
        ancestor: &str,
        descendant: &str,
    ) -> std::result::Result<bool, HostError> {
        // A shallow clone hides ancestors: its answers are not kept for another clone.
        let lasting = !self.facts()?.shallow;
        let answer = self.remembered("is-ancestor", &[ancestor, descendant], lasting, || {
            // A commit this clone lacks answers no, until a fetch brings it: not kept.
            Ok(
                match self.objects(|objects| objects.is_ancestor(ancestor, descendant))? {
                    Some(holds) => kept(Answer::Holds(holds)),
                    None => (Answer::Holds(false), false),
                },
            )
        })?;
        match answer {
            Answer::Holds(holds) => Ok(holds),
            _ => Err(HostError::new(
                "a stored is-ancestor answer is not a yes or no",
            )),
        }
    }

    fn sync_state(&self, commit: &str) -> std::result::Result<SyncState, HostError> {
        // One answer per commit and run, whichever call or rule asks first: a call that asks
        // while another computes the same commit waits for that answer.
        let slot = Arc::clone(
            self.states
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(commit.to_owned())
                .or_default(),
        );
        slot.get_or_init(|| {
            self.sync_state_at(commit).map_err(|error| {
                HostError::new(format!("git.sync-state at commit {commit}: {error}"))
            })
        })
        .clone()
    }
}

/// The kind of [`Cache::answer`] that holds `sync-state` answers.
const SYNC_STATE: &str = "sync-state";

/// The meaning of a stored `sync-state` answer, in its key: raised when the same commit and
/// configuration would answer differently, so answers stored before are not reused. 2: no drift
/// under the fallback. 3: only lasting load failures stored, validation per plugin, the lower
/// fuel default. 4: the fuel default back to 10^12, so a fuel failure stored under 10^11 is not
/// reused. 5: the generated checkout sets `persist-credentials: false`, so a workflow answered as
/// in sync before is drift now, under the same core version until it is bumped. 6: the generated
/// workflow has a `concurrency` group, so one written before is drift. 7: the generated workflow
/// meets the `ci/recommended` standard (named checkout and aggregate job, `permissions: {}`, a
/// timeout on every job, release comments), so one written before is drift. 8: a check's budget
/// is `--warn-after` and `--fail-after`, and a job no longer adds a failing one, so hooks and a
/// workflow written before are drift. 9: a commit whose generator options break the generator's
/// schema has no valid configuration, so the run's configuration answers for all of it; and an
/// answer under the run's configuration is keyed by what it reads of it ([`configuration_hash`]).
const SYNC_STATE_VERSION: u32 = 9;

/// The first byte of a stored answer that holds the paths.
const ANSWER: u8 = b'p';
/// The first byte of a stored answer that depends on more of the run than its key holds: under the
/// commit's key, on the run's configuration, whose hash the next key adds; under that key, on the
/// paths the run's generators write too, which the last key adds.
const RUN_DEPENDENT: u8 = b'r';

/// What a key of a run-dependent answer adds: the [`configuration_hash`] of the run.
const CONFIGURATION: &str = "configuration";
/// What it adds for an answer that a failed generator took part in: the hash of the configuration
/// and of the paths the run's generators write.
const OUTPUTS: &str = "outputs";

/// The cache key of a `sync-state` answer: the commit, the core's version, the `--plugin` `builds`,
/// and what of the run the answer depends on ([`CONFIGURATION`] or [`OUTPUTS`], and its hash).
fn answer_key(commit: &str, builds: &str, run: Option<(&str, &Sha256Sum)>) -> Sha256Sum {
    let mut hasher = Sha256::new();
    hasher.update(format!(
        "{SYNC_STATE}\0{SYNC_STATE_VERSION}\0{}\0{commit}\0{builds}",
        env!("CARGO_PKG_VERSION")
    ));
    if let Some((what, hash)) = run {
        hasher.update(format!("{what}\0{}\0", hash.as_str()));
    }
    Sha256Sum::from_digest(&hasher.finalize())
}

/// The sync state at a commit, what of the run took part in it, and whether it may be stored for
/// good.
struct Computed {
    state: SyncState,
    /// The run's configuration took part in it.
    uses_run: bool,
    /// The paths the run's generators write took part in it: a generator failed at the commit.
    uses_outputs: bool,
    /// False when a generator failed with an environment error (a passing failure) or the run
    /// outputs it used came from one: the answer holds for this run only.
    lasting: bool,
}

/// What git answers depend on beyond the commits they are about.
#[derive(Clone, Debug)]
struct Facts {
    /// `git --version`.
    version: String,
    /// Whether the clone is shallow.
    shallow: bool,
}

impl GitHistory {
    /// The history of a run on `snapshot` of `workspace`, with what the command line gave.
    fn new(
        snapshot: &Snapshot,
        workspace: &Workspace,
        run_git: RunGit,
        filter: &RuleFilter,
        run_loaded: Arc<Loaded>,
    ) -> Self {
        Self {
            git: snapshot.git().clone(),
            head: snapshot.commit().map(str::to_owned),
            range: run_git.range,
            message: run_git.message,
            hook: run_git.hook,
            overrides: Arc::clone(&run_loaded.overrides),
            run_loaded,
            filter: filter.clone(),
            builds: OnceLock::new(),
            run_workspace: workspace.clone(),
            run: OnceLock::new(),
            configuration: OnceLock::new(),
            commit_plugins: Mutex::new(BTreeMap::new()),
            loaded_at_commits: Mutex::new(Vec::new()),
            states: Mutex::new(BTreeMap::new()),
            counted: SyncStateCount::default(),
            objects: Mutex::new(None),
            merges: Mutex::new(Batch::Unstarted),
            writes: CacheWrites::default(),
            answers: OnceLock::new(),
            facts: OnceLock::new(),
            blobs: Mutex::new(BTreeMap::new()),
            snapshots: Arc::default(),
            generations: Arc::default(),
        }
    }

    fn facts(&self) -> std::result::Result<&Facts, HostError> {
        self.facts
            .get_or_init(|| {
                let version = self.git.output(&["--version"]).map_err(host)?;
                let shallow = self
                    .git
                    .try_text(&["rev-parse", "--is-shallow-repository"])
                    .map_err(host)?;
                Ok(Facts {
                    version: String::from_utf8_lossy(&version).trim().to_owned(),
                    shallow: shallow.as_deref() != Some("false"),
                })
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// The answer to a question about the full commit ids `of`: stored by an earlier run, or
    /// asked now and kept. A question about anything else (a ref, an abbreviated id), one that
    /// is not `lasting`, or one whose answer `ask` says not to keep, is asked and not kept.
    /// The error of a reader that failed on `path` at `commit`: when the commit's tree names the
    /// file, a partial clone could not fetch it, which [`unfetched`] says; else git's own `error`.
    fn unread(&self, commit: &str, path: &str, error: HostError) -> HostError {
        match self.objects(|objects| objects.names_a_file(commit, path)) {
            Ok(true) => unfetched(commit, path, error.message()),
            _ => error,
        }
    }

    fn remembered(
        &self,
        kind: &'static str,
        of: &[&str],
        lasting: bool,
        ask: impl FnOnce() -> std::result::Result<(Answer, bool), HostError>,
    ) -> std::result::Result<Answer, HostError> {
        let commits = match kind {
            "merge-tree" => &of[..2],
            "read-at" => &of[..1],
            _ => of,
        };
        if !lasting || !commits.iter().all(|id| crate::git::is_object_id(id)) {
            return ask().map(|(answer, _)| answer);
        }
        let question: Question = (kind, of.iter().map(|id| (*id).to_owned()).collect());
        let Some(answers) = self.answers.get_or_init(|| {
            Cache::from_env()
                .ok()
                .map(|cache| Mutex::new(Answers::load(&cache)))
        }) else {
            return ask().map(|(answer, _)| answer);
        };
        // Held while git answers: each question is asked once per run, whichever call asks first.
        let mut answers = answers.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((answer, first_use)) = answers.get(&question) {
            if first_use {
                self.counted.answered.fetch_add(1, Ordering::Relaxed);
            }
            return Ok(answer);
        }
        self.counted.asked.fetch_add(1, Ordering::Relaxed);
        let (answer, keep) = ask()?;
        if keep {
            answers.learn(question, answer.clone());
        }
        Ok(answer)
    }

    /// Stores the answers this run learned, and gives `ran` the run's counts, the cache write that
    /// failed first, and how the plugins loaded, those of `called` (the plugins with a call planned)
    /// and those `sync-state` needed.
    fn finish(&self, ran: &mut Ran, called: &BTreeSet<&PluginName>) {
        self.writes.note(self.store_answers());
        (ran.sync_states, ran.git_answers) = self.counted.read();
        ran.generated = self.generations.read();
        ran.cache_warning = self
            .writes
            .take()
            .or_else(|| self.generations.writes.take());
        ran.loads = self.run_loaded.loads(called);
        for loaded in self.loaded_for_sync_state() {
            ran.loads
                .add_for_sync_state(&loaded.loads(&BTreeSet::new()));
        }
    }

    /// The plugins `sync-state` loaded besides the run's own: those of the commits' own
    /// configurations, and the run's loaded again with its generators, when that was needed.
    fn loaded_for_sync_state(&self) -> Vec<Arc<Loaded>> {
        let mut loaded = self
            .loaded_at_commits
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(Ok(context)) = self.run.get() {
            loaded.extend(
                context
                    .loaded
                    .iter()
                    .filter(|again| !Arc::ptr_eq(again, &self.run_loaded))
                    .cloned(),
            );
        }
        loaded
    }

    /// Stores the answers this run learned, after the blob contents they name, and marks those it
    /// used. When a content cannot be stored, no answer is, and the files read get their times.
    fn store_answers(&self) -> Result<()> {
        let answers = self
            .answers
            .get()
            .and_then(Option::as_ref)
            .map(|answers| answers.lock().unwrap_or_else(PoisonError::into_inner));
        let blobs = std::mem::take(&mut *self.blobs.lock().unwrap_or_else(PoisonError::into_inner));
        if !blobs.is_empty() {
            let cache = Cache::from_env()?;
            for (blob, content) in &blobs {
                if let Err(error) = crate::cache::answers::store_blob(&cache, blob, content) {
                    if let Some(answers) = &answers {
                        answers.set_times();
                    }
                    return Err(error);
                }
            }
        }
        answers.map_or(Ok(()), |answers| answers.store(&Cache::from_env()?))
    }

    /// git's merge of `first` and `second`: through the run's `git merge-tree --stdin` when both
    /// are full ids, else, or when it fails, by a git process of its own, which says what is wrong.
    fn merge(&self, first: &str, second: &str) -> std::result::Result<Option<String>, HostError> {
        let ids = crate::git::is_object_id(first) && crate::git::is_object_id(second);
        let mut slot = self.merges.lock().unwrap_or_else(PoisonError::into_inner);
        if ids && matches!(*slot, Batch::Unstarted) {
            *slot = match self.git.merges() {
                Ok(Some(merges)) => Batch::Running(merges),
                Ok(None) | Err(_) => Batch::Unusable,
            };
        }
        if let Batch::Running(merges) = &mut *slot {
            if let Ok(answer) = merges.merge(first, second) {
                return Ok(answer);
            }
            *slot = Batch::Unstarted;
        } else {
            return self.git.merge_tree(first, second).map_err(host);
        }
        let answer = self.git.merge_tree(first, second).map_err(host)?;
        // git answered this question by itself: the batch failed for no reason of the question.
        *slot = Batch::Unusable;
        Ok(answer)
    }

    /// Asks the run's object reader, starting it on first use; after a failure the next question
    /// starts a fresh reader, as the protocol may be out of step.
    fn objects<T>(
        &self,
        ask: impl FnOnce(&mut Objects) -> Result<T>,
    ) -> std::result::Result<T, HostError> {
        let mut slot = self.objects.lock().unwrap_or_else(PoisonError::into_inner);
        if slot.is_none() {
            *slot = Some(Objects::new(&self.git).map_err(host)?);
        }
        let Some(objects) = slot.as_mut() else {
            return Err(HostError::new("git cat-file did not start"));
        };
        let answer = ask(objects);
        if answer.is_err() {
            *slot = None;
        }
        answer.map_err(host)
    }

    /// What `gate sync` produces at `commit` and which of it `gate sync --check` reports there.
    ///
    /// The generators run on the commit's tree with the commit's configuration and the plugins
    /// its `gate.lock` pins (or the run's `--plugin` builds). Only when that `gate.toml` is not a
    /// configuration of this core (it does not parse, or does not validate) do the run's own
    /// configuration and plugins run on the commit's tree instead, and then only `produced`
    /// answers: files another tool wrote cannot be judged by this core's generators, so `drift`
    /// is empty and a history rule judges by path alone. A generator that fails, or
    /// whose output `gate sync` would refuse, never fails the call: it answers the paths it could
    /// not produce. A commit without a `gate.toml` generates nothing.
    ///
    /// Answers are stored in the cache by commit, core version and `--plugin` builds; an answer
    /// the run's configuration took part in is stored under the hash of that configuration as well,
    /// and one a failed generator took part in under the paths the run's generators write too; the
    /// entry under the shorter key says so. Only that last kind runs the run's generators. An answer
    /// a generator's environment error took part in is not stored.
    ///
    /// # Errors
    /// Fails when git cannot read the commit, a plugin the commit pins cannot be fetched or does
    /// not match its pin, or the run's own configuration or plugins fail.
    fn sync_state_at(&self, commit: &str) -> Result<SyncState> {
        let cache = Cache::from_env()?;
        if let Some(state) = self.stored_state(&cache, commit)? {
            self.counted.stored.fetch_add(1, Ordering::Relaxed);
            return Ok(state);
        }

        self.counted.computed.fetch_add(1, Ordering::Relaxed);
        let computed = self.compute(commit)?;
        if !computed.lasting {
            return Ok(computed.state);
        }
        let mut key = self.state_key(commit, None);
        let further = |key: &Sha256Sum| {
            self.writes
                .note(store(&cache, key, RUN_DEPENDENT, &SyncState::default()));
        };
        if computed.uses_run {
            further(&key);
            let hash = self.configuration_hash()?;
            key = self.state_key(commit, Some((CONFIGURATION, hash)));
        }
        if computed.uses_outputs {
            further(&key);
            key = self.state_key(commit, Some((OUTPUTS, self.outputs_hash()?)));
        }
        self.writes
            .note(store(&cache, &key, ANSWER, &computed.state));
        Ok(computed.state)
    }

    /// The answer an earlier run stored for `commit`, when it still holds in this run.
    fn stored_state(&self, cache: &Cache, commit: &str) -> Result<Option<SyncState>> {
        let answered = |found: Option<(u8, SyncState)>| match found {
            Some((ANSWER, state)) => ControlFlow::Break(Some(state)),
            Some(_) => ControlFlow::Continue(()),
            None => ControlFlow::Break(None),
        };
        if let ControlFlow::Break(state) = answered(stored(cache, &self.state_key(commit, None))?) {
            return Ok(state);
        }
        let hash = self.configuration_hash()?;
        let key = self.state_key(commit, Some((CONFIGURATION, hash)));
        if let ControlFlow::Break(state) = answered(stored(cache, &key)?) {
            return Ok(state);
        }
        let key = self.state_key(commit, Some((OUTPUTS, self.outputs_hash()?)));
        Ok(stored(cache, &key)?.map(|(_, state)| state))
    }

    /// [`GitHistory::sync_state_at`] without the cache.
    fn compute(&self, commit: &str) -> Result<Computed> {
        let snapshot = Snapshot::open_shared(
            &self.git,
            Source::Commit(commit.to_owned()),
            &self.snapshots,
        )?;
        if snapshot.read(crate::config::FILE_NAME)?.is_none() {
            return Ok(Computed {
                state: SyncState::default(),
                uses_run: false,
                uses_outputs: false,
                lasting: true,
            });
        }
        match Workspace::from_snapshot(snapshot) {
            Ok(workspace) => {
                if let Some(computed) = self.at_own_configuration(&workspace)? {
                    return Ok(computed);
                }
            }
            Err(error) if matches!(error.kind(), crate::error::ErrorKind::Config) => {}
            Err(error) => return Err(error),
        }

        let context = self.run_context()?;
        let workspace = self.run_workspace.with_snapshot(Snapshot::open_shared(
            &self.git,
            Source::Commit(commit.to_owned()),
            &self.snapshots,
        )?);
        let generators = PluginGenerators::with_loaded(
            &workspace,
            context.loaded.clone(),
            Arc::clone(&self.generations),
        );
        let mut computed = self.state_in(&workspace, &generators, false)?;
        computed.uses_run = true;
        // `produced` already holds every drifting path, a failing generator's run outputs too.
        computed.state.drift.clear();
        Ok(computed)
    }

    /// The answer with the commit's own configuration; `None` when that configuration does not
    /// validate against its `gate.lock`, its plugins or the core, so the run's configuration
    /// answers.
    fn at_own_configuration(&self, workspace: &Workspace) -> Result<Option<Computed>> {
        let lock =
            match crate::lock::verify_with(workspace, &self.overrides.keys().cloned().collect()) {
                Ok(lock) => lock,
                Err(error) if matches!(error.kind(), crate::error::ErrorKind::Config) => {
                    return Ok(None);
                }
                Err(error) => return Err(error),
            };
        let plugins = self.commit_plugins(workspace, lock.as_ref())?;
        // The rules of a plugin that does not load cannot be checked; the configuration is still
        // checked against every plugin that loads. The generators of those answer, and the
        // others' answer their paths.
        if let Some(loaded) = &plugins.loaded
            && loaded
                .validate_except(workspace, &RuleFilter::new(Vec::new()), &plugins.unloadable)
                .is_err()
        {
            return Ok(None);
        }
        let generators =
            PluginGenerators::with_loaded(workspace, plugins.loaded, Arc::clone(&self.generations));
        match self.state_in(workspace, &generators, !plugins.unloadable.is_empty()) {
            Ok(computed) => Ok(Some(computed)),
            Err(error) if matches!(error.kind(), crate::error::ErrorKind::Config) => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// The plugins a commit's configuration declares, loaded once per run for each set of pins.
    ///
    /// # Errors
    /// Fails when a pinned component cannot be fetched or does not match its pin, or fails to load
    /// in a way that may pass by the next run (the deadline in `describe`, the machine) or that the
    /// core cannot tell from one (a trap in `describe`): an environment error, not an answer. A
    /// component that does not load under this core for good does not fail: its generators cannot
    /// produce.
    fn commit_plugins(&self, workspace: &Workspace, lock: Option<&Lock>) -> Result<CommitPlugins> {
        let mut hasher = Sha256::new();
        for (source, declarations) in &Wanted::of(workspace).plugins {
            hasher.update(format!("{source}\0"));
            for declaration in declarations {
                hasher.update(format!("{}\0", declaration.name));
            }
            if let Some(pin) = lock.and_then(|lock| lock.plugins.get(source)) {
                hasher.update(format!("{}\0", pin.sha256));
            }
        }
        let key = Sha256Sum::from_digest(&hasher.finalize());
        if let Some(plugins) = self
            .commit_plugins
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
        {
            return Ok(plugins.clone());
        }
        let unfetched = |error: &Error, own_build: &str| {
            Error::environment(format!(
                "a plugin this commit's gate.lock pins cannot be fetched or does not match its pin: {error}{own_build}"
            ))
        };
        let fetched = declared(workspace, lock, &self.overrides)
            .map_err(|error| unfetched(&error, ""))?
            .map(|plugins| {
                let mut fetcher = None;
                plugins
                    .into_iter()
                    .map(|plugin| {
                        let own_build = self.own_build(workspace, &plugin.name);
                        fetch_component(plugin, lock, &self.overrides, &mut fetcher)
                            .map_err(|error| unfetched(&error, &own_build))
                    })
                    .collect::<Result<Vec<_>>>()
            })
            .transpose()?;
        let plugins = match fetched {
            None => CommitPlugins {
                loaded: None,
                unloadable: BTreeSet::new(),
            },
            Some(fetched) => {
                let (loaded, failures) = instantiate(fetched, &self.overrides, false)?;
                if let Some((name, failure)) = blocking(&failures) {
                    return Err(self.not_loaded(workspace, name, failure));
                }
                CommitPlugins {
                    loaded: Some(Arc::new(loaded)),
                    unloadable: failures.into_keys().collect(),
                }
            }
        };
        self.loaded_at_commits
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(plugins.loaded.clone());
        self.commit_plugins
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, plugins.clone());
        Ok(plugins)
    }

    /// The error of a plugin the commit of `workspace` pins whose load keeps the commit from being
    /// answered.
    fn not_loaded(&self, workspace: &Workspace, name: &PluginName, failure: &LoadFailure) -> Error {
        let error = &failure.error;
        Error::environment(if failure.next_run == NextRun::MayPass {
            format!(
                "plugin {name}, which this commit's gate.lock pins, did not load in a way that may pass ({error}); run again"
            )
        } else {
            format!(
                "plugin {name}, which this commit's gate.lock pins, fails while it starts or describes itself ({error}); it is the plugin's own fault and comes back on every run, unless this machine was out of memory: report it to the plugin's authors{}",
                self.own_build(workspace, name)
            )
        })
    }

    /// The sentence that offers a build of one's own for the plugin the commit of `workspace`
    /// declares as `name`; empty when the run's configuration does not declare that plugin under that name:
    /// `--plugin` refuses the name then, or takes only a build of the other plugin.
    fn own_build(&self, workspace: &Workspace, name: &PluginName) -> String {
        let run = declared_as(&self.run_workspace, name);
        if run.is_some() && run == declared_as(workspace, name) {
            format!(". To use a build of your own, pass --plugin {name}=<path.wasm>")
        } else {
            String::new()
        }
    }

    /// The run's plugins, loaded once, when an answer has to be computed with them. They are the
    /// run's own with the generator plugins, and the configuration is checked as the run checked it,
    /// with the run's filter: a rule's needs follow `--rule` on both paths.
    fn run_context(&self) -> Result<&RunContext> {
        self.run
            .get_or_init(|| {
                let workspace = &self.run_workspace;
                let loaded = self.run_loaded.with_generators(workspace)?;
                loaded.validate(workspace, &self.filter)?;
                Ok(RunContext {
                    loaded: Some(loaded),
                    outputs: OnceLock::new(),
                    outputs_hash: OnceLock::new(),
                })
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// The paths each generator writes under the run's configuration, on the run's tree.
    fn run_outputs(&self) -> Result<&RunOutputs> {
        let context = self.run_context()?;
        Ok(context.outputs.get_or_init(|| {
            let workspace = &self.run_workspace;
            let generators = PluginGenerators::with_loaded(
                workspace,
                context.loaded.clone(),
                Arc::clone(&self.generations),
            );
            let mut by_entry: BTreeMap<EntryKey, BTreeSet<String>> = BTreeMap::new();
            for entry in sync::generator_entries(workspace) {
                if let Ok(outputs) = sync::generator_outputs(&entry, &generators) {
                    by_entry.entry(entry_key(&entry)).or_default().extend(
                        outputs
                            .into_iter()
                            .filter(|output| !output.seed)
                            .map(|output| output.path),
                    );
                }
            }
            RunOutputs {
                by_entry,
                transient: generators.had_passing_failure(),
            }
        }))
    }

    /// [`configuration_hash`] of the run's configuration, computed once.
    fn configuration_hash(&self) -> Result<&Sha256Sum> {
        self.configuration
            .get_or_init(|| configuration_hash(&self.run_workspace, &self.overrides))
            .as_ref()
            .map_err(Clone::clone)
    }

    /// The hash of the run's configuration and of the paths each of its generators writes on the
    /// run's tree (they read the run's files, which the configuration's hash does not cover).
    fn outputs_hash(&self) -> Result<&Sha256Sum> {
        let context = self.run_context()?;
        if let Some(hash) = context.outputs_hash.get() {
            return Ok(hash);
        }
        let outputs = self.run_outputs()?;
        let mut hasher = Sha256::new();
        hasher.update(format!("{}\0", self.configuration_hash()?.as_str()));
        for ((project, generator), paths) in &outputs.by_entry {
            hasher.update(format!(
                "{}\0{generator}\0{}\0",
                project.as_deref().unwrap_or("/"),
                paths.len()
            ));
            for path in paths {
                hasher.update(format!("{path}\0"));
            }
        }
        Ok(context
            .outputs_hash
            .get_or_init(|| Sha256Sum::from_digest(&hasher.finalize())))
    }

    /// What `gate sync` produces in `workspace` and which of it `gate sync --check` reports, both
    /// sorted. `produced` holds every output (generators', hooks', CI's) but seeds, and every path `gate sync`
    /// would remove (a tracked file under an owned glob that no generator writes, a hook or
    /// workflow gate wrote that the configuration no longer names); `drift` holds the outputs that
    /// are missing, differ or are not executable, and the paths it would remove. A `[generate]`
    /// entry whose generator fails, or whose output `gate sync` would refuse (outside the
    /// repository, a protected path, a path another output writes), writes nothing here: both
    /// lists hold the tracked files under its globs and the paths that entry writes under the
    /// run's configuration, and the answer uses the run's configuration.
    ///
    /// # Errors
    /// Fails when the core's own outputs (hooks, workflow) are wrong for the configuration, as a
    /// configuration error, or git cannot read the commit.
    /// With `unloadable` (a plugin of the configuration does not load under this core), the CI
    /// workflow, whose jobs depend on which rules read history, is answered as drifting too. When a
    /// generator call fails in a way that may pass, the answer holds for this run only.
    fn state_in(
        &self,
        workspace: &Workspace,
        generators: &PluginGenerators<'_>,
        unloadable: bool,
    ) -> Result<Computed> {
        let mut outputs = sync::core_outputs(workspace, generators)?;
        let entries = sync::generator_entries(workspace);
        let mut failed: BTreeSet<EntryKey> = BTreeSet::new();
        let mut written: Vec<(EntryKey, Vec<sync::Output>)> = Vec::new();
        // A generator's environment error may pass by the next run: the answer is not stored.
        for entry in &entries {
            match sync::generator_outputs(entry, generators) {
                Ok(files) => written.push((entry_key(entry), files)),
                Err(_) => {
                    failed.insert(entry_key(entry));
                }
            }
        }
        let mut writers: BTreeMap<&str, Vec<&EntryKey>> = BTreeMap::new();
        for (key, files) in &written {
            for file in files {
                writers.entry(file.path.as_str()).or_default().push(key);
            }
        }
        let core: BTreeSet<&str> = outputs.iter().map(|output| output.path.as_str()).collect();
        let shared: Vec<EntryKey> = writers
            .iter()
            .filter(|(path, keys)| keys.len() > 1 || core.contains(*path))
            .flat_map(|(_, keys)| keys.iter().map(|key| (*key).clone()))
            .collect();
        failed.extend(shared);
        for (key, files) in written {
            if !failed.contains(&key) {
                outputs.extend(files);
            }
        }
        let outputs = sync::sorted(outputs)?;

        let mut owned = Vec::new();
        for entry in &entries {
            match generators.owns(entry.project, entry.generator) {
                Ok(globs) => owned.extend(globs.into_iter().map(|glob| sync::Owned {
                    item: entry.generator.to_string(),
                    glob,
                })),
                Err(_) => {
                    failed.insert(entry_key(entry));
                }
            }
        }
        let mut transient = generators.had_passing_failure();

        let mut drift: BTreeSet<String> = sync::check(workspace, &outputs, &owned)?
            .iter()
            .filter_map(|finding| finding.location.as_ref()?.path().map(str::to_owned))
            .collect();
        let uses_outputs = !failed.is_empty();
        if uses_outputs {
            let run_outputs = self.run_outputs()?;
            transient |= run_outputs.transient;
            for key in &failed {
                drift.extend(run_outputs.by_entry.get(key).into_iter().flatten().cloned());
            }
        }
        if unloadable {
            drift.extend(
                outputs
                    .iter()
                    .filter(|output| output.item == "ci")
                    .map(|output| output.path.clone()),
            );
        }
        // What check reports beyond the outputs is what sync removes, which it owns too. A seed is
        // the project's file once written, so it is not produced.
        let produced: BTreeSet<String> = outputs
            .into_iter()
            .filter(|output| !output.seed)
            .map(|output| output.path)
            .chain(drift.iter().cloned())
            .collect();
        Ok(Computed {
            state: SyncState {
                produced: produced.into_iter().collect(),
                drift: drift.into_iter().collect(),
            },
            uses_run: uses_outputs,
            uses_outputs,
            lasting: !transient,
        })
    }

    /// [`answer_key`] for `commit` with this run's `--plugin` builds.
    fn state_key(&self, commit: &str, run: Option<(&str, &Sha256Sum)>) -> Sha256Sum {
        let builds = self.builds.get_or_init(|| {
            self.overrides
                .iter()
                .fold(String::new(), |mut builds, (name, (_, bytes))| {
                    let sha256 = Sha256Sum::from_digest(&Sha256::digest(bytes));
                    let _ = write!(builds, "{name}\0{}\0", sha256.as_str());
                    builds
                })
        });
        answer_key(commit, builds, run)
    }
}

/// Whether a call's failure, on a component that has loaded, may pass by the next call: the plugin
/// reports an environment failure, traps, runs past the deadline (wall-clock time, which load on
/// the machine stretches), or the runtime cannot start or the machine does not give the component
/// its memory (`Setup`). An interface break, or a fuel or memory limit, recurs for the same component
/// and input. So does `Load`, which after the load means a glob that a generator may not own in that
/// project (`Plugin::owned`).
fn passing_call_failure(kind: gate_runtime::ErrorKind) -> bool {
    matches!(
        kind,
        gate_runtime::ErrorKind::Setup
            | gate_runtime::ErrorKind::Trap
            | gate_runtime::ErrorKind::Deadline
            | gate_runtime::ErrorKind::Reported
    )
}

/// The key of a `[generate]` entry.
fn entry_key(entry: &sync::GeneratorEntry<'_>) -> EntryKey {
    (
        entry.project.map(str::to_owned),
        entry.generator.to_string(),
    )
}

/// The hash of what an answer under the configuration of `workspace` takes from it: the paths of the
/// core's own files, and each `[generate]` entry with its project, its plugin's sha256 (of its build
/// in `overrides`, else pinned in `gate.lock`) and what its call depends on, as the key of a stored
/// output holds it. Nothing else of the configuration changes which paths are produced at a commit:
/// under it an answer has no drift, so the text of the core's files does not count, and rule
/// settings, exceptions, the baseline and other plugins' pins do not either.
///
/// # Errors
/// Fails when `gate.lock` does not match the configuration, or a file the core writes is wrong.
fn configuration_hash(workspace: &Workspace, overrides: &Overrides) -> Result<Sha256Sum> {
    let lock = crate::lock::verify_with(workspace, &overrides.keys().cloned().collect())?;
    let plugins = declared(workspace, lock.as_ref(), overrides)?.unwrap_or_default();
    let mut hasher = Sha256::new();
    for path in sync::core_paths(workspace)? {
        hasher.update(format!("core\0{path}\0"));
    }
    for entry in sync::generator_entries(workspace) {
        let plugin = plugins
            .iter()
            .find(|plugin| plugin.name.as_str() == entry.generator.plugin());
        let call = plugin.map(|plugin| {
            GeneratorCall::of(workspace, entry.project, &plugin.name, entry.options)
                .key(plugin.sha256.as_str(), entry.generator.name())
        });
        hasher.update(format!(
            "generate\0{}\0{}\0{}\0",
            entry.project.unwrap_or("/"),
            entry.generator,
            call.as_ref().map_or("undeclared", Sha256Sum::as_str)
        ));
    }
    Ok(Sha256Sum::from_digest(&hasher.finalize()))
}

/// A stored `sync-state` answer: its first byte and the state. After the first byte come the
/// produced paths, each ended by NUL, then one NUL, then the drifting paths, each ended by NUL; a
/// path is never empty.
fn stored(cache: &Cache, key: &Sha256Sum) -> Result<Option<(u8, SyncState)>> {
    let file = cache.answer(SYNC_STATE, key);
    match std::fs::read(&file) {
        Ok(bytes) => {
            let Some((&tag, rest)) = bytes.split_first() else {
                return Ok(None);
            };
            let mut state = SyncState::default();
            let mut in_drift = false;
            for path in String::from_utf8_lossy(rest).split_terminator('\0') {
                if path.is_empty() {
                    in_drift = true;
                } else if in_drift {
                    state.drift.push(path.to_owned());
                } else {
                    state.produced.push(path.to_owned());
                }
            }
            crate::cache::touch(&file);
            Ok(Some((tag, state)))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::environment(format!(
            "cannot read {}: {error}; remove it, and gate computes it again",
            file.display()
        ))),
    }
}

/// Stores a `sync-state` answer: its first byte and the state, as [`stored`] reads it.
fn store(cache: &Cache, key: &Sha256Sum, tag: u8, state: &SyncState) -> Result<()> {
    let mut temporary = cache.temporary()?;
    let mut bytes = vec![tag];
    for path in &state.produced {
        bytes.extend_from_slice(path.as_bytes());
        bytes.push(0);
    }
    bytes.push(0);
    for path in &state.drift {
        bytes.extend_from_slice(path.as_bytes());
        bytes.push(0);
    }
    temporary.file().write_all(&bytes).map_err(|error| {
        Error::environment(format!(
            "cannot write {}: {error}",
            temporary.path().display()
        ))
    })?;
    cache.insert_answer(temporary, SYNC_STATE, key)?;
    Ok(())
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "used as map_err(host), which passes the error by value"
)]
fn host(error: Error) -> HostError {
    HostError::new(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repository_on(branch: &str) -> (tempfile::TempDir, Git) {
        let directory = tempfile::tempdir().expect("directory");
        let git = |arguments: &[&str]| {
            let status = std::process::Command::new("git")
                .args(arguments)
                .current_dir(directory.path())
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_AUTHOR_NAME", "Test")
                .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
                .env("GIT_COMMITTER_NAME", "Test")
                .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
                .status()
                .expect("git");
            assert!(status.success(), "git {arguments:?}");
        };
        git(&["init", "--quiet", "--initial-branch", branch]);
        git(&["commit", "--quiet", "--allow-empty", "--message", "first"]);
        // A tag with the branch's name: `symbolic-ref --short` would answer heads/<branch>.
        git(&["tag", branch]);
        let found = Git::discover(directory.path()).expect("discover");
        (directory, found)
    }

    #[test]
    fn the_branch_is_the_ci_variable_else_the_branch_head_is_on_even_beside_a_tag_of_its_name() {
        let (_directory, git) = repository_on("feature/login");
        assert_eq!(
            current_branch(None, &git).expect("branch").as_deref(),
            Some("feature/login")
        );
        assert_eq!(
            current_branch(Some(" ".to_owned()), &git)
                .expect("branch")
                .as_deref(),
            Some("feature/login"),
            "an empty variable names no branch"
        );
        assert_eq!(
            current_branch(Some("fix/from-a-pull-request".to_owned()), &git)
                .expect("branch")
                .as_deref(),
            Some("fix/from-a-pull-request"),
            "CI's variable names the branch of a detached pull request checkout"
        );
    }

    #[test]
    fn only_a_failure_that_recurs_marks_a_component_unloadable_for_good() {
        use gate_runtime::ErrorKind as Kind;
        // The core's limits on a describe without input: the same on every run.
        for kind in [Kind::Load, Kind::Plugin, Kind::OutOfFuel, Kind::OutOfMemory] {
            assert_eq!(after_load_failure(kind), NextRun::Same, "{kind:?}");
        }
        assert_eq!(
            after_load_failure(Kind::Trap),
            NextRun::SameUnlessNoMemory,
            "a trap comes back, but a machine without memory traps too: never stored"
        );
        for kind in [
            Kind::Setup,
            Kind::Request,
            Kind::Deadline,
            Kind::Reported,
            Kind::Configuration,
        ] {
            assert_eq!(
                after_load_failure(kind),
                NextRun::MayPass,
                "{kind:?} while loading answers for this run only"
            );
        }
        for kind in [Kind::Setup, Kind::Trap, Kind::Deadline, Kind::Reported] {
            assert!(passing_call_failure(kind), "{kind:?}");
        }
        for kind in [
            Kind::Load,
            Kind::Request,
            Kind::OutOfFuel,
            Kind::OutOfMemory,
            Kind::Plugin,
            Kind::Configuration,
        ] {
            assert!(!passing_call_failure(kind), "{kind:?}");
        }
    }

    /// Plugins that did not load, each with what the next run meets.
    type Failed = [(&'static str, NextRun)];

    #[test]
    fn a_trap_is_reported_before_a_failure_that_may_pass_and_an_unloadable_plugin_blocks_nothing() {
        let failures = |classes: &Failed| -> BTreeMap<PluginName, LoadFailure> {
            classes
                .iter()
                .map(|(name, next_run)| {
                    (
                        PluginName::try_from((*name).to_owned()).expect("a plugin name"),
                        LoadFailure {
                            error: Error::environment("it does not load"),
                            next_run: *next_run,
                        },
                    )
                })
                .collect()
        };
        let cases: [(&Failed, Option<&str>); 4] = [
            (&[], None),
            (&[("a", NextRun::Same)], None),
            (&[("a", NextRun::Same), ("b", NextRun::MayPass)], Some("b")),
            (
                &[
                    ("a", NextRun::MayPass),
                    ("b", NextRun::SameUnlessNoMemory),
                    ("c", NextRun::MayPass),
                ],
                Some("b"),
            ),
        ];
        for (classes, expected) in cases {
            let failures = failures(classes);
            assert_eq!(
                blocking(&failures).map(|(name, _)| name.as_str()),
                expected,
                "{classes:?}"
            );
        }
    }

    #[test]
    fn an_options_schema_that_is_not_a_json_schema_breaks_the_plugin_for_good() {
        let name = PluginName::try_from("hello".to_owned()).expect("a plugin name");
        for (text, problem) in [
            ("", "is not JSON"),
            ("not json", "is not JSON"),
            (r#"{"type": 5}"#, "is not a valid JSON Schema"),
        ] {
            let failure = schema(&name, "the plugin", text).expect_err(text);
            assert_eq!(failure.next_run, NextRun::Same, "{text}");
            let message = failure.error.to_string();
            assert!(
                message.contains("plugin hello: the plugin declares an options schema that")
                    && message.contains(problem)
                    && message.contains("the plugin is broken"),
                "{text}: {message}"
            );
        }
        let valid = r#"{"type": "object", "additionalProperties": false}"#;
        assert_eq!(
            schema(&name, "rule marker", valid).expect("a JSON Schema"),
            serde_json::json!({ "type": "object", "additionalProperties": false })
        );
    }

    #[test]
    fn a_generator_whose_options_schema_is_not_a_json_schema_breaks_the_plugin_for_good() {
        let name = PluginName::try_from("hello".to_owned()).expect("a plugin name");
        let declaring = |text: &str| PluginInfo {
            name: "hello".to_owned(),
            version: "0.1.0".to_owned(),
            options_schema: "true".to_owned(),
            rules: Vec::new(),
            generators: vec![gate_sdk::GeneratorInfo {
                name: "table".to_owned(),
                title: "A table".to_owned(),
                options_schema: text.to_owned(),
                owns: Vec::new(),
            }],
            presets: Vec::new(),
        };
        let failure = Declaration::of(&name, declaring(r#"{"type": 5}"#)).expect_err("no schema");
        assert_eq!(failure.next_run, NextRun::Same);
        let message = failure.error.to_string();
        assert!(
            message.contains(
                "plugin hello: generator table declares an options schema that is not a valid JSON Schema"
            ),
            "{message}"
        );
        let declaration =
            Declaration::of(&name, declaring(r#"{"type": "object"}"#)).expect("a JSON Schema");
        assert_eq!(
            declaration.generators.get("table"),
            Some(&serde_json::json!({ "type": "object" }))
        );
    }

    #[test]
    fn schema_violations_name_the_key() {
        let schema = serde_json::json!({
            "type": "object",
            "properties": { "max": { "type": "integer" } },
            "additionalProperties": false
        });
        let validator = JsonSchemaValidator;
        assert_eq!(
            validator.validate(&schema, &serde_json::json!({ "max": 3 })),
            Vec::<String>::new()
        );
        assert_eq!(
            validator.validate(&schema, &serde_json::json!({ "max": "three" })),
            vec![r#"/max: "three" is not an integer"#]
        );
        assert_eq!(
            validator.validate(&schema, &serde_json::json!({ "min": 1 })),
            vec!["unknown key min; the keys are max"]
        );
    }

    #[test]
    fn a_value_outside_an_enum_names_the_allowed_values() {
        // The shape schemars gives an optional enum with documented variants, and a plain enum.
        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "pack": { "anyOf": [{ "$ref": "#/$defs/Pack" }, { "type": "null" }] },
                "mode": { "type": "string", "enum": ["fast", "full"] },
                "size": { "anyOf": [{ "type": "integer" }, { "type": "string" }] }
            },
            "$defs": {
                "Pack": {
                    "oneOf": [
                        { "type": "string", "const": "react-vite", "description": "Vite" },
                        { "type": "string", "const": "nextjs", "description": "Next.js" },
                        { "type": "string", "const": "react-library", "description": "A library" }
                    ]
                }
            }
        });
        let validator = JsonSchemaValidator;
        assert_eq!(
            validator.validate(&schema, &serde_json::json!({ "pack": "nextjs" })),
            Vec::<String>::new()
        );
        assert_eq!(
            validator.validate(&schema, &serde_json::json!({ "pack": "next" })),
            vec![r#"/pack: "next" is not one of "react-vite", "nextjs" or "react-library""#]
        );
        assert_eq!(
            validator.validate(&schema, &serde_json::json!({ "mode": "slow" })),
            vec![r#"/mode: "slow" is not one of "fast" or "full""#]
        );
        // An anyOf of types, not of constants, names the types.
        assert_eq!(
            validator.validate(&schema, &serde_json::json!({ "size": true })),
            vec!["/size: true is not an integer or a string"]
        );
    }

    /// The validator's own words for the keywords T-092 translates; none may reach a message.
    const RAW: [&str; 8] = [
        "is not valid under any of the schemas",
        "valid under more than one of the schemas",
        "is not allowed for",
        "was expected",
        "is not of type",
        "is a required property",
        "Additional properties are not allowed",
        "False schema does not allow",
    ];

    /// What `schema` says of `value`, checked free of the validator's own words.
    fn said(schema: &Value, value: &Value) -> Vec<String> {
        let violations = JsonSchemaValidator.validate(schema, value);
        for violation in &violations {
            assert!(
                RAW.iter().all(|raw| !violation.contains(raw)),
                "{violation}"
            );
        }
        violations
    }

    /// The schema schemars gives the options of `git/branch-name`, cut to the keys the tests use.
    fn branch_name_schema() -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "template": { "type": ["string", "null"] },
                "pattern": { "type": ["string", "null"] },
                "subject": { "$ref": "#/$defs/Subject" }
            },
            "additionalProperties": false,
            "oneOf": [{ "required": ["template"] }, { "required": ["pattern"] }],
            "$defs": {
                "Subject": {
                    "anyOf": [
                        { "type": "string" },
                        { "type": "object", "additionalProperties": { "type": "string" } }
                    ]
                }
            }
        })
    }

    #[test]
    fn a_oneof_of_required_keys_names_the_keys() {
        let schema = branch_name_schema();
        assert_eq!(
            said(&schema, &serde_json::json!({ "pattern": "^main$" })),
            Vec::<String>::new()
        );
        assert_eq!(
            said(&schema, &serde_json::json!({})),
            vec!["sets none of template or pattern; set exactly one of them"]
        );
        assert_eq!(
            said(
                &schema,
                &serde_json::json!({ "pattern": "x", "template": ":type/:name" })
            ),
            vec!["sets template and pattern; set exactly one of template or pattern"]
        );
        let any = serde_json::json!({
            "type": "object",
            "anyOf": [{ "required": ["a"] }, { "required": ["b"] }]
        });
        assert_eq!(
            said(&any, &serde_json::json!({ "a": 1, "b": 2 })),
            Vec::<String>::new()
        );
        assert_eq!(
            said(&any, &serde_json::json!({})),
            vec!["sets none of a or b; set at least one of them"]
        );
    }

    #[test]
    fn an_anyof_names_its_forms_or_the_error_inside_the_one_the_value_has() {
        let schema = branch_name_schema();
        assert_eq!(
            said(
                &schema,
                &serde_json::json!({ "pattern": "x", "subject": { "name": "[a-z]+" } })
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            said(
                &schema,
                &serde_json::json!({ "pattern": "x", "subject": true })
            ),
            vec!["/subject: true is not a string or a table"]
        );
        // A table is the table form with a number in it.
        assert_eq!(
            said(
                &schema,
                &serde_json::json!({ "pattern": "x", "subject": { "name": 3 } })
            ),
            vec!["/subject/name: 3 is not a string"]
        );
    }

    #[test]
    fn a_tagged_oneof_names_its_tags_or_the_error_inside_the_tagged_form() {
        let schema = serde_json::json!({
            "type": "object",
            "properties": { "forms": { "type": "array", "items": { "$ref": "#/$defs/Form" } } },
            "$defs": {
                "Form": {
                    "oneOf": [
                        {
                            "type": "object",
                            "properties": {
                                "kind": { "const": "release" },
                                "subject": { "type": "string" }
                            },
                            "required": ["kind", "subject"]
                        },
                        {
                            "type": "object",
                            "properties": { "kind": { "const": "merge" } },
                            "required": ["kind"]
                        }
                    ]
                }
            }
        });
        assert_eq!(
            said(
                &schema,
                &serde_json::json!({ "forms": [{ "kind": "merge" }] })
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            said(
                &schema,
                &serde_json::json!({ "forms": [{ "kind": "relase" }] })
            ),
            vec![
                r#"/forms/0: {"kind":"relase"} is not a table with kind = "release" and subject or a table with kind = "merge""#
            ]
        );
        assert_eq!(
            said(
                &schema,
                &serde_json::json!({ "forms": [{ "kind": "release" }] })
            ),
            vec![
                r#"/forms/0: {"kind":"release"} is not a table with kind = "release" and subject or a table with kind = "merge""#
            ]
        );
        assert_eq!(
            said(
                &schema,
                &serde_json::json!({ "forms": [{ "kind": "release", "subject": 3 }] })
            ),
            vec!["/forms/0/subject: 3 is not a string"]
        );
    }

    #[test]
    fn a_oneof_that_more_than_one_form_fits_names_the_forms() {
        let schema = serde_json::json!({
            "type": "object",
            "properties": { "n": { "oneOf": [{ "type": "integer" }, { "type": "number" }] } }
        });
        assert_eq!(
            said(&schema, &serde_json::json!({ "n": 1.5 })),
            Vec::<String>::new()
        );
        assert_eq!(
            said(&schema, &serde_json::json!({ "n": 3 })),
            vec![
                "/n: 3 fits more than one of the forms an integer or a number; change it so it fits exactly one"
            ]
        );
    }

    #[test]
    fn a_form_that_cannot_be_named_keeps_a_generic_message_with_the_path() {
        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "none": { "oneOf": [{ "allOf": [{ "type": "integer" }] }, { "type": "string" }] },
                "many": { "oneOf": [{ "minLength": 1 }, { "type": "string" }] },
                "not": { "not": { "minLength": 3 } },
                "contains": { "type": "array", "contains": { "minimum": 10 } }
            }
        });
        assert_eq!(
            said(
                &schema,
                &serde_json::json!({ "none": "x", "not": "ab", "contains": [11] })
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            said(&schema, &serde_json::json!({ "none": true })),
            vec!["/none: true fits none of the forms this option allows"]
        );
        assert_eq!(
            said(&schema, &serde_json::json!({ "many": "x" })),
            vec![
                r#"/many: "x" fits more than one of the forms this option allows; it must fit exactly one"#
            ]
        );
        assert_eq!(
            said(&schema, &serde_json::json!({ "not": "abcd" })),
            vec![r#"/not: "abcd" is not allowed here"#]
        );
        assert_eq!(
            said(&schema, &serde_json::json!({ "contains": [1] })),
            vec!["/contains: [1] holds no item of the form this option needs"]
        );
    }

    #[test]
    fn not_const_type_required_keys_false_and_contains_say_what_to_write() {
        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "kind": { "const": "release" },
                "max": { "type": "integer" },
                "name": { "not": { "type": "integer" } },
                "old": false,
                "checks": { "type": "array", "contains": { "const": "files" } },
                "forms": { "type": "array", "items": { "type": "object", "required": ["kind"] } }
            },
            "additionalProperties": false,
            "not": { "required": ["legacy"] }
        });
        assert_eq!(
            said(
                &schema,
                &serde_json::json!({
                    "kind": "release", "max": 3, "name": "a", "checks": ["files"],
                    "forms": [{ "kind": "merge" }]
                })
            ),
            Vec::<String>::new()
        );
        let cases = [
            (
                serde_json::json!({ "kind": "draft" }),
                r#"/kind: "draft" is not "release", the only value allowed here"#,
            ),
            (
                serde_json::json!({ "max": "three" }),
                r#"/max: "three" is not an integer"#,
            ),
            (
                serde_json::json!({ "name": 3 }),
                "/name: 3 must not be an integer",
            ),
            (
                serde_json::json!({ "old": 1 }),
                "/old: 1 is not allowed here",
            ),
            (
                serde_json::json!({ "checks": ["branch"] }),
                r#"/checks: ["branch"] holds no item that is "files""#,
            ),
            (
                serde_json::json!({ "forms": [{}] }),
                "/forms/0: kind is required; set it",
            ),
        ];
        for (value, expected) in cases {
            assert_eq!(said(&schema, &value), vec![expected]);
        }
        let mut violations = said(&schema, &serde_json::json!({ "legacy": 1 }));
        violations.sort();
        assert_eq!(
            violations,
            vec![
                "sets legacy, which is not allowed here; remove it",
                "unknown key legacy; the keys are kind, max, name, old, checks and forms",
            ]
        );
        let closed = serde_json::json!({ "type": "object", "additionalProperties": false });
        assert_eq!(
            said(&closed, &serde_json::json!({ "a": 1, "b": 2 })),
            vec!["unknown keys a and b; this table takes no keys"]
        );
    }

    #[test]
    fn an_error_inside_then_or_else_names_the_if() {
        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "forms": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "if": { "properties": { "kind": { "const": "release" } }, "required": ["kind"] },
                        "then": { "required": ["subject"] }
                    }
                }
            },
            "if": { "required": ["template"] },
            "then": { "properties": { "template": { "type": "string" } } },
            "else": { "required": ["pattern"] }
        });
        assert_eq!(
            said(
                &schema,
                &serde_json::json!({ "pattern": "x", "forms": [{ "kind": "merge" }] })
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            said(
                &schema,
                &serde_json::json!({ "pattern": "x", "forms": [{ "kind": "release" }] })
            ),
            vec![
                r#"/forms/0: subject is required; set it, because /forms/0 is a table with kind = "release""#
            ]
        );
        assert_eq!(
            said(&schema, &serde_json::json!({})),
            vec!["pattern is required; set it, because template is not set"]
        );
        assert_eq!(
            said(&schema, &serde_json::json!({ "template": 3 })),
            vec!["/template: 3 is not a string, because template is set"]
        );
    }

    #[test]
    fn a_branch_lacking_a_required_key_does_not_fit_and_the_nearest_branch_speaks() {
        let schema = serde_json::json!({ "oneOf": [
            { "type": "object", "properties": { "a": { "type": "string" } }, "required": ["a"] },
            { "type": "object", "required": ["b"] }
        ] });
        assert_eq!(
            said(&schema, &serde_json::json!({ "a": "x" })),
            Vec::<String>::new()
        );
        assert_eq!(
            said(&schema, &serde_json::json!({ "a": 1 })),
            vec!["/a: 1 is not a string"]
        );
        // Two tables without required keys both fit: the first of the nearest speaks, and the
        // message never says the table is not a table.
        let two = serde_json::json!({ "oneOf": [
            { "type": "object", "properties": { "a": { "type": "string" } } },
            { "type": "object", "properties": { "b": { "type": "integer" } } }
        ] });
        assert_eq!(
            said(&two, &serde_json::json!({ "a": 1, "b": "x" })),
            vec!["/a: 1 is not a string"]
        );
        // The forms the value already has are not listed; with none left, the generic message.
        let held = serde_json::json!({ "anyOf": [
            { "type": "object", "not": { "required": ["a"] } },
            { "type": "string" }
        ] });
        assert_eq!(
            said(&held, &serde_json::json!({ "a": 1 })),
            vec![r#"{"a":1} is not a string"#]
        );
        let all_held = serde_json::json!({ "anyOf": [
            { "type": "object", "not": { "required": ["a"] } },
            { "type": "object", "not": { "required": ["b"] } }
        ] });
        assert_eq!(
            said(&all_held, &serde_json::json!({ "a": 1, "b": 2 })),
            vec![r#"{"a":1,"b":2} fits none of the forms this option allows"#]
        );
    }

    #[test]
    fn a_key_choice_names_keys_only_when_two_are_set() {
        // Branches that only require keys all pass for a value that is not a table.
        assert_eq!(
            said(&branch_name_schema(), &serde_json::json!("x")),
            vec![r#""x" is not a table"#]
        );
        let untyped =
            serde_json::json!({ "oneOf": [{ "required": ["a"] }, { "required": ["b"] }] });
        assert_eq!(
            said(&untyped, &serde_json::json!(3)),
            vec!["3 is not a table"]
        );
        let twice = serde_json::json!({ "oneOf": [{ "required": ["a"] }, { "required": ["a"] }] });
        assert_eq!(
            said(&twice, &serde_json::json!({ "a": 1 })),
            vec![
                r#"{"a":1} fits more than one of the forms this option allows; it must fit exactly one"#
            ]
        );
    }

    #[test]
    fn an_if_on_a_tag_is_named_only_when_the_tag_is_required() {
        let items = |item: Value| {
            serde_json::json!({
                "type": "object",
                "properties": { "forms": { "type": "array", "items": item } }
            })
        };
        let unrequired = items(serde_json::json!({
            "type": "object",
            "if": { "properties": { "kind": { "const": "release" } } },
            "then": { "required": ["subject"] }
        }));
        // The `if` holds for a table without kind, so "because it is a release form" may be false.
        assert_eq!(
            said(&unrequired, &serde_json::json!({ "forms": [{}] })),
            vec!["/forms/0: subject is required; set it"]
        );
        let beside = items(serde_json::json!({
            "type": "object",
            "required": ["kind"],
            "if": { "properties": { "kind": { "const": "release" } } },
            "then": { "required": ["subject"] }
        }));
        assert_eq!(
            said(
                &beside,
                &serde_json::json!({ "forms": [{ "kind": "release" }] })
            ),
            vec![
                r#"/forms/0: subject is required; set it, because /forms/0 is a table with kind = "release""#
            ]
        );
    }

    #[test]
    fn a_key_a_pattern_matches_is_known_and_the_patterns_are_named() {
        let schema = serde_json::json!({
            "type": "object",
            "properties": { "a": {} },
            "patternProperties": { "^x-": {} },
            "additionalProperties": false
        });
        assert_eq!(
            said(&schema, &serde_json::json!({ "a": 1, "x-y": 2 })),
            Vec::<String>::new()
        );
        assert_eq!(
            said(&schema, &serde_json::json!({ "a": 1, "x-y": 2, "b": 3 })),
            vec!["unknown key b; the keys are a and keys matching ^x-"]
        );
    }

    #[test]
    fn keys_named_like_keywords_are_read_as_keys() {
        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "if": { "type": "string" },
                "then": { "type": "string" },
                "else": { "type": "string" },
                "additionalProperties": false
            }
        });
        assert_eq!(
            said(
                &schema,
                &serde_json::json!({ "if": "a", "then": "b", "else": "c" })
            ),
            Vec::<String>::new()
        );
        for (value, expected) in [
            (serde_json::json!({ "if": 3 }), "/if: 3 is not a string"),
            (serde_json::json!({ "then": 3 }), "/then: 3 is not a string"),
            (serde_json::json!({ "else": 3 }), "/else: 3 is not a string"),
            (
                serde_json::json!({ "additionalProperties": 1 }),
                "/additionalProperties: 1 is not allowed here",
            ),
        ] {
            assert_eq!(said(&schema, &value), vec![expected]);
        }
    }

    #[test]
    fn naming_a_union_past_the_budget_is_the_generic_message() {
        let branches = |count: usize| -> Vec<Value> {
            (0..count)
                .map(|_| serde_json::json!({ "$ref": "#/$defs/S" }))
                .collect()
        };
        let union = |count: usize| {
            serde_json::json!({
                "properties": { "u": { "anyOf": branches(count) } },
                "$defs": { "S": { "type": "string" } }
            })
        };
        assert_eq!(
            said(&union(10), &serde_json::json!({ "u": 3 })),
            vec!["/u: 3 is not a string"]
        );
        assert_eq!(
            said(&union(300), &serde_json::json!({ "u": 3 })),
            vec!["/u: 3 fits none of the forms this option allows"]
        );
    }

    #[test]
    fn an_enum_of_only_null_says_null() {
        let schema = serde_json::json!({ "properties": { "n": { "enum": [null] } } });
        assert_eq!(
            said(&schema, &serde_json::json!({ "n": 3 })),
            vec!["/n: 3 is not null, the only value allowed here"]
        );
    }

    #[test]
    fn a_then_in_a_definition_keeps_its_if_and_a_ref_out_of_a_then_drops_it() {
        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "inside": { "$ref": "#/$defs/Inside" },
                "out": { "$ref": "#/$defs/Out" }
            },
            "$defs": {
                "Inside": { "type": "object", "if": { "required": ["a"] }, "then": { "required": ["b"] } },
                "Out": { "type": "object", "if": { "required": ["a"] }, "then": { "$ref": "#/$defs/B" } },
                "B": { "required": ["b"] }
            }
        });
        // The canonical location is inside the definition's own `then`: the clause stays.
        assert_eq!(
            said(&schema, &serde_json::json!({ "inside": { "a": 1 } })),
            vec!["/inside: b is required; set it, because a is set at /inside"]
        );
        // The canonical location is `B`, which does not show the `then` that reached it: dropped.
        assert_eq!(
            said(&schema, &serde_json::json!({ "out": { "a": 1 } })),
            vec!["/out: b is required; set it"]
        );
    }

    #[test]
    fn a_long_table_is_shown_by_its_keys() {
        let schema = serde_json::json!({ "oneOf": [{ "type": "string" }, { "type": "integer" }] });
        assert_eq!(
            said(
                &schema,
                &serde_json::json!({ "first": "a long value", "second": "another long value", "third": 3 })
            ),
            vec!["a table of first, second and third is not a string or an integer"]
        );
    }

    #[test]
    fn a_sync_state_key_of_the_earlier_layout_is_no_key_of_this_one() {
        let commit = "c".repeat(40);
        let configuration = Sha256Sum::from_digest(&[1; 32]);
        // Before, each run-dependent answer was stored under the configuration's hash and the
        // outputs', here none, both under the name `configuration`.
        let run = format!("{}\0", configuration.as_str());
        let run = Sha256Sum::from_digest(&Sha256::digest(run.as_bytes()));
        let earlier = answer_key(&commit, "", Some((CONFIGURATION, &run)));
        let keys = [
            answer_key(&commit, "", None),
            answer_key(&commit, "", Some((CONFIGURATION, &configuration))),
            answer_key(&commit, "", Some((OUTPUTS, &run))),
        ];
        assert!(!keys.contains(&earlier));
        assert!(keys[0] != keys[1] && keys[1] != keys[2] && keys[0] != keys[2]);
    }

    #[test]
    fn what_sync_state_compiles_counts_as_compiled() {
        let mut loads = Loads {
            from_cache: 1,
            compiled: 2,
            compiling: Duration::from_millis(300),
            ..Loads::default()
        };
        loads.add_for_sync_state(&Loads {
            from_cache: 3,
            compiled: 4,
            compiling: Duration::from_millis(5000),
            ..Loads::default()
        });
        loads.add_for_sync_state(&Loads {
            from_cache: 5,
            ..Loads::default()
        });
        assert_eq!(
            loads,
            Loads {
                from_cache: 9,
                compiled: 6,
                compiling: Duration::from_millis(5300),
                for_sync_state: 12,
                ..Loads::default()
            }
        );
    }

    #[test]
    fn a_sync_state_a_run_reads_counts_as_used() {
        let directory = tempfile::tempdir().expect("cache");
        let cache = Cache::at(directory.path());
        let key = Sha256Sum::from_digest(&[7; 32]);
        let mut temporary = cache.temporary().expect("temporary");
        temporary
            .file()
            .write_all(b"\x01produced\0")
            .expect("write");
        let file = cache
            .insert_answer(temporary, SYNC_STATE, &key)
            .expect("insert");
        crate::cache::used_days_ago(&file, 40);
        assert_eq!(
            crate::cache::older_than_30(&cache),
            std::slice::from_ref(&file)
        );

        let (tag, state) = stored(&cache, &key).expect("read").expect("stored");
        assert_eq!((tag, state.produced), (1, vec!["produced".to_owned()]));
        assert_eq!(
            crate::cache::older_than_30(&cache),
            Vec::<PathBuf>::new(),
            "the run read the state"
        );
    }
}
