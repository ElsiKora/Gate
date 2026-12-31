//! `gate init`, `gate lock`, `gate cache prune` and the `bin/gate` launcher, against a local
//! fixture server: no test touches the network.

#[path = "../../gate-host/tests/host/http.rs"]
mod http;

#[path = "../../gate-runtime/tests/support/component.rs"]
mod built;

#[path = "support/script.rs"]
mod script;

use std::fmt::Write as _;
use std::io::{BufRead as _, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use http::{Route, Server, release_json, sha256};
use script::write_script;

/// The version of the core under test.
const VERSION: &str = env!("CARGO_PKG_VERSION");

const TARGETS: [&str; 2] = ["aarch64-apple-darwin", "x86_64-unknown-linux-musl"];

/// The released target this machine runs, if any.
fn host_target() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Some("aarch64-apple-darwin"),
        ("linux", "x86_64") => Some("x86_64-unknown-linux-musl"),
        _ => None,
    }
}

struct Repo {
    directory: tempfile::TempDir,
    /// A directory first on `PATH`, with a `gh` that is not signed in.
    bin: tempfile::TempDir,
    cache: tempfile::TempDir,
}

impl Repo {
    fn new() -> Self {
        let repo = Self {
            directory: tempfile::tempdir().expect("repository"),
            bin: tempfile::tempdir().expect("bin"),
            cache: tempfile::tempdir().expect("cache"),
        };
        repo.fake_gh("echo 'not signed in' >&2\nexit 1\n");
        repo.git(&["init", "-q", "-b", "main"]);
        repo
    }

    fn path(&self) -> &Path {
        self.directory.path()
    }

    fn write(&self, path: &str, contents: &str) -> &Self {
        let full = self.path().join(path);
        std::fs::create_dir_all(full.parent().expect("parent")).expect("directories");
        std::fs::write(full, contents).expect("write");
        self
    }

    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.path().join(path)).expect("read")
    }

    fn fake_gh(&self, body: &str) {
        write_script(&self.bin.path().join("gh"), &format!("#!/bin/sh\n{body}"));
    }

    fn git(&self, arguments: &[&str]) {
        let output = self
            .environment(
                Command::new("git")
                    .arg("-C")
                    .arg(self.path())
                    .args(arguments),
                None,
            )
            .output()
            .expect("git");
        assert!(
            output.status.success(),
            "git {arguments:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn commit(&self) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", "configure"]);
    }

    /// A command with no credential, no proxy, the test's `gh` first on `PATH`, the cache in a
    /// temporary directory, and GitHub at `server`.
    fn environment<'a>(
        &self,
        command: &'a mut Command,
        server: Option<&Server>,
    ) -> &'a mut Command {
        let path = format!("{}:/usr/bin:/bin", self.bin.path().display());
        command
            .current_dir(self.path())
            .env("PATH", path)
            .env("GATE_CACHE_DIR", self.cache.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.invalid");
        for name in [
            "GIT_DIR",
            "GIT_INDEX_FILE",
            "GIT_WORK_TREE",
            "GATE_GITHUB_TOKEN",
            "GITHUB_TOKEN",
            "GATE_STEP",
            "GH_TOKEN",
            "GH_ENTERPRISE_TOKEN",
            "GATE_GITHUB_API_URL",
            "GATE_GITHUB_URL",
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
            "http_proxy",
            "https_proxy",
            "all_proxy",
        ] {
            command.env_remove(name);
        }
        if let Some(server) = server {
            command
                .env("GATE_GITHUB_API_URL", server.url(""))
                .env("GATE_GITHUB_URL", server.url(""));
        }
        command
    }

    fn gate(&self, arguments: &[&str], server: Option<&Server>, env: &[(&str, &str)]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_gate"));
        self.environment(command.args(arguments), server);
        for (name, value) in env {
            command.env(name, value);
        }
        command.output().expect("gate")
    }

    /// Runs `bin/gate` under `dash` (the strictest POSIX shell at hand), with its own cache.
    fn launcher(&self, cache: &Path, arguments: &[&str]) -> Command {
        let shell = ["/bin/dash", "/usr/bin/dash"]
            .into_iter()
            .find(|path| Path::new(path).exists())
            .unwrap_or("/bin/sh");
        let mut command = Command::new(shell);
        self.environment(
            command.arg(self.path().join("bin/gate")).args(arguments),
            None,
        );
        command.env("GATE_CACHE_DIR", cache);
        command
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A core archive whose `gate` prints its arguments.
fn core_archive() -> Vec<u8> {
    let directory = tempfile::tempdir().expect("archive");
    let gate = directory.path().join("gate");
    write_script(&gate, "#!/bin/sh\nprintf 'pinned core ran: %s\\n' \"$*\"\n");
    let archive = directory.path().join("core.tar.gz");
    let status = Command::new("tar")
        .arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(directory.path())
        .arg("gate")
        .status()
        .expect("tar");
    assert!(status.success());
    std::fs::read(archive).expect("read archive")
}

/// The core's release of ElsiKora/Gate on the fixture, which stands in for github.com.
fn core_release(server: &Server, archive: &[u8], delay: Duration) {
    core_release_of(server, VERSION, archive, delay);
}

/// [`core_release`] of core `version`.
fn core_release_of(server: &Server, version: &str, archive: &[u8], delay: Duration) {
    let mut assets = Vec::new();
    for (index, target) in TARGETS.into_iter().enumerate() {
        let name = format!("gate-{target}.tar.gz");
        let path = format!("/ElsiKora/Gate/releases/download/v{version}/{name}");
        server.route(&path, Route::ok(archive).delayed(delay));
        assets.push((
            name,
            server.url(&format!("/repos/ElsiKora/Gate/releases/assets/{index}")),
            server.url(&path),
        ));
    }
    let digest = sha256(archive);
    let listed: Vec<(&str, &str, &str, Option<&str>)> = assets
        .iter()
        .map(|(name, api, download)| {
            (
                name.as_str(),
                api.as_str(),
                download.as_str(),
                Some(digest.as_str()),
            )
        })
        .collect();
    server.serve(
        &format!("/repos/ElsiKora/Gate/releases/tags/v{version}"),
        release_json(&listed),
    );
}

/// Every file below `root`, relative.
fn files(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                pending.push(path);
            } else {
                found.push(path.strip_prefix(root).expect("below").to_path_buf());
            }
        }
    }
    found.sort();
    found
}

/// A cached core that no longer hashes to what was recorded, or is a link, is installed again
/// before it runs.
fn reinstalls_a_bad_core(repo: &Repo, server: &Server, cache: &Path, core: &Path, target: &str) {
    let downloads = |server: &Server| {
        server
            .requests()
            .iter()
            .filter(|request| request.path.ends_with(&format!("gate-{target}.tar.gz")))
            .count()
    };
    let before = downloads(server);

    // A cached core that no longer hashes to what was recorded, or is a link, is installed
    // again before it runs.
    let installed = cache.join(core);
    std::fs::write(&installed, "#!/bin/sh\necho tampered\n").expect("tamper");
    let output = repo.launcher(cache, &["check"]).output().expect("launcher");
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert_eq!(text(&output.stdout), "pinned core ran: check\n");
    let elsewhere = cache.join("elsewhere");
    std::fs::copy(&installed, &elsewhere).expect("copy");
    std::fs::remove_file(&installed).expect("remove");
    std::os::unix::fs::symlink(&elsewhere, &installed).expect("link");
    let output = repo.launcher(cache, &["check"]).output().expect("launcher");
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(
        !std::fs::symlink_metadata(&installed)
            .expect("core")
            .file_type()
            .is_symlink(),
        "the link was replaced by the verified core"
    );
    assert_eq!(
        downloads(server),
        before + 2,
        "each bad core was fetched again"
    );
    std::fs::remove_file(&elsewhere).expect("remove");
}

