//! The command line on synthetic repositories: expected text, formats and exit codes.

use std::fmt::Write as _;
use std::path::Path;
use std::process::{Command, Output};

#[path = "support/script.rs"]
mod script;

use script::write_script;

/// The version of the core under test.
const VERSION: &str = env!("CARGO_PKG_VERSION");

struct Repo {
    directory: tempfile::TempDir,
    cache: tempfile::TempDir,
}

impl Repo {
    fn new() -> Self {
        let repo = Self {
            directory: tempfile::tempdir().expect("temporary directory"),
            cache: tempfile::tempdir().expect("temporary cache"),
        };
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

    /// [`write_script`] at `path` of the repository.
    fn script(&self, path: &str, contents: &str) {
        write_script(&self.path().join(path), contents);
    }

    fn git(&self, arguments: &[&str]) {
        let output = isolated(
            Command::new("git")
                .arg("-C")
                .arg(self.path())
                .args(arguments),
        )
        .output()
        .expect("git");
        assert!(
            output.status.success(),
            "git {arguments:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
    }

    fn gate(&self, arguments: &[&str]) -> Output {
        self.gate_with(arguments, &[])
    }

    fn gate_with(&self, arguments: &[&str], environment: &[(&str, &str)]) -> Output {
        isolated(
            Command::new(env!("CARGO_BIN_EXE_gate"))
                .args(arguments)
                .current_dir(self.path())
                .env("GATE_CACHE_DIR", self.cache.path()),
        )
        .envs(environment.iter().copied())
        .output()
        .expect("gate")
    }

    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.path().join(path)).expect("read")
    }
}

fn isolated(command: &mut Command) -> &mut Command {
    command
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .env_remove("GIT_DIR")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GATE_HEAVY_WRAPPER")
        .env_remove("GATE_STEP")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("utf-8")
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("utf-8")
}

/// A pnpm monorepo with no plugins: `server` and `web` depend on `shared`; `tools/gen` is a project
/// by its gate.toml alone.
fn monorepo() -> Repo {
    let repo = Repo::new();
    repo.write(
        "gate.toml",
        concat!(
            "[gate]\nversion = \"",
            env!("CARGO_PKG_VERSION"),
            "\"\n\n[workspace]\nprojects = \"pnpm\"\nignore = [\"samples/**\"]\n"
        ),
    )
    .write(
        "pnpm-workspace.yaml",
        "packages:\n  - apps/*\n  - packages/*\n",
    )
    .write("package.json", "{\"name\": \"root\", \"private\": true}\n")
    .write(
        "apps/server/package.json",
        "{\"name\": \"@acme/server\", \"dependencies\": {\"shared\": \"workspace:*\"}}\n",
    )
    .write("apps/server/gate.toml", "[project]\nname = \"server\"\n")
    .write("apps/server/src/main.ts", "export const main = 1;\n")
    .write(
        "apps/web/package.json",
        "{\"name\": \"web\", \"dependencies\": {\"shared\": \"workspace:*\"}}\n",
    )
    .write("apps/web/index.ts", "export {};\n")
    .write("packages/shared/package.json", "{\"name\": \"shared\"}\n")
    .write("packages/shared/index.ts", "export const shared = 1;\n")
    .write("tools/gen/gate.toml", "[project]\nname = \"gen\"\n")
    .write("tools/gen/run.sh", "echo gen\n")
    .write("samples/demo/package.json", "{\"name\": \"demo\"}\n")
    .write("docs/guide.md", "# Guide\n");
    repo.commit("initial");
    repo
}

