//! `node/peer-versions`: every package a lockfile installs has its peers, in the versions it asks
//! for. An install with `legacy-peer-deps` or `--force` passes without them, and says nothing.

use std::collections::{BTreeMap, BTreeSet};

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Error, Result, Rule, Run, Scope, Tree};
use globset::{GlobBuilder, GlobMatcher};

use crate::json::{self, Value};
use crate::peer_range::{Range, Version};
use crate::repo::{self, directory, file_name, join, normalize};
use crate::yaml;

#[derive(Debug, Default)]
pub(crate) struct PeerVersions;

/// The options of `node/peer-versions`.
#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(
    crate = "gate_sdk::serde",
    deny_unknown_fields,
    rename_all = "kebab-case"
)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Options {
    /// Lockfiles the rule leaves out, such as a test's fixtures: globs relative to the repository
    /// root, whose `*` does not cross `/`.
    #[serde(default)]
    pub ignore: Vec<String>,
}

/// The lockfiles of npm.
const NPM: [&str; 2] = ["package-lock.json", "npm-shrinkwrap.json"];
/// The lockfile of pnpm.
const PNPM: &str = "pnpm-lock.yaml";
/// The lockfiles whose peers the rule does not read, with the tool that writes each.
const OTHERS: [(&str, &str); 3] = [
    ("yarn.lock", "Yarn"),
    ("bun.lock", "Bun"),
    ("bun.lockb", "Bun"),
];
/// What the rule reads, as `unread` names it.
const READS: &str = "the rule reads package-lock.json and npm-shrinkwrap.json of lockfileVersion 2 \
                     and 3 (npm 7 and later) and pnpm-lock.yaml of lockfileVersion 6 and 9 (pnpm 8 \
                     and later); install with one of these, or name the file in the rule's option \
                     ignore";

/// The sections of a project that install packages, in both formats.
const INSTALLS: [&str; 3] = ["dependencies", "devDependencies", "optionalDependencies"];

/// One peer that an installed package asks for.
struct Peer {
    /// The package that asks, and its version.
    package: String,
    version: String,
    /// The line of the lockfile that writes the range.
    line: usize,
    name: String,
    range: String,
    optional: bool,
    found: Found,
}

/// What is locked where the package looks for its peer.
#[derive(Clone, Eq, Ord, PartialEq, PartialOrd)]
enum Found {
    Nothing,
    /// A package whose version the lockfile does not say.
    Unversioned,
    Version(String),
}

/// What a lockfile holds for the rule.
enum Lockfile {
    Peers(Vec<Peer>),
    /// Peers the rule does not read; what the file is.
    Unread(String),
    /// Nothing under this section, though the project has dependencies.
    Incomplete(&'static str),
}

impl Rule for PeerVersions {
    type Options = Options;
    const NAME: &'static str = "peer-versions";
    const TITLE: &'static str = "Every locked package has its peers, in the versions it asks for";
    const ASPECTS: &'static [&'static str] = &["missing", "version", "unread", "stale-ignore"];
    const SCOPE: Scope = Scope::Repository;

    fn check(&self, run: &mut Run<'_, Options>) -> Result<()> {
        let globs = globs(&run.options().ignore)?;
        let tree = run.tree();
        let mut used = vec![false; globs.len()];
        for path in tree.paths() {
            let name = file_name(&path);
            let other = OTHERS.iter().find(|(file, _)| *file == name);
            if (!NPM.contains(&name) && name != PNPM && other.is_none())
                || path.split('/').any(|segment| segment == "node_modules")
            {
                continue;
            }
            let mut ignored = false;
            for (glob, used) in globs.iter().zip(&mut used) {
                if glob.is_match(&path) {
                    *used = true;
                    ignored = true;
                }
            }
            if ignored {
                continue;
            }
            let lockfile = if let Some((_, tool)) = other {
                Lockfile::Unread(format!("a lockfile of {tool}"))
            } else if name == PNPM {
                pnpm(&tree, &path)?
            } else {
                npm(&tree, &path)?
            };
            let (message, help) = match lockfile {
                Lockfile::Peers(peers) => {
                    judge(run, &path, &peers);
                    continue;
                }
                Lockfile::Unread(what) => (
                    format!(
                        "{path} is {what}, whose peer ranges this rule does not read, so its \
                         peers are not checked"
                    ),
                    READS,
                ),
                Lockfile::Incomplete(section) => (
                    format!(
                        "{path} has nothing under {section}, though its project has \
                         dependencies, so their peers are not checked"
                    ),
                    "install again, so that the package manager writes the whole lockfile, and \
                     commit it, or name the file in the rule's option ignore",
                ),
            };
            crate::report(run.report(), "unread", (&path, None), name, message, help);
        }
        stale(run, &tree, &used);
        Ok(())
    }
}