#[test]
fn init_writes_the_launcher_and_lock_and_the_launcher_runs_the_pinned_core() {
    let Some(target) = host_target() else {
        return;
    };
    let server = Server::start();
    let archive = core_archive();
    core_release(&server, &archive, Duration::from_millis(300));
    let repo = Repo::new();

    let output = repo.gate(&["init"], Some(&server), &[]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert_eq!(
        text(&output.stdout),
        concat!(
            "wrote gate.toml\nwrote bin/gate\nwrote gate.lock: core ",
            env!("CARGO_PKG_VERSION"),
            "\ncommit them: git add gate.toml gate.lock bin/gate\n"
        )
    );
    assert!(repo.read("gate.toml").contains(concat!(
        "[gate]\nversion = \"",
        env!("CARGO_PKG_VERSION"),
        "\"\n"
    )));
    let lock = repo.read("gate.lock");
    let digest = sha256(&archive);
    assert!(
        lock.contains(&format!(
            "[core.targets.{target}]\nurl = \"{}\"\nsha256 = \"{digest}\"\n",
            server.url(&format!(
                "/ElsiKora/Gate/releases/download/v{VERSION}/gate-{target}.tar.gz"
            ))
        )),
        "{lock}"
    );

    // Two first runs at once, on an empty cache: both run the core, and one entry is installed.
    let fresh = tempfile::tempdir().expect("cache");
    let children: Vec<_> = (0..2)
        .map(|_| {
            repo.launcher(fresh.path(), &["check", "--staged"])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .expect("launcher")
        })
        .collect();
    for child in children {
        let output = child.wait_with_output().expect("wait");
        assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
        assert_eq!(text(&output.stdout), "pinned core ran: check --staged\n");
    }
    let core = PathBuf::from("core").join(&digest);
    assert_eq!(
        files(fresh.path()),
        vec![
            PathBuf::from("CACHEDIR.TAG"),
            core.join("gate"),
            core.join("gate.sha256")
        ]
    );
    reinstalls_a_bad_core(&repo, &server, fresh.path(), &core.join("gate"), target);
    server.stop();

    let output = repo
        .launcher(fresh.path(), &["list", "--origin"])
        .output()
        .expect("launcher");
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert_eq!(
        text(&output.stdout),
        "pinned core ran: list --origin\n",
        "cached: no network needed"
    );

    repo.commit();
    let output = repo.gate(&["init"], None, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(
        text(&output.stdout).starts_with("kept bin/gate\n"),
        "a second init keeps the launcher and the lock: {}",
        text(&output.stdout)
    );
}

#[test]
fn lock_and_init_name_what_to_take_out_before_the_pin_moves_to_another_core() {
    let server = Server::start();
    core_release_of(&server, "9.9.9", &core_archive(), Duration::ZERO);
    let repo = Repo::new();
    let asking = |version: &str, extra: &str| format!("[gate]\nversion = \"{version}\"\n{extra}");
    let refused = "\n[hooks]\npre-commit = [\"check --staged | tee log\"]\n";
    let refusal = "gate: configuration error: gate.toml:4: [hooks] pre-commit: \"check --staged | tee log\": \"|\" is shell syntax; a hook or job entry holds gate arguments only, a shell command belongs in [steps]";
    let old_lock = pinned(&[]);
    repo.write("gate.toml", &asking("9.9.9", refused));
    repo.write("gate.lock", &old_lock);
    repo.commit();

    for command in ["lock", "init"] {
        let output = repo.gate(&[command], Some(&server), &[]);
        assert_eq!(output.status.code(), Some(2), "{command}");
        assert_eq!(
            text(&output.stderr),
            format!(
                "{refusal}; this is gate {VERSION}, and gate.toml asks for gate 9.9.9 ([gate] version), which may accept it: if gate.lock pins 9.9.9 already, run bin/gate; if not, take out what is refused here, run gate lock, then put it back\n"
            ),
            "{command}"
        );
        assert_eq!(repo.read("gate.lock"), old_lock, "{command}");
    }

    repo.write("gate.toml", &asking(VERSION, refused));
    for command in ["lock", "init"] {
        let output = repo.gate(&[command], Some(&server), &[]);
        assert_eq!(output.status.code(), Some(2), "{command}");
        assert_eq!(text(&output.stderr), format!("{refusal}\n"), "{command}");
    }

    // What the error says to do: with the refused entry taken out, the pin moves.
    repo.write("gate.toml", &asking("9.9.9", ""));
    let output = repo.gate(&["lock"], Some(&server), &[]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(
        repo.read("gate.lock")
            .contains("[core]\nversion = \"9.9.9\"\n"),
        "{}",
        repo.read("gate.lock")
    );
    server.stop();
}

#[test]
fn the_launcher_fails_closed_when_the_core_download_stops_sending() {
    let Some(target) = host_target() else {
        return;
    };
    let server = Server::start();
    let archive = core_archive();
    // Half the archive, then silence for longer than the launcher's 30 s bound.
    server.route(
        "/core.tar.gz",
        Route::ok(archive.clone()).stalled(archive.len() / 2, Duration::from_secs(120)),
    );
    let repo = Repo::new();
    repo.write("bin/gate", include_str!("../src/launcher.sh"));
    repo.write(
        "gate.lock",
        &format!(
            "[core]\nversion = \"{VERSION}\"\n\n[core.targets.{target}]\nurl = \"{}\"\nsha256 = \"{}\"\n",
            server.url("/core.tar.gz"),
            sha256(&archive)
        ),
    );
    let cache = tempfile::tempdir().expect("cache");

    let started = Instant::now();
    let output = repo
        .launcher(cache.path(), &["check"])
        .output()
        .expect("launcher");
    let waited = started.elapsed();

    assert!(waited < Duration::from_secs(60), "failed after {waited:?}");
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(text(&output.stdout), "");
    let message = text(&output.stderr);
    assert!(
        message.contains(&format!(
            "cannot download gate-{target}.tar.gz from {}; try again",
            server.url("/core.tar.gz")
        )),
        "{message}"
    );
    assert_eq!(
        files(cache.path()),
        vec![PathBuf::from("CACHEDIR.TAG")],
        "no core installed"
    );
}

#[test]
fn the_launcher_fails_closed_on_a_checksum_mismatch() {
    let Some(target) = host_target() else {
        return;
    };
    let server = Server::start();
    let archive = core_archive();
    server.serve("/core.tar.gz", archive.clone());
    let repo = Repo::new();
    repo.write("bin/gate", include_str!("../src/launcher.sh"));
    let wrong = "f".repeat(64);
    repo.write(
        "gate.lock",
        &format!(
            "[core]\nversion = \"{VERSION}\"\n\n[core.targets.{target}]\nurl = \"{}\"\nsha256 = \"{wrong}\"\n",
            server.url("/core.tar.gz")
        ),
    );
    let cache = tempfile::tempdir().expect("cache");

    let output = repo
        .launcher(cache.path(), &["check"])
        .output()
        .expect("launcher");
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(text(&output.stdout), "");
    let message = text(&output.stderr);
    assert!(
        message.contains(&format!("checksum mismatch for gate-{target}.tar.gz")),
        "{message}"
    );
    assert!(message.contains(&wrong), "{message}");
    assert!(message.contains(&sha256(&archive)), "{message}");
    assert_eq!(
        files(cache.path()),
        vec![PathBuf::from("CACHEDIR.TAG")],
        "no core installed"
    );
}

#[test]
fn the_launcher_fails_closed_when_the_lock_pins_no_core_for_this_machine() {
    let Some(target) = host_target() else {
        return;
    };
    let other = TARGETS
        .into_iter()
        .find(|item| *item != target)
        .expect("another target");
    let repo = Repo::new();
    repo.write("bin/gate", include_str!("../src/launcher.sh"));
    repo.write(
        "gate.lock",
        &format!(
            "[core]\nversion = \"{VERSION}\"\n\n[core.targets.{other}]\nurl = \"https://github.com/ElsiKora/Gate/releases/download/v{VERSION}/gate-{other}.tar.gz\"\nsha256 = \"{}\"\n",
            "a".repeat(64)
        ),
    );
    let cache = tempfile::tempdir().expect("cache");
    let output = repo
        .launcher(cache.path(), &["check"])
        .output()
        .expect("launcher");
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        text(&output.stderr),
        format!(
            "gate: environment error: gate.lock pins no core for {target}; run gate lock and commit gate.lock\n"
        )
    );
    assert_eq!(files(cache.path()), Vec::<PathBuf>::new());
}

#[test]
fn half_an_enterprise_and_a_bad_redirect_hop_are_refused() {
    let Some(target) = host_target() else {
        return;
    };
    let server = Server::start();
    let repo = Repo::new();
    repo.write("bin/gate", include_str!("../src/launcher.sh"));
    let lock = |path: &str| {
        format!(
            "[core]\nversion = \"{VERSION}\"\n\n[core.targets.{target}]\nurl = \"{}\"\nsha256 = \"{}\"\n",
            server.url(path),
            "a".repeat(64)
        )
    };
    let cache = tempfile::tempdir().expect("cache");

    repo.write("gate.lock", &lock("/core.tar.gz"));
    let output = repo
        .launcher(cache.path(), &["check"])
        .env("GATE_GITHUB_URL", "https://github.example")
        .output()
        .expect("launcher");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        text(&output.stderr).contains("only one is set"),
        "{}",
        text(&output.stderr)
    );
    repo.write(
        "gate.toml",
        concat!("[gate]\nversion = \"", env!("CARGO_PKG_VERSION"), "\"\n"),
    );
    repo.commit();
    let output = repo.gate(
        &["lock"],
        None,
        &[("GATE_GITHUB_API_URL", "https://github.example/api/v3")],
    );
    assert_eq!(output.status.code(), Some(2));
    assert!(
        text(&output.stderr).contains("only one is set"),
        "{}",
        text(&output.stderr)
    );

    server.route(
        "/core.tar.gz",
        Route::redirect("http://localhost:1@evil.example/core.tar.gz"),
    );
    let output = repo
        .launcher(cache.path(), &["check"])
        .output()
        .expect("launcher");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        text(&output.stderr).contains("leads to http://localhost:1@evil.example"),
        "{}",
        text(&output.stderr)
    );
    assert!(
        files(cache.path())
            .iter()
            .all(|path| !path.starts_with("core")),
        "no core installed"
    );
}

/// A release of the core as the GitHub API writes it, keys in its order: the release's own `url`,
/// an `upload_url` with braces in it, the author, then each asset with its `url` and `name` before
/// the nested `uploader`, whose `url` is not an asset's. Asset `name` is asset 7; another target's
/// asset comes before it. Compact as `gh api` gets it, or pretty-printed as curl gets it.
fn github_release_json(server: &Server, name: &str, pretty: bool) -> String {
    let user = |id: u64| {
        serde_json::json!({
            "login": "release-bot",
            "id": id,
            "node_id": "U_kgDOexample",
            "avatar_url": "https://avatars.example.invalid/u/1?v=4",
            "url": server.url("/members/release-bot"),
            "html_url": server.url("/release-bot"),
            "type": "User",
            "site_admin": false
        })
    };
    let asset = |id: u64, file: &str| {
        serde_json::json!({
            "url": server.url(&format!("/repos/ElsiKora/Gate/releases/assets/{id}")),
            "id": id,
            "node_id": "RA_kwDOexample",
            "name": file,
            "label": "",
            "uploader": user(2),
            "content_type": "application/gzip",
            "state": "uploaded",
            "size": 1024,
            "digest": null,
            "download_count": 0,
            "created_at": "2026-11-18T00:00:00Z",
            "updated_at": "2026-11-18T00:00:00Z",
            "browser_download_url": server.url(&format!(
                "/ElsiKora/Gate/releases/download/v{VERSION}/{file}"
            ))
        })
    };
    let release = serde_json::json!({
        "url": server.url("/repos/ElsiKora/Gate/releases/3"),
        "assets_url": server.url("/repos/ElsiKora/Gate/releases/3/assets"),
        "upload_url": server.url("/repos/ElsiKora/Gate/releases/3/assets{?name,label}"),
        "html_url": server.url(&format!("/ElsiKora/Gate/releases/tag/v{VERSION}")),
        "id": 3,
        "author": user(1),
        "node_id": "RE_kwDOexample",
        "tag_name": format!("v{VERSION}"),
        "target_commitish": "main",
        "name": format!("v{VERSION}"),
        "draft": false,
        "immutable": false,
        "prerelease": true,
        "created_at": "2026-11-18T00:00:00Z",
        "published_at": "2026-11-18T00:00:00Z",
        "assets": [asset(6, "gate-other-target.tar.gz"), asset(7, name)],
        "tarball_url": server.url(&format!("/repos/ElsiKora/Gate/tarball/v{VERSION}")),
        "zipball_url": server.url(&format!("/repos/ElsiKora/Gate/zipball/v{VERSION}")),
        "body": format!("Notes, {{\"name\":\"{name}\"}}.\n\nSHA-256:")
    });
    if pretty {
        serde_json::to_string_pretty(&release).expect("json")
    } else {
        release.to_string()
    }
}

/// Serves `archive` as the private core asset `name` of the core's release and returns its download
/// URL: that URL answers 404 without a token; the API answers only `token`, with the release as
/// GitHub writes it (pretty-printed when `pretty`), and the asset redirects to storage that needs
/// no token.
fn private_core(server: &Server, archive: &[u8], name: &str, token: &str, pretty: bool) -> String {
    let download = server.url(&format!(
        "/ElsiKora/Gate/releases/download/v{VERSION}/{name}"
    ));
    server.route(
        concat!(
            "/repos/ElsiKora/Gate/releases/tags/v",
            env!("CARGO_PKG_VERSION")
        ),
        Route::ok(github_release_json(server, name, pretty)).authorized(&format!("Bearer {token}")),
    );
    server.route(
        "/repos/ElsiKora/Gate/releases/assets/7",
        Route::redirect(&server.url("/storage/core")).authorized(&format!("Bearer {token}")),
    );
    server.serve("/storage/core", archive.to_vec());
    download
}

#[test]
fn the_launcher_fetches_a_private_core_with_a_credential_it_never_shows() {
    let Some(target) = host_target() else {
        return;
    };
    let good = "ghp_launcherGood123";
    let wrong = "ghp_launcherWrong456";
    let server = Server::start();
    let archive = core_archive();
    let name = format!("gate-{target}.tar.gz");
    let download = private_core(&server, &archive, &name, good, false);
    let repo = Repo::new();
    repo.write("bin/gate", include_str!("../src/launcher.sh"));
    repo.write(
        "gate.lock",
        &format!(
            "[core]\nversion = \"{VERSION}\"\n\n[core.targets.{target}]\nurl = \"{download}\"\nsha256 = \"{}\"\n",
            sha256(&archive)
        ),
    );
    // A curl that logs its arguments: a token must never be on a command line.
    let arguments = repo.bin.path().join("curl.log");
    let curl = repo.bin.path().join("curl");
    write_script(
        &curl,
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >>'{}'\nexec /usr/bin/curl \"$@\"\n",
            arguments.display()
        ),
    );
    let run = |env: &[(&str, &str)]| {
        let cache = tempfile::tempdir().expect("cache");
        let mut command = repo.launcher(cache.path(), &["check"]);
        command
            .env("GATE_GITHUB_API_URL", server.url(""))
            .env("GATE_GITHUB_URL", server.url(""));
        for (key, value) in env {
            command.env(key, value);
        }
        let output = command.output().expect("launcher");
        let mut installed = files(cache.path());
        installed.retain(|path| path.starts_with("core"));
        (output, installed)
    };

    let (output, installed) = run(&[]);
    assert_eq!(output.status.code(), Some(2), "{}", text(&output.stderr));
    let message = text(&output.stderr);
    assert!(message.contains(&name), "{message}");
    assert!(message.contains("GATE_GITHUB_TOKEN"), "{message}");
    assert!(message.contains("ElsiKora/Gate"), "{message}");
    assert!(installed.is_empty(), "nothing installed: {installed:?}");

    let (output, installed) = run(&[("GATE_GITHUB_TOKEN", wrong)]);
    assert_eq!(output.status.code(), Some(2));
    let all = format!("{}{}", text(&output.stdout), text(&output.stderr));
    assert!(all.contains("$GATE_GITHUB_TOKEN"), "{all}");
    assert!(!all.contains(wrong), "the token never shows: {all}");
    assert!(installed.is_empty(), "nothing installed: {installed:?}");

    for env in [
        vec![("GITHUB_TOKEN", good)],
        vec![("GATE_GITHUB_TOKEN", good), ("GITHUB_TOKEN", wrong)],
    ] {
        let (output, installed) = run(&env);
        assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
        assert_eq!(text(&output.stdout), "pinned core ran: check\n");
        assert_eq!(installed.len(), 2, "the core and its sha256: {installed:?}");
    }
    repo.fake_gh(&format!(
        "[ \"$*\" = 'auth token --hostname {}' ] || exit 1\necho {good}\n",
        server.url("").trim_start_matches("http://")
    ));
    let (output, _) = run(&[]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert_eq!(text(&output.stdout), "pinned core ran: check\n");

    let logged = std::fs::read_to_string(&arguments).expect("curl log");
    assert!(
        !logged.contains(good) && !logged.contains(wrong),
        "no token on a command line: {logged}"
    );
    for request in server.requests() {
        if request.authorization.is_some() {
            assert!(
                request.path.starts_with("/repos/ElsiKora/Gate/releases/"),
                "a token went to {}",
                request.path
            );
        }
    }
    let storage: Vec<_> = server
        .requests()
        .into_iter()
        .filter(|request| request.path == "/storage/core")
        .collect();
    assert_eq!(storage.len(), 3, "three runs reached the storage");
}