/// The monorepo with plugins, a profile, presets, rules and an exception in `server`.
fn configured() -> Repo {
    let repo = monorepo();
    repo.write(
        "apps/server/gate.toml",
        r#"[project]
name = "server"
extends = ["layers/recommended"]

[plugins]
layers = { source = "ElsiKora/Gate:layers@0.1.0", options = { layout = "modules" } }

[languages.typescript]
tsconfig = "tsconfig.json"

[rules]
"layers/import-direction" = { level = "error", norm = "RULE-IMP-001", options = { roots = ["src"] } }
"layers/field-inventory" = { options-file = "gate/fields.json", levels = { hidden = "warning" }, norms = { hidden = "RULE-FLD-002" } }
"#,
    )
    .write("apps/server/gate/fields.json", "{\"hidden\": [\"password\"]}\n")
    .write(
        "apps/server/gate.exceptions.toml",
        r#"[[exception]]
rule = "layers/import-direction"
target = "src/main.ts:main"
reason = "historic import, removed with the next module split"
owner = "T-9"
"#,
    )
    .write(
        "gate.toml",
        concat!(r#"[gate]
version = ""#, env!("CARGO_PKG_VERSION"), r#""

[workspace]
projects = "pnpm"
ignore = ["samples/**"]

[plugins.git]
source = "ElsiKora/Gate:git@0.1.0"
options = { main = "main" }

[rules]
"git/commit-subject" = { level = "error", norm = "RULE-GIT-001" }

[[profiles]]
projects = ["apps/*"]

[profiles.plugins]
ledger = { source = "ElsiKora/Gate:ledger@0.1.0" }

[profiles.rules]
"ledger/*" = "off"
"#),
    )
    .write(
        "gate.lock",
        &pinned(&[
            "ElsiKora/Gate:git@0.1.0",
            "ElsiKora/Gate:layers@0.1.0",
            "ElsiKora/Gate:ledger@0.1.0",
        ]),
    );
    repo.commit("configure");
    repo
}

/// A `gate.lock` for the core under test and `sources`, with synthetic URLs and checksums.
fn pinned(sources: &[&str]) -> String {
    let mut text = String::from(concat!(
        "[core]\nversion = \"",
        env!("CARGO_PKG_VERSION"),
        "\"\n"
    ));
    for target in ["aarch64-apple-darwin", "x86_64-unknown-linux-musl"] {
        let _ = write!(
            text,
            "\n[core.targets.{target}]\nurl = \"https://example.invalid/gate-{target}.tar.gz\"\nsha256 = \"{}\"\n",
            "a".repeat(64)
        );
    }
    for source in sources {
        let _ = write!(
            text,
            "\n[plugins.\"{source}\"]\nurl = \"https://example.invalid/plugin.wasm\"\nsha256 = \"{}\"\n",
            "b".repeat(64)
        );
    }
    text
}

#[test]
fn check_on_a_monorepo_with_no_plugins_prints_an_empty_report() {
    let repo = monorepo();
    let output = repo.gate(&["check"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "gate check (tree): 0 rules, 0 errors, 0 warnings; projects: ran gen, server, shared, web; skipped none\n"
    );
}

#[test]
fn check_staged_runs_only_what_the_staged_change_touches() {
    let repo = monorepo();
    repo.write("packages/shared/index.ts", "export const shared = 2;\n");
    repo.git(&["add", "packages/shared/index.ts"]);
    repo.write("tools/gen/run.sh", "echo unstaged\n");

    let output = repo.gate(&["check", "--staged"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "ran server: depends on shared\n\
         ran shared: changed packages/shared/index.ts\n\
         ran web: depends on shared\n\
         skipped gen: no change\n\
         gate check (staged): 0 rules, 0 errors, 0 warnings; projects: ran server, shared, web; skipped gen\n"
    );
}

#[test]
fn check_changed_since_a_base() {
    let repo = monorepo();
    repo.git(&["checkout", "-q", "-b", "feature"]);
    repo.write("apps/web/index.ts", "export const web = 1;\n");
    repo.commit("web");

    let output = repo.gate(&["check", "--changed", "--base", "main"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "ran web: changed apps/web/index.ts\n\
         skipped gen: no change\n\
         skipped server: no change\n\
         skipped shared: no change\n\
         gate check (changed since main): 0 rules, 0 errors, 0 warnings; projects: ran web; skipped gen, server, shared\n"
    );
}

#[test]
fn check_json_is_one_document() {
    let repo = monorepo();
    let output = repo.gate(&["check", "--format", "json", "--rev", "HEAD"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("json");
    assert_eq!(report["mode"], "rev HEAD");
    assert_eq!(report["findings"], serde_json::json!([]));
    assert_eq!(report["projects"]["ran"].as_array().map(Vec::len), Some(4));
}

#[test]
fn list_prints_projects_and_the_settings_of_each_scope() {
    let repo = configured();
    let output = repo.gate(&["list"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        concat!(
            "projects (4):\n",
            "  gen     tools/gen        (gate.toml)\n",
            "  server  apps/server      (gate.toml, pnpm)  depends on shared\n",
            "  shared  packages/shared  (pnpm)\n",
            "  web     apps/web         (pnpm)             depends on shared\n",
            "repository (gate.toml):\n",
            "  plugin  git                 ElsiKora/Gate:git@0.1.0 (options)\n",
            "  rule    git/commit-subject  level error\n",
            "  rule    git/commit-subject  norm RULE-GIT-001\n",
            "project gen (tools/gen):\n",
            "  plugin  git  ElsiKora/Gate:git@0.1.0 (options)\n",
            "project server (apps/server):\n",
            "  plugin    git                            ElsiKora/Gate:git@0.1.0 (options)\n",
            "  plugin    layers                         ElsiKora/Gate:layers@0.1.0 (options)\n",
            "  plugin    ledger                         ElsiKora/Gate:ledger@0.1.0\n",
            "  language  typescript                     {\"tsconfig\":\"tsconfig.json\"}\n",
            "  extends   layers/recommended\n",
            "  rule      ledger/*                       level off\n",
            "  rule      layers/field-inventory         options-file apps/server/gate/fields.json\n",
            "  rule      layers/field-inventory#hidden  level warning\n",
            "  rule      layers/field-inventory#hidden  norm RULE-FLD-002\n",
            "  rule      layers/import-direction        level error\n",
            "  rule      layers/import-direction        norm RULE-IMP-001\n",
            "  rule      layers/import-direction        options\n",
            "project shared (packages/shared):\n",
            "  plugin  git  ElsiKora/Gate:git@0.1.0 (options)\n",
            "project web (apps/web):\n",
            "  plugin  git       ElsiKora/Gate:git@0.1.0 (options)\n",
            "  plugin  ledger    ElsiKora/Gate:ledger@0.1.0\n",
            "  rule    ledger/*  level off\n",
            "the rules the presets turn on are not shown: plugin git = ElsiKora/Gate:git@0.1.0 is not in the cache; run gate sync once to fetch it, or pass --plugin git=<file.wasm>\n",
        )
    );
}

#[test]
fn list_origin_prints_where_each_setting_came_from() {
    let repo = configured();
    let output = repo.gate(&["list", "--origin"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        concat!(
            "projects (4):\n",
            "  gen     tools/gen        (gate.toml)\n",
            "  server  apps/server      (gate.toml, pnpm)  depends on shared\n",
            "  shared  packages/shared  (pnpm)\n",
            "  web     apps/web         (pnpm)             depends on shared\n",
            "repository (gate.toml):\n",
            "  plugin  git                 ElsiKora/Gate:git@0.1.0 (options)  gate.toml:8 [plugins]\n",
            "  rule    git/commit-subject  level error                        gate.toml:13 [rules]\n",
            "  rule    git/commit-subject  norm RULE-GIT-001                  gate.toml:13 [rules]\n",
            "project gen (tools/gen):\n",
            "  plugin  git  ElsiKora/Gate:git@0.1.0 (options)  gate.toml:8 [plugins]\n",
            "project server (apps/server):\n",
            "  plugin    git                            ElsiKora/Gate:git@0.1.0 (options)          gate.toml:8 [plugins]\n",
            "  plugin    layers                         ElsiKora/Gate:layers@0.1.0 (options)       apps/server/gate.toml:6 [plugins]\n",
            "  plugin    ledger                         ElsiKora/Gate:ledger@0.1.0                 gate.toml:19 [[profiles]] plugins\n",
            "  language  typescript                     {\"tsconfig\":\"tsconfig.json\"}               apps/server/gate.toml:8 [languages]\n",
            "  extends   layers/recommended                                                        apps/server/gate.toml:3 [project] extends\n",
            "  rule      ledger/*                       level off                                  gate.toml:22 [[profiles]] rules\n",
            "  rule      layers/field-inventory         options-file apps/server/gate/fields.json  apps/server/gate.toml:13 [rules]\n",
            "  rule      layers/field-inventory#hidden  level warning                              apps/server/gate.toml:13 [rules]\n",
            "  rule      layers/field-inventory#hidden  norm RULE-FLD-002                          apps/server/gate.toml:13 [rules]\n",
            "  rule      layers/import-direction        level error                                apps/server/gate.toml:12 [rules]\n",
            "  rule      layers/import-direction        norm RULE-IMP-001                          apps/server/gate.toml:12 [rules]\n",
            "  rule      layers/import-direction        options                                    apps/server/gate.toml:12 [rules]\n",
            "project shared (packages/shared):\n",
            "  plugin  git  ElsiKora/Gate:git@0.1.0 (options)  gate.toml:8 [plugins]\n",
            "project web (apps/web):\n",
            "  plugin  git       ElsiKora/Gate:git@0.1.0 (options)  gate.toml:8 [plugins]\n",
            "  plugin  ledger    ElsiKora/Gate:ledger@0.1.0         gate.toml:19 [[profiles]] plugins\n",
            "  rule    ledger/*  level off                          gate.toml:22 [[profiles]] rules\n",
            "the rules the presets turn on are not shown: plugin git = ElsiKora/Gate:git@0.1.0 is not in the cache; run gate sync once to fetch it, or pass --plugin git=<file.wasm>\n",
        )
    );
}

#[test]
fn explain_prints_what_each_scope_says_about_a_rule_and_where() {
    let repo = configured();
    let output = repo.gate(&["explain", "layers/import-direction"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        concat!(
            "layers/import-direction\n",
            "  project server (apps/server):\n",
            "    plugin  layers                   ElsiKora/Gate:layers@0.1.0 (options)  apps/server/gate.toml:6 [plugins]\n",
            "    rule    layers/import-direction  level error                           apps/server/gate.toml:12 [rules]\n",
            "    rule    layers/import-direction  norm RULE-IMP-001                     apps/server/gate.toml:12 [rules]\n",
            "    rule    layers/import-direction  options                               apps/server/gate.toml:12 [rules]\n",
            "  exceptions:\n",
            "    layers/import-direction at src/main.ts:main: historic import, removed with the next module split (owner T-9)  apps/server/gate.exceptions.toml:1\n",
            "  the rules the presets turn on are not shown: plugin git = ElsiKora/Gate:git@0.1.0 is not in the cache; run gate sync once to fetch it, or pass --plugin git=<file.wasm>\n",
        )
    );
}

#[test]
fn plugin_overrides_are_parsed_checked_and_refusable() {
    let repo = configured();
    repo.write("build/layers.wasm", "\0asm");

    let output = repo.gate(&[
        "check",
        "--plugin",
        "layers=build/layers.wasm",
        "--no-overrides",
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("--plugin layers=build/layers.wasm is refused by --no-overrides"),
        "{}",
        stderr(&output)
    );

    let output = repo.gate(&["check", "--plugin", "angular=build/layers.wasm"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("no gate.toml declares plugin angular"),
        "{}",
        stderr(&output)
    );

    let output = repo.gate(&["check", "--plugin", "layers=build/missing.wasm"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("cannot read the file"),
        "{}",
        stderr(&output)
    );

    let output = repo.gate(&["check", "--plugin", "layers"]);
    assert_eq!(
        output.status.code(),
        Some(2),
        "a value without = is a usage error"
    );
}

#[test]
fn baseline_write_stores_todays_findings_and_check_reads_it() {
    let repo = monorepo();
    let output = repo.gate(&["baseline", "write"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "wrote gate/baseline.json: 0 findings\ngate reads tracked files only; run git add gate/baseline.json\n"
    );
    let written = std::fs::read_to_string(repo.path().join("gate/baseline.json")).expect("file");
    assert_eq!(written, "{\n  \"findings\": []\n}\n");

    repo.commit("baseline");
    let output = repo.gate(&["baseline", "write"]);
    assert_eq!(stdout(&output), "wrote gate/baseline.json: 0 findings\n");
    let output = repo.gate(&["check"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
}

#[test]
fn a_configuration_error_exits_two_and_names_file_and_line() {
    let repo = monorepo();
    repo.write(
        "apps/server/gate.toml",
        "[project]\nname = \"server\"\nowner = \"me\"\n",
    );
    repo.commit("break");
    let output = repo.gate(&["check"]);
    assert_eq!(output.status.code(), Some(2));
    let message = stderr(&output);
    assert!(
        message.starts_with("gate: configuration error: apps/server/gate.toml:3:1: unknown field `owner`, expected `name` or `extends`"),
        "{message}"
    );
}

#[test]
fn a_run_over_warn_after_warns_and_over_fail_after_errors_once() {
    let repo = monorepo();
    let output = repo.gate(&["check", "--warn-after", "0.000001"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(
        text.starts_with("warning[gate/budget]: the run took "),
        "{text}"
    );
    assert!(text.contains(" ms, over --warn-after 0 ms\n  help: find the slow step with --timings, or raise --warn-after or --fail-after\n"), "{text}");
    assert!(text.contains("0 errors, 1 warning;"), "{text}");

    // Over the failure threshold alone, and over both: one error, which names both thresholds.
    let output = repo.gate(&["check", "--fail-after", "0.000001"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(
        text.starts_with("error[gate/budget]: the run took "),
        "{text}"
    );
    assert!(
        text.contains(" ms, over --fail-after 0 ms\n  help: find the slow step"),
        "{text}"
    );
    let output = repo.gate(&[
        "check",
        "--warn-after",
        "0.000001",
        "--fail-after",
        "0.000002",
    ]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(
        text.contains(" ms, over --fail-after 0 ms (and --warn-after 0 ms)"),
        "{text}"
    );
    assert!(text.contains("1 error, 0 warnings;"), "{text}");

    // Under both thresholds: nothing.
    let output = repo.gate(&["check", "--warn-after", "3600", "--fail-after", "7200"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        !stdout(&output).contains("gate/budget"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn fail_after_not_above_warn_after_and_the_removed_budget_options_are_usage_errors() {
    let repo = monorepo();
    for (fail, warn) in [("3", "3"), ("2", "3")] {
        let output = repo.gate(&["check", "--warn-after", warn, "--fail-after", fail]);
        assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
        assert!(
            stderr(&output).contains(&format!(
                "--fail-after ({fail} s) is not above --warn-after ({warn} s)"
            )),
            "{}",
            stderr(&output)
        );
    }
    for arguments in [
        &["check", "--budget", "3"][..],
        &["check", "--warn-after", "3", "--budget-fails"],
        &["check", "--warn-after", "0"],
        &["check", "--warn-after", "1e20"],
    ] {
        let output = repo.gate(arguments);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{arguments:?}: {}",
            stderr(&output)
        );
    }
    assert!(
        stderr(&repo.gate(&["check", "--budget", "3"])).contains("unexpected argument '--budget'")
    );
}

#[test]
fn a_core_other_than_the_pinned_one_refuses_to_run() {
    let repo = monorepo();
    repo.write(
        "gate.toml",
        "[gate]\nversion = \"9.9.9\"\n\n[workspace]\nprojects = \"pnpm\"\nignore = [\"samples/**\"]\n",
    );
    repo.commit("ask for another core");
    for arguments in [
        &["check"][..],
        &["list"],
        &["explain", "git/commit-subject"],
    ] {
        let output = repo.gate(arguments);
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
        assert!(
            stderr(&output).contains(concat!(
                "this is gate ",
                env!("CARGO_PKG_VERSION"),
                ", and gate.toml asks for gate 9.9.9"
            )),
            "{arguments:?}: {}",
            stderr(&output)
        );
    }
}

/// `[hooks]` with an entry this core refuses, as an entry of a later core would be.
const REFUSED: &str = "\n[hooks]\npre-commit = [\"check --staged | tee log\"]\n";

/// What this core says about [`REFUSED`], from its line on.
const REFUSAL: &str = "[hooks] pre-commit: \"check --staged | tee log\": \"|\" is shell syntax; a hook or job entry holds gate arguments only, a shell command belongs in [steps]";

/// The monorepo's gate.toml, asking for core `version`, with `extra` appended.
fn asking_for(version: &str, extra: &str) -> String {
    format!(
        "[gate]\nversion = \"{version}\"\n\n[workspace]\nprojects = \"pnpm\"\nignore = [\"samples/**\"]\n{extra}"
    )
}

/// The whole error for a configuration of core 9.9.9 that this core refuses.
fn cannot_judge() -> String {
    format!(
        "gate: environment error: this is gate {VERSION}, and gate.toml asks for gate 9.9.9 ([gate] version), so this core cannot judge it; run bin/gate, which runs the core gate.lock pins; if gate.lock still pins {VERSION}, run gate lock, which names what to take out first\n"
    )
}

#[test]
fn a_refused_configuration_of_another_core_is_said_to_be_another_cores() {
    let repo = monorepo();
    repo.write("gate.toml", &asking_for("9.9.9", REFUSED));
    repo.commit("a hook entry of a later core");
    for arguments in [
        &["check"][..],
        &["baseline", "write"],
        &["baseline", "prune"],
        &["list"],
        &["explain", "git/commit-subject"],
        &["sync"],
        &["sync", "--check"],
        &["sync", "--take-pins"],
        &["run", "first"],
        &["doctor"],
    ] {
        let output = repo.gate(arguments);
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
        assert_eq!(stderr(&output), cannot_judge(), "{arguments:?}");
        assert_eq!(stdout(&output), "", "{arguments:?}");
    }
}

#[test]
fn a_staged_configuration_of_another_core_is_read_from_the_index() {
    let repo = monorepo();
    let good = repo.read("gate.toml");
    repo.write("gate.toml", &asking_for("9.9.9", REFUSED));
    repo.git(&["add", "gate.toml"]);
    repo.write("gate.toml", &good);

    let output = repo.gate(&["check", "--staged"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stderr(&output), cannot_judge());

    let output = repo.gate(&["check"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
}

#[test]
fn an_error_after_the_root_file_is_another_cores_too() {
    for (path, contents) in [
        (
            "tools/gen/gate.toml",
            "[project]\nname = \"gen\"\n\n[later]\nkey = true\n",
        ),
        ("gate.exceptions.toml", "later = true\n"),
    ] {
        let repo = monorepo();
        repo.write(path, contents);
        repo.commit("a key of a later core");
        let output = repo.gate(&["check"]);
        assert_eq!(output.status.code(), Some(2), "{path}");
        assert!(
            stderr(&output).starts_with(&format!("gate: configuration error: {path}:")),
            "{path}, with the running version: {}",
            stderr(&output)
        );

        repo.write("gate.toml", &asking_for("9.9.9", ""));
        let output = repo.gate(&["check"]);
        assert_eq!(output.status.code(), Some(2), "{path}");
        assert_eq!(stderr(&output), cannot_judge(), "{path}");
    }
}

#[test]
fn a_configuration_error_stays_when_no_other_core_is_asked_for() {
    let repo = monorepo();
    for (configuration, error) in [
        (
            format!("[gate]\nversion = \"{VERSION}\"\n{REFUSED}"),
            format!("gate.toml:4: {REFUSAL}"),
        ),
        (
            "[gate]\n".to_owned(),
            "gate.toml:1:1: missing field `version`".to_owned(),
        ),
        (
            REFUSED.to_owned(),
            "gate.toml: [gate] is missing; add [gate] version = \"<the core version>\"".to_owned(),
        ),
        (
            "[gate]\nversion = 9\n".to_owned(),
            "gate.toml:2:11: invalid type: integer `9`, expected a string".to_owned(),
        ),
        (
            "[gate]\nversion = \"latest\"\n".to_owned(),
            "gate.toml:2:11: \"latest\" is not a version; write <major>.<minor>.<patch>, for example \"0.1.0\"".to_owned(),
        ),
        (
            "[gate]\nversion = \"9.9.9\"\n\n[hooks\n".to_owned(),
            "gate.toml:4:7: unclosed table, expected `]`".to_owned(),
        ),
    ] {
        repo.write("gate.toml", &configuration);
        for command in ["check", "sync", "lock"] {
            let output = repo.gate(&[command]);
            assert_eq!(output.status.code(), Some(2), "{command}: {configuration}");
            assert_eq!(
                stderr(&output),
                format!("gate: configuration error: {error}\n"),
                "{command}: {configuration}"
            );
        }
    }
}

#[test]
fn a_commit_that_asks_for_another_core_is_named() {
    for extra in [REFUSED, ""] {
        let repo = monorepo();
        repo.git(&["checkout", "-q", "-b", "later"]);
        repo.write("gate.toml", &asking_for("9.9.9", extra));
        repo.commit("move to a later core");
        let tip = git_in(repo.path(), &["rev-parse", "HEAD"]);
        let expected = format!(
            "gate: environment error: this is gate {VERSION}, and gate.toml of commit {tip} asks for gate 9.9.9 ([gate] version); with that commit checked out, run bin/gate, which runs the core its gate.lock pins; if that lock does not pin 9.9.9, run gate lock there and commit it\n"
        );
        // Pushed with that commit checked out, then from a checkout whose own configuration is
        // this core's.
        for checked_out in ["later", "main"] {
            repo.git(&["checkout", "-q", checked_out]);
            for arguments in [
                &["check", "--push", "main..later"][..],
                &["check", "--rev", "later"],
            ] {
                let output = repo.gate(arguments);
                assert_eq!(
                    output.status.code(),
                    Some(2),
                    "{checked_out}: {arguments:?}"
                );
                assert_eq!(
                    stderr(&output),
                    expected,
                    "{checked_out}: {arguments:?} {extra}"
                );
            }
        }
        let output = repo.gate(&["check"]);
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    }
}

#[test]
fn sync_and_doctor_still_run_on_a_readable_configuration_of_another_core() {
    let repo = monorepo();
    repo.write("gate.toml", &asking_for("9.9.9", ""));
    repo.commit("ask for another core");
    for (arguments, summary) in [
        (&["sync", "--check"][..], "gate sync --check: "),
        (&["doctor"][..], "gate doctor: "),
    ] {
        let output = repo.gate(arguments);
        assert!(
            stdout(&output).contains(summary) && !stderr(&output).contains("this is gate"),
            "{arguments:?}: {}{}",
            stdout(&output),
            stderr(&output)
        );
    }
}

const ROOT: &str = concat!(
    "[gate]\nversion = \"",
    env!("CARGO_PKG_VERSION"),
    "\"\n\n[workspace]\nprojects = \"pnpm\"\nignore = [\"samples/**\"]\n"
);

/// The monorepo with `extra` appended to the root gate.toml, committed.
fn with_root(extra: &str) -> Repo {
    let repo = monorepo();
    repo.write("gate.toml", &format!("{ROOT}{extra}"));
    repo.commit("configure");
    repo
}

/// `bin/gate`, the launcher the hooks call, running the binary under test.
fn launcher(repo: &Repo) {
    repo.script(
        "bin/gate",
        &format!(
            "#!/bin/sh\nexec '{}' \"$@\"\n",
            env!("CARGO_BIN_EXE_gate").replace('\'', "'\\''")
        ),
    );
}

const HOOKS: &str = r#"
[hooks]
budget = { warn-after = 3, fail-after = 30 }
pre-commit = ["check --staged"]
commit-msg = ["check --commit-message"]
pre-push = ["check --push"]
"#;

const MARKER: &str =
    "# Generated by gate sync from gate.toml [hooks]; edit gate.toml, then run gate sync.";

#[test]
fn sync_writes_the_hooks_byte_stable_and_sets_the_hooks_path() {
    let repo = with_root(HOOKS);
    launcher(&repo);

    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("wrote .githooks/pre-commit\n"), "{text}");
    assert!(
        text.contains("set core.hooksPath to .githooks (it was not set)\n"),
        "{text}"
    );
    assert!(
        text.ends_with("gate sync: 3 generated, 3 written, 0 removed\n"),
        "{text}"
    );

    assert_eq!(
        repo.read(".githooks/pre-commit"),
        format!(
            "#!/bin/sh\n{MARKER}\nset -e\nbin/gate check --staged --warn-after 3 --fail-after 30 --hook\n"
        )
    );
    assert_eq!(
        repo.read(".githooks/commit-msg"),
        format!(
            "#!/bin/sh\n{MARKER}\nset -e\nbin/gate check --commit-message \"$1\" --warn-after 3 --fail-after 30 --hook\n"
        )
    );
    assert_eq!(
        repo.read(".githooks/pre-push"),
        format!(
            "#!/bin/sh\n{MARKER}\nset -e\nrefs=$(cat)\n\
             while read -r local_ref local_sha remote_ref remote_sha; do\n\
             \x20 [ -n \"$local_sha\" ] || continue\n\
             \x20 [ \"$local_sha\" != 0000000000000000000000000000000000000000 ] || continue\n\
             \x20 bin/gate check --push \"$remote_sha..$local_sha\" --target-ref \"$remote_ref\" --warn-after 3 --fail-after 30 --hook </dev/null\n\
             done <<EOF\n$refs\nEOF\n"
        )
    );
    let hooks_path = Command::new("git")
        .args([
            "-C",
            &repo.path().to_string_lossy(),
            "config",
            "core.hooksPath",
        ])
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("git");
    assert_eq!(stdout(&hooks_path), ".githooks\n");

    let before: Vec<String> = ["pre-commit", "commit-msg", "pre-push"]
        .iter()
        .map(|hook| repo.read(&format!(".githooks/{hook}")))
        .collect();
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        stdout(&output).ends_with("gate sync: 3 generated, 0 written, 0 removed\n"),
        "{}",
        stdout(&output)
    );
    let after: Vec<String> = ["pre-commit", "commit-msg", "pre-push"]
        .iter()
        .map(|hook| repo.read(&format!(".githooks/{hook}")))
        .collect();
    assert_eq!(before, after);

    // The commit runs pre-commit and commit-msg through bin/gate; both pass on this tree.
    repo.commit("hooks");
    let output = repo.gate(&["sync", "--check"]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    assert_eq!(
        stdout(&output),
        "gate sync --check: 3 generated files, 0 out of date\n"
    );
}

#[test]
fn sync_check_reports_a_hand_edited_a_missing_and_a_stale_hook() {
    let repo = with_root(HOOKS);
    launcher(&repo);
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    repo.commit("hooks");

    let edited = format!("{}echo skipped\n", repo.read(".githooks/pre-commit"));
    repo.write(".githooks/pre-commit", &edited);
    let output = repo.gate(&["sync", "--check"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(
        text.starts_with(
            "error[gate/sync#hooks] .githooks/pre-commit: .githooks/pre-commit differs from what gate sync writes"
        ),
        "{text}"
    );
    assert!(
        text.ends_with("gate sync --check: 3 generated files, 1 out of date\n"),
        "{text}"
    );

    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(stdout(&output).contains("wrote .githooks/pre-commit\n"));
    let output = repo.gate(&["sync", "--check"]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));

    repo.write(
        "gate.toml",
        &format!("{ROOT}\n[hooks]\npre-commit = [\"check --staged\"]\npre-push = [\"check --push\"]\npost-merge = [\"check\"]\n"),
    );
    repo.commit("hooks changed");
    let output = repo.gate(&["sync", "--check"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("error[gate/sync#hooks] .githooks/commit-msg: .githooks/commit-msg was generated by gate sync and gate.toml no longer names it"), "{text}");
    assert!(
        text.contains(
            "error[gate/sync#hooks] .githooks/post-merge: .githooks/post-merge is missing"
        ),
        "{text}"
    );
    assert!(
        text.contains("error[gate/sync#hooks] .githooks/pre-commit: .githooks/pre-commit differs"),
        "{text}"
    );
    assert!(
        text.ends_with("gate sync --check: 3 generated files, 4 out of date\n"),
        "{text}"
    );

    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("removed .githooks/commit-msg (no longer generated)\n"),
        "{}",
        stdout(&output)
    );
    assert!(!repo.path().join(".githooks/commit-msg").exists());
}

/// Two projects, `api` and `site`, by their gate.toml alone, and a workflow whose heavy job runs
/// only when one of them changed.
fn two_projects() -> Repo {
    let repo = Repo::new();
    repo.write(
        "gate.toml",
        concat!(
            r#"[gate]
version = ""#,
            env!("CARGO_PKG_VERSION"),
            r#""

[ci.github]
workflow = ".github/workflows/gate.yml"
checkout = "actions/checkout@0123456789abcdef0123456789abcdef01234567"

[ci.github.jobs.check]
name = "Check"
timeout-minutes = 10
run = ["check --push"]

[ci.github.jobs.heavy]
name = "Heavy"
projects = ["api", "site"]
timeout-minutes = 30
run = ["run test --push"]
"#
        ),
    )
    .write("apps/api/gate.toml", "[project]\nname = \"api\"\n")
    .write("apps/api/main.ts", "export const api = 1;\n")
    .write("apps/site/gate.toml", "[project]\nname = \"site\"\n")
    .write("apps/site/index.ts", "export const site = 1;\n")
    .write("docs/guide.md", "# Guide\n");
    repo.commit("initial");
    repo
}

#[test]
fn the_push_range_jobs_pass_the_remote_ref_with_the_range() {
    let repo = two_projects();
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let workflow = repo.read(".github/workflows/gate.yml");
    let changes = &workflow[workflow.find("\n  changes:\n").expect("changes job")..];
    let changes = &changes[..changes.find("\n  check:\n").unwrap_or(changes.len())];
    let check = &workflow[workflow.find("\n  check:\n").expect("check job")..];
    let check = &check[..check.find("\n  heavy:\n").unwrap_or(check.len())];
    for job in [changes, check] {
        assert!(job.contains("--target-ref \"$GATE_TARGET_REF\""), "{job}");
        assert!(
            job.contains("\n          GATE_TARGET_REF: ${{ github.base_ref && format('refs/heads/{0}', github.base_ref) || github.ref }}"),
            "the pull request's base branch, or the pushed ref: {job}"
        );
    }
}

#[test]
fn the_workflow_skips_the_heavy_job_when_only_docs_changed() {
    let repo = two_projects();
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let workflow = repo.read(".github/workflows/gate.yml");

    assert!(
        workflow.starts_with("# Generated by gate sync from gate.toml [ci.github]"),
        "{workflow}"
    );
    assert!(
        workflow.contains(
            "bin/gate check --list-changed-projects --format github-output --push \"$GATE_RANGE\" --target-ref \"$GATE_TARGET_REF\" >> \"$GITHUB_OUTPUT\""
        ),
        "{workflow}"
    );
    assert!(
        workflow.contains("projects: ${{ steps.changes.outputs.projects }}"),
        "{workflow}"
    );
    let heavy = &workflow[workflow.find("\n  heavy:\n").expect("heavy job")..];
    assert!(heavy.contains("\n    needs:\n      - changes\n"), "{heavy}");
    assert!(
        heavy.contains(
            "\n    if: ${{ !cancelled() && (needs.changes.result != 'success' || contains(fromJSON(needs.changes.outputs.projects), 'api') || contains(fromJSON(needs.changes.outputs.projects), 'site')) }}\n"
        ),
        "a heavy job runs when its projects changed, and when nobody knows what changed: {heavy}"
    );
    let changes = &workflow[workflow.find("\n  changes:\n").expect("changes job")..];
    let changes = &changes[..changes.find("\n  check:\n").unwrap_or(changes.len())];
    assert!(
        changes.contains("\n        with:\n          fetch-depth: 0\n"),
        "{changes}"
    );
    assert!(
        changes.contains(
            "\n      - name: Check the generated files\n        run: bin/gate sync --check\n"
        ),
        "a hook or workflow edited by hand fails the changes job: {changes}"
    );
    let check = &workflow[workflow.find("\n  check:\n").expect("check job")..];
    let check = &check[..check.find("\n  heavy:\n").unwrap_or(check.len())];
    assert!(!check.contains("needs:"), "{check}");
    assert!(!check.contains("if:"), "{check}");
    assert!(
        check.contains("\n        run: bin/gate check --push \"$GATE_RANGE\" --target-ref \"$GATE_TARGET_REF\" --no-overrides\n"),
        "the range and the target ref follow --push, the other flags after them: {check}"
    );
    assert!(
        check.contains("\n          fetch-depth: 0\n"),
        "a pushed range needs the history: {check}"
    );
    repo.commit("workflow");

    // The check job's run line, as the runner runs it, with the range the changes job compares.
    repo.write("docs/guide.md", "# Guide\n\nPushed.\n");
    repo.commit("pushed");
    let base = stdout(
        &isolated(Command::new("git").args(["rev-parse", "HEAD~1"]))
            .current_dir(repo.path())
            .output()
            .expect("git"),
    );
    let run = check
        .lines()
        .find_map(|line| line.trim().strip_prefix("run: "))
        .expect("the check job's run line");
    launcher(&repo);
    let output = isolated(Command::new("sh").args(["-c", run]))
        .current_dir(repo.path())
        .env("GATE_RANGE", format!("{}..HEAD", base.trim()))
        .env("GATE_TARGET_REF", "refs/heads/main")
        .output()
        .expect("sh");
    assert_eq!(output.status.code(), Some(0), "{run}: {}", stderr(&output));

    repo.write("docs/guide.md", "# Guide\n\nMore.\n");
    repo.commit("docs");
    let output = repo.gate(&[
        "check",
        "--list-changed-projects",
        "--format",
        "github-output",
        "--push",
        "HEAD~1..HEAD",
    ]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "projects=[\".\"]\nrepository=true\n",
        "the root project owns docs/; neither api nor site is listed, so the heavy job's if: is false"
    );

    repo.write("apps/site/index.ts", "export const site = 2;\n");
    repo.commit("site");
    let output = repo.gate(&[
        "check",
        "--list-changed-projects",
        "--format",
        "github-output",
        "--push",
        "HEAD~1..HEAD",
    ]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stdout(&output), "projects=[\"site\"]\nrepository=true\n");
}

/// The output of git run in `directory`, trimmed.
fn git_in(directory: &Path, arguments: &[&str]) -> String {
    let output = isolated(Command::new("git").arg("-C").arg(directory).args(arguments))
        .output()
        .expect("git");
    assert!(
        output.status.success(),
        "git {arguments:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    stdout(&output).trim().to_owned()
}

#[test]
fn a_force_pushed_range_whose_base_the_clone_lacks_selects_every_project() {
    // A branch is pushed, then force-pushed over its tip; a fresh clone, as CI makes one, holds
    // only the new tip, and the push event's `before` is the replaced one.
    let work = two_projects();
    let remote = tempfile::tempdir().expect("remote");
    git_in(remote.path(), &["init", "-q", "--bare", "-b", "main"]);
    let url = format!("file://{}", remote.path().display());
    work.git(&["remote", "add", "origin", &url]);
    work.write("apps/api/main.ts", "export const api = 2;\n");
    work.commit("api");
    work.git(&["push", "-q", "origin", "main"]);
    let replaced = git_in(work.path(), &["rev-parse", "HEAD"]);
    work.write("apps/api/main.ts", "export const api = 3;\n");
    work.git(&["add", "-A"]);
    work.git(&["commit", "-q", "--amend", "-m", "api, again"]);
    work.git(&["push", "-q", "--force", "origin", "main"]);
    let tip = git_in(work.path(), &["rev-parse", "HEAD"]);

    let clone = Repo {
        directory: tempfile::tempdir().expect("clone"),
        cache: tempfile::tempdir().expect("clone cache"),
    };
    git_in(clone.path(), &["clone", "-q", &url, "."]);
    assert_eq!(git_in(clone.path(), &["rev-parse", "HEAD"]), tip);
    let lacks = isolated(Command::new("git").args(["cat-file", "-e", &replaced]))
        .current_dir(clone.path())
        .output()
        .expect("git");
    assert!(!lacks.status.success(), "the clone holds no replaced tip");

    let range = format!("{replaced}..{tip}");
    let output = clone.gate(&[
        "check",
        "--list-changed-projects",
        "--format",
        "github-output",
        "--push",
        &range,
        "--target-ref",
        "refs/heads/main",
    ]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "projects=[\".\",\"api\",\"site\"]\nrepository=true\n",
        "every project"
    );
    assert_eq!(
        stderr(&output),
        format!(
            "gate: --push {range}: the base {replaced} is no commit of this clone (a force push replaced it, or it was never fetched); every project counts as changed\n"
        )
    );

    // The pre-push hook's command takes the same range the same way.
    let output = clone.gate(&["check", "--push", &range, "--target-ref", "refs/heads/main"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        stderr(&output).contains(&format!("the base {replaced} is no commit of this clone")),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_pushed_base_that_is_no_commit_id_or_no_commit_still_stops() {
    let repo = two_projects();
    let tree = git_in(repo.path(), &["rev-parse", "HEAD^{tree}"]);
    // A SHA-256 length id in this SHA-1 repository: git cannot even look it up, which is no
    // absent commit.
    let long = "ab".repeat(32);
    for base in ["origin/nowhere", "1234abc", tree.as_str(), long.as_str()] {
        let range = format!("{base}..HEAD");
        let output = repo.gate(&["check", "--list-changed-projects", "--push", &range]);
        assert_eq!(output.status.code(), Some(2), "{base}: {}", stdout(&output));
        assert!(
            stderr(&output).contains(&format!(
                "--push {range}: {base} names no commit; fetch the remote branch first"
            )),
            "{base}: {}",
            stderr(&output)
        );
    }
}

#[test]
fn a_run_on_a_pushed_range_whose_base_the_clone_lacks_runs_every_project() {
    let repo = with_root(STEPS);
    let missing = "9".repeat(40);
    let range = format!("{missing}..HEAD");
    let output = repo.gate(&["run", "first", "--push", &range]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        stderr(&output).contains(&format!(
            "gate: --push {range}: the base {missing} is no commit of this clone (a force push replaced it, or it was never fetched); every project counts as changed\n"
        )),
        "{}",
        stderr(&output)
    );
    assert!(
        stdout(&output).contains(&format!(
            "gate run first (push {range}): 1 step, 0 failed; projects: ran gen, server, shared, web; skipped none\n"
        )),
        "{}",
        stdout(&output)
    );
}

const STEPS: &str = r#"
[steps]
first = { run = "echo first" }
broken = { run = "exit 3" }
last = { run = "echo last" }

[suites]
all = ["first", "broken", "last"]
stop = { steps = ["first", "broken", "last"], fail-fast = true }
"#;

#[test]
fn a_suite_runs_every_step_prints_each_exit_code_and_fails() {
    let repo = with_root(STEPS);
    let output = repo.gate(&["run", "all"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let lines: Vec<String> = stdout(&output)
        .lines()
        .filter(|line| line.starts_with("repository ") || line.starts_with("gate run "))
        .map(|line| match line.rfind(" (") {
            Some(at) if line.starts_with("repository ") => line[..at].to_owned(),
            _ => line.to_owned(),
        })
        .collect();
    assert_eq!(
        lines,
        [
            "repository first: exit 0",
            "repository broken: exit 3",
            "repository last: exit 0",
            "gate run all (tree): 3 steps, 1 failed; projects: ran gen, server, shared, web; skipped none",
        ],
        "{}",
        stdout(&output)
    );
}

#[test]
fn fail_fast_stops_the_suite_at_the_first_failure() {
    let repo = with_root(STEPS);
    let output = repo.gate(&["run", "stop"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("repository broken: exit 3 ("), "{text}");
    assert!(
        text.contains("repository last: not run (fail-fast) ("),
        "{text}"
    );
    assert!(!stderr(&output).contains("gate run: repository last: echo last"));
}

#[test]
fn a_step_past_its_timeout_is_stopped() {
    let repo = with_root("\n[steps]\nslow = { run = \"sleep 30\", timeout = 1 }\n");
    let started = std::time::Instant::now();
    let output = repo.gate(&["run", "slow"]);
    assert!(started.elapsed() < std::time::Duration::from_secs(15));
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("repository slow: timed out after 1 s ("),
        "{}",
        stdout(&output)
    );
}

const WRAPPED: &str =
    "\n[steps]\nbuild = { run = \"echo built\", heavy = true }\nlight = { run = \"echo light\" }\n";

fn wrapper(repo: &Repo, name: &str) {
    repo.script(
        name,
        "#!/bin/sh\necho \"$0 $*\" >> wrapped.log\nexec \"$@\"\n",
    );
}

#[test]
fn heavy_steps_take_the_wrapper_from_configuration_before_the_environment() {
    let repo = monorepo();
    wrapper(&repo, "queue.sh");
    wrapper(&repo, "other.sh");
    repo.write(
        "gate.toml",
        &format!("{ROOT}\n[run]\nheavy-wrapper = \"./queue.sh\"\n{WRAPPED}"),
    );
    repo.commit("wrapped");

    let output = repo.gate_with(&["run", "build"], &[("GATE_HEAVY_WRAPPER", "./other.sh")]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(repo.read("wrapped.log"), "./queue.sh echo built\n");

    let output = repo.gate(&["run", "light"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(repo.read("wrapped.log"), "./queue.sh echo built\n");
}

#[test]
fn heavy_steps_take_the_wrapper_from_the_environment() {
    let repo = monorepo();
    wrapper(&repo, "other.sh");
    repo.write("gate.toml", &format!("{ROOT}{WRAPPED}"));
    repo.commit("wrapped");

    let output = repo.gate_with(&["run", "build"], &[("GATE_HEAVY_WRAPPER", "./other.sh")]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(repo.read("wrapped.log"), "./other.sh echo built\n");

    let output = repo.gate(&["run", "build"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        repo.read("wrapped.log"),
        "./other.sh echo built\n",
        "no wrapper, no queue"
    );
}

#[test]
fn a_staged_files_step_receives_exactly_the_staged_matching_paths() {
    let repo = monorepo();
    repo.write(
        "gate.toml",
        &format!(
            "{ROOT}\n[steps]\nlint = {{ run = \"sh record.sh\", files = \"staged\", glob = \"**/*.ts\" }}\n"
        ),
    )
    .write("record.sh", "printf '%s\\n' \"$@\" > received.txt\n")
    .write("packages/shared/gone.ts", "export {};\n");
    repo.commit("lint step");

    repo.write("apps/server/src/main.ts", "export const main = 2;\n")
        .write("packages/shared/a b.ts", "export const ab = 1;\n")
        .write("docs/guide.md", "# Guide, staged\n");
    repo.git(&[
        "add",
        "apps/server/src/main.ts",
        "packages/shared/a b.ts",
        "docs/guide.md",
    ]);
    repo.git(&["rm", "-q", "packages/shared/gone.ts"]);
    repo.write("apps/web/index.ts", "export const unstaged = 1;\n");

    let output = repo.gate(&["run", "lint"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        repo.read("received.txt"),
        "apps/server/src/main.ts\npackages/shared/a b.ts\n"
    );
    assert!(
        stderr(&output).contains("gate run: repository lint: sh record.sh apps/server/src/main.ts 'packages/shared/a b.ts'"),
        "{}",
        stderr(&output)
    );

    repo.git(&["reset", "-q"]);
    repo.git(&["checkout", "-q", "--", "packages/shared/gone.ts"]);
    let output = repo.gate(&["run", "lint"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("repository lint: skipped: no staged files matching **/*.ts ("),
        "{}",
        stdout(&output)
    );
}

#[test]
fn rule_filters_that_name_no_configured_rule_are_configuration_errors() {
    let repo = monorepo();
    let output = repo.gate(&["check", "--rule", "layers/import-direction"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        stderr(&output),
        "gate: configuration error: --rule layers/import-direction names no configured rule: no gate.toml declares plugin layers; gate list prints the configured rules\n"
    );

    let output = repo.gate(&["check", "--rule", "gate/sync"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("the core's own rules cannot be chosen or skipped"),
        "{}",
        stderr(&output)
    );

    let output = repo.gate(&["check", "--rule", "layers/import-direction#hidden"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("without #<aspect>"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn skip_filters_that_name_no_configured_rule_are_configuration_errors() {
    let repo = monorepo();
    let output = repo.gate(&["check", "--skip-rule", "layers/import-direction"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        stderr(&output),
        "gate: configuration error: --skip-rule layers/import-direction names no configured rule: no gate.toml declares plugin layers; gate list prints the configured rules\n"
    );

    let output = repo.gate(&["check", "--skip-rule", "gate/sync"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output)
            .contains("--skip-rule gate/sync: the core's own rules cannot be chosen or skipped"),
        "{}",
        stderr(&output)
    );

    let output = repo.gate(&["check", "--skip-rule", "layers/import-direction#hidden"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("--skip-rule leaves whole rules out of a run")
            && stderr(&output).contains("without #<aspect>"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_core_rule_norm_is_printed_with_its_finding() {
    let repo = with_root(&format!(
        "{HOOKS}\n[rules]\n\"gate/sync\" = {{ norm = \"DEC-1\", norms = {{ hooks = \"DEC-2\" }} }}\n"
    ));
    launcher(&repo);
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    repo.commit("hooks");

    let edited = format!("{}echo skipped\n", repo.read(".githooks/pre-commit"));
    repo.write(".githooks/pre-commit", &edited);
    let output = repo.gate(&["sync", "--check"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(
        text.starts_with("error[gate/sync#hooks] .githooks/pre-commit: "),
        "{text}"
    );
    assert!(text.contains("\n  norm: DEC-2\n"), "{text}");
}

#[test]
fn every_generated_checkout_keeps_no_credentials() {
    let repo = with_root(&format!(
        "\n[ci.github]\nworkflow = \".github/workflows/gate.yml\"\ncheckout = \"actions/checkout@{ACTION}\"\n\n[ci.github.jobs.lint]\nname = \"Lint\"\ntimeout-minutes = 10\nrun = [\"check\"]\n\n[ci.github.jobs.shallow]\nname = \"Shallow\"\ntimeout-minutes = 10\nfetch-depth = 5\nrun = [\"check\"]\n"
    ));
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let workflow = repo.read(".github/workflows/gate.yml");

    // Each checkout, with or without a fetch depth, says persist-credentials: false.
    let checkouts = workflow
        .matches(&format!(
            "      - name: Check out the repository\n        uses: actions/checkout@{ACTION}\n"
        ))
        .count();
    assert_eq!(checkouts, 3, "changes, lint and shallow: {workflow}");
    assert_eq!(
        workflow
            .matches("\n          persist-credentials: false\n")
            .count(),
        checkouts,
        "{workflow}"
    );
    assert!(
        job(&workflow, "shallow").contains(&format!(
            "      - name: Check out the repository\n        uses: actions/checkout@{ACTION}\n        with:\n          fetch-depth: 5\n          persist-credentials: false\n"
        )),
        "{}",
        job(&workflow, "shallow")
    );
    repo.commit("workflow");

    // A workflow an earlier core wrote, whose checkouts kept the credentials, is drift.
    let earlier = workflow
        .replace("        with:\n          persist-credentials: false\n", "")
        .replace("          persist-credentials: false\n", "");
    assert_ne!(earlier, workflow);
    repo.write(".github/workflows/gate.yml", &earlier);
    repo.commit("a workflow from an earlier core");
    let output = repo.gate(&["sync", "--check"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("[gate/sync#ci] .github/workflows/gate.yml"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn the_workflow_cancels_superseded_runs_except_on_the_default_branch() {
    let repo = with_root(&format!(
        "\n[ci.github]\nworkflow = \".github/workflows/gate.yml\"\ncheckout = \"actions/checkout@{ACTION}\"\n\n[ci.github.jobs.lint]\nname = \"Lint\"\ntimeout-minutes = 10\nrun = [\"check --push\"]\n"
    ));
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let workflow = repo.read(".github/workflows/gate.yml");

    // It runs on pushes and pull requests, and its runs share one group per workflow file and ref;
    // a newer run cancels the one in progress for every ref but the default branch.
    assert!(
        workflow.contains("\non:\n  push:\n    branches:\n      - main\n  pull_request:\n    branches:\n      - main\n"),
        "{workflow}"
    );
    let concurrency = concat!(
        "\nconcurrency:\n",
        "  group: .github/workflows/gate.yml@${{ github.ref }}\n",
        "  cancel-in-progress: ${{ github.ref != format('refs/heads/{0}', github.event.repository.default_branch) }}\n",
        "jobs:\n",
    );
    assert_eq!(workflow.matches(concurrency).count(), 1, "{workflow}");
    assert_eq!(workflow.matches("concurrency:").count(), 1, "{workflow}");
    repo.commit("workflow");

    // A workflow 0.3.1 wrote, which cancelled superseded pull request runs only, is drift.
    let earlier = workflow.replace(
        "${{ github.ref != format('refs/heads/{0}', github.event.repository.default_branch) }}",
        "${{ github.event_name == 'pull_request' }}",
    );
    assert_ne!(earlier, workflow);
    repo.write(".github/workflows/gate.yml", &earlier);
    repo.commit("a workflow from 0.3.1");
    let output = repo.gate(&["sync", "--check"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("[gate/sync#ci] .github/workflows/gate.yml"),
        "{}",
        stdout(&output)
    );
    repo.write(".github/workflows/gate.yml", &workflow);
    repo.commit("the workflow again");

    // A workflow written before the group, by 0.2.0, is drift.
    let earlier = workflow.replace(concurrency, "\njobs:\n");
    assert_ne!(earlier, workflow);
    repo.write(".github/workflows/gate.yml", &earlier);
    repo.commit("a workflow from an earlier core");
    let output = repo.gate(&["sync", "--check"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("[gate/sync#ci] .github/workflows/gate.yml"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn default_branch_runs_gives_each_push_to_the_default_branch_a_run_only_when_asked() {
    let default = workflow_0_3_0_now();
    let every_push = replace_once(
        &default,
        "  group: .github/workflows/gate.yml@${{ github.ref }}\n",
        "  group: .github/workflows/gate.yml@${{ github.ref == format('refs/heads/{0}', github.event.repository.default_branch) && github.run_id || github.ref }}\n",
    );
    for (extra, expected) in [
        ("", &default),
        ("default-branch-runs = \"latest\"\n", &default),
        ("default-branch-runs = \"every-push\"\n", &every_push),
    ] {
        let repo = workflow_0_3_0_repo(extra);
        let output = repo.gate(&["sync"]);
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        let workflow = repo.read(".github/workflows/gate.yml");
        assert!(workflow == *expected, "{extra}:\n{workflow}");
    }

    let output = workflow_0_3_0_repo("default-branch-runs = \"all\"\n").gate(&["sync"]);
    assert_eq!(output.status.code(), Some(2), "{}", stdout(&output));
    assert!(
        stderr(&output).contains("unknown variant `all`, expected `latest` or `every-push`"),
        "{}",
        stderr(&output)
    );
}

const ACTION: &str = "0123456789abcdef0123456789abcdef01234567";

/// The text of one job of a workflow, from its id line to the next job.
fn job(workflow: &str, id: &str) -> String {
    let header = format!("  {id}:");
    workflow
        .lines()
        .skip_while(|line| *line != header)
        .enumerate()
        .take_while(|(index, line)| *index == 0 || line.starts_with("   "))
        .fold(String::new(), |mut text, (_, line)| {
            text.push_str(line);
            text.push('\n');
            text
        })
}

#[test]
fn ci_jobs_take_branch_globs_working_directories_after_steps_and_fetch_depth() {
    let repo = with_root(&format!(
        r#"
[ci.github]
workflow = ".github/workflows/gate.yml"
branches = ["**"]
checkout = "actions/checkout@{ACTION}"

[ci.github.jobs.static]
name = "Static"
timeout-minutes = 10
working-directory = "apps/server"
steps = [
  {{ name = "Node", uses = "actions/setup-node@{ACTION}" }},
  {{ name = "Install", run = "npm ci" }},
  {{ name = "Tools", run = "make", working-directory = "tools/gen" }},
]
after = [
  {{ name = "Upload", uses = "actions/upload-artifact@{ACTION}", with = {{ path = "reports/" }}, if = "always() && hashFiles('reports/**') != ''" }},
  {{ name = "Summary", run = "cat summary.txt", if = "always()" }},
]
run = ["run static"]

[ci.github.jobs.history]
name = "History"
timeout-minutes = 10
run = ["run history"]

[ci.github.jobs.revision]
name = "Revision"
timeout-minutes = 10
run = ["check --rev HEAD"]

[ci.github.jobs.shallow]
name = "Shallow"
timeout-minutes = 10
fetch-depth = 5
budget = {{ warn-after = 60, fail-after = 300 }}
run = ["check", "check --warn-after 3", "check --fail-after=200"]

[steps]
static = {{ run = "echo static" }}
policy = {{ run = "bin/gate check --rev HEAD" }}

[suites]
history = ["policy"]
"#
    ));
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let workflow = repo.read(".github/workflows/gate.yml");

    assert!(
        workflow.contains("  push:\n    branches:\n      - \"**\"\n  pull_request:\n    branches:\n      - \"**\"\n"),
        "{workflow}"
    );

    let static_job = &job(&workflow, "static");
    assert!(
        static_job.contains(&format!(
            "\n    steps:\n      - name: Check out the repository\n        uses: actions/checkout@{ACTION}\n        with:\n          persist-credentials: false\n      - name: Node\n        uses: actions/setup-node@{ACTION}\n      - name: Install\n        run: npm ci\n        working-directory: apps/server\n      - name: Tools\n        run: make\n        working-directory: tools/gen\n      - name: gate run static\n        run: bin/gate run static\n        env:\n          GATE_BRANCH: ${{{{ github.head_ref || github.ref_name }}}}\n          GATE_GITHUB_TOKEN: ${{{{ secrets.GATE_GITHUB_TOKEN || github.token }}}}\n      - name: Upload\n        if: always() && hashFiles('reports/**') != ''\n        uses: actions/upload-artifact@{ACTION}\n        with:\n          path: reports/\n      - name: Summary\n        if: always()\n        run: cat summary.txt\n        working-directory: apps/server\n"
        )),
        "no fetch-depth without history; the job's directory for its run steps, not for actions or gate commands; after steps after the gate commands: {static_job}"
    );

    for id in ["history", "revision"] {
        assert!(
            job(&workflow, id).contains(&format!(
                "      - name: Check out the repository\n        uses: actions/checkout@{ACTION}\n        with:\n          fetch-depth: 0\n"
            )),
            "{id}: {}",
            job(&workflow, id)
        );
    }
    let shallow = &job(&workflow, "shallow");
    assert!(
        shallow.contains("\n          fetch-depth: 5\n"),
        "{shallow}"
    );
    assert!(
        shallow.contains(
            "\n        run: bin/gate check --no-overrides --warn-after 60 --fail-after 300\n"
        ),
        "the job's budget passes exactly its thresholds: {shallow}"
    );
    assert!(
        shallow.contains("\n        run: bin/gate check --warn-after 3 --no-overrides\n"),
        "an entry with its own threshold keeps exactly that, and nothing makes it fail: {shallow}"
    );
    assert!(
        shallow.contains("\n        run: bin/gate check --fail-after=200 --no-overrides\n"),
        "a threshold written with = counts as written: {shallow}"
    );
}

#[test]
fn ci_steps_refuse_if_before_the_gate_commands_and_a_directory_on_an_action() {
    for (extra, message) in [
        (
            "steps = [{ name = \"Early\", run = \"true\", if = \"always()\" }]\n",
            "jobs.lint: steps 1: if belongs to an after step",
        ),
        (
            &*format!(
                "steps = [{{ uses = \"actions/setup-node@{ACTION}\", working-directory = \"apps\" }}]\n"
            ),
            "jobs.lint: steps 1: working-directory belongs to a run step",
        ),
    ] {
        let repo = with_root(&format!(
            "\n[ci.github]\nworkflow = \".github/workflows/gate.yml\"\ncheckout = \"actions/checkout@{ACTION}\"\n\n[ci.github.jobs.lint]\nname = \"Lint\"\ntimeout-minutes = 10\nrun = [\"check\"]\n{extra}"
        ));
        let output = repo.gate(&["sync"]);
        assert_eq!(output.status.code(), Some(2), "{extra}");
        assert!(stderr(&output).contains(message), "{}", stderr(&output));
    }

    for (hooks, message) in [
        (
            "pre-push = [\"check --push main..topic\"]",
            "write --push without a value; the hook or the job supplies it",
        ),
        (
            "pre-push = [\"check --push=main..topic\"]",
            "write --push without a value; the hook or the job supplies it",
        ),
        (
            "commit-msg = [\"check --commit-message=message.txt\"]",
            "write --commit-message without a value; the hook or the job supplies it",
        ),
        (
            "pre-push = [\"check --push --target-ref refs/heads/main\"]",
            "remove --target-ref; the hook or the job passes it with --push",
        ),
        (
            "pre-commit = [\"check --staged --hook\"]",
            "remove --hook; the generated hooks pass it to every check, and a job is not a hook",
        ),
    ] {
        let repo = with_root(&format!("\n[hooks]\n{hooks}\n"));
        let output = repo.gate(&["sync"]);
        assert_eq!(output.status.code(), Some(2), "{hooks}");
        assert!(
            stderr(&output).contains(message),
            "{hooks}: {}",
            stderr(&output)
        );
    }

    for run in [
        "check --commit-message",
        "check --commit-message=message.txt",
        "check --push=main..topic",
        "check --hook",
    ] {
        let repo = with_root(&format!(
            "\n[ci.github]\nworkflow = \".github/workflows/gate.yml\"\ncheckout = \"actions/checkout@{ACTION}\"\n\n[ci.github.jobs.lint]\nname = \"Lint\"\ntimeout-minutes = 10\nrun = [\"{run}\"]\n"
        ));
        let output = repo.gate(&["sync"]);
        assert_eq!(output.status.code(), Some(2), "{run}");
        let expected = if run == "check --commit-message" {
            "jobs.lint: \"check --commit-message\": a job has no commit message file; --commit-message belongs in a [hooks] commit-msg entry"
        } else if run == "check --hook" {
            "jobs.lint: \"check --hook\": remove --hook; the generated hooks pass it to every check, and a job is not a hook"
        } else {
            "without a value; the hook or the job supplies it"
        };
        assert!(
            stderr(&output).contains(expected),
            "{run}: {}",
            stderr(&output)
        );
    }
}

#[test]
fn a_commit_msg_entry_that_also_picks_a_tree_is_a_configuration_error() {
    for (entry, flag) in [
        ("check --commit-message --staged", "--staged"),
        ("check --push --commit-message", "--push"),
        ("check --commit-message --rev=HEAD", "--rev"),
    ] {
        let repo = with_root(&format!("\n[hooks]\ncommit-msg = [\"{entry}\"]\n"));
        let output = repo.gate(&["sync"]);
        assert_eq!(output.status.code(), Some(2), "{entry}");
        let expected = format!(
            "[hooks] commit-msg: \"{entry}\": remove {flag}; --commit-message checks only the message being written"
        );
        assert!(
            stderr(&output).contains(&expected),
            "{entry}: {}",
            stderr(&output)
        );
    }
}

#[test]
fn target_ref_needs_push_and_a_full_ref_name() {
    let repo = with_root("\n# --target-ref without --push\n");
    let output = repo.gate(&["check", "--target-ref", "refs/heads/main"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("--push <RANGE>"),
        "{}",
        stderr(&output)
    );
    let output = repo.gate(&["run", "lint", "--target-ref", "refs/heads/main"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("--push <RANGE>"),
        "{}",
        stderr(&output)
    );

    let output = repo.gate(&["check", "--push", "HEAD~1..HEAD", "--target-ref", "main"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains(
            "\"main\" is not a full ref; pass the full remote ref, such as refs/heads/main"
        ),
        "{}",
        stderr(&output)
    );

    // A ref needs a name after refs/.
    for bare in ["refs/", "refs/heads/"] {
        let output = repo.gate(&["check", "--push", "HEAD~1..HEAD", "--target-ref", bare]);
        assert_eq!(output.status.code(), Some(2), "{bare}");
        assert!(
            stderr(&output).contains(&format!("{bare:?} is not a full ref")),
            "{bare}: {}",
            stderr(&output)
        );
    }

    // clap drops `requires = "push"` beside an argument that conflicts with --push: check and run
    // refuse it themselves, with the same message.
    let refused: [&[&str]; 3] = [
        &["check", "--staged", "--target-ref", "refs/heads/main"],
        &["check", "--rev", "HEAD", "--target-ref", "refs/heads/main"],
        &["run", "lint", "--staged", "--target-ref", "refs/heads/main"],
    ];
    for arguments in refused {
        let output = repo.gate(arguments);
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
        assert!(
            stderr(&output).contains(
                "--target-ref names the remote ref a --push range updates; pass it with --push"
            ),
            "{arguments:?}: {}",
            stderr(&output)
        );
    }
}

#[test]
fn a_push_flag_anywhere_in_an_entry_gets_the_range_and_only_in_pre_push() {
    let repo = with_root("\n[hooks]\npre-push = [\"check --push --fail-fast\"]\n");
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        repo.read(".githooks/pre-push").contains(
            "  bin/gate check --push \"$remote_sha..$local_sha\" --target-ref \"$remote_ref\" --fail-fast --hook </dev/null\n"
        ),
        "{}",
        repo.read(".githooks/pre-push")
    );

    let repo = with_root("\n[hooks]\npre-commit = [\"check --push --fail-fast\"]\n");
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains(
            "[hooks] pre-commit: \"--push\" checks the pushed refs, which only pre-push receives"
        ),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_configuration_whose_hooks_or_workflow_sync_refuses_does_not_load() {
    let action = "0123456789abcdef0123456789abcdef01234567";
    let cases = [
        (
            "\n[hooks]\npre-commit = [\"check --push\"]\n".to_owned(),
            "[hooks] pre-commit: \"--push\" checks the pushed refs, which only pre-push receives",
        ),
        (
            format!(
                "\n[ci.github]\nworkflow = \".github/workflows/gate.yml\"\ncheckout = \"actions/checkout@{action}\"\n\n[ci.github.jobs.lint]\nname = \"Lint\"\ntimeout-minutes = 10\nrun = [\"check\"]\nprojects = [\"nowhere\"]\n"
            ),
            "[ci.github] jobs.lint: projects names \"nowhere\", which is not a project",
        ),
    ];
    for (section, message) in &cases {
        let repo = with_root(section);
        // Not only gate sync: every command that loads the configuration refuses it, so a
        // configuration that loads always generates its own files.
        for arguments in [&["check"][..], &["list"][..], &["sync", "--check"][..]] {
            let output = repo.gate(arguments);
            assert_eq!(
                output.status.code(),
                Some(2),
                "{arguments:?}: {}",
                stderr(&output)
            );
            assert!(
                stderr(&output).contains(message),
                "{arguments:?}: {}",
                stderr(&output)
            );
        }
    }
}

#[test]
fn every_pushed_ref_is_checked_even_when_a_call_reads_its_input() {
    let repo = with_root("\n[hooks]\npre-push = [\"check --push\"]\n");
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    // A launcher that records its arguments and swallows its input, as a step reading stdin would.
    repo.script(
        "bin/gate",
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> calls.log\ncat > /dev/null\n",
    );
    let one = "a".repeat(40);
    let two = "b".repeat(40);
    let base = "c".repeat(40);
    let refs = format!(
        "refs/heads/one {one} refs/heads/one {base}\nrefs/heads/two {two} refs/heads/two {base}\n"
    );
    let mut child = isolated(&mut Command::new("sh"))
        .arg(".githooks/pre-push")
        .current_dir(repo.path())
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("hook");
    std::io::Write::write_all(child.stdin.as_mut().expect("stdin"), refs.as_bytes()).expect("refs");
    drop(child.stdin.take());
    assert!(child.wait().expect("hook").success());
    assert_eq!(
        repo.read("calls.log"),
        format!(
            "check --push {base}..{one} --target-ref refs/heads/one --hook\ncheck --push {base}..{two} --target-ref refs/heads/two --hook\n"
        ),
        "each pushed ref, with the remote ref it goes to"
    );
}

#[test]
fn a_step_reads_nothing_from_the_input_of_gate() {
    let repo = with_root("\n[steps]\nslurp = { run = \"cat\" }\n");
    let mut child = isolated(&mut Command::new(env!("CARGO_BIN_EXE_gate")))
        .args(["run", "slurp"])
        .current_dir(repo.path())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("gate");
    std::io::Write::write_all(
        child.stdin.as_mut().expect("stdin"),
        b"refs that belong to the hook\n",
    )
    .expect("input");
    let output = child.wait_with_output().expect("gate");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        !stdout(&output).contains("refs that belong"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn a_changed_files_step_on_the_first_push_of_a_branch_gets_every_tracked_path() {
    let repo = with_root(
        "\n[steps]\nlint = { run = \"echo linted\", files = \"changed\", glob = \"**/*.ts\" }\n",
    );
    let output = repo.gate(&[
        "run",
        "lint",
        "--push",
        &format!("{}..HEAD", "0".repeat(40)),
    ]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(
        text.contains(
            "linted apps/server/src/main.ts apps/web/index.ts packages/shared/index.ts\n"
        ),
        "a zero base selects everything, so every tracked .ts file is linted: {text}"
    );
}

/// Whether the process `pid` still runs.
fn alive(pid: &str) -> bool {
    Command::new("kill")
        .args(["-0", pid.trim()])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Whether the process `pid` is gone within ten seconds: a killed grandchild stays visible to
/// `kill -0` until init reaps it, which a loaded machine can delay.
fn gone(pid: &str) -> bool {
    (0..500).any(|_| {
        let gone = !alive(pid);
        if !gone {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        gone
    })
}

/// Waits up to ten seconds for `path` to hold a line.
fn wait_for(path: &Path) -> String {
    for _ in 0..500 {
        if let Ok(text) = std::fs::read_to_string(path)
            && text.ends_with('\n')
        {
            return text;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("{} was not written", path.display());
}

#[test]
fn a_timed_out_step_loses_children_that_ignore_term() {
    let repo = with_root(
        "\n[steps]\nstubborn = { run = \"(trap '' TERM; sleep 30) & echo $! > child.pid; wait\", timeout = 1 }\n",
    );
    let output = repo.gate(&["run", "stubborn"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("timed out after 1 s"),
        "{}",
        stdout(&output)
    );
    let pid = repo.read("child.pid");
    assert!(gone(&pid), "the child that ignored TERM got KILL");
}

#[test]
fn an_interrupted_run_stops_the_running_step_and_exits_130() {
    let repo = with_root("\n[steps]\nlong = { run = \"sleep 30 & echo $! > child.pid; wait\" }\n");
    let child = isolated(&mut Command::new(env!("CARGO_BIN_EXE_gate")))
        .args(["run", "long"])
        .current_dir(repo.path())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("gate");
    let pid = wait_for(&repo.path().join("child.pid"));
    let status = Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .expect("kill");
    assert!(status.success());
    let output = child.wait_with_output().expect("gate");
    assert_eq!(output.status.code(), Some(130), "{}", stderr(&output));
    assert!(gone(&pid), "the step's background child is gone");
}

const LAUNCHER_TEXT: &str = include_str!("../src/launcher.sh");

/// A repository doctor finds ready: the launcher of this core, a tracked lock pinning the core
/// for both release targets, a writable cache.
fn ready(extra: &str) -> (Repo, tempfile::TempDir) {
    let repo = with_root(&format!("\n# doctor\n{extra}"));
    repo.script("bin/gate", LAUNCHER_TEXT);
    repo.write("gate.lock", &pinned(&[]));
    repo.commit("lock");
    (repo, tempfile::tempdir().expect("cache"))
}

fn doctor(repo: &Repo, cache: &str) -> (Option<i32>, String) {
    let output = repo.gate_with(&["doctor"], &[("GATE_CACHE_DIR", cache)]);
    (output.status.code(), stdout(&output))
}

#[test]
fn doctor_says_ready_when_every_check_holds() {
    let (repo, cache) = ready("");
    let (code, text) = doctor(&repo, &cache.path().to_string_lossy());
    assert_eq!(code, Some(0), "{text}");
    assert!(
        text.contains(concat!(
            "ok   launcher: bin/gate is the launcher of gate ",
            env!("CARGO_PKG_VERSION"),
            "\n"
        )),
        "{text}"
    );
    assert!(
        text.contains(concat!(
            "ok   lock: gate.lock pins gate ",
            env!("CARGO_PKG_VERSION"),
            " and 0 plugins\n"
        )),
        "{text}"
    );
    assert!(
        text.contains("ok   plugins: gate.lock pins no plugin\n"),
        "{text}"
    );
    assert!(text.ends_with("gate doctor: ready\n"), "{text}");
}

/// What a doctor case does to a ready repository.
type Breaks = Box<dyn Fn(&Repo)>;

#[test]
fn doctor_names_each_failing_check_and_what_to_do() {
    let other = if cfg!(target_os = "macos") {
        "x86_64-unknown-linux-musl"
    } else {
        "aarch64-apple-darwin"
    };
    let cases: Vec<(&str, Breaks, &str)> = vec![
        (
            "",
            Box::new(|repo: &Repo| {
                std::fs::remove_file(repo.path().join("bin/gate")).expect("remove");
            }),
            "fix  launcher: bin/gate is missing; run gate init\n",
        ),
        (
            "",
            Box::new(|repo: &Repo| {
                repo.write("bin/gate", "#!/bin/sh\nexit 0\n");
            }),
            concat!(
                "fix  launcher: bin/gate differs from the launcher gate ",
                env!("CARGO_PKG_VERSION"),
                " writes; run gate init, then commit it\n"
            ),
        ),
        (
            "",
            Box::new(|repo: &Repo| {
                std::fs::remove_file(repo.path().join("bin/gate")).expect("remove");
                repo.write("bin/gate", LAUNCHER_TEXT);
            }),
            "fix  launcher: bin/gate is not executable",
        ),
        (
            "",
            Box::new(|repo: &Repo| {
                repo.git(&["rm", "-q", "gate.lock"]);
                repo.commit("no lock");
            }),
            "fix  lock: gate.lock is not tracked, and bin/gate reads the core from it; run gate lock, then commit gate.lock\n",
        ),
        (
            "",
            Box::new(|repo: &Repo| {
                repo.write("gate.lock", "");
                repo.commit("empty lock");
            }),
            concat!(
                "fix  lock: gate.lock does not match the configuration: it pins no core, and gate.toml asks for ",
                env!("CARGO_PKG_VERSION"),
                " ([gate] version); run gate lock and commit gate.lock\n"
            ),
        ),
        (
            "",
            Box::new(move |repo: &Repo| {
                repo.write(
                    "gate.lock",
                    &format!(
                        "[core]\nversion = \"{VERSION}\"\n\n[core.targets.{other}]\nurl = \"https://example.invalid/gate.tar.gz\"\nsha256 = \"{}\"\n",
                        "a".repeat(64)
                    ),
                );
                repo.commit("other machine");
            }),
            "fix  lock: gate.lock does not match the configuration: it has no core archive for",
        ),
        (
            "\n[hooks]\npre-commit = [\"check --staged\"]\n",
            Box::new(|_: &Repo| {}),
            "fix  hooks: gate.toml has [hooks], and gate sync has not written them yet; run gate sync to write .githooks and set core.hooksPath\n",
        ),
    ];
    for (extra, break_it, expected) in cases {
        let (repo, cache) = ready(extra);
        break_it(&repo);
        let (code, text) = doctor(&repo, &cache.path().to_string_lossy());
        assert_eq!(code, Some(1), "{expected}: {text}");
        assert!(text.contains(expected), "{expected}: {text}");
        assert!(
            text.ends_with("gate doctor: fix the lines marked fix\n"),
            "{text}"
        );
    }

    let (repo, _) = ready("");
    let (code, text) = doctor(&repo, "relative/cache");
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("fix  cache: no cache directory"), "{text}");

    let repo = configured();
    repo.script("bin/gate", LAUNCHER_TEXT);
    let cache = tempfile::tempdir().expect("cache");
    let (code, text) = doctor(&repo, &cache.path().to_string_lossy());
    assert_eq!(code, Some(1), "{text}");
    assert!(
        text.contains("fix  plugins: not in the cache: ElsiKora/Gate:git@0.1.0, ElsiKora/Gate:layers@0.1.0, ElsiKora/Gate:ledger@0.1.0; run gate check once with network access\n"),
        "{text}"
    );
}

#[test]
fn doctor_asks_for_the_git_the_readme_names() {
    let (repo, cache) = ready("");
    let cache = cache.path().to_string_lossy().into_owned();
    let directory = tempfile::tempdir().expect("a directory");
    let git = directory.path().join("git");
    let path = format!(
        "{}:{}",
        directory.path().display(),
        std::env::var("PATH").unwrap_or_default()
    );
    for (version, code, line) in [
        (
            "2.35.8",
            1,
            "fix  git: git version 2.35.8 is older than 2.36; update git\n",
        ),
        ("2.36.0", 0, "ok   git: git version 2.36.0\n"),
    ] {
        write_script(
            &git,
            &format!(
                "#!/bin/sh\nPATH=${{PATH#*:}}\nif [ \"$*\" = --version ]; then echo 'git version {version}'; exit 0; fi\nexec git \"$@\"\n"
            ),
        );
        let environment = [("GATE_CACHE_DIR", cache.as_str()), ("PATH", path.as_str())];
        let output = repo.gate_with(&["doctor"], &environment);
        let text = stdout(&output);
        assert_eq!(output.status.code(), Some(code), "{text}");
        assert!(text.contains(line), "{text}");
    }
    let readme = include_str!("../../../README.md");
    assert!(readme.contains("- `git` 2.36 or later on `PATH`"));
}

#[test]
fn doctor_says_the_hooks_are_not_written_before_the_first_sync_and_do_not_run_once_written() {
    let (repo, directory) = ready("\n[hooks]\npre-commit = [\"check --staged\"]\n");
    let cache = directory.path().to_string_lossy().into_owned();
    let (code, text) = doctor(&repo, &cache);
    assert_eq!(code, Some(1), "{text}");
    assert!(
        text.contains("fix  hooks: gate.toml has [hooks], and gate sync has not written them yet; run gate sync to write .githooks and set core.hooksPath\n"),
        "{text}"
    );

    repo.write(".githooks/pre-commit", "#!/bin/sh\n");
    repo.commit("hooks written");
    let (code, text) = doctor(&repo, &cache);
    assert_eq!(code, Some(1), "{text}");
    assert!(
        text.contains("fix  hooks: core.hooksPath is not set, so the hooks in .githooks do not run; run gate sync\n"),
        "{text}"
    );
}

#[test]
fn doctor_reports_a_changed_plugin_and_leaves_the_cache_as_it_is() {
    let repo = configured();
    repo.script("bin/gate", LAUNCHER_TEXT);
    let cache = tempfile::tempdir().expect("cache");
    let blob = cache.path().join("blobs/sha256").join("b".repeat(64));
    std::fs::create_dir_all(blob.parent().expect("parent")).expect("blobs");
    std::fs::write(&blob, b"not the plugin").expect("plant");
    let (code, text) = doctor(&repo, &cache.path().to_string_lossy());
    assert_eq!(code, Some(1), "{text}");
    assert!(
        text.contains("fix  plugins: in the cache but not matching the sha256 gate.lock pins: ElsiKora/Gate:git@0.1.0, ElsiKora/Gate:layers@0.1.0, ElsiKora/Gate:ledger@0.1.0; run gate check once with network access\n"),
        "{text}"
    );
    assert_eq!(
        std::fs::read(&blob).expect("still there"),
        b"not the plugin"
    );
}

#[test]
fn a_workflow_moved_anywhere_leaves_no_stale_copy() {
    let ci = |path: &str| {
        format!(
            "\n# {path}\n[ci.github]\nworkflow = \"{path}\"\ncheckout = \"actions/checkout@{ACTION}\"\n\n[ci.github.jobs.lint]\nname = \"Lint\"\ntimeout-minutes = 10\nrun = [\"check\"]\n"
        )
    };
    let repo = with_root(&ci("ci/gate.yml"));
    assert_eq!(repo.gate(&["sync"]).status.code(), Some(0));
    repo.commit("workflow in ci/");

    repo.write(
        "gate.toml",
        &format!("{ROOT}{}", ci(".github/workflows/gate.yml")),
    );
    repo.commit("moved");
    let output = repo.gate(&["sync", "--check"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stdout(&output).contains("error[gate/sync#ci] ci/gate.yml: ci/gate.yml was generated by gate sync and gate.toml no longer names it"),
        "{}",
        stdout(&output)
    );
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(!repo.path().join("ci/gate.yml").exists());
}

/// `two_projects` with `aggregate = "<id>"` in `[ci.github]`.
fn two_projects_with_aggregate(id: &str) -> Repo {
    let repo = two_projects();
    let configuration = repo.read("gate.toml").replace(
        "checkout = \"actions/checkout@0123456789abcdef0123456789abcdef01234567\"\n",
        &format!(
            "checkout = \"actions/checkout@0123456789abcdef0123456789abcdef01234567\"\naggregate = \"{id}\"\n"
        ),
    );
    repo.write("gate.toml", &configuration);
    repo.commit("an aggregate job");
    repo
}

/// The aggregate job `two_projects_with_aggregate("gate")` adds after its other jobs.
const AGGREGATE_JOB: &str = r#"  gate:
    name: gate
    runs-on: ubuntu-24.04
    timeout-minutes: 5
    needs:
      - changes
      - check
      - heavy
    if: ${{ always() }}
    permissions: {}
    steps:
      - name: Require every job to succeed or be skipped
        run: failed=$(printf '%s' "$NEEDS" | jq -r 'to_entries[] | select(.value.result != "success" and .value.result != "skipped") | "\(.key) is \(.value.result)"'); if [ -n "$failed" ]; then printf 'jobs that neither succeeded nor were skipped:\n%s\n' "$failed"; exit 1; fi
        env:
          NEEDS: ${{ toJSON(needs) }}
"#;

#[test]
fn an_aggregate_job_needs_every_job_and_leaves_the_rest_of_the_workflow_as_it_was() {
    let without = two_projects();
    let output = without.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let plain = without.read(".github/workflows/gate.yml");
    assert!(!plain.contains("always()"), "{plain}");

    let with = two_projects_with_aggregate("gate");
    let output = with.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let workflow = with.read(".github/workflows/gate.yml");
    assert_eq!(workflow, format!("{plain}{AGGREGATE_JOB}"));
}

#[test]
fn sync_check_reports_an_edited_aggregate_job() {
    let repo = two_projects_with_aggregate("gate");
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    repo.commit("synced");
    let output = repo.gate(&["sync", "--check"]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    let generated = repo.read(".github/workflows/gate.yml");

    for (edit, from, to) in [
        (
            "needs",
            "      - heavy\n    if: ${{ always() }}\n",
            "    if: ${{ always() }}\n",
        ),
        (
            "if",
            "    if: ${{ always() }}\n",
            "    if: ${{ success() }}\n",
        ),
    ] {
        assert!(generated.contains(from), "{edit}: {generated}");
        repo.write(".github/workflows/gate.yml", &generated.replace(from, to));
        let output = repo.gate(&["sync", "--check"]);
        assert_eq!(output.status.code(), Some(1), "{edit}: {}", stdout(&output));
        assert!(
            stdout(&output).contains(
                "error[gate/sync#ci] .github/workflows/gate.yml: .github/workflows/gate.yml differs from what gate sync writes"
            ),
            "{edit}: {}",
            stdout(&output)
        );
    }
}

#[test]
fn an_aggregate_id_that_another_job_has_is_a_configuration_error() {
    for (id, message) in [
        (
            "heavy",
            "[ci.github] aggregate = \"heavy\": the id is a job of [ci.github.jobs]; the aggregate is a job of its own, so choose an id no job has",
        ),
        (
            "changes",
            "[ci.github] aggregate = \"changes\": the id is the generated changes job's; choose another id",
        ),
        ("All Jobs", "\"All Jobs\" is not a valid job id"),
        (
            "1-required",
            "\"1-required\" is not a valid job id; start with a lowercase letter",
        ),
    ] {
        let repo = two_projects_with_aggregate(id);
        for command in [&["sync"][..], &["sync", "--check"], &["check"]] {
            let output = repo.gate(command);
            assert_eq!(output.status.code(), Some(2), "{id} {command:?}");
            assert!(
                stderr(&output).contains("configuration error")
                    && stderr(&output).contains(message),
                "{id} {command:?}: {}",
                stderr(&output)
            );
        }
        assert!(
            !repo.path().join(".github/workflows/gate.yml").exists(),
            "{id}"
        );
    }

    // A job of [ci.github.jobs] follows the same rule: GitHub refuses the whole workflow otherwise.
    let repo = two_projects();
    let configuration = repo
        .read("gate.toml")
        .replace("[ci.github.jobs.check]", "[ci.github.jobs.1-check]");
    repo.write("gate.toml", &configuration);
    repo.commit("a job id that starts with a digit");
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(2), "{}", stdout(&output));
    assert!(
        stderr(&output)
            .contains("\"1-check\" is not a valid job id; start with a lowercase letter"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_step_gets_the_arguments_after_two_dashes_and_with_stdin_the_input_of_gate() {
    let repo = with_root(
        "\n[steps]\nfirst = { run = \"printf 'first %s %s\\\\n' \\\"$1\\\" \\\"$2\\\"; cat\" }\nsecond = { run = \"printf 'second %s\\\\n' \\\"$1\\\"; cat\" }\n\n[suites]\nboth = [\"first\", \"second\"]\n",
    );
    let mut child = isolated(&mut Command::new(env!("CARGO_BIN_EXE_gate")))
        .args(["run", "both", "--stdin", "--", "message file", "two"])
        .current_dir(repo.path())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("gate");
    std::io::Write::write_all(child.stdin.as_mut().expect("stdin"), b"refs/heads/main\n")
        .expect("input");
    drop(child.stdin.take());
    let output = child.wait_with_output().expect("gate");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(
        text.contains(
            "first message file two\nrefs/heads/main\nsecond message file\nrefs/heads/main\n"
        ),
        "each step gets the arguments as $1, $2 and its own copy of the input: {text}"
    );
}

#[test]
fn a_run_entry_of_a_hook_passes_the_hook_arguments_and_in_pre_push_the_refs() {
    let repo = with_root(
        r#"
[hooks]
commit-msg = ["run message"]
pre-push = ["run refs", "run refs --push"]

[steps]
message = { run = "cp \"$1\" seen-message.txt" }
refs = { run = "printf '%s\\n' \"$1\" >> seen-remote.txt; cat >> seen-refs.txt" }
"#,
    );
    launcher(&repo);
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let pre_push = repo.read(".githooks/pre-push");
    assert!(
        pre_push.contains(
            "{ [ -z \"$refs\" ] || printf '%s\\n' \"$refs\"; } | bin/gate run refs --stdin -- \"$@\"\n"
        ),
        "{pre_push}"
    );
    assert_eq!(
        repo.read(".githooks/commit-msg"),
        format!("#!/bin/sh\n{MARKER}\nset -e\nbin/gate run message -- \"$@\"\n")
    );

    repo.write("message.txt", "feat: a message\n");
    let status = isolated(&mut Command::new("sh"))
        .args([".githooks/commit-msg", "message.txt"])
        .current_dir(repo.path())
        .env("GATE_CACHE_DIR", repo.cache.path())
        .status()
        .expect("commit-msg");
    assert!(status.success());
    assert_eq!(repo.read("seen-message.txt"), "feat: a message\n");

    let head = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(repo.path())
        .output()
        .expect("rev-parse");
    let head = String::from_utf8_lossy(&head.stdout).trim().to_owned();
    let refs = format!(
        "refs/heads/main {head} refs/heads/main {}\n",
        "0".repeat(40)
    );
    let mut child = isolated(&mut Command::new("sh"))
        .args([
            ".githooks/pre-push",
            "origin",
            "https://example.invalid/repo.git",
        ])
        .current_dir(repo.path())
        .env("GATE_CACHE_DIR", repo.cache.path())
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("pre-push");
    std::io::Write::write_all(child.stdin.as_mut().expect("stdin"), refs.as_bytes()).expect("refs");
    drop(child.stdin.take());
    assert!(child.wait().expect("pre-push").success());
    assert_eq!(
        repo.read("seen-remote.txt"),
        "origin\norigin\n",
        "both run entries get the remote's name as $1"
    );
    assert_eq!(
        repo.read("seen-refs.txt"),
        format!("{refs}{refs}"),
        "both run entries get the pushed refs on their standard input"
    );
}

#[test]
fn a_step_gets_no_token_gate_reads_releases_with_unless_its_env_sets_one() {
    let repo = with_root(
        "\n[steps]\nplain = { run = \"echo \\\"tokens ${GATE_GITHUB_TOKEN-none} ${GITHUB_TOKEN-none}\\\"\" }\nown = { run = \"echo \\\"own $GITHUB_TOKEN\\\"\", env = { GITHUB_TOKEN = \"set-by-the-step\" } }\n\n[suites]\nboth = [\"plain\", \"own\"]\n",
    );
    let output = repo.gate_with(
        &["run", "both"],
        &[
            ("GATE_GITHUB_TOKEN", "secret-one"),
            ("GITHUB_TOKEN", "secret-two"),
        ],
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("tokens none none\n"), "{text}");
    assert!(text.contains("own set-by-the-step\n"), "{text}");
    assert!(!text.contains("secret-"), "{text}");
}

#[test]
fn a_step_sees_its_own_name_the_innermost_of_nested_runs_unless_its_env_sets_another() {
    let gate = env!("CARGO_BIN_EXE_gate");
    let repo = with_root(&format!(
        "\n[steps]\nouter = {{ run = \"echo \\\"outer: $GATE_STEP\\\"; '{gate}' run inner\" }}\ninner = {{ run = \"echo \\\"inner: $GATE_STEP\\\"\" }}\nown = {{ run = \"echo \\\"own: $GATE_STEP\\\"\", env = {{ GATE_STEP = \"mine\" }} }}\n\n[suites]\nall = [\"outer\", \"own\"]\n"
    ));
    let output = repo.gate(&["run", "all"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let text = stdout(&output);
    for line in ["outer: outer\n", "inner: inner\n", "own: mine\n"] {
        assert!(text.contains(line), "{line}{text}");
    }
}

#[test]
fn a_hook_hands_a_family_to_gate_and_not_the_files_of_a_directory_of_that_name() {
    let repo = with_root(
        "\n[hooks]\npre-commit = [\"check --staged --rule git/* --skip-rule=layers/*\"]\n",
    );
    repo.write("git/notes.md", "# Notes\n")
        .write("git/other.md", "# Other\n");
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        repo.read(".githooks/pre-commit"),
        format!(
            "#!/bin/sh\n{MARKER}\nset -e\nbin/gate check --staged --rule 'git/*' '--skip-rule=layers/*' --hook\n"
        )
    );
    // Added and not committed: a commit would run the hook, and its launcher is not written yet.
    repo.git(&["add", "-A"]);
    let output = repo.gate(&["sync", "--check"]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));

    // A launcher that records its arguments, one per line.
    repo.script(
        "bin/gate",
        "#!/bin/sh\nprintf '%s\\n' \"$@\" > arguments.txt\n",
    );
    let status = isolated(&mut Command::new("sh"))
        .arg(".githooks/pre-commit")
        .current_dir(repo.path())
        .status()
        .expect("hook");
    assert!(status.success());
    assert_eq!(
        repo.read("arguments.txt"),
        "check\n--staged\n--rule\ngit/*\n--skip-rule=layers/*\n--hook\n"
    );
}

#[test]
fn a_ci_job_without_timeout_minutes_or_with_an_empty_release_is_a_configuration_error() {
    for (job, message) in [
        (
            "name = \"Lint\"\nrun = [\"check\"]\n",
            "[ci.github] jobs.lint: timeout-minutes is not set; give the job's time limit in minutes",
        ),
        (
            "name = \"Lint\"\ntimeout-minutes = 0\nrun = [\"check\"]\n",
            "[ci.github] jobs.lint: timeout-minutes is 0",
        ),
        (
            &*format!(
                "name = \"Lint\"\ntimeout-minutes = 10\nrun = [\"check\"]\nsteps = [{{ name = \"Node\", uses = \"actions/setup-node@{ACTION} # \" }}]\n"
            ),
            "the release after \" # \" is empty or spans lines",
        ),
    ] {
        let repo = with_root(&format!(
            "\n[ci.github]\nworkflow = \".github/workflows/gate.yml\"\ncheckout = \"actions/checkout@{ACTION} # v4.2.2\"\n\n[ci.github.jobs.lint]\n{job}"
        ));
        let output = repo.gate(&["sync"]);
        assert_eq!(output.status.code(), Some(2), "{job}");
        assert!(stderr(&output).contains(message), "{}", stderr(&output));
    }
}

/// `two_projects` with `jobs` (more `[ci.github.jobs.<id>]` tables) appended, and `aggregate`
/// set when one is given.
fn two_projects_with_jobs(jobs: &str, aggregate: Option<&str>) -> Repo {
    let repo = match aggregate {
        Some(id) => two_projects_with_aggregate(id),
        None => two_projects(),
    };
    let configuration = format!("{}\n{jobs}", repo.read("gate.toml"));
    repo.write("gate.toml", &configuration);
    repo.commit("jobs with needs");
    repo
}

/// The text of the job `id` of a generated workflow, from its `  <id>:` line to the next job.
fn job_section<'a>(workflow: &'a str, id: &str) -> &'a str {
    let start = workflow
        .find(&format!("\n  {id}:\n"))
        .unwrap_or_else(|| panic!("job {id}: {workflow}"))
        + 1;
    let rest = &workflow[start..];
    let end = rest
        .match_indices('\n')
        .map(|(at, _)| at + 1)
        .find(|at| {
            rest[*at..]
                .strip_prefix("  ")
                .is_some_and(|line| line.starts_with(|first: char| first.is_ascii_lowercase()))
        })
        .unwrap_or(rest.len());
    &rest[..end]
}

/// The `if:` and the `needs:` of the job `id` of a generated workflow.
fn job_needs_and_if(workflow: &str, id: &str) -> (Vec<String>, String) {
    let job = job_section(workflow, id);
    let condition = job
        .lines()
        .find_map(|line| line.strip_prefix("    if: "))
        .unwrap_or_else(|| panic!("job {id} has no if: {job}"))
        .to_owned();
    let needs = job
        .split("\n    needs:\n")
        .nth(1)
        .unwrap_or_else(|| panic!("job {id} has no needs: {job}"))
        .lines()
        .map_while(|line| line.strip_prefix("      - "))
        .map(str::to_owned)
        .collect();
    (needs, condition)
}

/// What a GitHub runner knows when it decides a job's `if`: whether the run was cancelled, the
/// result of each needed job, and the projects the `changes` job listed.
struct Run<'a> {
    cancelled: bool,
    results: &'a [(&'a str, &'a str)],
    projects: &'a [&'a str],
}

/// A value of a GitHub expression, as far as the generated conditions use them.
#[derive(Clone, Debug, PartialEq)]
enum Value {
    Bool(bool),
    Text(String),
    List(Vec<String>),
}

/// The tokens of a GitHub expression: operators, parentheses, commas, words, and strings with a
/// leading `'`.
fn tokenize(inner: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = inner.chars().peekable();
    while let Some(&next) = chars.peek() {
        match next {
            ' ' => {
                chars.next();
            }
            '\'' => {
                chars.next();
                let text: String = chars.by_ref().take_while(|c| *c != '\'').collect();
                tokens.push(format!("'{text}"));
            }
            '(' | ')' | ',' => {
                tokens.push(next.to_string());
                chars.next();
            }
            '!' | '=' | '&' | '|' => {
                let mut operator = String::new();
                while let Some(&c) = chars.peek() {
                    if "!=&|".contains(c) && !(operator == "!" && c == '!') {
                        operator.push(c);
                        chars.next();
                    } else {
                        break;
                    }
                }
                tokens.push(operator);
            }
            _ => {
                let mut word = String::new();
                while let Some(&c) = chars.peek() {
                    if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                        word.push(c);
                        chars.next();
                    } else {
                        break;
                    }
                }
                assert!(!word.is_empty(), "unexpected {next:?} in {inner}");
                tokens.push(word);
            }
        }
    }
    tokens
}

/// A parser of the tokens of a generated condition that evaluates it for `run` as it goes.
struct Parser<'t, 'r> {
    tokens: &'t [String],
    at: usize,
    run: &'r Run<'r>,
}

impl Parser<'_, '_> {
    fn peek(&self) -> Option<&str> {
        self.tokens.get(self.at).map(String::as_str)
    }
    fn take(&mut self) -> String {
        let token = self.tokens[self.at].clone();
        self.at += 1;
        token
    }
    fn expect(&mut self, token: &str) {
        assert_eq!(self.take(), token);
    }
    fn or(&mut self) -> Value {
        let mut left = self.and();
        while self.peek() == Some("||") {
            self.take();
            let right = self.and();
            left = Value::Bool(left == Value::Bool(true) || right == Value::Bool(true));
        }
        left
    }
    fn and(&mut self) -> Value {
        let mut left = self.comparison();
        while self.peek() == Some("&&") {
            self.take();
            let right = self.comparison();
            left = Value::Bool(left == Value::Bool(true) && right == Value::Bool(true));
        }
        left
    }
    fn comparison(&mut self) -> Value {
        let left = self.unary();
        match self.peek() {
            Some("==") => {
                self.take();
                Value::Bool(left == self.unary())
            }
            Some("!=") => {
                self.take();
                Value::Bool(left != self.unary())
            }
            _ => left,
        }
    }
    fn unary(&mut self) -> Value {
        if self.peek() == Some("!") {
            self.take();
            return Value::Bool(self.unary() != Value::Bool(true));
        }
        let token = self.take();
        if token == "(" {
            let value = self.or();
            self.expect(")");
            return value;
        }
        if let Some(text) = token.strip_prefix('\'') {
            return Value::Text(text.to_owned());
        }
        match token.as_str() {
            "cancelled" => {
                self.expect("(");
                self.expect(")");
                Value::Bool(self.run.cancelled)
            }
            "contains" => {
                self.expect("(");
                let list = self.or();
                self.expect(",");
                let item = self.or();
                self.expect(")");
                match (list, item) {
                    (Value::List(list), Value::Text(item)) => Value::Bool(list.contains(&item)),
                    other => panic!("contains({other:?})"),
                }
            }
            "fromJSON" => {
                self.expect("(");
                let value = self.or();
                self.expect(")");
                value
            }
            "needs.changes.outputs.projects" => Value::List(
                self.run
                    .projects
                    .iter()
                    .map(|project| (*project).to_owned())
                    .collect(),
            ),
            word => {
                let id = word
                    .strip_prefix("needs.")
                    .and_then(|rest| rest.strip_suffix(".result"))
                    .unwrap_or_else(|| panic!("the generator writes no {word:?}"));
                let result = self
                    .run
                    .results
                    .iter()
                    .find(|(job, _)| *job == id)
                    .map_or_else(|| panic!("no result for {id}"), |(_, result)| *result);
                Value::Text(result.to_owned())
            }
        }
    }
}

/// The generated `${{ ... }}` condition evaluated for `run`, as GitHub evaluates it. It knows
/// only what the generator may write (`!`, `&&`, `||`, parentheses, `==`, `!=`, `cancelled()`,
/// `contains`, `fromJSON`, `needs.<id>.result`, `needs.changes.outputs.projects`) and panics on
/// anything else, such as `success()` or `always()`.
fn evaluate(condition: &str, run: &Run<'_>) -> bool {
    let inner = condition
        .strip_prefix("${{ ")
        .and_then(|rest| rest.strip_suffix(" }}"))
        .unwrap_or_else(|| panic!("not an expression: {condition}"));
    let tokens = tokenize(inner);
    let mut parser = Parser {
        tokens: &tokens,
        at: 0,
        run,
    };
    let value = parser.or();
    assert_eq!(parser.at, tokens.len(), "trailing tokens in {inner}");
    value == Value::Bool(true)
}

/// A `reports` job after `check` and `heavy` (which lists `api` and `site`), with `when` and
/// optionally `projects`.
fn reports_job(when: &str, projects: &str) -> String {
    format!(
        "[ci.github.jobs.reports]\nname = \"Reports\"\nneeds = [\"heavy\", \"check\"]\nwhen = \"{when}\"\n{projects}timeout-minutes = 10\nrun = [\"run reports\"]\n"
    )
}

#[test]
fn a_completed_job_runs_after_its_jobs_whatever_their_result_unless_the_run_is_cancelled() {
    let repo = two_projects_with_jobs(&reports_job("completed", ""), None);
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let workflow = repo.read(".github/workflows/gate.yml");
    let (needs, condition) = job_needs_and_if(&workflow, "reports");
    assert_eq!(needs, ["heavy", "check"], "the named jobs as written");
    assert_eq!(condition, "${{ !cancelled() }}");

    for (check, heavy, projects, cancelled, runs, case) in [
        (
            "success",
            "success",
            &["api"][..],
            false,
            true,
            "both succeeded",
        ),
        (
            "failure",
            "success",
            &["api"][..],
            false,
            true,
            "a red suite: reports still run",
        ),
        (
            "success",
            "failure",
            &["api"][..],
            false,
            true,
            "a red projects job",
        ),
        (
            "success",
            "skipped",
            &[][..],
            false,
            true,
            "heavy's projects did not change",
        ),
        (
            "success",
            "cancelled",
            &["api"][..],
            true,
            false,
            "the run was cancelled",
        ),
    ] {
        let run = Run {
            cancelled,
            results: &[("check", check), ("heavy", heavy), ("changes", "success")],
            projects,
        };
        assert_eq!(evaluate(&condition, &run), runs, "{case}");
    }
}

#[test]
fn a_succeeded_job_runs_only_when_every_job_it_names_succeeded() {
    let repo = two_projects_with_jobs(&reports_job("succeeded", ""), None);
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let workflow = repo.read(".github/workflows/gate.yml");
    let (needs, condition) = job_needs_and_if(&workflow, "reports");
    assert_eq!(needs, ["heavy", "check"]);
    assert_eq!(
        condition,
        "${{ !cancelled() && needs.heavy.result == 'success' && needs.check.result == 'success' }}"
    );

    for (check, heavy, projects, cancelled, runs, case) in [
        (
            "success",
            "success",
            &["api"][..],
            false,
            true,
            "both succeeded",
        ),
        (
            "failure",
            "success",
            &["api"][..],
            false,
            false,
            "check failed",
        ),
        (
            "success",
            "skipped",
            &[][..],
            false,
            false,
            "heavy's projects did not change",
        ),
        (
            "success",
            "success",
            &["api"][..],
            true,
            false,
            "the run was cancelled",
        ),
    ] {
        let run = Run {
            cancelled,
            results: &[("check", check), ("heavy", heavy), ("changes", "success")],
            projects,
        };
        assert_eq!(evaluate(&condition, &run), runs, "{case}");
    }
}

#[test]
fn a_job_with_needs_and_projects_needs_changes_first_and_keeps_the_projects_condition() {
    let projects = "projects = [\"site\"]\n";
    for (when, runs_when_heavy_skipped) in [("completed", true), ("succeeded", false)] {
        let repo = two_projects_with_jobs(&reports_job(when, projects), None);
        let output = repo.gate(&["sync"]);
        assert_eq!(output.status.code(), Some(0), "{when}: {}", stderr(&output));
        let workflow = repo.read(".github/workflows/gate.yml");
        let (needs, condition) = job_needs_and_if(&workflow, "reports");
        assert_eq!(needs, ["changes", "heavy", "check"], "{when}");
        let projects_condition = "!cancelled() && (needs.changes.result != 'success' || contains(fromJSON(needs.changes.outputs.projects), 'site'))";
        let expected = if when == "completed" {
            format!("${{{{ {projects_condition} }}}}")
        } else {
            format!(
                "${{{{ {projects_condition} && needs.heavy.result == 'success' && needs.check.result == 'success' }}}}"
            )
        };
        assert_eq!(condition, expected, "{when}");

        let results =
            |changes, heavy| [("changes", changes), ("check", "success"), ("heavy", heavy)];
        for (changes, heavy, projects, runs, case) in [
            ("success", "success", &["site"][..], true, "site changed"),
            (
                "success",
                "success",
                &["api"][..],
                false,
                "site did not change",
            ),
            (
                "failure",
                "success",
                &[][..],
                true,
                "nobody knows what changed",
            ),
            (
                "success",
                "skipped",
                &["site"][..],
                runs_when_heavy_skipped,
                "site changed, heavy's projects did not",
            ),
        ] {
            let run = Run {
                cancelled: false,
                results: &results(changes, heavy),
                projects,
            };
            assert_eq!(evaluate(&condition, &run), runs, "{when}: {case}");
        }
    }
}

#[test]
fn the_aggregate_job_needs_a_job_with_needs_too() {
    let repo = two_projects_with_jobs(&reports_job("completed", ""), Some("gate"));
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let workflow = repo.read(".github/workflows/gate.yml");
    let (needs, condition) = job_needs_and_if(&workflow, "gate");
    assert_eq!(needs, ["changes", "check", "heavy", "reports"]);
    assert_eq!(condition, "${{ always() }}");
}

#[test]
fn sync_check_reports_an_edited_needs_or_if_of_a_job_with_needs() {
    let repo = two_projects_with_jobs(&reports_job("succeeded", ""), Some("gate"));
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    repo.commit("synced");
    let output = repo.gate(&["sync", "--check"]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    let generated = repo.read(".github/workflows/gate.yml");

    for (edit, from, to) in [
        (
            "needs reordered",
            "    needs:\n      - heavy\n      - check\n",
            "    needs:\n      - check\n      - heavy\n",
        ),
        (
            "needs shortened",
            "    needs:\n      - heavy\n      - check\n",
            "    needs:\n      - heavy\n",
        ),
        (
            "if",
            "    if: ${{ !cancelled() && needs.heavy.result == 'success' && needs.check.result == 'success' }}\n",
            "    if: ${{ success() }}\n",
        ),
    ] {
        assert!(generated.contains(from), "{edit}: {generated}");
        repo.write(
            ".github/workflows/gate.yml",
            &generated.replacen(from, to, 1),
        );
        let output = repo.gate(&["sync", "--check"]);
        assert_eq!(output.status.code(), Some(1), "{edit}: {}", stdout(&output));
        assert!(
            stdout(&output).contains(
                "error[gate/sync#ci] .github/workflows/gate.yml: .github/workflows/gate.yml differs from what gate sync writes"
            ),
            "{edit}: {}",
            stdout(&output)
        );
    }
}

#[test]
fn a_needs_or_when_that_cannot_hold_is_a_configuration_error() {
    let job = |id: &str, keys: &str| {
        format!(
            "[ci.github.jobs.{id}]\nname = \"{id}\"\n{keys}timeout-minutes = 10\nrun = [\"check\"]\n"
        )
    };
    for (jobs, message) in [
        (
            job("reports", "needs = [\"missing\"]\nwhen = \"completed\"\n"),
            "[ci.github] jobs.reports: needs names \"missing\", which is not a job of [ci.github.jobs]; name a job id the table has",
        ),
        (
            job("reports", "needs = [\"reports\"]\nwhen = \"completed\"\n"),
            "[ci.github] jobs.reports: needs names the job itself; a job cannot run after itself",
        ),
        (
            job("reports", "needs = [\"changes\"]\nwhen = \"completed\"\n"),
            "[ci.github] jobs.reports: needs names \"changes\", the generated changes job; list projects instead",
        ),
        (
            job("reports", "needs = [\"gate\"]\nwhen = \"completed\"\n"),
            "[ci.github] jobs.reports: needs names \"gate\", the aggregate job, which runs after every job; remove it",
        ),
        (
            job(
                "reports",
                "needs = [\"check\", \"check\"]\nwhen = \"completed\"\n",
            ),
            "[ci.github] jobs.reports: needs names \"check\" twice; name each job once",
        ),
        (
            job("reports", "needs = [\"check\"]\n"),
            "[ci.github] jobs.reports: when is not set; with needs, write when = \"succeeded\"",
        ),
        (
            job("reports", "when = \"completed\"\n"),
            "[ci.github] jobs.reports: when is set without needs; name the jobs in needs or remove when",
        ),
        (
            job("reports", "needs = [\"check\"]\nwhen = \"always\"\n"),
            "unknown variant `always`, expected `succeeded` or `completed`",
        ),
        (
            format!(
                "{}{}{}",
                job("first", "needs = [\"third\"]\nwhen = \"completed\"\n"),
                job("second", "needs = [\"first\"]\nwhen = \"succeeded\"\n"),
                job(
                    "third",
                    "needs = [\"check\", \"second\"]\nwhen = \"completed\"\n"
                ),
            ),
            "[ci.github] jobs.first: needs forms a cycle: first -> third -> second -> first; remove one of these needs",
        ),
    ] {
        let repo = two_projects_with_jobs(&jobs, Some("gate"));
        for command in [&["sync"][..], &["sync", "--check"], &["check"]] {
            let output = repo.gate(command);
            assert_eq!(output.status.code(), Some(2), "{message} {command:?}");
            assert!(
                stderr(&output).contains("configuration error")
                    && stderr(&output).contains(message),
                "{command:?}: {}",
                stderr(&output)
            );
        }
        assert!(
            !repo.path().join(".github/workflows/gate.yml").exists(),
            "{message}"
        );
    }
}

/// A root `gate.toml` without `needs` or `when` whose `[ci.github]` uses `projects`, `after`,
/// `steps`, `services`, `setup`, `working-directory`, `fetch-depth`, `budget`, `environment`,
/// `permissions` and `aggregate`; `{VERSION}` stands for the core's version.
const WORKFLOW_0_3_0_ROOT: &str = r#"[gate]
version = "{VERSION}"

[ci.github]
workflow = ".github/workflows/gate.yml"
name = "Gate"
branches = ["main", "release/**"]
checkout = "actions/checkout@0123456789abcdef0123456789abcdef01234567 # v4.2.2"
runs-on = "ubuntu-24.04"
aggregate = "gate-passed"
setup = [
  { name = "Set up Node", uses = "actions/setup-node@0123456789abcdef0123456789abcdef01234567 # v4.4.0", with = { node-version = "24" } },
]

[ci.github.jobs.check]
name = "Check"
timeout-minutes = 15
budget = { warn-after = 120, fail-after = 300 }
run = ["check --push"]

[ci.github.jobs.unit]
name = "Unit tests"
projects = ["api", "site"]
timeout-minutes = 30
working-directory = "apps"
fetch-depth = 1
services = { postgres = { image = "postgres:17", ports = ["5432:5432"] } }
steps = [{ name = "Install", run = "npm ci", env = { CI = "true" } }]
after = [
  { name = "Upload the reports", if = "always()", uses = "actions/upload-artifact@0123456789abcdef0123456789abcdef01234567 # v4.6.2", with = { path = "reports/" } },
  { name = "Summarize", if = "failure()", run = "cat reports/summary.txt", working-directory = "apps/api" },
]
run = ["run unit --push"]

[ci.github.jobs.publish]
name = "Publish"
timeout-minutes = 10
environment = "release"
permissions = { contents = "write" }
projects = ["api"]
run = ["check"]
"#;

/// The workflow the released 0.3.0 core (`gate 0.3.0`, the core `gate.lock` pinned at `v0.3.0`)
/// wrote for [`WORKFLOW_0_3_0_ROOT`] with `bin/gate sync`; its sha256 is
/// `66faec8c3c72fba95e8448c7985229b7c3efe836f4d895d69a0398c64bc2d8f9`.
const WORKFLOW_0_3_0: &str = r#"# Generated by gate sync from gate.toml [ci.github]; edit gate.toml, then run gate sync.
name: Gate
on:
  push:
    branches:
      - main
      - release/**
  pull_request:
    branches:
      - main
      - release/**
permissions: {}
concurrency:
  group: .github/workflows/gate.yml@${{ github.ref }}
  cancel-in-progress: ${{ github.event_name == 'pull_request' }}
jobs:
  changes:
    name: Changes
    runs-on: ubuntu-24.04
    timeout-minutes: 15
    permissions:
      contents: read
    outputs:
      projects: ${{ steps.changes.outputs.projects }}
    steps:
      - name: Check out the repository
        uses: actions/checkout@0123456789abcdef0123456789abcdef01234567 # v4.2.2
        with:
          fetch-depth: 0
          persist-credentials: false
      - name: Check the generated files
        run: bin/gate sync --check
        env:
          GATE_BRANCH: ${{ github.head_ref || github.ref_name }}
          GATE_GITHUB_TOKEN: ${{ secrets.GATE_GITHUB_TOKEN || github.token }}
      - id: changes
        name: List the changed projects
        run: bin/gate check --list-changed-projects --format github-output --push "$GATE_RANGE" --target-ref "$GATE_TARGET_REF" >> "$GITHUB_OUTPUT"
        env:
          GATE_BRANCH: ${{ github.head_ref || github.ref_name }}
          GATE_GITHUB_TOKEN: ${{ secrets.GATE_GITHUB_TOKEN || github.token }}
          GATE_RANGE: ${{ github.event.pull_request.base.sha || github.event.before || '0000000000000000000000000000000000000000' }}..${{ github.sha }}
          GATE_TARGET_REF: ${{ github.base_ref && format('refs/heads/{0}', github.base_ref) || github.ref }}
  check:
    name: Check
    runs-on: ubuntu-24.04
    timeout-minutes: 15
    permissions:
      contents: read
    steps:
      - name: Check out the repository
        uses: actions/checkout@0123456789abcdef0123456789abcdef01234567 # v4.2.2
        with:
          fetch-depth: 0
          persist-credentials: false
      - name: Set up Node
        uses: actions/setup-node@0123456789abcdef0123456789abcdef01234567 # v4.4.0
        with:
          node-version: "24"
      - name: gate check --push
        run: bin/gate check --push "$GATE_RANGE" --target-ref "$GATE_TARGET_REF" --no-overrides --warn-after 120 --fail-after 300
        env:
          GATE_BRANCH: ${{ github.head_ref || github.ref_name }}
          GATE_GITHUB_TOKEN: ${{ secrets.GATE_GITHUB_TOKEN || github.token }}
          GATE_RANGE: ${{ github.event.pull_request.base.sha || github.event.before || '0000000000000000000000000000000000000000' }}..${{ github.sha }}
          GATE_TARGET_REF: ${{ github.base_ref && format('refs/heads/{0}', github.base_ref) || github.ref }}
  publish:
    name: Publish
    runs-on: ubuntu-24.04
    needs:
      - changes
    if: ${{ !cancelled() && (needs.changes.result != 'success' || contains(fromJSON(needs.changes.outputs.projects), 'api')) }}
    timeout-minutes: 10
    permissions:
      contents: write
    environment: release
    steps:
      - name: Check out the repository
        uses: actions/checkout@0123456789abcdef0123456789abcdef01234567 # v4.2.2
        with:
          persist-credentials: false
      - name: Set up Node
        uses: actions/setup-node@0123456789abcdef0123456789abcdef01234567 # v4.4.0
        with:
          node-version: "24"
      - name: gate check
        run: bin/gate check --no-overrides
        env:
          GATE_BRANCH: ${{ github.head_ref || github.ref_name }}
          GATE_GITHUB_TOKEN: ${{ secrets.GATE_GITHUB_TOKEN || github.token }}
  unit:
    name: Unit tests
    runs-on: ubuntu-24.04
    needs:
      - changes
    if: ${{ !cancelled() && (needs.changes.result != 'success' || contains(fromJSON(needs.changes.outputs.projects), 'api') || contains(fromJSON(needs.changes.outputs.projects), 'site')) }}
    timeout-minutes: 30
    permissions:
      contents: read
    services:
      postgres:
        image: postgres:17
        ports:
          - "5432:5432"
    steps:
      - name: Check out the repository
        uses: actions/checkout@0123456789abcdef0123456789abcdef01234567 # v4.2.2
        with:
          fetch-depth: 1
          persist-credentials: false
      - name: Set up Node
        uses: actions/setup-node@0123456789abcdef0123456789abcdef01234567 # v4.4.0
        with:
          node-version: "24"
      - name: Install
        run: npm ci
        working-directory: apps
        env:
          CI: "true"
      - name: gate run unit --push
        run: bin/gate run unit --push "$GATE_RANGE" --target-ref "$GATE_TARGET_REF"
        env:
          GATE_BRANCH: ${{ github.head_ref || github.ref_name }}
          GATE_GITHUB_TOKEN: ${{ secrets.GATE_GITHUB_TOKEN || github.token }}
          GATE_RANGE: ${{ github.event.pull_request.base.sha || github.event.before || '0000000000000000000000000000000000000000' }}..${{ github.sha }}
          GATE_TARGET_REF: ${{ github.base_ref && format('refs/heads/{0}', github.base_ref) || github.ref }}
      - name: Upload the reports
        if: always()
        uses: actions/upload-artifact@0123456789abcdef0123456789abcdef01234567 # v4.6.2
        with:
          path: reports/
      - name: Summarize
        if: failure()
        run: cat reports/summary.txt
        working-directory: apps/api
  gate-passed:
    name: gate-passed
    runs-on: ubuntu-24.04
    timeout-minutes: 5
    needs:
      - changes
      - check
      - publish
      - unit
    if: ${{ always() }}
    permissions: {}
    steps:
      - name: Require every job to succeed or be skipped
        run: failed=$(printf '%s' "$NEEDS" | jq -r 'to_entries[] | select(.value.result != "success" and .value.result != "skipped") | "\(.key) is \(.value.result)"'); if [ -n "$failed" ]; then printf 'jobs that neither succeeded nor were skipped:\n%s\n' "$failed"; exit 1; fi
        env:
          NEEDS: ${{ toJSON(needs) }}
"#;

/// The `cancel-in-progress` line 0.3.0 and 0.3.1 wrote, and the one this core writes.
const CANCEL_0_3_0: &str = "cancel-in-progress: ${{ github.event_name == 'pull_request' }}";
const CANCEL: &str = "cancel-in-progress: ${{ github.ref != format('refs/heads/{0}', github.event.repository.default_branch) }}";

/// [`WORKFLOW_0_3_0`] as this core writes it for the same configuration: only the
/// `cancel-in-progress` line differs. The released 0.3.8 writes this very file; its sha256 is
/// `fe881aa64b2f2dd8164081989b29e89ff9a51515965167a4ebe2ef43c4cc9a37`.
fn workflow_0_3_0_now() -> String {
    assert_eq!(WORKFLOW_0_3_0.matches(CANCEL_0_3_0).count(), 1);
    WORKFLOW_0_3_0.replace(CANCEL_0_3_0, CANCEL)
}

/// A repository with [`WORKFLOW_0_3_0_ROOT`] and its projects, `[ci.github]` given `extra` lines.
fn workflow_0_3_0_repo(extra: &str) -> Repo {
    let repo = Repo::new();
    repo.write(
        "gate.toml",
        &WORKFLOW_0_3_0_ROOT.replace("{VERSION}", VERSION).replace(
            "aggregate = \"gate-passed\"\n",
            &format!("aggregate = \"gate-passed\"\n{extra}"),
        ),
    )
    .write("apps/api/gate.toml", "[project]\nname = \"api\"\n")
    .write("apps/api/main.ts", "export const api = 1;\n")
    .write("apps/site/gate.toml", "[project]\nname = \"site\"\n")
    .write("apps/site/index.ts", "export const site = 1;\n");
    repo.commit("a configuration of 0.3.0");
    repo
}

#[test]
fn a_configuration_without_the_new_keys_generates_the_0_3_0_workflow_but_its_cancel_line() {
    let repo = workflow_0_3_0_repo("");
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let workflow = repo.read(".github/workflows/gate.yml");
    // Only the `cancel-in-progress` line moved since 0.3.0: no cache steps, the aggregate job named
    // by its id.
    assert!(
        workflow == workflow_0_3_0_now(),
        "the workflow differs from the one 0.3.0 wrote, beyond cancel-in-progress:\n{workflow}"
    );
}

/// The listing step of the `changes` job, and its `projects` output, as [`WORKFLOW_0_3_0`] has them.
const LISTING_OUTPUT: &str =
    "    outputs:\n      projects: ${{ steps.changes.outputs.projects }}\n";
const LISTING_STEP: &str = r#"      - id: changes
        name: List the changed projects
        run: bin/gate check --list-changed-projects --format github-output --push "$GATE_RANGE" --target-ref "$GATE_TARGET_REF" >> "$GITHUB_OUTPUT"
        env:
          GATE_BRANCH: ${{ github.head_ref || github.ref_name }}
          GATE_GITHUB_TOKEN: ${{ secrets.GATE_GITHUB_TOKEN || github.token }}
          GATE_RANGE: ${{ github.event.pull_request.base.sha || github.event.before || '0000000000000000000000000000000000000000' }}..${{ github.sha }}
          GATE_TARGET_REF: ${{ github.base_ref && format('refs/heads/{0}', github.base_ref) || github.ref }}
"#;

/// `text` with `from`, which it holds exactly once, replaced by `to`.
fn replace_once(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from}\nin\n{text}");
    text.replacen(from, to, 1)
}

#[test]
fn with_no_job_listing_projects_the_changes_job_only_checks_the_generated_files() {
    // The 0.3.0 configuration with `projects` taken out of its two jobs: nothing reads the
    // `projects` output any more.
    let root = replace_once(
        &replace_once(WORKFLOW_0_3_0_ROOT, "projects = [\"api\", \"site\"]\n", ""),
        "projects = [\"api\"]\n",
        "",
    );
    // What this core wrote for it before: the jobs without `needs` and `if`, the changes job as
    // in 0.3.0. Now the listing step and the output are gone, and nothing else moves.
    let before = replace_once(
        &replace_once(
            &workflow_0_3_0_now(),
            "    needs:\n      - changes\n    if: ${{ !cancelled() && (needs.changes.result != 'success' || contains(fromJSON(needs.changes.outputs.projects), 'api')) }}\n",
            "",
        ),
        "    needs:\n      - changes\n    if: ${{ !cancelled() && (needs.changes.result != 'success' || contains(fromJSON(needs.changes.outputs.projects), 'api') || contains(fromJSON(needs.changes.outputs.projects), 'site')) }}\n",
        "",
    );
    let expected = replace_once(&replace_once(&before, LISTING_OUTPUT, ""), LISTING_STEP, "");

    for cache in [false, true] {
        let repo = Repo::new();
        let mut text = root.replace("{VERSION}", VERSION);
        if cache {
            text = replace_once(
                &text,
                "aggregate = \"gate-passed\"\n",
                "aggregate = \"gate-passed\"\ncache = true\n",
            );
        }
        repo.write("gate.toml", &text)
            .write("apps/api/gate.toml", "[project]\nname = \"api\"\n")
            .write("apps/api/main.ts", "export const api = 1;\n")
            .write("apps/site/gate.toml", "[project]\nname = \"site\"\n")
            .write("apps/site/index.ts", "export const site = 1;\n");
        repo.commit("no job lists projects");
        let output = repo.gate(&["sync"]);
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        let workflow = repo.read(".github/workflows/gate.yml");
        assert!(!workflow.contains("list-changed-projects"), "{workflow}");
        assert!(!workflow.contains("outputs:"), "{workflow}");
        if cache {
            // The check of the generated files is the job's last bin/gate step, which the save
            // reads, so it carries the id.
            let changes = job(&workflow, "changes");
            assert!(
                changes.contains(
                    "      - id: changes\n        name: Check the generated files\n        run: bin/gate sync --check\n"
                ),
                "{changes}"
            );
            let stripped = uncached(&workflow, &["changes", "check", "publish", "unit"]).replace(
                "      - id: changes\n        name: Check the generated files\n",
                "      - name: Check the generated files\n",
            );
            assert!(
                stripped == expected,
                "beyond the cache, the workflow differs:\n{stripped}"
            );
        } else {
            assert!(
                workflow == expected,
                "the workflow differs beyond the listing step and its output:\n{workflow}"
            );
        }
    }
}

/// The cache of a job with `[ci.github] cache = true`: what it restores, under which keys.
const CACHE_PATH: &str = r#""${{ runner.temp }}/gate-cache/blobs\n${{ runner.temp }}/gate-cache/modules\n${{ runner.temp }}/gate-cache/results\n${{ runner.temp }}/gate-cache/declarations\n${{ runner.temp }}/gate-cache/git""#;
const CACHE_RESTORE: &str =
    "actions/cache/restore@55cc8345863c7cc4c66a329aec7e433d2d1c52a9 # v6.1.0";
const CACHE_SAVE: &str = "actions/cache/save@55cc8345863c7cc4c66a329aec7e433d2d1c52a9 # v6.1.0";
const CACHE_ENV: &str = "          GATE_CACHE_DIR: ${{ runner.temp }}/gate-cache\n";

/// The restore step of the job `id`. Its restore keys, in order: the job under the same
/// `gate.lock`, the job under any lock (a moved pin starts warm), any job. No key but the first
/// carries the lock's hash.
fn cache_restore_step(id: &str) -> String {
    format!(
        "      - id: gate-cache\n        name: Restore the Gate cache\n        uses: {CACHE_RESTORE}\n        with:\n          path: {CACHE_PATH}\n          key: {CACHE_KEY}{id}/{CACHE_LOCK}${{{{ github.sha }}}}\n          restore-keys: \"{CACHE_KEY}{id}/{CACHE_LOCK}\\n{CACHE_KEY}{id}/\\n{CACHE_KEY}\"\n"
    )
}

/// The start of every key: the runner's OS and architecture.
const CACHE_KEY: &str = "gate/${{ runner.os }}/${{ runner.arch }}/";

/// The part of a key after the job: the hash of `gate.lock`.
const CACHE_LOCK: &str = "${{ hashFiles('gate.lock') }}/";

/// The prune and save steps of the job `id`, both under the condition of the save, which reads
/// the job's last `bin/gate` step. The prune removes what the current `gate.lock` no longer pins and
/// what has gone unused for 30 days, right before the save; when it fails, it names the CI fix.
fn cache_save_step(id: &str) -> String {
    let last = last_step(id);
    let condition = format!(
        "${{{{ !cancelled() && steps.{last}.outcome != 'skipped' && steps.gate-cache.outputs.cache-hit != 'true' }}}}"
    );
    let prune = format!(
        "bin/gate cache prune --yes --older-than 30 || {{ echo \"::error title=Gate cache::the prune of the Gate cache failed (see above). To start this job from an empty cache, delete its entries on this branch and on the default branch, with gh cache list --key {CACHE_KEY}{id}/ --ref <ref> and gh cache delete <id>\"; exit 1; }}"
    );
    format!(
        "      - name: Prune the Gate cache\n        if: {condition}\n        run: {prune}\n        env:\n          GATE_BRANCH: ${{{{ github.head_ref || github.ref_name }}}}\n{CACHE_ENV}          GATE_GITHUB_TOKEN: ${{{{ secrets.GATE_GITHUB_TOKEN || github.token }}}}\n      - name: Save the Gate cache\n        if: {condition}\n        uses: {CACHE_SAVE}\n        with:\n          path: {CACHE_PATH}\n          key: ${{{{ steps.gate-cache.outputs.cache-primary-key }}}}\n"
    )
}

/// The id of the last `bin/gate` step of the job `id`: `changes` in the generated job.
fn last_step(id: &str) -> &'static str {
    if id == "changes" {
        "changes"
    } else {
        "gate-run"
    }
}

/// `workflow` without what `cache = true` adds to the jobs `ids`.
fn uncached(workflow: &str, ids: &[&str]) -> String {
    let mut stripped = workflow.to_owned();
    for id in ids {
        stripped = stripped
            .replace(&cache_restore_step(id), "")
            .replace(&cache_save_step(id), "");
    }
    stripped.replace(CACHE_ENV, "").replace(
        "      - id: gate-run\n        name: gate ",
        "      - name: gate ",
    )
}

#[test]
fn a_cached_workflow_restores_and_saves_the_gate_cache_in_every_job_that_runs_bin_gate() {
    let repo = workflow_0_3_0_repo("cache = true\n");
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let workflow = repo.read(".github/workflows/gate.yml");

    // Each job that runs bin/gate restores right after its checkout, before setup, and saves last,
    // only when its last bin/gate step ran.
    for id in ["changes", "check", "publish", "unit"] {
        let text = job(&workflow, id);
        let restore = cache_restore_step(id);
        let at = text
            .find(&restore)
            .unwrap_or_else(|| panic!("{id}: {text}"));
        assert!(
            text[..at].ends_with("          persist-credentials: false\n"),
            "{id}: the restore step follows the checkout: {text}"
        );
        assert!(
            text.ends_with(&cache_save_step(id)),
            "{id}: the save step is last: {text}"
        );
        assert_eq!(
            text.matches("uses: actions/cache/").count(),
            2,
            "{id}: {text}"
        );
        // A move of a pin changes the key and the first restore key only: the job's own entries
        // under any lock still match the second.
        assert_eq!(
            text.matches("hashFiles('gate.lock')").count(),
            2,
            "{id}: {text}"
        );
        assert!(
            text.contains(&format!("\\n{CACHE_KEY}{id}/\\n{CACHE_KEY}\"\n")),
            "{id}: the job's entries under any lock, then any job's: {text}"
        );
    }
    // The aggregate job runs no bin/gate and touches no cache.
    assert!(
        !job(&workflow, "gate-passed").contains("cache"),
        "{workflow}"
    );

    // The cached parts are exactly the five; the core and the tools are downloaded and verified in
    // every job.
    assert_eq!(
        workflow.matches(&format!("path: {CACHE_PATH}\n")).count(),
        8
    );
    for never in ["gate-cache/core", "gate-cache/tools", "gate-cache/tmp"] {
        assert!(!workflow.contains(never), "{never}: {workflow}");
    }

    // Every bin/gate step, and no other, gets GATE_CACHE_DIR, between the branch and the token:
    // the five gate commands and the four jobs' prunes.
    let runs = workflow.matches("        run: bin/gate ").count();
    assert_eq!(runs, 9, "{workflow}");
    assert_eq!(
        workflow
            .matches("        run: bin/gate cache prune --yes --older-than 30 || ")
            .count(),
        4,
        "{workflow}"
    );
    assert_eq!(
        workflow
            .matches(&format!(
                "          GATE_BRANCH: ${{{{ github.head_ref || github.ref_name }}}}\n{CACHE_ENV}          GATE_GITHUB_TOKEN: "
            ))
            .count(),
        runs,
        "{workflow}"
    );
    assert_eq!(workflow.matches(CACHE_ENV).count(), runs, "{workflow}");

    // The last bin/gate step of each job of [ci.github.jobs] has the id the save step reads.
    assert_eq!(
        workflow
            .matches("      - id: gate-run\n        name: gate ")
            .count(),
        3,
        "{workflow}"
    );

    // Without its cache steps, ids and variable, the workflow is the one without `cache`, byte for
    // byte.
    assert!(
        uncached(&workflow, &["changes", "check", "publish", "unit"]) == workflow_0_3_0_now(),
        "{workflow}"
    );

    // An edited key is drift.
    repo.commit("synced");
    let output = repo.gate(&["sync", "--check"]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    repo.write(
        ".github/workflows/gate.yml",
        &workflow.replacen(
            "/${{ github.sha }}\n          restore-keys:",
            "/\n          restore-keys:",
            1,
        ),
    );
    let output = repo.gate(&["sync", "--check"]);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    assert!(
        stdout(&output).contains("[gate/sync#ci] .github/workflows/gate.yml"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn no_restore_key_of_a_cached_job_matches_the_entries_of_a_job_whose_id_it_starts() {
    let repo = Repo::new();
    repo.write(
        "gate.toml",
        &format!(
            r#"[gate]
version = "{VERSION}"

[ci.github]
workflow = ".github/workflows/gate.yml"
checkout = "actions/checkout@{ACTION} # v4.2.2"
aggregate = "gate-passed"
cache = true

[ci.github.jobs.lint]
name = "Lint"
timeout-minutes = 10
run = ["check"]

[ci.github.jobs.lint-x]
name = "Lint more"
timeout-minutes = 10
run = ["check"]
"#
        ),
    );
    repo.commit("configure");
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let workflow = repo.read(".github/workflows/gate.yml");
    let (lint, other) = (job(&workflow, "lint"), job(&workflow, "lint-x"));
    assert!(lint.contains(&cache_restore_step("lint")), "{lint}");
    assert!(other.contains(&cache_restore_step("lint-x")), "{other}");

    // The key every entry of lint-x is saved under, as the restore step of lint-x names it.
    let saved = format!("{CACHE_KEY}lint-x/{CACHE_LOCK}${{{{ github.sha }}}}");
    // Every restore key of lint that names a job ends that job's id with `/`, so none is a prefix
    // of a key of lint-x; only the last, which names no job, matches any job's entries.
    let restore_keys = [
        format!("{CACHE_KEY}lint/{CACHE_LOCK}"),
        format!("{CACHE_KEY}lint/"),
    ];
    for key in &restore_keys {
        assert!(!saved.starts_with(key.as_str()), "{key} matches {saved}");
        assert!(
            format!("{CACHE_KEY}lint/{CACHE_LOCK}${{{{ github.sha }}}}").starts_with(key.as_str()),
            "{key} matches the entries of lint"
        );
    }
}

#[test]
fn a_cached_job_with_needs_and_when_keeps_its_needs_and_condition() {
    let configuration = |extra: &str| {
        format!(
            r#"[gate]
version = "{VERSION}"

[ci.github]
workflow = ".github/workflows/gate.yml"
checkout = "actions/checkout@{ACTION} # v4.2.2"
aggregate = "gate-passed"
{extra}
[ci.github.jobs.build]
name = "Build"
timeout-minutes = 10
run = ["check"]

[ci.github.jobs.unit]
name = "Unit tests"
projects = ["api"]
timeout-minutes = 10
run = ["run unit --push"]

[ci.github.jobs.reports]
name = "Reports"
needs = ["build", "unit"]
when = "completed"
timeout-minutes = 10
run = ["run reports", "check --push"]

[ci.github.jobs.deploy]
name = "Deploy"
projects = ["api"]
needs = ["build"]
when = "succeeded"
timeout-minutes = 10
run = ["run deploy"]

[steps]
unit = {{ run = "true" }}
reports = {{ run = "true" }}
deploy = {{ run = "true" }}
"#
        )
    };
    let workflows: Vec<String> = ["", "cache = true\n"]
        .iter()
        .map(|extra| {
            let repo = Repo::new();
            repo.write("gate.toml", &configuration(extra))
                .write("apps/api/gate.toml", "[project]\nname = \"api\"\n")
                .write("apps/api/main.ts", "export const api = 1;\n");
            repo.commit("configure");
            let output = repo.gate(&["sync"]);
            assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
            repo.read(".github/workflows/gate.yml")
        })
        .collect();
    let (plain, cached) = (&workflows[0], &workflows[1]);

    // The jobs keep the needs and the condition of 0.3.1, and each restores and saves its own cache.
    let reports = job(cached, "reports");
    assert!(
        reports.contains("    needs:\n      - build\n      - unit\n    if: ${{ !cancelled() }}\n"),
        "{reports}"
    );
    let deploy = job(cached, "deploy");
    assert!(
        deploy.contains(
            "    needs:\n      - changes\n      - build\n    if: ${{ !cancelled() && (needs.changes.result != 'success' || contains(fromJSON(needs.changes.outputs.projects), 'api')) && needs.build.result == 'success' }}\n"
        ),
        "{deploy}"
    );
    for (id, text) in [("reports", &reports), ("deploy", &deploy)] {
        assert!(text.contains(&cache_restore_step(id)), "{id}: {text}");
        assert!(text.ends_with(&cache_save_step(id)), "{id}: {text}");
    }
    // Of the two gate commands of reports, only the last carries the id the save step reads.
    assert!(
        reports.contains("      - name: gate run reports\n")
            && reports.contains("      - id: gate-run\n        name: gate check --push\n"),
        "{reports}"
    );
    // The aggregate job still needs every job and touches no cache.
    assert!(
        job(cached, "gate-passed").contains(
            "    needs:\n      - changes\n      - build\n      - deploy\n      - reports\n      - unit\n"
        ) && !job(cached, "gate-passed").contains("cache"),
        "{cached}"
    );
    // Apart from the cache, the workflow is the uncached one byte for byte.
    assert!(
        uncached(cached, &["changes", "build", "unit", "reports", "deploy"]) == *plain,
        "{cached}"
    );
}

#[test]
fn aggregate_name_names_the_aggregate_job_and_changes_nothing_else() {
    let repo = workflow_0_3_0_repo("aggregate-name = \"Gate passed\"\n");
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let workflow = repo.read(".github/workflows/gate.yml");
    let named = "  gate-passed:\n    name: Gate passed\n";
    assert!(workflow.contains(named), "{workflow}");
    assert!(
        workflow.replace(named, "  gate-passed:\n    name: gate-passed\n") == workflow_0_3_0_now(),
        "{workflow}"
    );
}

#[test]
fn an_aggregate_name_without_an_aggregate_or_empty_is_a_configuration_error() {
    for (configuration, message) in [
        (
            WORKFLOW_0_3_0_ROOT.replace(
                "aggregate = \"gate-passed\"\n",
                "aggregate-name = \"Gate passed\"\n",
            ),
            "[ci.github] aggregate-name is set without aggregate; set aggregate to the job's id, or remove aggregate-name",
        ),
        (
            WORKFLOW_0_3_0_ROOT.replace(
                "aggregate = \"gate-passed\"\n",
                "aggregate = \"gate-passed\"\naggregate-name = \" \"\n",
            ),
            "[ci.github] aggregate-name is empty; name the aggregate job or remove the key",
        ),
        (
            WORKFLOW_0_3_0_ROOT.replace(
                "aggregate = \"gate-passed\"\n",
                "aggregate = \"gate-passed\"\naggregate-name = \"Changes\"\n",
            ),
            "[ci.github] aggregate-name = \"Changes\" is the name of the generated changes job; GitHub would show two checks of that name, so choose another aggregate-name",
        ),
        (
            WORKFLOW_0_3_0_ROOT.replace(
                "aggregate = \"gate-passed\"\n",
                "aggregate = \"gate-passed\"\naggregate-name = \"Unit tests\"\n",
            ),
            "[ci.github] aggregate-name = \"Unit tests\" is the name of jobs.unit; GitHub would show two checks of that name, so choose another aggregate-name or rename the job",
        ),
    ] {
        let repo = Repo::new();
        repo.write("gate.toml", &configuration.replace("{VERSION}", VERSION))
            .write("apps/api/gate.toml", "[project]\nname = \"api\"\n")
            .write("apps/site/gate.toml", "[project]\nname = \"site\"\n");
        repo.commit("configure");
        for command in [&["sync"][..], &["sync", "--check"], &["check"]] {
            let output = repo.gate(command);
            assert_eq!(output.status.code(), Some(2), "{message} {command:?}");
            assert!(
                stderr(&output).contains("configuration error")
                    && stderr(&output).contains(message),
                "{command:?}: {}",
                stderr(&output)
            );
        }
    }
}

/// The pins of [`WORKFLOW_0_3_0_ROOT`] a Dependabot update moves in its generated workflow, with
/// `cache = true`: the checkout, a pin gate.toml names, in every job; the cache restore, a pin it
/// only defaults, in every job; the setup step's action, named inside an inline table.
const CHECKOUT_FROM: &str = "actions/checkout@0123456789abcdef0123456789abcdef01234567 # v4.2.2";
const CHECKOUT_TO: &str = "actions/checkout@89abcdef0123456789abcdef0123456789abcdef # v4.3.0";
const RESTORE_TO: &str = "actions/cache/restore@fedcba9876543210fedcba9876543210fedcba98 # v6.2.0";
const SAVE_TO: &str = "actions/cache/save@fedcba9876543210fedcba9876543210fedcba98 # v6.2.0";
const NODE_FROM: &str = "actions/setup-node@0123456789abcdef0123456789abcdef01234567 # v4.4.0";
const NODE_TO: &str = "actions/setup-node@00112233445566778899aabbccddeeff00112233 # v4.5.0";
const WORKFLOW_PATH: &str = ".github/workflows/gate.yml";

/// A cached [`WORKFLOW_0_3_0_ROOT`] repository with its workflow committed, then the workflow with
/// `edit` applied committed over it, as a pull request would bring it. Answers the repository,
/// its `gate.toml` and the edited workflow.
fn pin_update(edit: impl Fn(&str) -> String) -> (Repo, String, String) {
    let repo = workflow_0_3_0_repo("cache = true\n");
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    repo.commit("the workflow");
    let edited = edit(&repo.read(WORKFLOW_PATH));
    repo.write(WORKFLOW_PATH, &edited);
    repo.commit("a pin update");
    let gate_toml = repo.read("gate.toml");
    (repo, gate_toml, edited)
}

/// The three moves of a Dependabot update, every occurrence of each.
fn dependabot(workflow: &str) -> String {
    for (pin, count) in [(CHECKOUT_FROM, 4), (CACHE_RESTORE, 4), (NODE_FROM, 3)] {
        assert_eq!(workflow.matches(pin).count(), count, "{pin}");
    }
    workflow
        .replace(CHECKOUT_FROM, CHECKOUT_TO)
        .replace(CACHE_RESTORE, RESTORE_TO)
        .replace(NODE_FROM, NODE_TO)
}

#[test]
fn a_pin_update_of_the_generated_workflow_is_named_and_taken_into_gate_toml() {
    let (repo, gate_toml, updated) = pin_update(dependabot);

    let output = repo.gate(&["sync", "--check"]);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    assert!(
        stdout(&output).contains(&format!(
            "error[gate/sync#ci] {WORKFLOW_PATH}: {WORKFLOW_PATH} differs from what gate sync writes only in pins of actions gate.toml names ({CACHE_RESTORE} -> {RESTORE_TO}; {CHECKOUT_FROM} -> {CHECKOUT_TO}; {NODE_FROM} -> {NODE_TO}); take them into gate.toml with gate sync --take-pins, or run gate sync to keep gate.toml's"
        )),
        "{}",
        stdout(&output)
    );

    let output = repo.gate(&["sync", "--take-pins"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    for (from, to) in [
        (CACHE_RESTORE, RESTORE_TO),
        (CHECKOUT_FROM, CHECKOUT_TO),
        (NODE_FROM, NODE_TO),
    ] {
        assert!(
            stdout(&output).contains(&format!("took {from} -> {to} into gate.toml\n")),
            "{}",
            stdout(&output)
        );
    }
    // Only the pin values change, and the defaulted restore pin gets a line after the checkout;
    // every other byte of gate.toml stays.
    let expected = gate_toml
        .replace(
            &format!("checkout = \"{CHECKOUT_FROM}\"\n"),
            &format!("checkout = \"{CHECKOUT_TO}\"\ncache-restore = \"{RESTORE_TO}\"\n"),
        )
        .replace(
            &format!("uses = \"{NODE_FROM}\""),
            &format!("uses = \"{NODE_TO}\""),
        );
    assert_eq!(repo.read("gate.toml"), expected);
    assert!(
        repo.read(WORKFLOW_PATH) == updated,
        "the workflow is the pull request's, byte for byte"
    );

    let output = repo.gate(&["sync", "--check"]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    let output = repo.gate(&["check"]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));

    // Taking again finds nothing to take and changes nothing.
    let output = repo.gate(&["sync", "--take-pins"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(!stdout(&output).contains("took "), "{}", stdout(&output));
    assert_eq!(repo.read("gate.toml"), expected);
}

#[test]
fn a_plain_sync_puts_gate_toml_pins_back_and_names_each_one() {
    let (repo, gate_toml, _) = pin_update(dependabot);
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    for (from, to) in [
        (CACHE_RESTORE, RESTORE_TO),
        (CHECKOUT_FROM, CHECKOUT_TO),
        (NODE_FROM, NODE_TO),
    ] {
        assert!(
            stderr(&output).contains(&format!(
                "gate: {WORKFLOW_PATH}: wrote {from} where it held {to}, since gate.toml names the first; to take the second, restore {WORKFLOW_PATH} and run gate sync --take-pins\n"
            )),
            "{}",
            stderr(&output)
        );
    }
    assert_eq!(repo.read("gate.toml"), gate_toml);
    let output = repo.gate(&["sync", "--check"]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
}

/// `gate sync --take-pins` in `repo` fails with exit 2 and a one-line message holding `wanted`,
/// and leaves `gate.toml` and the workflow as they were.
fn refused(repo: &Repo, wanted: &str) {
    let gate_toml = repo.read("gate.toml");
    let workflow = std::fs::read_to_string(repo.path().join(WORKFLOW_PATH)).ok();
    let output = repo.gate(&["sync", "--take-pins"]);
    assert_eq!(output.status.code(), Some(2), "{}", stdout(&output));
    let text = stderr(&output);
    assert!(text.contains(wanted), "{text}");
    assert_eq!(text.lines().count(), 1, "one line: {text}");
    assert_eq!(repo.read("gate.toml"), gate_toml);
    assert_eq!(
        std::fs::read_to_string(repo.path().join(WORKFLOW_PATH)).ok(),
        workflow
    );
}

#[test]
fn any_other_difference_is_refused_and_takes_nothing() {
    // Another line edited along with the pins.
    let (repo, _, _) = pin_update(|workflow| {
        dependabot(workflow).replace("        run: npm ci\n", "        run: npm install\n")
    });
    let output = repo.gate(&["sync", "--check"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stdout(&output).contains(&format!(
            "{WORKFLOW_PATH} differs from what gate sync writes (edited by hand, or gate.toml changed); run gate sync"
        )),
        "{}",
        stdout(&output)
    );
    refused(
        &repo,
        "differs from what gate sync writes in more than pins of actions gate.toml names (line ",
    );

    // The checkout moved in one job and not in the others: one key writes them all.
    let (repo, _, _) = pin_update(|workflow| workflow.replacen(CHECKOUT_FROM, CHECKOUT_TO, 1));
    let output = repo.gate(&["sync", "--check"]);
    assert!(
        stdout(&output).contains("(edited by hand, or gate.toml changed)"),
        "{}",
        stdout(&output)
    );
    refused(&repo, &format!("{CHECKOUT_FROM} moved at line "));

    // An action replaced by another.
    let (repo, _, _) = pin_update(|workflow| {
        workflow.replace(
            CHECKOUT_FROM,
            "someone/checkout@89abcdef0123456789abcdef0123456789abcdef # v4.3.0",
        )
    });
    refused(&repo, "differs in more than the pin of actions/checkout");

    // A pin moved to a tag: check_pinned refuses it as in gate.toml.
    let (repo, _, _) =
        pin_update(|workflow| workflow.replace(CHECKOUT_FROM, "actions/checkout@v4.3.0"));
    refused(&repo, "is not pinned by commit");

    // --check writes nothing; --take-pins writes gate.toml.
    let (repo, _, _) = pin_update(dependabot);
    let output = repo.gate(&["sync", "--check", "--take-pins"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        stderr(&output),
        "gate: configuration error: --take-pins writes gate.toml and --check writes nothing; drop one of the two\n"
    );

    // No workflow to take pins from.
    refused(&monorepo(), "gate.toml has no [ci.github]");
}

#[test]
fn defaulted_pins_with_no_place_in_gate_toml_are_refused_with_every_line_to_add() {
    let repo = Repo::new();
    repo.write(
        "gate.toml",
        &format!(
            "[gate]\nversion = \"{VERSION}\"\n\n[ci]\ngithub = {{ workflow = \"{WORKFLOW_PATH}\", checkout = \"{CHECKOUT_FROM}\", cache = true, jobs = {{ check = {{ name = \"Check\", timeout-minutes = 5, run = [\"check\"] }} }} }}\n"
        ),
    );
    repo.commit("an inline [ci.github]");
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    repo.commit("the workflow");
    // Dependabot moves both cache actions, which share a repository and a commit.
    let workflow = repo
        .read(WORKFLOW_PATH)
        .replace(CACHE_RESTORE, RESTORE_TO)
        .replace(CACHE_SAVE, SAVE_TO);
    repo.write(WORKFLOW_PATH, &workflow);
    repo.commit("a pin update");
    refused(
        &repo,
        &format!(
            "gate: configuration error: --take-pins: gate.toml has no unambiguous place for cache-restore and cache-save; add cache-restore = \"{RESTORE_TO}\" and cache-save = \"{SAVE_TO}\" to [ci.github] by hand, then run gate sync --take-pins"
        ),
    );
}

#[test]
fn a_pin_moved_two_ways_or_a_missing_workflow_is_refused() {
    let other = "actions/checkout@00112233445566778899aabbccddeeff00112233 # v4.3.1";
    let (repo, _, _) = pin_update(|workflow| {
        workflow
            .replacen(CHECKOUT_FROM, CHECKOUT_TO, 1)
            .replace(CHECKOUT_FROM, other)
    });
    refused(
        &repo,
        &format!("{CHECKOUT_FROM} moved to {CHECKOUT_TO} at line "),
    );

    refused(
        &workflow_0_3_0_repo(""),
        &format!(
            "gate: configuration error: --take-pins: {WORKFLOW_PATH} is missing, so it holds no pin to take; run gate sync without --take-pins"
        ),
    );
}

#[test]
fn a_taken_pin_that_does_not_generate_the_committed_workflow_puts_gate_toml_back() {
    // YAML reads `#` with no space before it as part of the ref: gate.toml can take the pin, but
    // gate sync then writes `@<commit> # v4.3.0`, not the line the pull request holds.
    let squeezed = CHECKOUT_TO.replace(" # ", "#");
    let (repo, _, _) = pin_update(|workflow| workflow.replace(CHECKOUT_FROM, &squeezed));
    refused(
        &repo,
        "gate: configuration error: --take-pins: gate.toml with the taken pins writes line ",
    );
    let output = repo.gate(&["sync", "--take-pins"]);
    assert!(
        stderr(&output).contains(&format!(
            "uses: {CHECKOUT_TO}\" where it holds \""
        )) && stderr(&output).contains(&format!(
            "uses: {squeezed}\", so gate.toml was put back as it was; write that line as gate sync writes it, or set the pins in gate.toml by hand, then run gate sync\n"
        )),
        "{}",
        stderr(&output)
    );
}

#[test]
fn without_the_cache_a_step_holding_the_cache_default_takes_only_its_own_pin() {
    let upload = "actions/upload-artifact@0123456789abcdef0123456789abcdef01234567 # v4.6.2";
    let repo = workflow_0_3_0_repo("");
    let gate_toml = repo.read("gate.toml").replace(upload, CACHE_SAVE);
    repo.write("gate.toml", &gate_toml);
    repo.commit("an after step on the cache's save pin");
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    repo.commit("the workflow");
    let workflow = repo.read(WORKFLOW_PATH);
    assert_eq!(workflow.matches(CACHE_SAVE).count(), 1);
    repo.write(WORKFLOW_PATH, &workflow.replace(CACHE_SAVE, SAVE_TO));
    repo.commit("a pin update");

    let output = repo.gate(&["sync", "--take-pins"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        repo.read("gate.toml"),
        gate_toml.replace(CACHE_SAVE, SAVE_TO)
    );
    let output = repo.gate(&["sync", "--check"]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
}

#[test]
fn the_cache_pins_need_the_cache_and_their_defaults_change_nothing() {
    let repo = workflow_0_3_0_repo(&format!("cache-save = \"{CACHE_SAVE}\"\n"));
    let output = repo.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains(
            "[ci.github] cache-save is set without cache = true; set cache = true, or remove cache-save"
        ),
        "{}",
        stderr(&output)
    );

    let defaults = workflow_0_3_0_repo(&format!(
        "cache = true\ncache-restore = \"{CACHE_RESTORE}\"\ncache-save = \"{CACHE_SAVE}\"\n"
    ));
    let plain = workflow_0_3_0_repo("cache = true\n");
    for repo in [&defaults, &plain] {
        let output = repo.gate(&["sync"]);
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    }
    assert_eq!(defaults.read(WORKFLOW_PATH), plain.read(WORKFLOW_PATH));

    let unpinned =
        workflow_0_3_0_repo("cache = true\ncache-restore = \"actions/cache/restore@v6\"\n");
    let output = unpinned.gate(&["sync"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains(
            "[ci.github] cache-restore: \"actions/cache/restore@v6\" is not pinned by commit"
        ),
        "{}",
        stderr(&output)
    );
}

/// `[staged] whole-files`, and a step that takes the staged paths and leaves `ran.txt` when it runs.
const WHOLE_FILES: &str = r#"
[staged]
whole-files = true

[steps]
format = { run = "touch ran.txt; echo formatted", files = "staged" }
all = { run = "touch ran.txt" }
"#;

const PARTLY_STAGED: &str = "the staged content differs from the working tree, so a tool that reads the file checks content the commit does not hold";
const INTENT_TO_ADD: &str =
    "the index names the file without its content (git add -N), so the commit leaves it out";

/// A path's `gate/whole-files` finding, as the text report prints it.
fn not_whole(aspect: &str, path: &str, message: &str) -> String {
    format!(
        "error[gate/whole-files#{aspect}] {path}: {message}\n  help: stage the whole file with git add -- {path}, then commit with plain git commit\n"
    )
}

/// The `gate/whole-files` lines of `gate check --staged`, and that it exits 1 only when it has any.
fn refusals(repo: &Repo) -> Vec<String> {
    let output = repo.gate(&["check", "--staged"]);
    let found: Vec<String> = stdout(&output)
        .lines()
        .filter(|line| line.starts_with("error[gate/whole-files#"))
        .map(|line| {
            let (head, _) = line.split_once(": ").expect("a message");
            head.trim_start_matches("error[gate/whole-files#")
                .replace(']', "")
        })
        .collect();
    assert_eq!(
        output.status.code(),
        Some(i32::from(!found.is_empty())),
        "{}{}",
        stdout(&output),
        stderr(&output)
    );
    found
}

#[test]
fn a_partly_staged_file_is_refused_until_it_is_staged_whole() {
    let repo = with_root(WHOLE_FILES);
    repo.write("docs/guide.md", "# Guide, staged\n");
    repo.git(&["add", "docs/guide.md"]);
    assert_eq!(refusals(&repo), Vec::<String>::new());

    repo.write("docs/guide.md", "# Guide, edited again\n");
    let finding = not_whole("partly-staged", "docs/guide.md", PARTLY_STAGED);
    let output = repo.gate(&["check", "--staged"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(stdout(&output).starts_with(&finding), "{}", stdout(&output));
    assert!(
        stdout(&output).contains("gate check (staged): 0 rules, 1 error, 0 warnings; "),
        "{}",
        stdout(&output)
    );

    // With --staged, whatever the step takes; without it, when the step takes the staged paths.
    for (arguments, mode) in [
        (["run", "all", "--staged"].as_slice(), "all (staged)"),
        (["run", "format", "--staged"].as_slice(), "format (staged)"),
        (["run", "format"].as_slice(), "format (tree)"),
    ] {
        let output = repo.gate(arguments);
        assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
        assert_eq!(
            stdout(&output),
            format!("{finding}gate run {mode}: refused, no step ran\n")
        );
        assert!(!repo.path().join("ran.txt").exists(), "{arguments:?}");
    }

    // A run that takes no staged paths, a check of the tree, and the list of projects.
    for arguments in [
        ["run", "all"].as_slice(),
        ["check"].as_slice(),
        ["check", "--staged", "--list-changed-projects"].as_slice(),
    ] {
        let output = repo.gate(arguments);
        assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    }

    repo.git(&["add", "docs/guide.md"]);
    assert_eq!(refusals(&repo), Vec::<String>::new());
    let output = repo.gate(&["run", "format", "--staged"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
}

#[test]
fn an_intent_to_add_entry_is_refused() {
    let repo = with_root(WHOLE_FILES);
    repo.write("docs/new page.md", "# New\n");
    repo.git(&["add", "-N", "docs/new page.md"]);

    let finding = format!(
        "error[gate/whole-files#intent-to-add] docs/new page.md: {INTENT_TO_ADD}\n  help: stage the whole file with git add -- 'docs/new page.md', then commit with plain git commit\n"
    );
    let output = repo.gate(&["check", "--staged"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(stdout(&output).starts_with(&finding), "{}", stdout(&output));
    let output = repo.gate(&["run", "all", "--staged"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        format!("{finding}gate run all (staged): refused, no step ran\n")
    );

    std::fs::remove_file(repo.path().join("docs/new page.md")).expect("remove");
    assert_eq!(refusals(&repo), ["intent-to-add docs/new page.md"]);
    repo.write("docs/new page.md", "# New\n");
    repo.git(&["add", "docs/new page.md"]);
    assert_eq!(refusals(&repo), Vec::<String>::new());
}

#[test]
fn only_a_staged_path_that_differs_in_the_working_tree_is_partly_staged() {
    let repo = with_root(WHOLE_FILES);
    let none = Vec::<String>::new();
    let restore = || repo.git(&["reset", "-q", "--hard"]);

    // An unstaged edit of another file, and an untracked file, are not in the commit.
    repo.write("docs/guide.md", "# Staged\n");
    repo.git(&["add", "docs/guide.md"]);
    repo.write("tools/gen/run.sh", "echo unstaged\n")
        .write("untracked.txt", "untracked\n");
    assert_eq!(refusals(&repo), none);

    // Staged, then put back to what HEAD holds, or deleted, in the working tree.
    repo.write("docs/guide.md", "# Guide\n");
    assert_eq!(refusals(&repo), ["partly-staged docs/guide.md"]);
    std::fs::remove_file(repo.path().join("docs/guide.md")).expect("remove");
    assert_eq!(refusals(&repo), ["partly-staged docs/guide.md"]);
    restore();

    repo.git(&["mv", "docs/guide.md", "docs/moved.md"]);
    assert_eq!(refusals(&repo), none);
    repo.write("docs/moved.md", "# Guide\n\nEdited after the move.\n");
    assert_eq!(refusals(&repo), ["partly-staged docs/moved.md"]);
    restore();

    repo.git(&["rm", "-q", "docs/guide.md"]);
    assert_eq!(refusals(&repo), none);
    restore();
    repo.git(&["rm", "-q", "--cached", "docs/guide.md"]);
    assert_eq!(refusals(&repo), none);
    restore();

    // Line endings git converts are no difference; a mode is.
    repo.git(&["config", "core.autocrlf", "true"]);
    repo.write("docs/guide.md", "# Guide\r\nwindows\r\n");
    repo.git(&["add", "docs/guide.md"]);
    assert_eq!(refusals(&repo), none);
    std::fs::set_permissions(
        repo.path().join("docs/guide.md"),
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .expect("chmod");
    assert_eq!(refusals(&repo), ["partly-staged docs/guide.md"]);
}

#[test]
fn a_submodule_is_compared_by_its_commit() {
    let repo = with_root(WHOLE_FILES);
    let vendor = repo.path().join("vendor");
    std::fs::create_dir(&vendor).expect("directory");
    let commit = |text: &str| {
        std::fs::write(vendor.join("file.txt"), text).expect("write");
        git_in(&vendor, &["add", "-A"]);
        git_in(&vendor, &["commit", "-q", "-m", "vendor"]);
    };
    git_in(&vendor, &["init", "-q", "-b", "main"]);
    commit("one\n");
    repo.git(&["add", "vendor"]);
    assert_eq!(refusals(&repo), Vec::<String>::new());

    std::fs::write(vendor.join("file.txt"), "edited inside\n").expect("write");
    assert_eq!(refusals(&repo), Vec::<String>::new());

    commit("two\n");
    repo.git(&["config", "diff.ignoreSubmodules", "all"]);
    assert_eq!(refusals(&repo), ["partly-staged vendor"]);
    repo.git(&["add", "--", "vendor"]);
    assert_eq!(refusals(&repo), Vec::<String>::new());
}

/// A repository on `main` with the submodule `vendor`, whose branch `bump` moves the submodule; the
/// submodule's upstream, which must outlive the repository's use of it; and the commit `bump` names.
fn with_a_submodule_to_bump() -> (Repo, tempfile::TempDir, String) {
    let upstream = tempfile::tempdir().expect("upstream");
    git_in(upstream.path(), &["init", "-q", "-b", "main"]);
    std::fs::write(upstream.path().join("file.txt"), "one\n").expect("write");
    git_in(upstream.path(), &["add", "-A"]);
    git_in(upstream.path(), &["commit", "-q", "-m", "one"]);

    let repo = with_root(WHOLE_FILES);
    repo.git(&[
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "--quiet",
        "add",
        upstream.path().to_str().expect("utf-8"),
        "vendor",
    ]);
    repo.commit("vendor");
    repo.git(&["switch", "-q", "-c", "bump"]);
    repo.write("vendor/file.txt", "two\n")
        .write("docs/guide.md", "# Bumped\n");
    git_in(
        &repo.path().join("vendor"),
        &["commit", "-q", "-a", "-m", "two"],
    );
    repo.commit("bump");
    let bumped = git_in(repo.path(), &["rev-parse", "HEAD:vendor"]);
    repo.git(&["switch", "-q", "main"]);
    repo.git(&["submodule", "--quiet", "update", "--", "vendor"]);
    assert_ne!(git_in(repo.path(), &["rev-parse", "HEAD:vendor"]), bumped);
    (repo, upstream, bumped)
}

#[test]
fn a_whole_file_merge_that_moves_a_submodule_says_how_to_keep_the_merged_commit() {
    let (repo, _upstream, bumped) = with_a_submodule_to_bump();

    // The merge stages the other branch's commit and leaves the submodule's checkout as it was. With
    // this setting git submodule update does nothing unless it is told to check out.
    repo.git(&["config", "submodule.vendor.update", "none"]);
    pre_commit(&repo, "check --staged --hook");
    repo.git(&["merge", "-q", "--no-ff", "--no-commit", "bump"]);
    let (committed, text) = git_commit(&repo, repo.path(), &[]);
    assert!(!committed, "{text}");
    assert!(
        text.contains(
            "error[gate/whole-files#partly-staged] vendor: the submodule is not checked out at the staged commit, so a tool that reads it checks content the commit does not hold\n  help: to keep the staged commit, as after a merge, run git submodule update --checkout -- vendor; to commit the checked-out one instead, run git add -- vendor; then commit with plain git commit\n"
        ),
        "{text}"
    );
    assert!(text.contains("0 rules, 1 error, 0 warnings"), "{text}");

    repo.git(&["submodule", "update", "--checkout", "--", "vendor"]);
    let (committed, text) = git_commit(&repo, repo.path(), &[]);
    assert!(committed, "{text}");
    assert_eq!(git_in(repo.path(), &["rev-parse", "HEAD:vendor"]), bumped);
    assert_eq!(
        git_in(repo.path(), &["rev-parse", "HEAD^2"]),
        git_in(repo.path(), &["rev-parse", "bump"])
    );
}

#[test]
fn a_whole_file_whose_timestamp_alone_changed_passes_whatever_git_refreshes() {
    let repo = with_root(WHOLE_FILES);
    repo.git(&["config", "diff.autoRefreshIndex", "false"]);
    repo.write("docs/guide.md", "# Staged\n");
    repo.git(&["add", "docs/guide.md"]);
    std::fs::File::options()
        .write(true)
        .open(repo.path().join("docs/guide.md"))
        .expect("open")
        .set_modified(std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1))
        .expect("timestamp");
    // Without a refresh git lists the file.
    assert_eq!(
        git_in(repo.path(), &["diff", "--name-only"]),
        "docs/guide.md"
    );
    assert_eq!(refusals(&repo), Vec::<String>::new());
}

#[test]
fn the_whole_files_help_stages_the_named_file_alone() {
    for name in ["-A", ":x", "*.g", "a b"] {
        let repo = with_root(WHOLE_FILES);
        repo.write(name, "staged\n");
        repo.git(&["--literal-pathspecs", "add", "--", name]);
        repo.write(name, "edited again\n")
            .write("other.g", "untracked\n");

        let output = repo.gate(&["check", "--staged"]);
        let text = stdout(&output);
        let (_, help) = text
            .split_once("  help: stage the whole file with ")
            .expect("help");
        let (command, _) = help.split_once(", then commit").expect("command");
        let ran = isolated(
            Command::new("sh")
                .args(["-c", command])
                .current_dir(repo.path()),
        )
        .status()
        .expect("sh");
        assert!(ran.success(), "{command}");
        assert_eq!(refusals(&repo), Vec::<String>::new(), "{command}");
        assert_eq!(
            git_in(repo.path(), &["diff", "--cached", "--name-only"]),
            name
        );
    }
}

#[test]
fn whole_files_is_read_from_the_index_by_check_and_from_the_working_tree_by_run() {
    let steps = &WHOLE_FILES[WHOLE_FILES.find("[steps]").expect("steps")..];
    let on = format!("{ROOT}{WHOLE_FILES}");
    let off = format!("{ROOT}\n{steps}");

    // A staged gate.toml that is edited again is itself partly staged.
    for (staged, edited, check, run) in [(&on, &off, 1, 0), (&off, &on, 0, 1)] {
        let repo = monorepo();
        repo.write("gate.toml", staged);
        repo.git(&["add", "gate.toml"]);
        repo.write("gate.toml", edited);
        let output = repo.gate(&["check", "--staged"]);
        assert_eq!(output.status.code(), Some(check), "{}", stdout(&output));
        let output = repo.gate(&["run", "all", "--staged"]);
        assert_eq!(output.status.code(), Some(run), "{}", stdout(&output));
    }
}

#[test]
fn git_is_asked_about_whole_files_only_when_gate_toml_says_so() {
    let steps = &WHOLE_FILES[WHOLE_FILES.find("[steps]").expect("steps")..];
    let off = format!("\n{steps}");
    for (root, asked) in [(WHOLE_FILES, true), (off.as_str(), false)] {
        let repo = with_root(root);
        repo.write("docs/guide.md", "# Staged\n");
        repo.git(&["add", "docs/guide.md"]);
        for (name, arguments) in [
            ("check", ["check", "--staged"].as_slice()),
            ("run", ["run", "all", "--staged"].as_slice()),
        ] {
            let trace = repo.cache.path().join(name);
            let path = trace.to_str().expect("utf-8");
            let output = repo.gate_with(arguments, &[("GIT_TRACE", path)]);
            assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
            let calls = std::fs::read_to_string(&trace).expect("trace");
            assert!(calls.contains("--cached"), "{calls}");
            assert_eq!(calls.contains("--ita-"), asked, "{calls}");
        }

        // A run without --staged, as the hook of a commit starts it.
        let trace = repo.cache.path().join("hook");
        let path = trace.to_str().expect("utf-8");
        let output = repo.gate_with(
            &["run", "all"],
            &[("GIT_TRACE", path), ("GIT_INDEX_FILE", ".git/index")],
        );
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        let calls = std::fs::read_to_string(&trace).expect("trace");
        assert_eq!(calls.contains("--ita-"), asked, "{calls}");
    }
}

#[test]
fn a_baseline_entry_does_not_accept_a_file_that_is_not_staged_whole() {
    let repo = with_root(WHOLE_FILES);
    let rule = gate_host::config::RuleId::parse("gate/whole-files").expect("rule");
    let mut finding =
        gate_host::findings::Finding::new(&rule, gate_host::findings::Level::Error, PARTLY_STAGED);
    finding.aspect = "partly-staged".to_owned();
    finding.location = Some(gate_host::findings::Location::File {
        path: "docs/guide.md".to_owned(),
        span: None,
    });
    let entry = gate_host::BaselineEntry::of(&finding);
    repo.write(
        "gate/baseline.json",
        &serde_json::json!({ "findings": [entry] }).to_string(),
    );
    repo.commit("baseline");

    repo.write("docs/guide.md", "# Staged\n");
    repo.git(&["add", "docs/guide.md"]);
    repo.write("docs/guide.md", "# Edited again\n");
    assert_eq!(refusals(&repo), ["partly-staged docs/guide.md"]);
}

/// Writes a `pre-commit` hook that runs `gate <arguments>` with the binary under test.
fn pre_commit(repo: &Repo, arguments: &str) {
    git_hook(repo, "pre-commit", arguments);
}

/// Writes the git hook `name`, which runs `gate <arguments>` with the binary under test.
fn git_hook(repo: &Repo, name: &str, arguments: &str) {
    let path = format!(".git/hooks/{name}");
    repo.script(
        &path,
        &format!(
            "#!/bin/sh\nexec '{}' {arguments}\n",
            env!("CARGO_BIN_EXE_gate").replace('\'', "'\\''")
        ),
    );
}

/// `git commit <arguments>` in `directory`, its hook's output, and `y` for the hunks of `-p`.
fn git_commit(repo: &Repo, directory: &Path, arguments: &[&str]) -> (bool, String) {
    let answers = repo.cache.path().join("answers");
    std::fs::write(&answers, "y\ny\ny\n").expect("write");
    let output = isolated(
        Command::new("git")
            .arg("-C")
            .arg(directory)
            .args(["commit", "-m", "change"])
            .args(arguments)
            .env("GATE_CACHE_DIR", repo.cache.path())
            .stdin(std::fs::File::open(&answers).expect("open")),
    )
    .output()
    .expect("git");
    (
        output.status.success(),
        format!("{}{}", stdout(&output), stderr(&output)),
    )
}

#[test]
fn every_form_of_git_commit_that_brings_a_temporary_index_is_refused_in_the_hook() {
    for hook in ["check --staged --hook", "run all --staged", "run all"] {
        let repo = with_root(WHOLE_FILES);
        pre_commit(&repo, hook);
        for (arguments, index) in [
            (["-a"].as_slice(), ".git/index.lock"),
            (["-p"].as_slice(), ".git/index.lock"),
            (["-i", "docs/guide.md"].as_slice(), ".git/index.lock"),
            (["-o", "docs/guide.md"].as_slice(), ".git/next-index-"),
            (["docs/guide.md"].as_slice(), ".git/next-index-"),
        ] {
            repo.write("docs/guide.md", "# Guide, changed\n");
            let (committed, text) = git_commit(&repo, repo.path(), arguments);
            assert!(!committed, "{hook} {arguments:?}: {text}");
            let start = format!(
                "error[gate/whole-files#temporary-index]: the commit uses a temporary index, {index}"
            );
            assert!(text.contains(&start), "{hook} {arguments:?}: {text}");
            assert!(
                text.contains(
                    "\n  help: stage whole files with git add <file>, then commit with plain git commit\n"
                ),
                "{hook} {arguments:?}: {text}"
            );
            assert!(!repo.path().join("ran.txt").exists(), "{arguments:?}");
        }

        repo.git(&["add", "docs/guide.md"]);
        let (committed, text) = git_commit(&repo, repo.path(), &[]);
        assert!(committed, "{hook}: {text}");
        repo.write("docs/guide.md", "# Guide, amended\n");
        repo.git(&["add", "docs/guide.md"]);
        let (committed, text) = git_commit(&repo, repo.path(), &["--amend"]);
        assert!(committed, "{hook}: {text}");
    }
}

#[test]
fn a_linked_worktree_commits_from_its_own_index() {
    let repo = with_root(WHOLE_FILES);
    pre_commit(&repo, "check --staged --hook");
    let directory = tempfile::tempdir().expect("temporary directory");
    let linked = directory.path().join("linked");
    repo.git(&[
        "worktree",
        "add",
        "-q",
        "-b",
        "linked",
        linked.to_str().expect("utf-8"),
    ]);
    std::fs::write(linked.join("docs/guide.md"), "# Linked\n").expect("write");

    let (committed, text) = git_commit(&repo, &linked, &["-a"]);
    assert!(!committed, "{text}");
    assert!(
        text.contains("error[gate/whole-files#temporary-index]"),
        "{text}"
    );
    git_in(&linked, &["add", "docs/guide.md"]);
    let (committed, text) = git_commit(&repo, &linked, &[]);
    assert!(committed, "{text}");
}

#[test]
fn an_index_named_by_hand_is_refused_only_when_it_is_another_file() {
    let repo = with_root(WHOLE_FILES);
    let own = repo.path().join(".git/index");
    let other = repo.path().join(".git/other-index");
    std::fs::copy(&own, &other).expect("copy");

    for (index, code) in [
        (".git/index", 0),
        (own.to_str().expect("utf-8"), 0),
        (".git/other-index", 1),
        (other.to_str().expect("utf-8"), 1),
    ] {
        let output = repo.gate_with(&["check", "--staged"], &[("GIT_INDEX_FILE", index)]);
        assert_eq!(output.status.code(), Some(code), "{index}");
    }
}

#[test]
fn an_index_that_is_not_whole_files_passes_unless_gate_toml_refuses_it() {
    let steps = &WHOLE_FILES[WHOLE_FILES.find("[steps]").expect("steps")..];
    let mut reports = Vec::new();
    for root in [
        format!("\n{steps}"),
        format!("\n[staged]\n\n{steps}"),
        format!("\n[staged]\nwhole-files = false\n\n{steps}"),
    ] {
        let repo = with_root(&root);
        repo.write("docs/guide.md", "# Staged\n");
        repo.git(&["add", "docs/guide.md"]);
        repo.write("docs/guide.md", "# Edited again\n")
            .write("new.md", "# New\n");
        repo.git(&["add", "-N", "new.md"]);

        let output = repo.gate(&["check", "--staged"]);
        assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
        assert_eq!(stderr(&output), "");
        reports.push(stdout(&output));
        let output = repo.gate(&["run", "format", "--staged"]);
        assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
        assert!(repo.path().join("ran.txt").exists());

        for hook in ["check --staged --hook", "run all"] {
            pre_commit(&repo, hook);
            repo.write("docs/guide.md", &format!("# Before {hook}\n"));
            let (committed, text) = git_commit(&repo, repo.path(), &["-a"]);
            assert!(committed, "{hook}: {text}");
        }
    }
    assert_eq!(
        reports[0],
        "skipped gen: no change\n\
         skipped server: no change\n\
         skipped shared: no change\n\
         skipped web: no change\n\
         gate check (staged): 0 rules, 0 errors, 0 warnings; projects: ran none; skipped gen, server, shared, web\n"
    );
    assert_eq!(reports[0], reports[1]);
    assert_eq!(reports[0], reports[2]);
}

#[test]
fn a_step_that_stages_files_itself_does_not_run_on_a_partly_staged_file() {
    let repo = with_root(
        "\n[staged]\nwhole-files = true\n\n[steps]\nfix = { run = \"touch ran.txt; git add -A\" }\n",
    );
    repo.write("docs/guide.md", "# Staged\n");
    repo.git(&["add", "docs/guide.md"]);
    repo.write("docs/guide.md", "# Edited again\n");
    let index = || git_in(repo.path(), &["ls-files", "--stage"]);
    let before = index();

    let output = repo.gate(&["run", "fix", "--staged"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(!repo.path().join("ran.txt").exists());
    assert_eq!(index(), before);

    // Such a step finds the staged files on its own, so without --staged nothing refuses, and
    // what it stages hides the partly staged file from the check after it.
    let output = repo.gate(&["run", "fix"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_ne!(index(), before);
    assert_eq!(refusals(&repo), Vec::<String>::new());
}

/// `[staged] whole-files` in a repository whose root is a project, with the project `web` nested in
/// it, and `steps` after the key.
fn nested_in_a_root_project(steps: &str) -> Repo {
    let repo = Repo::new();
    repo.write(
        "gate.toml",
        &format!("[gate]\nversion = \"{VERSION}\"\n\n[staged]\nwhole-files = true\n\n{steps}"),
    )
    .write("apps/web/gate.toml", "[project]\nname = \"web\"\n")
    .write("apps/web/index.ts", "export {};\n");
    repo.commit("initial");
    repo
}

/// The nested project's file, staged and then edited again.
fn partly_stage_the_nested_file(repo: &Repo) {
    repo.write("apps/web/index.ts", "export const staged = 1;\n");
    repo.git(&["add", "apps/web/index.ts"]);
    repo.write("apps/web/index.ts", "export const edited = 2;\n");
}

#[test]
fn a_commit_hook_refuses_a_run_when_only_a_nested_project_is_partly_staged() {
    let repo = nested_in_a_root_project("[steps]\nfix = { run = \"touch ran.txt; git add -A\" }\n");
    pre_commit(&repo, "run fix");
    partly_stage_the_nested_file(&repo);
    let index = || git_in(repo.path(), &["ls-files", "--stage"]);
    let before = index();

    let (committed, text) = git_commit(&repo, repo.path(), &[]);
    assert!(!committed, "{text}");
    let refused = format!(
        "{}gate run fix (tree): refused, no step ran\n",
        not_whole("partly-staged", "apps/web/index.ts", PARTLY_STAGED)
    );
    assert!(text.contains(&refused), "{text}");
    assert!(!repo.path().join("ran.txt").exists());
    assert_eq!(index(), before);

    // Staged whole, the root's step runs although the commit touches the nested project alone. With
    // --staged it is left out.
    repo.git(&["add", "apps/web/index.ts"]);
    let output = repo.gate(&["run", "fix", "--staged"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("gate run fix (staged): 0 steps, 0 failed"),
        "{}",
        stdout(&output)
    );
    assert!(!repo.path().join("ran.txt").exists());
    let (committed, text) = git_commit(&repo, repo.path(), &[]);
    assert!(committed, "{text}");
    assert!(repo.path().join("ran.txt").exists());
}

#[test]
fn a_step_that_takes_staged_files_ahead_of_a_suite_has_the_index_judged() {
    let repo = nested_in_a_root_project(
        r#"[steps]
index = { run = ":", files = "staged" }
fix = { run = "touch ran.txt; git add -A" }

[suites]
staged = ["index", "fix"]
"#,
    );
    pre_commit(&repo, "run staged");
    partly_stage_the_nested_file(&repo);

    let refused = format!(
        "{}gate run staged (tree): refused, no step ran\n",
        not_whole("partly-staged", "apps/web/index.ts", PARTLY_STAGED)
    );
    let (committed, text) = git_commit(&repo, repo.path(), &[]);
    assert!(!committed, "{text}");
    assert!(text.contains(&refused), "{text}");
    // By hand as well.
    let output = repo.gate(&["run", "staged"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_eq!(stdout(&output), refused);
    assert!(!repo.path().join("ran.txt").exists());

    repo.git(&["add", "apps/web/index.ts"]);
    let (committed, text) = git_commit(&repo, repo.path(), &[]);
    assert!(committed, "{text}");
    assert!(text.contains("index: skipped: no staged files"), "{text}");
    assert!(repo.path().join("ran.txt").exists());
}

#[test]
fn the_hooks_of_a_commit_judge_a_run_until_the_commit_is_made() {
    for (hook, arguments, refused) in [
        ("commit-msg", [].as_slice(), Some("partly-staged")),
        (
            "prepare-commit-msg",
            ["-a", "--no-verify"].as_slice(),
            Some("temporary-index"),
        ),
        // The commit is made, so nothing of it is staged any more.
        ("post-commit", ["--no-verify"].as_slice(), None),
    ] {
        let repo = with_root(WHOLE_FILES);
        git_hook(&repo, hook, "run all");
        repo.write("docs/guide.md", "# Staged\n");
        repo.git(&["add", "docs/guide.md"]);
        repo.write("docs/guide.md", "# Edited again\n");

        let (committed, text) = git_commit(&repo, repo.path(), arguments);
        assert_eq!(committed, refused.is_none(), "{hook}: {text}");
        if let Some(aspect) = refused {
            assert!(
                text.contains(&format!("error[gate/whole-files#{aspect}]")),
                "{hook}: {text}"
            );
            assert!(
                text.contains("gate run all (tree): refused, no step ran"),
                "{hook}: {text}"
            );
        }
        assert_eq!(
            repo.path().join("ran.txt").exists(),
            refused.is_none(),
            "{hook}: {text}"
        );
    }
}

#[test]
fn a_merge_that_moves_a_submodule_is_refused_by_a_run_in_pre_merge_commit() {
    let (repo, _upstream, _) = with_a_submodule_to_bump();
    let head = git_in(repo.path(), &["rev-parse", "HEAD"]);
    git_hook(&repo, "pre-merge-commit", "run all");

    let output = isolated(
        Command::new("git")
            .arg("-C")
            .arg(repo.path())
            .args(["merge", "--no-ff", "-m", "merge", "bump"])
            .env("GATE_CACHE_DIR", repo.cache.path()),
    )
    .output()
    .expect("git");
    let text = format!("{}{}", stdout(&output), stderr(&output));
    assert!(!output.status.success(), "{text}");
    assert!(
        text.contains("error[gate/whole-files#partly-staged] vendor: "),
        "{text}"
    );
    assert!(
        text.contains("gate run all (tree): refused, no step ran"),
        "{text}"
    );
    assert!(!repo.path().join("ran.txt").exists());
    assert_eq!(git_in(repo.path(), &["rev-parse", "HEAD"]), head);
}

#[test]
fn a_check_before_a_tool_that_stages_files_refuses_when_git_does_not_mark_the_hook() {
    let repo = nested_in_a_root_project("[steps]\nfix = { run = \"touch ran.txt; git add -A\" }\n");
    launcher(&repo);
    repo.commit("launcher");
    // The hook the guide advises.
    repo.script(
        ".git/hooks/pre-commit",
        "#!/bin/sh\nset -e\nbin/gate check --staged --hook\nbin/gate run fix -- \"$@\"\nbin/gate check --staged --hook\n",
    );
    partly_stage_the_nested_file(&repo);
    let index = || git_in(repo.path(), &["ls-files", "--stage"]);
    let before = index();

    // As git gui starts it: git sets no GIT_INDEX_FILE.
    let output = isolated(
        Command::new("git")
            .arg("-C")
            .arg(repo.path())
            .args(["hook", "run", "pre-commit"])
            .env("GATE_CACHE_DIR", repo.cache.path()),
    )
    .output()
    .expect("git");
    let text = format!("{}{}", stdout(&output), stderr(&output));
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(
        text.contains("error[gate/whole-files#partly-staged] apps/web/index.ts: "),
        "{text}"
    );
    assert!(!repo.path().join("ran.txt").exists());
    assert_eq!(index(), before);

    // Staged whole, the step runs between the two checks and the commit holds what it staged.
    repo.git(&["add", "apps/web/index.ts"]);
    let (committed, text) = git_commit(&repo, repo.path(), &[]);
    assert!(committed, "{text}");
    git_in(repo.path(), &["cat-file", "-e", "HEAD:ran.txt"]);
}

#[test]
fn a_run_is_judged_by_the_index_variable_of_a_hook_but_a_pushed_range_is_not() {
    let repo = with_root(WHOLE_FILES);
    repo.write("docs/guide.md", "# Staged\n");
    repo.git(&["add", "docs/guide.md"]);
    repo.write("docs/guide.md", "# Edited again\n");

    // The same index, by hand and with what git sets for the hooks of a commit.
    let hook = [("GIT_INDEX_FILE", ".git/index")];
    for (arguments, by_hand, in_a_hook) in [
        (["run", "all"].as_slice(), 0, 1),
        (
            ["run", "all", "--changed", "--base", "HEAD"].as_slice(),
            0,
            1,
        ),
        (["run", "all", "--push", "HEAD~1..HEAD"].as_slice(), 0, 0),
        (["run", "format", "--push", "HEAD~1..HEAD"].as_slice(), 1, 1),
    ] {
        let output = repo.gate(arguments);
        assert_eq!(output.status.code(), Some(by_hand), "{arguments:?}");
        let output = repo.gate_with(arguments, &hook);
        assert_eq!(output.status.code(), Some(in_a_hook), "{arguments:?}");
    }
}

#[test]
fn a_run_inside_a_step_that_edited_a_staged_file_passes_without_the_hooks_index_variable() {
    let repo = nested_in_a_root_project(
        r#"[steps]
inner = { run = "touch ran.txt" }
judged = { run = "echo '// fixed' >> apps/web/index.ts; bin/gate run inner" }
unset = { run = "echo '// fixed' >> apps/web/index.ts; env -u GIT_INDEX_FILE bin/gate run inner && git add -A" }
"#,
    );
    launcher(&repo);
    repo.commit("launcher");
    repo.write("apps/web/index.ts", "export const staged = 1;\n");
    repo.git(&["add", "apps/web/index.ts"]);

    pre_commit(&repo, "run judged");
    let (committed, text) = git_commit(&repo, repo.path(), &[]);
    assert!(!committed, "{text}");
    assert!(
        text.contains("gate run inner (tree): refused, no step ran"),
        "{text}"
    );
    assert!(!repo.path().join("ran.txt").exists());

    repo.git(&["add", "apps/web/index.ts"]);
    pre_commit(&repo, "run unset");
    let (committed, text) = git_commit(&repo, repo.path(), &[]);
    assert!(committed, "{text}");
    assert!(repo.path().join("ran.txt").exists());
}

#[test]
fn a_whole_files_refusal_is_a_finding_that_nothing_leaves_out() {
    let repo = with_root(&format!(
        "{WHOLE_FILES}\n[rules]\n\"gate/whole-files\" = {{ norm = \"DEC-1\", norms = {{ partly-staged = \"DEC-2\" }} }}\n"
    ));
    repo.write("docs/guide.md", "# Staged\n");
    repo.git(&["add", "docs/guide.md"]);
    repo.write("docs/guide.md", "# Edited again\n");

    let output = repo.gate(&["check", "--staged", "--format", "json"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("json");
    assert_eq!(report["errors"], 1);
    let finding = &report["findings"][0];
    assert_eq!(finding["rule"], "gate/whole-files");
    assert_eq!(finding["aspect"], "partly-staged");
    assert_eq!(finding["level"], "error");
    assert_eq!(finding["norm"], "DEC-2");
    assert!(finding["location"].to_string().contains("docs/guide.md"));

    let output = repo.gate(&["run", "all", "--staged"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("\n  norm: DEC-2\n"),
        "{}",
        stdout(&output)
    );

    for flag in ["--rule", "--skip-rule"] {
        let output = repo.gate(&["check", "--staged", flag, "gate/whole-files"]);
        assert_eq!(output.status.code(), Some(2), "{}", stdout(&output));
    }

    // An exception cannot name it.
    repo.write(
        "gate.exceptions.toml",
        "[[exception]]\nrule = \"gate/whole-files\"\ntarget = \"docs/guide.md\"\nreason = \"a test\"\n",
    );
    repo.git(&["add", "gate.exceptions.toml"]);
    let output = repo.gate(&["check", "--staged"]);
    assert_eq!(output.status.code(), Some(2), "{}", stdout(&output));
    assert!(
        stderr(&output).contains("rules are the core's own and cannot be configured"),
        "{}",
        stderr(&output)
    );
}