/// The globs of `ignore`.
fn globs(patterns: &[String]) -> Result<Vec<GlobMatcher>> {
    let mut seen = BTreeSet::new();
    let mut globs = Vec::new();
    for pattern in patterns {
        if pattern.trim().is_empty() {
            return Err(Error::config(
                "node/peer-versions option ignore: a glob is empty; remove it",
            ));
        }
        if !seen.insert(pattern) {
            return Err(Error::config(format!(
                "node/peer-versions option ignore: \"{pattern}\" is listed twice; list it once"
            )));
        }
        let glob = GlobBuilder::new(pattern)
            .literal_separator(true)
            .build()
            .map_err(|error| {
                Error::config(format!(
                    "node/peer-versions option ignore: \"{pattern}\" is not a glob ({error}); \
                     write one relative to the repository root, such as \
                     \"tests/fixtures/**/package-lock.json\""
                ))
            })?;
        globs.push(glob.compile_matcher());
    }
    Ok(globs)
}

/// `stale-ignore`: a glob of `ignore` that leaves no lockfile out, where the options are written.
///
/// Without an options file that is the root `gate.toml`, which alone can hold the options of a
/// repository-scope rule. The host names no configuration file for the repository's call when the
/// root is itself a project, but the file is there.
fn stale(run: &mut Run<'_, Options>, tree: &Tree<'_>, used: &[bool]) {
    let file = run
        .options_file()
        .or(run.config_file())
        .unwrap_or("gate.toml")
        .to_owned();
    let text = tree.text(&file).unwrap_or_default();
    let patterns = run.options().ignore.clone();
    for (pattern, _) in patterns.iter().zip(used).filter(|(_, used)| !**used) {
        // The glob as a whole string first: a longer glob, or a comment, can hold its text too.
        let quoted = [format!("\"{pattern}\""), format!("'{pattern}'")];
        let line = text
            .lines()
            .position(|line| {
                !line.trim_start().starts_with('#')
                    && quoted.iter().any(|quoted| line.contains(quoted))
            })
            .or_else(|| {
                text.lines()
                    .position(|line| line.contains(pattern.as_str()))
            });
        crate::report(
            run.report(),
            "stale-ignore",
            (&file, line.map(|index| index + 1)),
            pattern,
            format!("the glob \"{pattern}\" in ignore of node/peer-versions matches no lockfile"),
            "remove the glob, or correct it to the lockfile it leaves out",
        );
    }
}

/// `missing` and `version`: one finding per package version, peer and version found.
fn judge(run: &mut Run<'_, Options>, path: &str, peers: &[Peer]) {
    let mut seen = BTreeSet::new();
    for peer in peers {
        let Peer {
            package,
            version,
            line,
            name,
            range,
            optional,
            found,
        } = peer;
        let (aspect, message, help) = match found {
            Found::Nothing if !optional => (
                "missing",
                format!(
                    "{path} locks {package} {version} without its peer {name}, which it asks for \
                     in \"{range}\""
                ),
                format!(
                    "install {name} in \"{range}\" beside {package} and commit the lockfile; \
                     legacy-peer-deps and --force hide a missing peer, they do not install it"
                ),
            ),
            Found::Version(locked) if !meets(locked, range) => (
                "version",
                format!(
                    "{path} locks {name} {locked}, but its peer range in {package} {version} is \
                     \"{range}\""
                ),
                format!(
                    "install {name} in \"{range}\", or a version of {package} that accepts \
                     {name} {locked}, and commit the lockfile"
                ),
            ),
            _ => continue,
        };
        if seen.insert((package, version, name, found)) {
            crate::report(
                run.report(),
                aspect,
                (path, Some(*line)),
                &format!("{package}>{name}"),
                message,
                &help,
            );
        }
    }
}