/// GitHub answers curl with pretty-printed JSON, one key per line, and `gh api` with compact JSON:
/// the launcher finds the asset in both, with the system's `awk`.
#[test]
fn the_launcher_finds_a_private_asset_in_compact_and_pretty_release_json() {
    let Some(target) = host_target() else {
        return;
    };
    let token = "ghp_launcherShape789";
    let archive = core_archive();
    let name = format!("gate-{target}.tar.gz");
    for pretty in [false, true] {
        let server = Server::start();
        let download = private_core(&server, &archive, &name, token, pretty);
        let repo = Repo::new();
        repo.write("bin/gate", include_str!("../src/launcher.sh"));
        repo.write(
            "gate.lock",
            &format!(
                "[core]\nversion = \"{VERSION}\"\n\n[core.targets.{target}]\nurl = \"{download}\"\nsha256 = \"{}\"\n",
                sha256(&archive)
            ),
        );
        let cache = tempfile::tempdir().expect("cache");
        let output = repo
            .launcher(cache.path(), &["check"])
            .env("GATE_GITHUB_API_URL", server.url(""))
            .env("GATE_GITHUB_URL", server.url(""))
            .env("GATE_GITHUB_TOKEN", token)
            .output()
            .expect("launcher");
        assert_eq!(
            output.status.code(),
            Some(0),
            "pretty {pretty}: {}",
            text(&output.stderr)
        );
        assert_eq!(
            text(&output.stdout),
            "pinned core ran: check\n",
            "pretty {pretty}"
        );
        let assets: Vec<_> = server
            .requests()
            .into_iter()
            .filter(|request| {
                request
                    .path
                    .starts_with("/repos/ElsiKora/Gate/releases/assets/")
            })
            .map(|request| request.path)
            .collect();
        assert_eq!(
            assets,
            ["/repos/ElsiKora/Gate/releases/assets/7"],
            "pretty {pretty}: only the asset named {name}"
        );
    }
}

/// A repository whose root declares plugin `house` of the private repository acme/rules.
fn private_plugin(server: &Server) -> Repo {
    core_release(server, &core_archive(), Duration::ZERO);
    server.route(
        "/acme/rules/releases/download/plugin-house-v1.2.0/house.wasm",
        Route::status(404),
    );
    server.route(
        "/repos/acme/rules/releases/tags/plugin-house-v1.2.0",
        Route::ok(release_json(&[(
            "house.wasm",
            &server.url("/repos/acme/rules/releases/assets/7"),
            &server.url("/acme/rules/releases/download/plugin-house-v1.2.0/house.wasm"),
            None,
        )]))
        .authorized("Bearer good-credential"),
    );
    server.route(
        "/repos/acme/rules/releases/assets/7",
        Route::redirect(&server.url("/storage/house")).authorized("Bearer good-credential"),
    );
    server.serve("/storage/house", b"\0asm house".to_vec());

    let repo = Repo::new();
    repo.write(
        "gate.toml",
        concat!(
            "[gate]\nversion = \"",
            env!("CARGO_PKG_VERSION"),
            "\"\n\n[plugins]\nhouse = { source = \"acme/rules:house@1.2.0\" }\n"
        ),
    );
    repo.commit();
    repo
}

#[test]
fn a_private_plugin_needs_a_credential_and_the_credential_never_shows() {
    let server = Server::start();
    let repo = private_plugin(&server);

    let output = repo.gate(&["lock"], Some(&server), &[]);
    assert_eq!(output.status.code(), Some(2));
    let message = text(&output.stderr);
    assert!(
        message.contains("plugin-house-v1.2.0 of acme/rules"),
        "{message}"
    );
    assert!(message.contains("GATE_GITHUB_TOKEN"), "{message}");

    let wrong = "wrong-credential-that-must-not-show";
    let output = repo.gate(&["lock"], Some(&server), &[("GATE_GITHUB_TOKEN", wrong)]);
    assert_eq!(output.status.code(), Some(2));
    let all = format!("{}{}", text(&output.stdout), text(&output.stderr));
    assert!(all.contains("$GATE_GITHUB_TOKEN"), "{all}");
    assert!(!all.contains(wrong), "the credential appears: {all}");
    assert!(!repo.path().join("gate.lock").exists(), "no lock written");

    let output = repo.gate(
        &["lock"],
        Some(&server),
        &[("GITHUB_TOKEN", "good-credential")],
    );
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(!text(&output.stdout).contains("good-credential"));
    assert!(repo.read("gate.lock").contains(&format!(
        "[plugins.\"acme/rules:house@1.2.0\"]\nurl = \"{}\"\nsha256 = \"{}\"\n",
        server.url("/acme/rules/releases/download/plugin-house-v1.2.0/house.wasm"),
        sha256(b"\0asm house")
    )));

    for request in server.requests() {
        if request.authorization.is_some() {
            assert!(
                request.path.starts_with("/repos/"),
                "a credential went to {}",
                request.path
            );
        }
    }

    std::fs::remove_file(repo.path().join("gate.lock")).expect("remove lock");
    repo.fake_gh("printf 'good-credential\\n'\n");
    let output = repo.gate(&["lock"], Some(&server), &[]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "gh auth token: {}",
        text(&output.stderr)
    );
}

fn pinned(sources: &[(&str, char)]) -> String {
    let mut text = String::from(concat!(
        "[core]\nversion = \"",
        env!("CARGO_PKG_VERSION"),
        "\"\n"
    ));
    for target in TARGETS {
        let _ = write!(
            text,
            "\n[core.targets.{target}]\nurl = \"https://example.invalid/gate-{target}.tar.gz\"\nsha256 = \"{}\"\n",
            "a".repeat(64)
        );
    }
    for (source, digit) in sources {
        let _ = write!(
            text,
            "\n[plugins.\"{source}\"]\nurl = \"https://example.invalid/{digit}.wasm\"\nsha256 = \"{}\"\n",
            digit.to_string().repeat(64)
        );
    }
    text
}

fn with_plugins() -> Repo {
    let repo = Repo::new();
    repo.write(
        "gate.toml",
        concat!("[gate]\nversion = \"", env!("CARGO_PKG_VERSION"), "\"\n\n[plugins]\ngit = { source = \"ElsiKora/Gate:git@0.1.0\" }\nhouse = { source = \"acme/rules:house@1.3.0\" }\n"),
    )
    .write(
        "gate.lock",
        &pinned(&[("ElsiKora/Gate:git@0.1.0", 'b'), ("acme/rules:house@1.2.0", 'c')]),
    );
    repo.commit();
    repo
}

#[test]
fn check_fails_when_the_lock_does_not_match_the_configuration() {
    let repo = with_plugins();
    let output = repo.gate(&["check"], None, &[]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        text(&output.stderr),
        "gate: configuration error: gate.lock does not match the configuration: it does not pin plugin house = acme/rules:house@1.3.0 (gate.toml:6 [plugins]); it pins acme/rules:house@1.2.0, which no gate.toml declares; run gate lock and commit gate.lock\n"
    );
}

#[test]
fn lock_set_moves_exactly_the_one_pin() {
    let repo = with_plugins();
    let before = repo.read("gate.lock");
    let url = "https://github.com/acme/rules/releases/download/plugin-house-v1.3.0/house.wasm";
    let build = tempfile::tempdir().expect("build");
    let file = build.path().join("house.wasm");
    std::fs::write(&file, b"\0asm house 1.3.0").expect("build");
    let hash = sha256(b"\0asm house 1.3.0");

    let output = repo.gate(
        &[
            "lock",
            "--set",
            &format!("house={url}"),
            "--file",
            path(&file),
        ],
        None,
        &[],
    );
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert_eq!(
        text(&output.stdout),
        format!(
            "gate.lock: pinned house to {url} sha256 {hash} from {}, now in the cache\n",
            file.display()
        )
    );
    let after = repo.read("gate.lock");
    let expected = before
        .replace(
            "[plugins.\"acme/rules:house@1.2.0\"]",
            "[plugins.\"acme/rules:house@1.3.0\"]",
        )
        .replace("https://example.invalid/c.wasm", url)
        .replace(&"c".repeat(64), &hash);
    assert_eq!(
        after,
        format!("# Written by `gate lock`. Commit it; never edit it by hand.\n\n{expected}")
    );

    let output = repo.gate(&["check"], None, &[]);
    assert!(
        !text(&output.stderr).contains("gate.lock"),
        "the moved pin matches: {}",
        text(&output.stderr)
    );
}

#[test]
fn lock_set_pins_several_plugins_in_one_run_or_none() {
    let repo = with_plugins();
    let before = repo.read("gate.lock");
    let git_url = "https://github.com/ElsiKora/Gate/releases/download/plugin-git-v0.1.0/git.wasm";
    let house_url =
        "https://github.com/acme/rules/releases/download/plugin-house-v1.3.0/house.wasm";
    let build = tempfile::tempdir().expect("build");
    let git = build.path().join("git.wasm");
    let house = build.path().join("house.wasm");
    std::fs::write(&git, b"\0asm git 0.1.0").expect("build");
    std::fs::write(&house, b"\0asm house 1.3.0").expect("build");
    let (git_hash, house_hash) = (sha256(b"\0asm git 0.1.0"), sha256(b"\0asm house 1.3.0"));
    let set_git = format!("git={git_url}");
    let set_house = format!("house={house_url}");

    // A --set without its --file, and one plugin named twice, are refused before anything moves.
    for (arguments, said) in [
        (
            vec![
                "lock",
                "--set",
                &set_git,
                "--set",
                &set_house,
                "--file",
                path(&git),
            ],
            "--set is given 2 times and --file 1 times; give each --set its own --file, in the same order",
        ),
        (
            vec![
                "lock",
                "--set",
                &set_git,
                "--file",
                path(&git),
                "--set",
                &set_git,
                "--file",
                path(&git),
            ],
            "--set names plugin git twice; give each plugin one --set",
        ),
    ] {
        let output = repo.gate(&arguments, None, &[]);
        assert_eq!(output.status.code(), Some(2), "{}", text(&output.stderr));
        assert!(
            text(&output.stderr).contains(said),
            "{}",
            text(&output.stderr)
        );
    }
    assert_eq!(repo.read("gate.lock"), before, "gate.lock is unchanged");
    assert!(
        blobs(repo.cache.path()).is_empty(),
        "a refused run admits nothing"
    );

    let output = repo.gate(
        &[
            "lock",
            "--set",
            &set_git,
            "--file",
            path(&git),
            "--set",
            &set_house,
            "--file",
            path(&house),
        ],
        None,
        &[],
    );
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert_eq!(
        text(&output.stdout),
        format!(
            "gate.lock: pinned git to {git_url} sha256 {git_hash} from {}, now in the cache\ngate.lock: pinned house to {house_url} sha256 {house_hash} from {}, now in the cache\n",
            git.display(),
            house.display()
        )
    );
    let after = repo.read("gate.lock");
    assert!(
        after.contains(&format!("url = \"{git_url}\"\nsha256 = \"{git_hash}\"\n"))
            && after.contains(&format!(
                "url = \"{house_url}\"\nsha256 = \"{house_hash}\"\n"
            ))
            && after.contains("[plugins.\"acme/rules:house@1.3.0\"]")
            && !after.contains("house@1.2.0"),
        "{after}"
    );
    assert_eq!(
        blobs(repo.cache.path()).len(),
        2,
        "both builds are in the cache"
    );
}

