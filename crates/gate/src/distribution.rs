//! `gate init`, `gate lock` and `gate cache prune`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use gate_host::cache::{Bounds, Cache, Entry, Reason, Sha256Sum};
use gate_host::config::PluginName;
use gate_host::lock::{self, Guard, LOCK_FILE, Lock, Pin, Wanted};
use gate_host::{Error, Fetcher, Git, Workspace, files};

/// The launcher `gate init` writes to `bin/gate`.
pub const LAUNCHER: &str = include_str!("launcher.sh");

/// Where the launcher goes, relative to the repository root.
pub const LAUNCHER_PATH: &str = "bin/gate";

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What `gate lock` was asked.
#[derive(Debug, Default)]
pub struct LockRequest {
    /// Each `--set <name>=<url>`, in order.
    pub set: Vec<String>,
    /// Each `--file <path>`: the built plugin the `--set` at the same place pins.
    pub file: Vec<PathBuf>,
    /// `--plugin` overrides, which `gate lock` refuses.
    pub overrides: Vec<String>,
}

/// `gate lock`: resolves what the configuration declares into `gate.lock`, or, with `--set` and
/// `--file`, pins plugins to local builds under their future release URLs: each build's sha256
/// goes into its pin and its bytes into the cache, where `gate check` finds them.
///
/// # Errors
/// Fails with an override, on a configuration error, and when a release cannot be resolved.
pub fn lock(request: &LockRequest) -> Result<String, Error> {
    if let Some(first) = request.overrides.first() {
        return Err(Error::config(format!(
            "gate lock refuses --plugin {first}: an override replaces a plugin for one gate check run and never enters gate.lock; pin the build under its release URL with gate lock --set <name>=<url> --file <path>"
        )));
    }
    let workspace = lock::open_to_lock(Path::new("."), lock::CORE_VERSION)?;
    let root = workspace.snapshot().git().root().to_path_buf();
    let wanted = Wanted::of(&workspace);

    if !request.set.is_empty() {
        return set(&workspace, &root, &wanted, request);
    }

    let mut text = String::new();
    let _guard = Guard::take(workspace.snapshot().git())?;
    let existing = match Lock::read(&root) {
        Ok(existing) => existing,
        Err(error) => {
            let _ = writeln!(
                text,
                "the old {LOCK_FILE} is unreadable ({}); resolving everything again",
                error.message()
            );
            None
        }
    };
    let fetcher = Fetcher::from_env()?;
    let resolution = lock::resolve(&wanted, existing.as_ref(), &fetcher)?;
    resolution.lock.write(&root)?;
    for (verb, items) in [
        ("resolved", &resolution.resolved),
        ("kept", &resolution.kept),
        ("removed", &resolution.removed),
    ] {
        for item in items {
            let _ = writeln!(text, "{verb} {item}");
        }
    }
    let _ = writeln!(text, "wrote {LOCK_FILE}");
    text.push_str(&untracked(&workspace));
    Ok(text)
}