/// Whether version `locked` is in `range`. A specifier that is not a range, and a version that is
/// not one, are not judged.
fn meets(locked: &str, range: &str) -> bool {
    match (Range::of(range), Version::parse(locked)) {
        (Some(range), Some(version)) => range.admits(&version),
        _ => true,
    }
}

/// The version the project in `place` has in its tracked `package.json`.
fn project(tree: &Tree<'_>, place: &str) -> Result<Found> {
    let Some(place) = normalize(place) else {
        return Ok(Found::Unversioned);
    };
    let manifest = repo::read_json(tree, &join(&place, "package.json"))?;
    Ok(manifest
        .as_ref()
        .and_then(|manifest| repo::string_member(manifest, "version"))
        .map_or(Found::Unversioned, |(version, _)| {
            Found::Version(version.to_owned())
        }))
}

/// Whether a project's entry or `package.json` lists a dependency to install.
fn depends(project: &json::Node) -> bool {
    INSTALLS.iter().any(|section| {
        project
            .get(section)
            .is_some_and(|listed| !listed.members().is_empty())
    })
}

/// npm's lockfile: `packages` maps each place in the tree (`node_modules/a/node_modules/b`) to the
/// package there, with its peers.
fn npm(tree: &Tree<'_>, path: &str) -> Result<Lockfile> {
    let Some(document) = repo::read_json(tree, path)? else {
        return Ok(Lockfile::Peers(Vec::new()));
    };
    let version = document.get("lockfileVersion").map(json::Node::render);
    match version.as_deref() {
        Some("2" | "3") => {}
        Some(version) => {
            return Ok(Lockfile::Unread(format!(
                "an npm lockfile of lockfileVersion {version}"
            )));
        }
        None => {
            return Ok(Lockfile::Unread(
                "an npm lockfile without a lockfileVersion".to_owned(),
            ));
        }
    }
    let packages = document
        .get("packages")
        .map(json::Node::members)
        .unwrap_or_default();
    if !packages
        .iter()
        .any(|member| member.key.contains("node_modules/"))
    {
        let mut expected =
            depends(&document) || packages.iter().any(|member| depends(&member.value));
        if !expected && packages.is_empty() {
            // Nothing in the lockfile names the project's dependencies; its package.json does.
            expected = repo::read_json(tree, &join(directory(path), "package.json"))?
                .is_some_and(|manifest| depends(&manifest));
        }
        if expected {
            return Ok(Lockfile::Incomplete("packages"));
        }
    }
    let places: BTreeMap<&str, &json::Node> = packages
        .iter()
        .map(|member| (member.key.as_str(), &member.value))
        .collect();
    let mut peers = Vec::new();
    for member in packages {
        let (place, entry) = (member.key.as_str(), &member.value);
        let Some(folder) = installed(place) else {
            continue;
        };
        let text = |key| repo::string_member(entry, key).map(|(text, _)| text);
        let meta = entry.get("peerDependenciesMeta");
        for peer in entry
            .get("peerDependencies")
            .map(json::Node::members)
            .unwrap_or_default()
        {
            // A name the package also depends on is its dependency; npm drops the peer.
            let own = ["dependencies", "optionalDependencies"]
                .iter()
                .any(|section| {
                    entry
                        .get(section)
                        .is_some_and(|own| own.get(&peer.key).is_some())
                });
            if own {
                continue;
            }
            peers.push(Peer {
                package: text("name").unwrap_or(folder).to_owned(),
                version: text("version").unwrap_or("without a version").to_owned(),
                line: peer.line,
                name: peer.key.clone(),
                range: peer.value.as_str().unwrap_or_default().to_owned(),
                optional: meta
                    .and_then(|meta| meta.get(&peer.key))
                    .and_then(|meta| meta.get("optional"))
                    .and_then(json::Node::as_bool)
                    == Some(true),
                found: npm_peer(tree, directory(path), &places, place, &peer.key)?,
            });
        }
    }
    Ok(Lockfile::Peers(peers))
}

/// The name of the package installed at `place`; `None` for a project of the repository.
fn installed(place: &str) -> Option<&str> {
    let at = place.rfind("node_modules/")?;
    let name = &place[at + "node_modules/".len()..];
    let segments = name.split('/').count();
    let expected = if name.starts_with('@') { 2 } else { 1 };
    ((at == 0 || place[..at].ends_with('/')) && segments == expected).then_some(name)
}