fn path(file: &Path) -> &str {
    file.to_str().expect("a UTF-8 path")
}

/// Takes the guard of `repo`'s `gate.lock` as a first run would, before the run under test starts.
fn hold_guard(repo: &Repo) -> std::fs::File {
    hold_guard_in(&repo.path().join(".git"))
}

/// Takes the `gate.lock` guard of the worktree whose git directory is `git_dir`.
fn hold_guard_in(git_dir: &Path) -> std::fs::File {
    let file = std::fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(git_dir.join("gate.lock.guard"))
        .expect("the guard file");
    file.lock().expect("the test takes the guard first");
    file
}

/// Starts `gate` with `arguments` in `repo`; its stderr comes line by line from the receiver.
fn spawn_gate(
    repo: &Repo,
    arguments: &[&str],
    server: Option<&Server>,
) -> (Child, Receiver<String>) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_gate"));
    repo.environment(command.args(arguments), server);
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("gate");
    let stderr = child.stderr.take().expect("stderr");
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    (child, receiver)
}

/// Whether the run said that it waits for the guard before its stderr ended. Order comes from the
/// run's own output; the minute only turns a hang into a failure.
fn waited(lines: &Receiver<String>) -> bool {
    waited_keeping(lines, &mut Vec::new())
}

/// [`waited`], keeping the lines it read in `seen`.
fn waited_keeping(lines: &Receiver<String>, seen: &mut Vec<String>) -> bool {
    loop {
        match lines.recv_timeout(Duration::from_secs(60)) {
            Ok(line) if line.starts_with("gate: waiting for another gate run") => {
                seen.push(line);
                return true;
            }
            Ok(line) => seen.push(line),
            Err(RecvTimeoutError::Disconnected) => return false,
            Err(RecvTimeoutError::Timeout) => {
                panic!("gate neither said it waits nor ended within a minute")
            }
        }
    }
}

const HOUSE_URL: &str =
    "https://github.com/acme/rules/releases/download/plugin-house-v1.3.0/house.wasm";

#[test]
fn two_lock_set_runs_keep_both_pins() {
    let repo = with_plugins();
    let before = repo.read("gate.lock");
    let build = tempfile::tempdir().expect("build");
    let file = build.path().join("house.wasm");
    std::fs::write(&file, b"\0asm house 1.3.0").expect("build");
    let hash = sha256(b"\0asm house 1.3.0");

    // A first run has read gate.lock and holds the guard; the second starts meanwhile.
    let first = hold_guard(&repo);
    let (second, lines) = spawn_gate(
        &repo,
        &[
            "lock",
            "--set",
            &format!("house={HOUSE_URL}"),
            "--file",
            path(&file),
        ],
        None,
    );
    let second_waited = waited(&lines);
    // The first run writes what it read with the git plugin moved, then lets go.
    repo.write(
        "gate.lock",
        &before.replace(
            "https://example.invalid/b.wasm",
            "https://example.invalid/moved.wasm",
        ),
    );
    drop(first);
    let output = second.wait_with_output().expect("gate");
    let said: Vec<String> = lines.iter().collect();

    let after = repo.read("gate.lock");
    assert!(
        after.contains("url = \"https://example.invalid/moved.wasm\""),
        "the first run's pin is kept: {after}"
    );
    assert!(
        after.contains(&format!("url = \"{HOUSE_URL}\"\nsha256 = \"{hash}\"\n")),
        "the second run's pin is not lost: {after}"
    );
    assert!(second_waited, "the second run waited: {said:?}");
    assert_eq!(output.status.code(), Some(0), "{said:?}");
}

#[test]
fn a_waiting_lock_set_whose_file_changed_fails_closed() {
    let repo = with_plugins();
    let before = repo.read("gate.lock");
    let build = tempfile::tempdir().expect("build");
    let file = build.path().join("house.wasm");
    std::fs::write(&file, b"\0asm house 1.3.0").expect("build");

    let first = hold_guard(&repo);
    let (second, lines) = spawn_gate(
        &repo,
        &[
            "lock",
            "--set",
            &format!("house={HOUSE_URL}"),
            "--file",
            path(&file),
        ],
        None,
    );
    assert!(waited(&lines), "the second run waits for the first");
    // The build changes while the run waits, after it hashed the file.
    std::fs::write(&file, b"\0asm house 1.3.0, rebuilt").expect("rebuild");
    drop(first);
    let output = second.wait_with_output().expect("gate");
    let said = lines.iter().collect::<Vec<_>>().join("\n");

    assert_eq!(output.status.code(), Some(2), "{said}");
    assert!(said.contains("changed while gate read it"), "{said}");
    assert_eq!(repo.read("gate.lock"), before, "gate.lock is unchanged");
}

/// Publishes `acme/rules:house@1.3.0` on `server`; returns the download URL and the sha256.
fn house_release(server: &Server) -> (String, String) {
    let download = server.url("/acme/rules/releases/download/plugin-house-v1.3.0/house.wasm");
    let bytes = b"\0asm house 1.3.0, released".to_vec();
    let hash = sha256(&bytes);
    server.serve(
        "/repos/acme/rules/releases/tags/plugin-house-v1.3.0",
        release_json(&[(
            "house.wasm",
            &server.url("/repos/acme/rules/releases/assets/9"),
            &download,
            Some(&hash),
        )]),
    );
    server.serve(
        "/acme/rules/releases/download/plugin-house-v1.3.0/house.wasm",
        bytes,
    );
    (download, hash)
}

/// Runs `arguments` while the test holds the guard as a first run would; the first run then writes
/// `first` as its `gate.lock` and lets go. Returns the `gate.lock` the waiting run leaves.
fn after_a_first_run(repo: &Repo, server: &Server, arguments: &[&str], first: &str) -> String {
    let guard = hold_guard(repo);
    let (second, lines) = spawn_gate(repo, arguments, Some(server));
    let second_waited = waited(&lines);
    repo.write("gate.lock", first);
    drop(guard);
    let output = second.wait_with_output().expect("gate");
    let said: Vec<String> = lines.iter().collect();
    let after = repo.read("gate.lock");
    assert!(
        after.contains("url = \"https://example.invalid/"),
        "the first run's pins are kept: {after}"
    );
    assert!(second_waited, "{arguments:?} waited: {said:?}");
    assert_eq!(output.status.code(), Some(0), "{said:?}");
    after
}

#[test]
fn a_waiting_lock_resolves_on_top_of_the_first_runs_pins() {
    let server = Server::start();
    let (download, hash) = house_release(&server);
    let repo = Repo::new();
    repo.write(
        "gate.toml",
        concat!("[gate]\nversion = \"", env!("CARGO_PKG_VERSION"), "\"\n\n[plugins]\ngit = { source = \"ElsiKora/Gate:git@0.1.0\" }\nhouse = { source = \"acme/rules:house@1.3.0\" }\n"),
    )
    .write("gate.lock", &pinned(&[("ElsiKora/Gate:git@0.1.0", 'b')]));
    repo.commit();
    let moved = pinned(&[("ElsiKora/Gate:git@0.1.0", 'b')]).replace(
        "https://example.invalid/b.wasm",
        "https://example.invalid/moved.wasm",
    );

    let after = after_a_first_run(&repo, &server, &["lock"], &moved);
    assert!(
        after.contains("url = \"https://example.invalid/moved.wasm\""),
        "the first run's pin is kept: {after}"
    );
    assert!(
        after.contains(&format!("url = \"{download}\"\nsha256 = \"{hash}\"\n")),
        "the second run's pin is not lost: {after}"
    );
}

#[test]
fn a_waiting_init_resolves_on_top_of_the_first_runs_lock() {
    let server = Server::start();
    core_release(&server, &core_archive(), Duration::ZERO);
    let (download, hash) = house_release(&server);
    let repo = Repo::new();
    repo.write(
        "gate.toml",
        concat!(
            "[gate]\nversion = \"",
            env!("CARGO_PKG_VERSION"),
            "\"\n\n[plugins]\nhouse = { source = \"acme/rules:house@1.3.0\" }\n"
        ),
    );
    repo.commit();

    // The first run pins the core only; the waiting init keeps it and adds the plugin.
    let after = after_a_first_run(&repo, &server, &["init"], &pinned(&[]));
    assert!(
        after.contains(&format!(
            "url = \"https://example.invalid/gate-{}.tar.gz\"",
            TARGETS[0]
        )),
        "the first run's core pin is kept: {after}"
    );
    assert!(
        after.contains(&format!("url = \"{download}\"\nsha256 = \"{hash}\"\n")),
        "the second run's pin is not lost: {after}"
    );
}

#[test]
fn a_guard_that_cannot_be_taken_says_what_to_do() {
    let repo = with_plugins();
    let before = repo.read("gate.lock");
    std::fs::create_dir(repo.path().join(".git/gate.lock.guard"))
        .expect("a directory in the guard's place");
    let build = tempfile::tempdir().expect("build");
    let file = build.path().join("house.wasm");
    std::fs::write(&file, b"\0asm house 1.3.0").expect("build");

    let output = repo.gate(
        &[
            "lock",
            "--set",
            &format!("house={HOUSE_URL}"),
            "--file",
            path(&file),
        ],
        None,
        &[],
    );
    let said = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{said}");
    let guard = Path::new(".git").join("gate.lock.guard");
    assert!(
        said.contains(&format!("{} to update gate.lock: ", guard.display())),
        "{said}"
    );
    assert!(
        said.contains("is writable and on a local file system"),
        "{said}"
    );
    assert!(!said.contains("one gate lock at a time"), "{said}");
    assert_eq!(repo.read("gate.lock"), before, "gate.lock is unchanged");
}

/// The entries of the blob cache under `cache`.
fn blobs(cache: &Path) -> Vec<PathBuf> {
    let directory = cache.join("blobs/sha256");
    if !directory.exists() {
        return Vec::new();
    }
    files(&directory)
}

/// A repository whose `gate.toml` turns on `git/commit-message` from the git plugin of this release,
/// pinned in `gate.lock` to `url` with the sha256 `hash`, and committed.
fn git_pinned(url: &str, hash: &str) -> Repo {
    let source = format!("ElsiKora/Gate:git@{VERSION}");
    let repo = Repo::new();
    repo.write(
        "gate.toml",
        &format!(
            "[gate]\nversion = \"{VERSION}\"\n\n[plugins]\ngit = {{ source = \"{source}\", options = {{ main = [\"refs/heads/main\"] }} }}\n\n[rules]\n\"git/commit-message\" = \"error\"\n"
        ),
    )
    .write(
        "gate.lock",
        &pinned(&[(&source, 'b')])
            .replace("https://example.invalid/b.wasm", url)
            .replace(&"b".repeat(64), hash),
    );
    repo.commit();
    repo
}