/// `gate lock --set <name>=<url> --file <path>`, once or more: every pin is checked before any
/// build enters the cache or `gate.lock` is written.
fn set(
    workspace: &Workspace,
    root: &Path,
    wanted: &Wanted,
    request: &LockRequest,
) -> Result<String, Error> {
    if request.set.len() != request.file.len() {
        return Err(Error::config(format!(
            "--set is given {} times and --file {} times; give each --set its own --file, in the same order",
            request.set.len(),
            request.file.len()
        )));
    }
    let mut pins: Vec<(PluginName, Pin, &Path)> = Vec::new();
    for (set, file) in request.set.iter().zip(&request.file) {
        let (name, url) = set.split_once('=').ok_or_else(|| {
            Error::config(format!(
                "--set {set:?} is not <name>=<url>; for example house=https://github.com/acme/rules/releases/download/plugin-house-v1.3.0/house.wasm"
            ))
        })?;
        let name = PluginName::try_from(name.to_owned()).map_err(Error::config)?;
        if pins.iter().any(|(pinned, _, _)| *pinned == name) {
            return Err(Error::config(format!(
                "--set names plugin {name} twice; give each plugin one --set"
            )));
        }
        let sha256 = gate_host::cache::hash_file(file)
            .map_err(|error| Error::environment(format!("--file: {}", error.message())))?;
        let pin = Pin {
            url: url.to_owned(),
            sha256,
        };
        pins.push((name, pin, file.as_path()));
    }

    // The files are hashed before the guard is taken and again under it, before any build is
    // admitted, so a build that changes while this run waits is refused. Every check first:
    // nothing enters the cache or gate.lock while a pin is refused.
    let _guard = Guard::take(workspace.snapshot().git())?;
    let mut locked = Lock::read(root)?;
    for (name, pin, _) in &pins {
        locked = Some(lock::set(wanted, locked, name, pin.clone())?);
    }
    let changed = |file: &Path, sha256: &Sha256Sum, now: &Sha256Sum| {
        Error::environment(format!(
            "--file {} changed while gate read it (sha256 {sha256}, then {now}); gate.lock is unchanged: run gate lock --set again once the build has finished",
            file.display()
        ))
    };
    for (_, pin, file) in &pins {
        let now = gate_host::cache::hash_file(file)
            .map_err(|error| Error::environment(format!("--file: {}", error.message())))?;
        if now != pin.sha256 {
            return Err(changed(file, &pin.sha256, &now));
        }
    }
    let cache = Cache::from_env()?;
    let mut text = String::new();
    for (name, pin, file) in &pins {
        let admitted = cache.admit(file)?;
        if admitted != pin.sha256 {
            return Err(changed(file, &pin.sha256, &admitted));
        }
        let _ = writeln!(
            text,
            "{LOCK_FILE}: pinned {name} to {} sha256 {} from {}, now in the cache",
            pin.url,
            pin.sha256,
            file.display()
        );
    }
    if let Some(locked) = locked {
        locked.write(root)?;
    }
    text.push_str(&untracked(workspace));
    Ok(text)
}

fn untracked(workspace: &Workspace) -> String {
    if workspace.snapshot().contains(LOCK_FILE) {
        String::new()
    } else {
        format!("gate reads tracked files only; run git add {LOCK_FILE}\n")
    }
}

/// `gate init`: writes a starting `gate.toml` when there is none, the launcher `bin/gate`, and
/// `gate.lock`.
///
/// # Errors
/// Fails outside a git repository, when a file cannot be written, and when the core's release
/// cannot be resolved.
pub fn init() -> Result<String, Error> {
    let git = Git::discover(Path::new("."))?;
    let root = git.root().to_path_buf();
    let mut text = String::new();

    let config = root.join("gate.toml");
    let fresh = !config.exists();
    if fresh {
        files::replace(&config, starting_config().as_bytes())?;
        text.push_str("wrote gate.toml\n");
    }

    let launcher = root.join(LAUNCHER_PATH);
    if std::fs::read_to_string(&launcher).is_ok_and(|current| current == LAUNCHER) {
        text.push_str("kept bin/gate\n");
    } else {
        if let Some(directory) = launcher.parent() {
            std::fs::create_dir_all(directory).map_err(|error| {
                Error::environment(format!("cannot create {}: {error}", directory.display()))
            })?;
        }
        // Replaced, never written in place: a launcher that runs meanwhile reads the old file
        // or the new one, and the new one is executable before it appears.
        files::replace_executable(&launcher, LAUNCHER.as_bytes())?;
        text.push_str("wrote bin/gate\n");
    }

    // A fresh gate.toml is not tracked yet, so its only pin is the core.
    let wanted = if fresh {
        Wanted::core(VERSION)
    } else {
        Wanted::of(&lock::open_to_lock(&root, lock::CORE_VERSION)?)
    };
    let _guard = Guard::take(&git)?;
    let existing = Lock::read(&root).ok().flatten();
    let resolution = lock::resolve(&wanted, existing.as_ref(), &Fetcher::from_env()?)?;
    resolution.lock.write(&root)?;
    let _ = writeln!(text, "wrote {LOCK_FILE}: core {}", wanted.core);
    text.push_str("commit them: git add gate.toml gate.lock bin/gate\n");
    Ok(text)
}

fn starting_config() -> String {
    format!(
        r#"#:schema https://github.com/ElsiKora/Gate/releases/download/v{VERSION}/gate.schema.json

[gate]
version = "{VERSION}"

# Add plugins and turn their rules on, then run bin/gate lock. For example, branch names and
# commit messages as ElsiKora's linters check them (main names your main branch):
#
# [plugins]
# git = {{ source = "ElsiKora/Gate:git@{VERSION}", options = {{ main = ["refs/remotes/origin/main", "refs/heads/main"] }} }}
#
# [rules]
# "git/branch-name" = {{ level = "error", options = {{ template = ":type/:ticket-:name" }} }}
# "git/commit-message" = "error"
"#
    )
}