/// What the package at `place` loads as `peer`: the nearest `node_modules/<peer>`, going up.
fn npm_peer(
    tree: &Tree<'_>,
    root: &str,
    places: &BTreeMap<&str, &json::Node>,
    place: &str,
    peer: &str,
) -> Result<Found> {
    let mut at = place;
    let entry = loop {
        if let Some(entry) = places.get(join(at, &format!("node_modules/{peer}")).as_str()) {
            break *entry;
        }
        if at.is_empty() {
            return Ok(Found::Nothing);
        }
        at = directory(at);
    };
    let version = |entry: &json::Node| {
        repo::string_member(entry, "version").map(|(version, _)| Found::Version(version.to_owned()))
    };
    if let Some(found) = version(entry) {
        return Ok(found);
    }
    // A link to a project: its own entry says the version, else its package.json.
    match repo::string_member(entry, "resolved") {
        Some((target, _))
            if entry.get("link").map(|link| &link.value) == Some(&Value::Bool(true)) =>
        {
            match places.get(target).and_then(|project| version(project)) {
                Some(found) => Ok(found),
                None => project(tree, &join(root, target)),
            }
        }
        _ => Ok(Found::Unversioned),
    }
}

/// pnpm's lockfile. In 9, `packages` maps `<name>@<version>` to the peers it asks for, and
/// `snapshots` maps it, once per set of peers (`a@1.0.0(b@2.0.0)`), to what it got. In 6,
/// `packages` holds both, under `/<name>@<version>(...)`.
fn pnpm(tree: &Tree<'_>, path: &str) -> Result<Lockfile> {
    let Some(bytes) = tree.bytes(path) else {
        return Ok(Lockfile::Peers(Vec::new()));
    };
    let text = String::from_utf8(bytes)
        .map_err(|_| Error::new(format!("{path} is not UTF-8 text; save it as UTF-8")))?;
    let document = yaml::parse_last(&text)
        .map_err(|message| Error::new(format!("{path} is not YAML ({message}); fix it")))?;
    let Some(version) = document.get("lockfileVersion").and_then(yaml::Node::scalar) else {
        return Ok(Lockfile::Unread(
            "a pnpm lockfile without a lockfileVersion".to_owned(),
        ));
    };
    let resolved = match version.split('.').next() {
        Some("6") => "packages",
        Some("9") => "snapshots",
        _ => {
            return Ok(Lockfile::Unread(format!(
                "a pnpm lockfile of lockfileVersion {version}"
            )));
        }
    };
    if let Some(section) = empty_section(&document, resolved) {
        return Ok(Lockfile::Incomplete(section));
    }
    let packages: BTreeMap<&str, &yaml::Node> = entries(document.get("packages")).collect();
    let projects: BTreeSet<String> = entries(document.get("importers"))
        .filter_map(|(place, _)| normalize(place))
        .collect();
    let mut peers = Vec::new();
    for (key, variant) in entries(document.get(resolved)) {
        let Some(entry) = packages
            .get(key)
            .or_else(|| packages.get(without_peers(key)))
        else {
            continue;
        };
        let Some(ranges) = entry.get("peerDependencies").and_then(yaml::Node::mapping) else {
            continue;
        };
        let place = local(entry);
        // A project of the workspace, installed as a copy (`injected`), is still a project.
        if place
            .and_then(normalize)
            .is_some_and(|place| projects.contains(&place))
        {
            continue;
        }
        let (package, version) = split(without_peers(key));
        let package = scalar(entry, "name").unwrap_or(package);
        let version = match (scalar(entry, "version"), place) {
            (Some(version), _) => version.to_owned(),
            (None, Some(place)) => match project(tree, &join(directory(path), place))? {
                Found::Version(version) => version,
                _ => format!("file:{place}"),
            },
            (None, None) => version.to_owned(),
        };
        let meta = entry.get("peerDependenciesMeta");
        for (peer, range) in ranges {
            let Some(name) = peer.scalar() else {
                continue;
            };
            let reference = ["dependencies", "optionalDependencies"]
                .iter()
                .find_map(|section| variant.get(section).and_then(|got| scalar(got, name)));
            peers.push(Peer {
                package: package.to_owned(),
                version: version.clone(),
                line: peer.line,
                name: name.to_owned(),
                range: range.scalar().unwrap_or_default().to_owned(),
                optional: meta
                    .and_then(|meta| meta.get(name))
                    .and_then(|meta| scalar(meta, "optional"))
                    == Some("true"),
                found: match reference {
                    Some(reference) => {
                        pnpm_peer(tree, directory(path), &packages, name, reference)?
                    }
                    None => Found::Nothing,
                },
            });
        }
    }
    Ok(Lockfile::Peers(peers))
}