#[test]
fn lock_set_file_admits_the_build_and_check_runs_exactly_it_before_it_is_published() {
    let server = Server::start();
    let wasm = git_component();
    let url = server.url(&format!(
        "/acme/releases/download/plugin-git-v{VERSION}/git.wasm"
    ));
    let repo = git_pinned(&url, &"b".repeat(64));
    let build = tempfile::tempdir().expect("build");
    let file = build.path().join("git.wasm");
    std::fs::write(&file, &wasm).expect("build");
    let hash = sha256(&wasm);

    let output = repo.gate(
        &[
            "lock",
            "--set",
            &format!("git={url}"),
            "--file",
            path(&file),
        ],
        None,
        &[],
    );
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(
        repo.read("gate.lock")
            .contains(&format!("url = \"{url}\"\nsha256 = \"{hash}\"\n")),
        "{}",
        repo.read("gate.lock")
    );
    let entry = repo.cache.path().join("blobs/sha256").join(&hash);
    assert_eq!(
        std::fs::read(&entry).expect("the build is in the cache"),
        wasm
    );
    repo.commit();

    // The asset is not published: the URL answers 404, so the run can only use the admitted build.
    let output = repo.gate(&["check"], None, &[]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}{}",
        text(&output.stdout),
        text(&output.stderr)
    );
    assert!(
        text(&output.stdout).contains("gate check (tree): 1 rule, 0 errors"),
        "{}",
        text(&output.stdout)
    );
    assert!(server.requests().is_empty(), "nothing was downloaded");
    server.stop();
}

#[test]
fn another_file_under_the_pinned_sha256_is_refused_and_nothing_runs() {
    let server = Server::start();
    let url = server.url("/acme/releases/download/plugin-git-v9.9.9/git.wasm");
    let repo = git_pinned(&url, &"b".repeat(64));
    let build = tempfile::tempdir().expect("build");
    let file = build.path().join("git.wasm");
    std::fs::write(&file, b"\0asm the build that was pinned").expect("build");
    let output = repo.gate(
        &[
            "lock",
            "--set",
            &format!("git={url}"),
            "--file",
            path(&file),
        ],
        None,
        &[],
    );
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    repo.commit();
    let hash = sha256(b"\0asm the build that was pinned");
    let entry = repo.cache.path().join("blobs/sha256").join(&hash);
    std::fs::write(&entry, b"\0asm another build").expect("replace the entry");

    let output = repo.gate(&["check"], None, &[]);
    assert_eq!(output.status.code(), Some(2), "{}", text(&output.stderr));
    assert!(
        !text(&output.stdout).contains("gate check"),
        "no rule ran: {}",
        text(&output.stdout)
    );
    assert!(
        !entry.exists(),
        "the entry that is not the pinned file is gone"
    );
    assert!(
        text(&output.stderr).contains(&format!("plugin git = ElsiKora/Gate:git@{VERSION}: "))
            && text(&output.stderr).contains("--file <the built .wasm>"),
        "{}",
        text(&output.stderr)
    );
    server.stop();
}

/// The parts of the cache a generated CI job with `[ci.github] cache = true` restores; `core/` and
/// `tools/` never are (`crates/gate/tests/cli.rs` checks the generated paths).
const RESTORED: [&str; 5] = ["blobs", "modules", "results", "declarations", "git"];

/// A copy of the parts of `cache` a CI job restores, in a new directory, as `actions/cache` puts
/// them in a fresh job.
fn restored(cache: &Path) -> tempfile::TempDir {
    let copy = tempfile::tempdir().expect("restored cache");
    for part in RESTORED {
        let from = cache.join(part);
        if !from.exists() {
            continue;
        }
        for file in files(&from) {
            let to = copy.path().join(part).join(&file);
            std::fs::create_dir_all(to.parent().expect("parent")).expect("directories");
            std::fs::copy(from.join(&file), &to).expect("copy");
        }
    }
    copy
}

#[test]
fn a_tampered_plugin_in_a_restored_cache_is_never_run() {
    let server = Server::start();
    let wasm = git_component();
    let route = format!("/acme/releases/download/plugin-git-v{VERSION}/git.wasm");
    let url = server.url(&route);
    let repo = git_pinned(&url, &"b".repeat(64));
    let build = tempfile::tempdir().expect("build");
    let file = build.path().join("git.wasm");
    std::fs::write(&file, &wasm).expect("build");
    let hash = sha256(&wasm);
    let output = repo.gate(
        &[
            "lock",
            "--set",
            &format!("git={url}"),
            "--file",
            path(&file),
        ],
        None,
        &[],
    );
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    repo.commit();
    // A first job fills the cache: the plugin, its compiled module, its declaration, its results.
    let output = repo.gate(&["check"], None, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(
        repo.cache.path().join("modules").exists() && repo.cache.path().join("results").exists(),
        "the first run filled the cache"
    );
    // A later commit, so the call is not answered from the result cache and the plugin must load.
    repo.write("later.txt", "a later commit\n");
    repo.commit();
    let tampered = b"\0asm a plugin someone put into the cache entry";

    // A later job restores the cache, in which another step of the branch replaced the plugin. The
    // asset is not published, so the run cannot fetch the pinned file: it fails closed.
    let first = restored(repo.cache.path());
    let entry = first.path().join("blobs/sha256").join(&hash);
    std::fs::write(&entry, tampered).expect("tamper with the restored plugin");
    let output = repo.gate(&["check"], None, &[("GATE_CACHE_DIR", path(first.path()))]);
    assert_eq!(
        output.status.code(),
        Some(2),
        "{}{}",
        text(&output.stdout),
        text(&output.stderr)
    );
    assert!(
        !text(&output.stdout).contains("gate check"),
        "no rule ran: {}",
        text(&output.stdout)
    );
    assert!(!entry.exists(), "the tampered entry is gone");
    let asked = server.requests().len();
    assert_eq!(
        asked,
        1,
        "it asked for the pinned file: {:?}",
        server.requests()
    );

    // With the asset published, the run fetches the pinned file in place of the tampered one.
    server.serve(&route, wasm.clone());
    let second = restored(repo.cache.path());
    let entry = second.path().join("blobs/sha256").join(&hash);
    std::fs::write(&entry, tampered).expect("tamper with the restored plugin");
    let output = repo.gate(&["check"], None, &[("GATE_CACHE_DIR", path(second.path()))]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}{}",
        text(&output.stdout),
        text(&output.stderr)
    );
    assert_eq!(
        std::fs::read(&entry).expect("the entry"),
        wasm,
        "the entry is the pinned file again"
    );
    assert_eq!(
        server.requests().len(),
        asked + 1,
        "one download: {:?}",
        server.requests()
    );
    server.stop();
}

/// The hello example plugin built from this tree, as a second plugin a lock pins.
fn hello_component() -> Vec<u8> {
    built::component("gate-plugin-hello", "gate_plugin_hello", "")
        .1
        .clone()
}

/// The paths the server was asked for, from the `from`th request on.
fn asked_since(server: &Server, from: usize) -> Vec<String> {
    server
        .requests()
        .into_iter()
        .skip(from)
        .map(|request| request.path)
        .collect()
}

/// A repository pinning two plugins, git and hello, whose cache a first job filled; then the git
/// pin moved to another build, served at another URL, and the hello pin stayed.
struct MovedPin {
    server: Server,
    repo: Repo,
    /// The sha256 of the git build pinned first, of the build it moved to, and of hello.
    git: String,
    moved: String,
    hello: String,
    /// The bytes of the build the git pin moved to, and of hello.
    moved_bytes: Vec<u8>,
    hello_bytes: Vec<u8>,
    /// The route of the moved build.
    moved_route: &'static str,
}

impl MovedPin {
    fn new() -> Self {
        let server = Server::start();
        let git_bytes = git_component();
        // The same component with one more custom section: other bytes under another sha256, as
        // a release moves the pin.
        let mut moved_bytes = git_bytes.clone();
        moved_bytes.extend_from_slice(&[0, 6, 5]);
        moved_bytes.extend_from_slice(b"moved");
        let hello_bytes = hello_component();
        let git_route = format!("/acme/releases/download/plugin-git-v{VERSION}/git.wasm");
        let moved_route = "/acme/releases/download/plugin-git-moved/git.wasm";
        let hello_route = "/acme/releases/download/plugin-hello-v0.1.0/hello.wasm";
        server.serve(&git_route, git_bytes.clone());
        server.serve(moved_route, moved_bytes.clone());
        server.serve(hello_route, hello_bytes.clone());
        let (git, moved, hello) = (
            sha256(&git_bytes),
            sha256(&moved_bytes),
            sha256(&hello_bytes),
        );

        let git_source = format!("ElsiKora/Gate:git@{VERSION}");
        let hello_source = "acme/rules:hello@0.1.0";
        let repo = Repo::new();
        repo.write(
            "gate.toml",
            &format!(
                "[gate]\nversion = \"{VERSION}\"\n\n[plugins]\ngit = {{ source = \"{git_source}\", options = {{ main = [\"refs/heads/main\"] }} }}\nhello = {{ source = \"{hello_source}\" }}\n\n[rules]\n\"git/commit-message\" = \"error\"\n"
            ),
        )
        .write(
            "gate.lock",
            &pinned(&[(&git_source, 'b'), (hello_source, 'c')])
                .replace("https://example.invalid/b.wasm", &server.url(&git_route))
                .replace(&"b".repeat(64), &git)
                .replace("https://example.invalid/c.wasm", &server.url(hello_route))
                .replace(&"c".repeat(64), &hello),
        );
        repo.commit();

        // A job under the first lock fills the cache: both plugins, the git plugin's compiled
        // module, both declarations and the git call's result.
        passed(&repo.gate(&["check"], None, &[]));
        assert_eq!(asked_since(&server, 0).len(), 2, "{:?}", server.requests());
        // A later job under the same lock restores it and answers the call from its result.
        let same = restored(repo.cache.path());
        let output = checked_in(&repo, same.path());
        assert!(
            text(&output.stderr).contains("timings: load: not loaded, every call cached: git\n"),
            "{}",
            text(&output.stderr)
        );

        repo.write(
            "gate.lock",
            &repo
                .read("gate.lock")
                .replace(&server.url(&git_route), &server.url(moved_route))
                .replace(&git, &moved),
        );
        Self {
            server,
            repo,
            git,
            moved,
            hello,
            moved_bytes,
            hello_bytes,
            moved_route,
        }
    }

    /// A copy of the first job's cache, as a job under the moved pin restores it, checked once.
    /// Its download of the first git build is changed before the run: the lock no longer names
    /// it, so the run never reads it.
    fn restored_and_checked(&self) -> (tempfile::TempDir, Output) {
        let copy = restored(self.repo.cache.path());
        std::fs::write(
            blob_at(copy.path(), &self.git),
            b"\0asm not the previous build",
        )
        .expect("change the previous blob");
        let output = checked_in(&self.repo, copy.path());
        (copy, output)
    }
}

/// Where the cache at `cache` holds the download with this sha256.
fn blob_at(cache: &Path, sha256: &str) -> PathBuf {
    cache.join("blobs/sha256").join(sha256)
}

/// The run passed its one rule.
fn passed(output: &Output) {
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}{}",
        text(&output.stdout),
        text(&output.stderr)
    );
    assert!(
        text(&output.stdout).contains("gate check (tree): 1 rule, 0 errors"),
        "{}",
        text(&output.stdout)
    );
}

/// `gate check --timings` of `repo` on the cache at `cache`, which passed.
fn checked_in(repo: &Repo, cache: &Path) -> Output {
    let output = repo.gate(
        &["check", "--timings"],
        None,
        &[("GATE_CACHE_DIR", path(cache))],
    );
    passed(&output);
    output
}