/// `gate cache prune`: lists, or with `yes` removes, the cache entries no `gate.lock` of the given
/// repositories (every worktree of each) pins, the derived entries nothing can use, and those the
/// bounds remove. With `yes` it first takes the `gate.lock` guard of each of those worktrees and
/// holds them until it has removed its entries.
///
/// # Errors
/// Fails when a repository or a lock cannot be read, or an entry cannot be removed.
pub fn prune(repositories: &[PathBuf], bounds: &Bounds, yes: bool) -> Result<String, Error> {
    let current = [PathBuf::from(".")];
    let repositories = if repositories.is_empty() {
        &current[..]
    } else {
        repositories
    };
    // A removal holds every worktree's guard from the first lock read to the last removal, so a
    // `gate lock` that has admitted a blob has written its pin before prune reads the locks.
    let _guards = if yes {
        Guard::take_worktrees(repositories).map_err(|error| {
            Error::environment(format!("{}; nothing was pruned", error.message()))
        })?
    } else {
        Vec::new()
    };
    let mut pinned = lock::Pinned::default();
    for repository in repositories {
        lock::pinned_in(repository, &mut pinned)?;
    }
    let referenced = &pinned.checksums;
    let locks = &pinned.files;

    let cache = Cache::from_env()?;
    let plan = cache.plan(referenced, &pinned.plugins, bounds)?;
    let entries = &plan.entries;
    let mut text = format!(
        "{} pinned by {} {}; cache {}\n",
        plural(referenced.len(), "entry", "entries"),
        locks.len(),
        if locks.len() == 1 { "lock" } else { "locks" },
        cache.root().display()
    );
    if locks.is_empty() {
        text.push_str("no gate.lock was found: every entry counts as unreferenced\n");
    }
    let total: u64 = entries.iter().map(|entry| entry.bytes).sum();
    if let Some(max) = plan.over {
        let _ = writeln!(
            text,
            "the cache stays at {}, over --max-size {}: what is left is pinned downloads, modules/ and files in use, which no bound removes",
            size(plan.left),
            size(max)
        );
    }
    if entries.is_empty() {
        text.push_str("nothing to remove\n");
        return Ok(text);
    }
    let verb = if yes { "removed" } else { "would remove" };
    let _ = writeln!(
        text,
        "{verb} {}, {}:",
        plural(entries.len(), "entry", "entries"),
        size(total)
    );
    for entry in entries {
        let _ = writeln!(
            text,
            "  {}  {}  {}",
            relative(&cache, entry),
            size(entry.bytes),
            why(entry.reason)
        );
    }
    if yes {
        cache.remove(entries)?;
    } else {
        text.push_str("run gate cache prune --yes to remove them\n");
    }
    Ok(text)
}

fn why(reason: Reason) -> String {
    match reason {
        Reason::Unpinned => "no lock pins it".to_owned(),
        Reason::Stale => "left by a run that stopped".to_owned(),
        Reason::Unnamed => "no stored answer names it".to_owned(),
        Reason::OldFormat => "an older results format".to_owned(),
        Reason::Older(days) => format!(
            "last used more than {} ago",
            plural(usize::try_from(days).unwrap_or(usize::MAX), "day", "days")
        ),
        Reason::OlderAnswers { removed, of, days } => format!(
            "{removed} of {}, last used more than {} ago; the file stays with the others",
            plural(of, "answer", "answers"),
            plural(usize::try_from(days).unwrap_or(usize::MAX), "day", "days")
        ),
        Reason::OverSize(max) => format!("least recently used, over --max-size {}", size(max)),
    }
}

fn relative(cache: &Cache, entry: &Entry) -> String {
    entry
        .path
        .strip_prefix(cache.root())
        .unwrap_or(&entry.path)
        .display()
        .to_string()
}

fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

fn size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KiB", "MiB", "GiB", "TiB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes;
    let mut unit = 0;
    while value >= 1024 * 1024 && unit + 1 < UNITS.len() {
        value /= 1024;
        unit += 1;
    }
    let tenths = value * 10 / 1024;
    format!("{}.{} {}", tenths / 10, tenths % 10, UNITS[unit])
}

#[cfg(test)]
mod tests {
    use super::size;

    #[test]
    fn sizes_read_in_binary_units() {
        assert_eq!(size(512), "512 B");
        assert_eq!(size(1536), "1.5 KiB");
        assert_eq!(size(5 * 1024 * 1024), "5.0 MiB");
    }
}