/// The section of a pnpm lockfile that holds nothing though its project has dependencies.
/// `resolved` is the section that says what each package got.
fn empty_section(document: &yaml::Node, resolved: &'static str) -> Option<&'static str> {
    let empty = |section: &str| entries(document.get(section)).next().is_none();
    let sections = ["packages", resolved];
    let section = sections.into_iter().find(|section| empty(section))?;
    // A dependency on a project of the workspace is a link, which has no entry in the sections.
    let installs = |project: &yaml::Node| {
        INSTALLS.iter().any(|section| {
            entries(project.get(section)).any(|(_, dependency)| {
                dependency
                    .scalar()
                    .or_else(|| scalar(dependency, "version"))
                    .is_none_or(|version| !version.starts_with("link:"))
            })
        })
    };
    (sections.into_iter().any(|section| !empty(section))
        || installs(document)
        || entries(document.get("importers")).any(|(_, project)| installs(project)))
    .then_some(section)
}

/// The directory a package was installed from (`file:<directory>`, or a project of the workspace
/// that is `injected`), relative to the lockfile's; pnpm records no version for one.
fn local(entry: &yaml::Node) -> Option<&str> {
    entry
        .get("resolution")
        .and_then(|resolution| scalar(resolution, "directory"))
}

/// The version `reference` names: a version, a key of `packages` (an alias, a tarball, a git
/// commit, a directory), or `link:` and a project's directory relative to the lockfile's.
fn pnpm_peer(
    tree: &Tree<'_>,
    root: &str,
    packages: &BTreeMap<&str, &yaml::Node>,
    name: &str,
    reference: &str,
) -> Result<Found> {
    if let Some(target) = reference.strip_prefix("link:") {
        return project(tree, &join(root, target));
    }
    let bare = without_peers(reference);
    let entry = [reference, bare, &format!("{name}@{bare}")]
        .iter()
        .find_map(|key| packages.get(*key));
    let recorded = entry.and_then(|entry| scalar(entry, "version"));
    if recorded.is_none()
        && let Some(place) = entry.and_then(|entry| local(entry))
    {
        return project(tree, &join(root, place));
    }
    let version = recorded
        .or_else(|| Version::parse(bare).map(|_| bare))
        .unwrap_or_else(|| split(bare).1);
    Ok(if Version::parse(version).is_some() {
        Found::Version(version.to_owned())
    } else {
        Found::Unversioned
    })
}

/// The entries of a mapping whose keys are scalars.
fn entries(node: Option<&yaml::Node>) -> impl Iterator<Item = (&str, &yaml::Node)> {
    node.and_then(yaml::Node::mapping)
        .unwrap_or_default()
        .iter()
        .filter_map(|(key, value)| key.scalar().map(|key| (key, value)))
}

fn scalar<'n>(node: &'n yaml::Node, key: &str) -> Option<&'n str> {
    node.get(key).and_then(yaml::Node::scalar)
}

/// `key` without its set of peers: `a@1.0.0` of `a@1.0.0(b@2.0.0)`.
fn without_peers(key: &str) -> &str {
    key.split_once('(').map_or(key, |(key, _)| key)
}

/// The name and the version of `<name>@<version>`, with or without a leading `/`.
fn split(key: &str) -> (&str, &str) {
    let key = key.strip_prefix('/').unwrap_or(key);
    // A scoped name starts with `@`, so the search starts after the first character.
    match key.char_indices().skip(1).find(|(_, c)| *c == '@') {
        Some((at, _)) => (&key[..at], &key[at + 1..]),
        None => (key, ""),
    }
}