#[test]
fn a_cache_restored_after_a_pin_moved_serves_only_what_the_new_lock_pins() {
    let moved = MovedPin::new();
    let asked = moved.server.requests().len();
    let (copy, output) = moved.restored_and_checked();
    let cache = copy.path();
    let stderr = text(&output.stderr);

    // The moved plugin is fetched and loads; the unmoved one comes from the restored cache; the
    // previous pin's download is not read.
    assert_eq!(
        asked_since(&moved.server, asked),
        vec![moved.moved_route.to_owned()]
    );
    let read = |sha256: &str| std::fs::read(blob_at(cache, sha256)).expect("a blob");
    assert_eq!(read(&moved.moved), moved.moved_bytes);
    assert_eq!(read(&moved.hello), moved.hello_bytes);
    assert_eq!(read(&moved.git), b"\0asm not the previous build");
    // No result stored under the first lock answers the moved plugin's call: it runs, and its
    // result is stored under the new pin.
    assert!(stderr.contains("timings: load git: module "), "{stderr}");
    assert!(!stderr.contains("every call cached"), "{stderr}");
    assert!(cache.join("results").join(&moved.moved).is_dir());

    // The next job, restoring what that one saved, answers the call from the new result.
    let next = restored(cache);
    let output = checked_in(&moved.repo, next.path());
    assert!(
        text(&output.stderr).contains("timings: load: not loaded, every call cached: git\n"),
        "{}",
        text(&output.stderr)
    );
    assert_eq!(asked_since(&moved.server, asked + 1), Vec::<String>::new());
    moved.server.stop();
}

#[test]
fn the_prune_before_a_save_removes_what_a_moved_pin_left_and_keeps_the_rest() {
    let moved = MovedPin::new();
    let (copy, _) = moved.restored_and_checked();
    let cache = copy.path();

    // A prune it cannot do fails, saying what to do: a copy of the restored parts alone, without
    // the tag `bin/gate` writes, may not be Gate's cache.
    let untagged = restored(cache);
    let prune = |cache: &Path| {
        moved.repo.gate(
            &["cache", "prune", "--yes"],
            None,
            &[("GATE_CACHE_DIR", path(cache))],
        )
    };
    let output = prune(untagged.path());
    assert_eq!(output.status.code(), Some(2), "{}", text(&output.stdout));
    let stderr = text(&output.stderr);
    assert!(
        stderr.contains("has no CACHEDIR.TAG") && stderr.contains("nothing was pruned"),
        "{stderr}"
    );
    assert!(blob_at(untagged.path(), &moved.git).exists());

    // The job prunes what the new lock no longer pins: the previous pin's download, declaration
    // and results. What the lock pins and the compiled modules stay.
    let previous = [
        blob_at(cache, &moved.git),
        cache.join("declarations").join(&moved.git),
        cache.join("results").join(&moved.git),
    ];
    for path in &previous {
        assert!(
            path.exists(),
            "{} is there before the prune",
            path.display()
        );
    }
    let output = prune(cache);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    for gone in &previous {
        assert!(!gone.exists(), "{} is pruned", gone.display());
    }
    for kept in [
        blob_at(cache, &moved.moved),
        blob_at(cache, &moved.hello),
        cache.join("declarations").join(&moved.moved),
        cache.join("declarations").join(&moved.hello),
        cache.join("results").join(&moved.moved),
    ] {
        assert!(kept.exists(), "{} is kept", kept.display());
    }
    assert!(
        !files(&cache.join("modules")).is_empty(),
        "the compiled modules are kept"
    );

    // What the prune left answers the next job's call.
    let next = restored(cache);
    let output = checked_in(&moved.repo, next.path());
    assert!(
        text(&output.stderr).contains("timings: load: not loaded, every call cached: git\n"),
        "{}",
        text(&output.stderr)
    );
    moved.server.stop();
}

#[test]
fn a_pin_whose_blob_is_missing_and_cannot_be_downloaded_fails_closed_and_says_what_to_do() {
    let server = Server::start();
    let url = server.url("/acme/releases/download/plugin-git-v9.9.9/git.wasm");
    let repo = git_pinned(&url, &"d".repeat(64));

    let output = repo.gate(&["check"], None, &[]);
    assert_eq!(output.status.code(), Some(2), "{}", text(&output.stderr));
    assert!(
        !text(&output.stdout).contains("gate check"),
        "no rule ran: {}",
        text(&output.stdout)
    );
    let stderr = text(&output.stderr);
    assert!(
        stderr.contains(&format!("plugin git = ElsiKora/Gate:git@{VERSION}: ")),
        "{stderr}"
    );
    assert!(
        stderr.contains(&format!(
            "; if the asset is not published yet, publish it, or admit the build on this machine with gate lock --set git={url} --file <the built .wasm>"
        )),
        "{stderr}"
    );
    assert!(
        blobs(repo.cache.path()).is_empty(),
        "nothing entered the cache"
    );
    server.stop();
}

#[test]
fn a_refused_download_or_a_missing_credential_gets_no_admit_advice() {
    for status in [401, 403] {
        let server = Server::start();
        let path = "/acme/releases/download/plugin-git-v9.9.9/git.wasm";
        server.route(path, Route::status(status));
        let repo = git_pinned(&server.url(path), &"d".repeat(64));

        let output = repo.gate(&["check"], None, &[]);
        assert_eq!(output.status.code(), Some(2), "{}", text(&output.stderr));
        let stderr = text(&output.stderr);
        assert!(
            stderr.contains(&format!("HTTP {status}")) && !stderr.contains("--file"),
            "{stderr}"
        );
        server.stop();
    }

    // A GitHub release asset refused without a credential may be private: the advice is to set a
    // credential, never to pin a local build.
    let server = Server::start();
    let url = server.url("/acme/rules/releases/download/plugin-git-v9.9.9/git.wasm");
    let repo = git_pinned(&url, &"d".repeat(64));
    let output = repo.gate(&["check"], Some(&server), &[]);
    assert_eq!(output.status.code(), Some(2), "{}", text(&output.stderr));
    let stderr = text(&output.stderr);
    assert!(
        stderr.contains("was refused without a credential (HTTP 404)")
            && !stderr.contains("--file"),
        "{stderr}"
    );
    server.stop();
}

#[test]
fn a_gate_in_a_step_says_why_it_has_no_credential_and_the_same_check_as_an_entry_has_one() {
    let token = "invented-token-that-must-not-show";
    let server = Server::start();
    let bytes = b"\0asm no plugin";
    let url = server.url("/acme/rules/releases/download/plugin-git-v9.9.9/git.wasm");
    let bearer = format!("Bearer {token}");
    server.route(
        "/repos/acme/rules/releases/tags/plugin-git-v9.9.9",
        Route::ok(release_json(&[(
            "git.wasm",
            &server.url("/repos/acme/rules/releases/assets/7"),
            &url,
            None,
        )]))
        .authorized(&bearer),
    );
    server.route(
        "/repos/acme/rules/releases/assets/7",
        Route::redirect(&server.url("/storage/git")).authorized(&bearer),
    );
    server.serve("/storage/git", bytes.to_vec());
    let repo = git_pinned(&url, &sha256(bytes));
    let configured = repo.read("gate.toml");
    repo.write(
        "gate.toml",
        &format!(
            "{configured}\n[steps]\nhistory = {{ run = \"'{}' check\" }}\n",
            env!("CARGO_BIN_EXE_gate")
        ),
    );
    repo.commit();
    let fetched = || {
        server
            .requests()
            .iter()
            .any(|request| request.path == "/storage/git")
    };

    let environment = [("GATE_GITHUB_TOKEN", token)];
    let output = repo.gate(&["run", "history"], Some(&server), &environment);
    let said = format!("{}{}", text(&output.stdout), text(&output.stderr));
    assert_eq!(output.status.code(), Some(1), "{said}");
    assert!(
        said.contains(&format!(
            "at {url} was refused without a credential (HTTP 404): step history of gate run started this gate, and a step gets neither GATE_GITHUB_TOKEN nor GITHUB_TOKEN. If acme/rules is private, call gate outside gate run, from an entry of the CI job's run or of the hook"
        )),
        "{said}"
    );
    assert!(!said.contains(token), "the token shows: {said}");
    assert!(!fetched(), "the step had no credential");

    // The variable alone names the step, and a value that is no step's name counts as none.
    for (step, named) in [("history", true), ("No Step", false), ("", false)] {
        let output = repo.gate(&["check"], Some(&server), &[("GATE_STEP", step)]);
        let said = text(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{step:?}: {said}");
        assert!(
            said.contains("was refused without a credential (HTTP 404)"),
            "{step:?}: {said}"
        );
        assert_eq!(
            said.contains("of gate run started this gate"),
            named,
            "{step:?}: {said}"
        );
        assert_eq!(
            said.contains("; if acme/rules is private, set GATE_GITHUB_TOKEN"),
            !named,
            "{step:?}: {said}"
        );
    }

    // What the job runs for a `check` entry: the download succeeds, and only then is the file found
    // to be no plugin.
    let output = repo.gate(&["check"], Some(&server), &environment);
    let said = format!("{}{}", text(&output.stdout), text(&output.stderr));
    assert_eq!(output.status.code(), Some(2), "{said}");
    assert!(
        fetched() && !said.contains("without a credential") && !said.contains(token),
        "{said}"
    );
}

#[test]
fn lock_set_needs_a_readable_file_and_a_declared_name_and_has_no_sha256() {
    let server = Server::start();
    let url = server.url("/acme/releases/download/plugin-git-v9.9.9/git.wasm");
    let repo = git_pinned(&url, &"b".repeat(64));
    let before = repo.read("gate.lock");
    let build = tempfile::tempdir().expect("build");
    let file = build.path().join("git.wasm");
    std::fs::write(&file, b"\0asm a build").expect("build");
    let set = format!("git={url}");

    for arguments in [
        vec!["lock", "--set", &set],
        vec!["lock", "--file", path(&file)],
        vec!["lock", "--set", &set, "--sha256", &"e".repeat(64)],
    ] {
        let output = repo.gate(&arguments, None, &[]);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{arguments:?}: {}",
            text(&output.stderr)
        );
    }

    let missing = build.path().join("missing.wasm");
    let output = repo.gate(
        &["lock", "--set", &set, "--file", path(&missing)],
        None,
        &[],
    );
    assert_eq!(output.status.code(), Some(2));
    assert!(
        text(&output.stderr).contains(&format!("--file: cannot read {}", missing.display())),
        "{}",
        text(&output.stderr)
    );

    let output = repo.gate(
        &[
            "lock",
            "--set",
            &format!("house={url}"),
            "--file",
            path(&file),
        ],
        None,
        &[],
    );
    assert_eq!(output.status.code(), Some(2), "{}", text(&output.stderr));
    assert!(
        text(&output.stderr).contains("house"),
        "{}",
        text(&output.stderr)
    );

    assert_eq!(repo.read("gate.lock"), before, "gate.lock is unchanged");
    assert!(
        blobs(repo.cache.path()).is_empty(),
        "a refused pin admits nothing"
    );
    server.stop();
}

#[test]
fn overrides_are_refused_by_lock_and_by_no_overrides() {
    let repo = with_plugins();
    repo.write("build/house.wasm", "\0asm");

    let output = repo.gate(&["lock", "--plugin", "house=build/house.wasm"], None, &[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        text(&output.stderr).contains("gate lock refuses --plugin house=build/house.wasm"),
        "{}",
        text(&output.stderr)
    );

    let output = repo.gate(
        &[
            "check",
            "--plugin",
            "house=build/house.wasm",
            "--no-overrides",
        ],
        None,
        &[],
    );
    assert_eq!(output.status.code(), Some(2));
    assert!(
        text(&output.stderr).contains("is refused by --no-overrides"),
        "{}",
        text(&output.stderr)
    );
}

#[test]
fn cache_prune_lists_then_removes_only_what_no_lock_pins() {
    let repo = with_plugins();
    let cache = repo.cache.path();
    for (digit, contents) in [('b', "pinned"), ('d', "unpinned")] {
        let path = cache
            .join("blobs/sha256")
            .join(digit.to_string().repeat(64));
        std::fs::create_dir_all(path.parent().expect("parent")).expect("directories");
        std::fs::write(path, contents).expect("write");
    }
    let unpinned = PathBuf::from("blobs/sha256").join("d".repeat(64));

    // Without the tag gate writes on first use, the directory may not be gate's cache.
    let output = repo.gate(&["cache", "prune", "--yes"], None, &[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        text(&output.stderr).contains("has no CACHEDIR.TAG"),
        "{}",
        text(&output.stderr)
    );
    assert_eq!(files(cache).len(), 2, "nothing removed without the tag");
    std::fs::write(
        cache.join("CACHEDIR.TAG"),
        "Signature: 8a477f597d28d172789f06886806bc55\n",
    )
    .expect("tag");

    let output = repo.gate(&["cache", "prune"], None, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let listing = text(&output.stdout);
    assert!(
        listing.contains("would remove 1 entry, 8 B:\n"),
        "{listing}"
    );
    assert!(
        listing.contains(&format!("  {}  8 B  no lock pins it\n", unpinned.display())),
        "{listing}"
    );
    assert_eq!(files(cache).len(), 3, "a dry run removes nothing");

    let output = repo.gate(&["cache", "prune", "--yes"], None, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let left = vec![
        PathBuf::from("CACHEDIR.TAG"),
        PathBuf::from("blobs/sha256").join("b".repeat(64)),
    ];
    assert_eq!(files(cache), left);

    // A bound written wrong is refused before anything is listed.
    for (flag, value) in [
        ("--max-size", "2X"),
        ("--max-size", "G"),
        ("--max-size", "1.5G"),
        ("--older-than", "ten"),
        ("--older-than", "+30"),
    ] {
        let output = repo.gate(&["cache", "prune", flag, value], None, &[]);
        assert_eq!(output.status.code(), Some(2), "{flag} {value}");
        let form = if flag == "--max-size" {
            "write a whole number and M or G, such as 512M or 2G"
        } else {
            "is not a number of days; write a whole number, such as 30"
        };
        assert!(
            text(&output.stderr).contains(form),
            "{flag} {value}: {}",
            text(&output.stderr)
        );
    }

    // A pinned download larger than --max-size stays, and prune says why the cache stays over.
    std::fs::write(
        cache.join("blobs/sha256").join("b".repeat(64)),
        vec![b'p'; 2 << 20],
    )
    .expect("a large pinned download");
    let output = repo.gate(
        &[
            "cache",
            "prune",
            "--max-size",
            "1M",
            "--older-than",
            "0",
            "--yes",
        ],
        None,
        &[],
    );
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(
        text(&output.stdout).contains(
            "over --max-size 1.0 MiB: what is left is pinned downloads, modules/ and files in use, which no bound removes"
        ),
        "{}",
        text(&output.stdout)
    );
    assert_eq!(files(cache), left);
}

/// `with_plugins`, with its cache tagged as gate's.
fn with_plugins_and_a_tagged_cache() -> Repo {
    let repo = with_plugins();
    std::fs::write(
        repo.cache.path().join("CACHEDIR.TAG"),
        "Signature: 8a477f597d28d172789f06886806bc55\n",
    )
    .expect("tag");
    repo
}

/// `repo` with a linked worktree named `linked` in `parent`; its git directory is
/// `.git/worktrees/linked`.
fn linked_worktree(repo: &Repo, parent: &Path) -> PathBuf {
    let root = parent.join("linked");
    repo.git(&["worktree", "add", "-q", path(&root)]);
    root
}

/// Everything a run started by [`spawn_gate`] wrote to stderr: the lines [`waited_keeping`] read,
/// then the rest. Call it once the run has ended.
fn stderr_of(mut seen: Vec<String>, lines: &Receiver<String>) -> String {
    seen.extend(lines.iter());
    seen.join("\n")
}

/// Starts `gate cache prune` with `arguments` in `repo`, lets `before_end` act once the run has
/// said it waits or has ended, and returns whether it waited, its output and its stderr. A run
/// that waits for itself is stopped, so a broken guard fails the test instead of hanging it.
fn prune_run(
    repo: &Repo,
    arguments: &[&str],
    before_end: impl FnOnce(),
    may_wait: bool,
) -> (bool, Output, String) {
    let (mut child, lines) = spawn_gate(repo, arguments, None);
    let mut seen = Vec::new();
    let prune_waited = waited_keeping(&lines, &mut seen);
    if prune_waited && !may_wait {
        let _ = child.kill();
    }
    before_end();
    let output = child.wait_with_output().expect("prune");
    let stderr = stderr_of(seen, &lines);
    (prune_waited, output, stderr)
}

#[test]
fn a_cache_prune_waits_for_a_lock_set_between_admit_and_write() {
    let repo = with_plugins_and_a_tagged_cache();
    // As `gate lock --set house=<url> --file house.wasm` does under its guard: the build is
    // admitted to the cache first, and the pin is written after.
    let guard = hold_guard(&repo);
    let build = tempfile::tempdir().expect("build");
    let file = build.path().join("house.wasm");
    std::fs::write(&file, b"a house build that is not published yet").expect("build");
    let admitted = gate_host::cache::Cache::at(repo.cache.path())
        .admit(&file)
        .expect("admit");
    let blob = repo
        .cache
        .path()
        .join("blobs/sha256")
        .join(admitted.as_str());
    assert!(blob.exists(), "the build is in the cache");

    let (prune_waited, output, stderr) = prune_run(
        &repo,
        &["cache", "prune", "--yes"],
        || {
            repo.write(
                "gate.lock",
                &pinned(&[
                    ("ElsiKora/Gate:git@0.1.0", 'b'),
                    ("acme/rules:house@1.2.0", 'c'),
                ])
                .replace(&"c".repeat(64), admitted.as_str()),
            );
            drop(guard);
        },
        true,
    );

    assert!(
        prune_waited,
        "prune waits for the lock --set: {stderr}\n{}",
        text(&output.stdout)
    );
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert!(
        blob.exists(),
        "the build lock --set admitted and pinned stays: {stderr}\n{}",
        text(&output.stdout)
    );
}

#[test]
fn a_cache_prune_without_yes_takes_no_guard() {
    let repo = with_plugins_and_a_tagged_cache();
    let guard = hold_guard(&repo);
    let (listing_waited, output, stderr) =
        prune_run(&repo, &["cache", "prune"], || drop(guard), true);

    assert!(
        !listing_waited,
        "a listing removes nothing and waits for no gate lock: {stderr}"
    );
    assert_eq!(output.status.code(), Some(0), "{stderr}");
}

#[test]
fn a_cache_prune_waits_for_a_lock_run_in_another_worktree() {
    let repo = with_plugins_and_a_tagged_cache();
    let parent = tempfile::tempdir().expect("worktrees");
    linked_worktree(&repo, parent.path());
    // A `gate lock --set` in the linked worktree holds that worktree's guard only.
    let guard = hold_guard_in(&repo.path().join(".git/worktrees/linked"));
    let (prune_waited, output, stderr) =
        prune_run(&repo, &["cache", "prune", "--yes"], || drop(guard), true);

    assert!(
        prune_waited,
        "prune reads the linked worktree's gate.lock, so it waits for its guard: {stderr}"
    );
    assert_eq!(output.status.code(), Some(0), "{stderr}");
}

#[cfg(unix)]
#[test]
fn a_cache_prune_given_one_worktree_by_its_path_and_through_a_symlink_takes_its_guard_once() {
    let repo = with_plugins_and_a_tagged_cache();
    let parent = tempfile::tempdir().expect("worktrees");
    let linked = linked_worktree(&repo, parent.path());
    let links = tempfile::tempdir().expect("links");
    let link = links.path().join("linked");
    std::os::unix::fs::symlink(&linked, &link).expect("symlink");
    // No other run holds a guard: a guard taken twice would make prune wait for itself.
    let (prune_waited, output, stderr) = prune_run(
        &repo,
        &["cache", "prune", "--yes", path(&linked), path(&link)],
        || {},
        false,
    );

    assert!(
        !prune_waited,
        "prune takes each guard once and waits for none: {stderr}"
    );
    assert_eq!(output.status.code(), Some(0), "{stderr}");
}

#[test]
fn a_cache_prune_skips_a_locked_worktree_whose_directory_is_empty() {
    let repo = with_plugins_and_a_tagged_cache();
    let parent = tempfile::tempdir().expect("worktrees");
    let linked = linked_worktree(&repo, parent.path());
    repo.git(&[
        "worktree",
        "lock",
        "--reason",
        "on removable media",
        path(&linked),
    ]);
    // As when its media is not mounted: the mount point is there, and empty.
    std::fs::remove_dir_all(&linked).expect("unmount");
    std::fs::create_dir(&linked).expect("mount point");
    let (prune_waited, output, stderr) =
        prune_run(&repo, &["cache", "prune", "--yes"], || {}, false);

    assert!(!prune_waited, "{stderr}");
    assert_eq!(
        output.status.code(),
        Some(0),
        "a worktree with no .git has no lock and no run to wait for: {stderr}"
    );
}

#[test]
fn a_cache_prune_with_a_git_older_than_2_36_says_so() {
    let repo = with_plugins_and_a_tagged_cache();
    // A git 2.30 first on PATH: it knows no `worktree list -z` and answers with its usage, as gits
    // before 2.36 do; every other command goes to the real git.
    let git = repo.bin.path().join("git");
    write_script(
        &git,
        concat!(
            "#!/bin/sh\n",
            "case \" $* \" in\n",
            "  *\" worktree list \"*\" -z \"*) echo \"error: unknown switch \\`z'\" >&2;",
            " echo 'usage: git worktree list [<options>]' >&2; exit 129 ;;\n",
            "  *\" version \"*) echo 'git version 2.30.1'; exit 0 ;;\n",
            "esac\n",
            "PATH=/usr/bin:/bin exec git \"$@\"\n",
        ),
    );

    for arguments in [&["cache", "prune", "--yes"][..], &["cache", "prune"][..]] {
        let output = repo.gate(arguments, None, &[]);
        let stderr = text(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{arguments:?}: {stderr}");
        assert!(
            stderr.contains("gate cache prune needs git 2.36 or later (found 2.30.1)"),
            "{arguments:?}: {stderr}"
        );
        assert!(!stderr.contains("usage:"), "{arguments:?}: {stderr}");
    }
}

/// The git plugin built from this tree for wasm32-wasip2, as its release would carry it.
fn git_component() -> Vec<u8> {
    built::component("gate-plugin-git", "git", "").1.clone()
}

#[test]
fn every_suggestion_of_a_fresh_gate_toml_uncommented_checks_clean() {
    let server = Server::start();
    core_release(&server, &core_archive(), Duration::ZERO);
    let wasm = git_component();
    let tag = format!("plugin-git-v{VERSION}");
    let download = format!("/ElsiKora/Gate/releases/download/{tag}/git.wasm");
    server.serve(&download, wasm.clone());
    server.serve(
        &format!("/repos/ElsiKora/Gate/releases/tags/{tag}"),
        release_json(&[(
            "git.wasm",
            &server.url("/repos/ElsiKora/Gate/releases/assets/9"),
            &server.url(&download),
            Some(&sha256(&wasm)),
        )]),
    );
    let repo = Repo::new();
    let output = repo.gate(&["init"], Some(&server), &[]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));

    // A newcomer uncomments every suggested line: the tables and the entries in them.
    let fresh = repo.read("gate.toml");
    let uncommented: String = fresh
        .lines()
        .map(|line| match line.strip_prefix("# ") {
            Some(rest) if rest.starts_with('[') || rest.contains(" = ") => rest,
            _ => line,
        })
        .fold(String::new(), |mut text, line| {
            let _ = writeln!(text, "{line}");
            text
        });
    assert!(
        uncommented.contains("\n[plugins]\n") && uncommented.contains("\n[rules]\n"),
        "{uncommented}"
    );
    repo.write("gate.toml", &uncommented);
    // As init says: gate reads tracked files only.
    repo.git(&["add", "gate.toml", "gate.lock", "bin/gate"]);

    let output = repo.gate(&["lock"], Some(&server), &[]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    repo.commit();
    let output = repo.gate(&["check"], Some(&server), &[]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}{}",
        text(&output.stdout),
        text(&output.stderr)
    );
    assert!(
        text(&output.stdout).contains("gate check (tree): 2 rules, 0 errors"),
        "every suggested rule ran: {}",
        text(&output.stdout)
    );
    server.stop();
}

/// A repository pinning the git plugin built from this tree, admitted with `gate lock --set
/// --file` under a URL that answers 404, and committed. Returns it and the pinned sha256.
fn admitted(server: &Server) -> (Repo, String) {
    let wasm = git_component();
    let url = server.url(&format!(
        "/acme/releases/download/plugin-git-v{VERSION}/git.wasm"
    ));
    let repo = git_pinned(&url, &"b".repeat(64));
    let build = tempfile::tempdir().expect("build");
    let file = build.path().join("git.wasm");
    std::fs::write(&file, &wasm).expect("build");
    let output = repo.gate(
        &[
            "lock",
            "--set",
            &format!("git={url}"),
            "--file",
            path(&file),
        ],
        None,
        &[],
    );
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    repo.commit();
    (repo, sha256(&wasm))
}

/// The repository of [`admitted`], checked once with `--timings`: the plugin compiled, and its
/// declaration and its call's result are in the cache. Returns the repository, the pinned sha256
/// and what the first check wrote to stderr.
fn checked_once(server: &Server) -> (Repo, String, String) {
    let (repo, hash) = admitted(server);
    let output = repo.gate(&["check", "--timings"], None, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(
        text(&output.stdout).contains("gate check (tree): 1 rule, 0 errors"),
        "{}",
        text(&output.stdout)
    );
    (repo, hash, text(&output.stderr))
}

/// Removes the pinned blob from the cache, so a run that still reads it cannot.
fn remove_blob(repo: &Repo, hash: &str) {
    std::fs::remove_file(repo.cache.path().join("blobs/sha256").join(hash)).expect("remove");
}

/// The run failed with a gate error and no rule ran, so no cached result was served.
fn refused(output: &Output) {
    assert_eq!(
        output.status.code(),
        Some(2),
        "{}{}",
        text(&output.stdout),
        text(&output.stderr)
    );
    assert!(
        !text(&output.stdout).contains("gate check"),
        "no result was served: {}",
        text(&output.stdout)
    );
}

/// Sets the last use of `path` to `days` days ago, as an earlier run would have left it.
fn used_days_ago(path: &Path, days: u64) {
    std::fs::File::options()
        .write(true)
        .open(path)
        .and_then(|file| {
            file.set_modified(std::time::SystemTime::now() - Duration::from_hours(24 * days))
        })
        .expect("set the last use");
}

/// Writes `path`, with its directories, and sets its last use to `days` days ago.
fn left_by_another_core(path: &Path, days: u64) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("directories");
    std::fs::write(path, b"{}").expect("an entry of another core");
    used_days_ago(path, days);
}

#[test]
fn the_ci_prune_bound_removes_what_another_core_left_and_keeps_what_this_run_used() {
    let server = Server::start();
    let (repo, hash, _) = checked_once(&server);
    let cache = repo.cache.path();
    let declarations = cache.join("declarations").join(&hash);
    let results = cache.join("results").join(&hash);
    let ours: Vec<PathBuf> = [&declarations, &results]
        .into_iter()
        .flat_map(|directory| {
            files(directory)
                .into_iter()
                .map(|file| directory.join(file))
        })
        .collect();
    assert!(
        ours.iter().any(|path| path.starts_with(&declarations))
            && ours.iter().any(|path| path.starts_with(&results)),
        "a declaration and a result of this core: {ours:?}"
    );

    // The entry restored after a move of the core pin holds what the previous core wrote under
    // the same plugin: its declaration and its result, under names this core never reads. One
    // pair was last used 31 days ago, one 10 days ago. This core's own entries were last used
    // 31 days ago too.
    let digest = |text: &str| sha256(text.as_bytes());
    let old = [
        declarations.join(digest("a previous core")),
        results.join("ab").join(digest("a previous core's result")),
    ];
    let recent = [
        declarations.join(digest("a recent core")),
        results.join("cd").join(digest("a recent core's result")),
    ];
    for path in &old {
        left_by_another_core(path, 31);
    }
    for path in &recent {
        left_by_another_core(path, 10);
    }
    for path in &ours {
        used_days_ago(path, 31);
    }

    // A job of this core uses its own declaration and result, which sets their last use to now.
    let output = repo.gate(&["check", "--timings"], None, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(
        text(&output.stderr).contains("timings: load: not loaded, every call cached: git\n"),
        "{}",
        text(&output.stderr)
    );

    // The prune of a generated job removes what went unused longer than its bound, and nothing
    // the run used.
    let output = repo.gate(
        &["cache", "prune", "--yes", "--older-than", "30"],
        None,
        &[],
    );
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    for path in &old {
        assert!(!path.exists(), "{} is pruned", path.display());
    }
    for path in recent.iter().chain(&ours) {
        assert!(path.exists(), "{} is kept", path.display());
    }
    assert!(
        cache.join("blobs/sha256").join(&hash).exists(),
        "the pinned download is kept"
    );
    assert!(
        !files(&cache.join("modules")).is_empty(),
        "the compiled modules are kept"
    );

    // The next job finds everything it uses.
    let output = repo.gate(&["check", "--timings"], None, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(
        text(&output.stderr).contains("timings: load: not loaded, every call cached: git\n"),
        "{}",
        text(&output.stderr)
    );
    assert!(server.requests().is_empty(), "nothing was downloaded");
    server.stop();
}

#[test]
fn a_run_whose_every_call_is_cached_loads_no_plugin_and_says_so() {
    let server = Server::start();
    let (repo, hash, first) = checked_once(&server);
    // The first run compiled the plugin, and its timings say where the load went.
    assert!(first.contains("timings: load git: module "), "{first}");
    assert!(
        first.contains("timings: load: 1 read and verified in ")
            && first.contains(" ms; modules: 0 from the cache, 1 compiled; ")
            && first.contains(" ms compiling, not counted toward --warn-after and --fail-after\n"),
        "{first}"
    );

    // Without the plugin's bytes, the same inputs are answered from the result cache alone.
    remove_blob(&repo, &hash);
    let output = repo.gate(&["check", "--timings"], None, &[]);
    let stderr = text(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert!(
        text(&output.stdout).contains("gate check (tree): 1 rule, 0 errors"),
        "{}",
        text(&output.stdout)
    );
    assert!(
        stderr.contains("timings: load: not loaded, every call cached: git\n"),
        "{stderr}"
    );
    assert!(!stderr.contains("timings: load git:"), "{stderr}");
    assert!(server.requests().is_empty(), "nothing was downloaded");
    server.stop();
}

#[test]
fn a_warm_cache_serves_nothing_once_the_lock_no_longer_pins_the_plugin() {
    let server = Server::start();
    let (repo, hash, _) = checked_once(&server);
    let lock = repo.read("gate.lock");
    let entry = lock
        .find(&format!("\n[plugins.\"ElsiKora/Gate:git@{VERSION}\"]"))
        .expect("the git entry");
    repo.write("gate.lock", &lock[..entry]);
    assert!(!repo.read("gate.lock").contains(&hash));

    let output = repo.gate(&["check"], None, &[]);
    refused(&output);
    assert!(
        text(&output.stderr).contains(&format!(
            "gate.lock does not match the configuration: it does not pin plugin git = ElsiKora/Gate:git@{VERSION}"
        )),
        "{}",
        text(&output.stderr)
    );
    server.stop();
}

#[test]
fn a_warm_cache_serves_nothing_once_the_pinned_sha256_is_edited() {
    let server = Server::start();
    let (repo, hash, _) = checked_once(&server);
    let other = "e".repeat(64);
    repo.write("gate.lock", &repo.read("gate.lock").replace(&hash, &other));

    let output = repo.gate(&["check"], None, &[]);
    refused(&output);
    assert!(
        text(&output.stderr).contains(&format!("plugin git = ElsiKora/Gate:git@{VERSION}: ")),
        "{}",
        text(&output.stderr)
    );
    server.stop();
}

#[test]
fn a_plugin_option_is_checked_without_loading_the_plugin_and_a_new_value_misses_the_cache() {
    let server = Server::start();
    let (repo, hash, _) = checked_once(&server);
    remove_blob(&repo, &hash);
    let toml = repo.read("gate.toml");
    let main = "main = [\"refs/heads/main\"]";
    assert!(toml.contains(main), "{toml}");

    // A value the plugin's options schema refuses: the stored declaration reports it, though the
    // plugin's bytes are gone and every call was cached under the old value.
    repo.write("gate.toml", &toml.replace(main, "main = 5"));
    let output = repo.gate(&["check"], None, &[]);
    refused(&output);
    let stderr = text(&output.stderr);
    assert!(stderr.contains("plugin git options"), "{stderr}");
    assert!(
        !stderr.contains("admit the build"),
        "the plugin was not read: {stderr}"
    );

    // A value the schema takes but the plugin refuses: it is part of the call's request, so the
    // call misses the result cache and needs the plugin, whose bytes are gone: it fails closed.
    repo.write("gate.toml", &toml.replace(main, "main = []"));
    let output = repo.gate(&["check"], None, &[]);
    refused(&output);
    let stderr = text(&output.stderr);
    assert!(
        stderr.contains(&format!("plugin git = ElsiKora/Gate:git@{VERSION}: ")),
        "{stderr}"
    );
    server.stop();
}

#[test]
fn doctor_names_a_plugin_not_compiled_until_gate_sync_compiles_it() {
    let server = Server::start();
    let (repo, _) = admitted(&server);

    let output = repo.gate(&["doctor"], None, &[]);
    assert!(
        text(&output.stdout).contains(&format!(
            "fix  compiled: 1 plugin is not compiled yet under gate {VERSION} (ElsiKora/Gate:git@{VERSION}); run gate sync before the first commit, or the first gate check compiles it\n"
        )),
        "{}",
        text(&output.stdout)
    );

    let output = repo.gate(&["sync"], None, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let output = repo.gate(&["doctor"], None, &[]);
    assert!(
        text(&output.stdout).contains(&format!(
            "ok   compiled: every plugin of gate.lock in the cache is compiled under gate {VERSION}\n"
        )),
        "{}",
        text(&output.stdout)
    );
    server.stop();
}

#[test]
fn a_stored_declaration_that_does_not_parse_is_written_again() {
    let server = Server::start();
    let (repo, hash, _) = checked_once(&server);
    let directory = repo.cache.path().join("declarations").join(&hash);
    let entries = files(&directory);
    assert_eq!(entries.len(), 1, "{entries:?}");
    let entry = directory.join(&entries[0]);
    let declaration = std::fs::read(&entry).expect("the stored declaration");
    std::fs::write(&entry, &declaration[..declaration.len() / 2]).expect("truncate");

    // An entry that does not parse is no declaration: doctor does not call the plugin compiled.
    let output = repo.gate(&["doctor"], None, &[]);
    assert!(
        text(&output.stdout).contains("fix  compiled: 1 plugin is not compiled yet"),
        "{}",
        text(&output.stdout)
    );

    // The next check loads the plugin up front and stores its declaration again.
    let output = repo.gate(&["check"], None, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert_eq!(
        std::fs::read(&entry).expect("the declaration again"),
        declaration
    );
    let output = repo.gate(&["doctor"], None, &[]);
    assert!(
        text(&output.stdout).contains("ok   compiled: "),
        "{}",
        text(&output.stdout)
    );
    server.stop();
}
