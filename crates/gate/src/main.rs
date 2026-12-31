//! The `gate` command line.

mod distribution;
mod list;

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};
use gate_host::cache::Cache;
use gate_host::cli::{CheckArgs, OutputFormat, parse_target_ref, target_ref_without_push};
use gate_host::report::{render_finding, render_selection};
use gate_host::{
    ChangeRequest, CheckRequest, EXIT_FAILURE, Error, Fetcher, Format, PluginOverride, RuleFilter,
    RunOptions, SelectionFormat, Source, Workspace, doctor, run, sync, tools,
};

/// Gate: a modular repository linter and gate.
#[derive(Debug, Parser)]
#[command(name = "gate", version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Check the repository against its gate.toml files.
    Check(CheckArgs),
    /// Print the projects and the configured rules.
    List(ListArgs),
    /// Print what the configuration says about one rule, and where.
    Explain {
        /// The rule: <plugin>/<rule>, <plugin>/<rule>#<aspect> or <plugin>/*.
        rule: String,
        /// Read what a local build declares instead of its pin: <name>=<path.wasm>. Repeatable.
        #[arg(long = "plugin", value_name = "NAME=PATH", value_parser = PluginOverride::parse)]
        plugins: Vec<PluginOverride>,
    },
    /// Print the JSON Schema of gate.toml.
    Schema(SchemaArgs),
    /// Manage gate/baseline.json, the findings accepted as they are today.
    #[command(subcommand)]
    Baseline(BaselineCommand),
    /// Write the generated files: hooks, CI jobs, plugins' outputs.
    Sync(SyncArgs),
    /// Run a step or a suite in every scope the change selects.
    Run(RunCommandArgs),
    /// Check the working copy and the installation.
    Doctor,
    /// Write a starting gate.toml, the launcher bin/gate and gate.lock.
    Init,
    /// Resolve plugins and the core into gate.lock.
    Lock(LockArgs),
    /// Manage the shared cache of downloads and compiled plugins.
    #[command(subcommand)]
    Cache(CacheCommand),
}

#[derive(Debug, Args)]
struct LockArgs {
    /// Pin a plugin to its release asset URL before the asset is published: <name>=<url>. Needs
    /// --file; repeat both to pin several plugins, the n-th --file for the n-th --set.
    #[arg(long, value_name = "NAME=URL", requires = "file")]
    set: Vec<String>,
    /// The built plugin a --set pins: gate.lock gets its sha256 and the cache gets the file, so
    /// gate check runs exactly it.
    #[arg(long, value_name = "PATH", requires = "set")]
    file: Vec<PathBuf>,
    /// Refused: an override is for one gate check run and never enters gate.lock.
    #[arg(long = "plugin", value_name = "NAME=PATH", hide = true)]
    plugins: Vec<String>,
}

#[derive(Debug, Subcommand)]
enum CacheCommand {
    /// List the cache entries no gate.lock pins; --yes removes them.
    Prune(PruneArgs),
}

#[derive(Debug, Args)]
struct PruneArgs {
    /// Repositories whose gate.lock files, in every worktree, keep their entries; by default the
    /// current one.
    #[arg(value_name = "REPOSITORY")]
    repositories: Vec<PathBuf>,
    /// Remove the entries instead of listing them.
    #[arg(long)]
    yes: bool,
    /// Also remove the results and git answers last used more than this many days ago.
    #[arg(long, value_name = "DAYS", value_parser = parse_days)]
    older_than: Option<u64>,
    /// Also remove results and git answers, least recently used first, until the whole cache is
    /// at most this size: a number of mebibytes (512M) or gibibytes (2G). Pinned downloads stay.
    #[arg(long, value_name = "SIZE", value_parser = parse_size)]
    max_size: Option<u64>,
}

/// An `--older-than` value: a whole number of days.
fn parse_days(value: &str) -> Result<u64, String> {
    value
        .parse::<u64>()
        .ok()
        .filter(|_| value.bytes().all(|byte| byte.is_ascii_digit()))
        .ok_or_else(|| {
            format!("{value:?} is not a number of days; write a whole number, such as 30")
        })
}

/// A `--max-size` value: a whole number followed by `M` (MiB) or `G` (GiB).
fn parse_size(value: &str) -> Result<u64, String> {
    let wrong =
        || format!("{value:?} is not a size; write a whole number and M or G, such as 512M or 2G");
    let (digits, factor) = if let Some(digits) = value.strip_suffix('M') {
        (digits, 1_u64 << 20)
    } else if let Some(digits) = value.strip_suffix('G') {
        (digits, 1_u64 << 30)
    } else {
        return Err(wrong());
    };
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(wrong());
    }
    digits
        .parse::<u64>()
        .ok()
        .and_then(|number| number.checked_mul(factor))
        .ok_or_else(wrong)
}

#[derive(Debug, Args)]
struct SyncArgs {
    /// Write nothing: report every generated file that differs from gate.toml, and exit 1 if any.
    #[arg(long)]
    check: bool,
    /// Take the action pins a pin update (Dependabot's, say) moved in the committed workflow into
    /// gate.toml, then write every generated file. Any other difference is refused.
    #[arg(long)]
    take_pins: bool,
    /// Replace one pinned plugin with a local build for this run: <name>=<path.wasm>. Repeatable.
    #[arg(long = "plugin", value_name = "NAME=PATH", value_parser = PluginOverride::parse)]
    plugins: Vec<PluginOverride>,
}

#[derive(Debug, Args)]
struct RunCommandArgs {
    /// The step or suite.
    name: String,
    /// Run only in the projects the staged change touches; files = "staged" steps get the staged
    /// paths.
    #[arg(long, conflicts_with_all = ["changed", "push"])]
    staged: bool,
    /// Run only in the projects changed since --base.
    #[arg(long, requires = "base", conflicts_with = "push")]
    changed: bool,
    /// The revision --changed compares with.
    #[arg(long, value_name = "REV", requires = "changed")]
    base: Option<String>,
    /// Run only in the projects a pushed range <base>..<tip> touches.
    #[arg(long, value_name = "RANGE")]
    push: Option<String>,
    /// The remote ref the --push range goes to (the pre-push hook and CI pass it).
    #[arg(long, value_name = "REF", requires = "push", value_parser = parse_target_ref)]
    target_ref: Option<String>,
    /// Read standard input once and give it to every step on its standard input (the pre-push
    /// hook passes the pushed refs).
    #[arg(long)]
    stdin: bool,
    /// Given to every step as $1, $2, ... (a hook passes its own arguments).
    #[arg(last = true, value_name = "ARGUMENT")]
    arguments: Vec<String>,
}

#[derive(Debug, Args)]
struct ListArgs {
    /// The output format.
    #[arg(long, value_enum, default_value_t = ListFormat::Text)]
    format: ListFormat,
    /// Print the file, line and section each setting came from.
    #[arg(long)]
    origin: bool,
    /// Read what a local build declares instead of its pin: <name>=<path.wasm>. Repeatable.
    #[arg(long = "plugin", value_name = "NAME=PATH", value_parser = PluginOverride::parse)]
    plugins: Vec<PluginOverride>,
}

#[derive(Debug, Args)]
struct SchemaArgs {
    /// Print the schema of gate.exceptions.toml instead.
    #[arg(long)]
    exceptions: bool,
}

#[derive(Debug, Subcommand)]
enum BaselineCommand {
    /// Run a full check of the working tree and store all its findings in gate/baseline.json,
    /// replacing it: for the first baseline. Once findings are fixed, use prune, which adds none.
    Write,
    /// Run a full check of the working tree and remove from gate/baseline.json the entries that
    /// match no finding although their rule ran (an aspect set to off while its rule runs
    /// included), and re-key the entries written without a key for findings their plugin now
    /// keys; it never adds one, so a new finding stays reported.
    Prune,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum ListFormat {
    Text,
    Json,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    // On a thread with room for them, the calls into plugins need no thread each.
    let result = gate_host::with_room(|| dispatch(cli.command))
        .unwrap_or_else(|error| Err(Error::environment(error.to_string())));

    match result {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("gate: {error}");
            ExitCode::from(exit_byte(EXIT_FAILURE))
        }
    }
}

/// Runs one command; its exit code.
fn dispatch(command: Command) -> Result<u8, Error> {
    match command {
        Command::Check(arguments) => check(&arguments),
        Command::List(arguments) => list(&arguments),
        Command::Explain { rule, plugins } => explain(&rule, &plugins),
        Command::Schema(arguments) => schema(&arguments),
        Command::Baseline(BaselineCommand::Write) => baseline_write(),
        Command::Baseline(BaselineCommand::Prune) => baseline_prune(),
        Command::Sync(arguments) => sync(&arguments),
        Command::Run(arguments) => run(&arguments),
        Command::Doctor => doctor(),
        Command::Init => distribution::init().and_then(|text| print(&text)),
        Command::Lock(arguments) => distribution::lock(&distribution::LockRequest {
            set: arguments.set,
            file: arguments.file,
            overrides: arguments.plugins,
        })
        .and_then(|text| print(&text)),
        Command::Cache(CacheCommand::Prune(arguments)) => {
            let bounds = gate_host::cache::Bounds {
                older_than: arguments.older_than,
                max_size: arguments.max_size,
            };
            distribution::prune(&arguments.repositories, &bounds, arguments.yes)
                .and_then(|text| print(&text))
        }
    }
}

fn exit_byte(code: i32) -> u8 {
    u8::try_from(code).unwrap_or(2)
}

fn write_out(text: &str) -> Result<(), Error> {
    let mut stdout = std::io::stdout().lock();
    stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
        .map_err(Error::from)
}

fn print(text: &str) -> Result<u8, Error> {
    write_out(text)?;
    Ok(0)
}

fn check(arguments: &CheckArgs) -> Result<u8, Error> {
    if let Some(refusal) = arguments.refusal() {
        return Err(Error::config(refusal));
    }
    let commit_message = match &arguments.commit_message {
        None => None,
        Some(path) => Some(std::fs::read_to_string(path).map_err(|error| {
            Error::environment(format!(
                "--commit-message {}: cannot read the file: {error}",
                path.display()
            ))
        })?),
    };
    let changes = if let Some(range) = &arguments.push {
        ChangeRequest::Push {
            range: range.clone(),
            target_ref: arguments.target_ref.clone(),
        }
    } else if let Some(base) = arguments.base.as_ref().filter(|_| arguments.changed) {
        ChangeRequest::Since(base.clone())
    } else if arguments.staged {
        ChangeRequest::Staged
    } else {
        ChangeRequest::All
    };
    let source = if arguments.staged {
        Some(Source::Index)
    } else {
        arguments.rev.clone().map(Source::Commit)
    };
    let request = CheckRequest {
        source,
        changes,
        options: RunOptions {
            timings: arguments.run.timings,
            warn_after: arguments.run.warn_after,
            fail_after: arguments.run.fail_after,
            fail_fast: arguments.run.fail_fast,
        },
        overrides: arguments.plugins.clone(),
        no_overrides: arguments.no_overrides,
        list_changed_projects: arguments.list_changed_projects,
        commit_message,
        hook: arguments.hook,
        rules: RuleFilter::new(arguments.rules.clone()).skipping(arguments.skip_rules.clone()),
    };

    if arguments.list_changed_projects {
        let format = match arguments.format {
            OutputFormat::Text => SelectionFormat::Text,
            OutputFormat::Json => SelectionFormat::Json,
            OutputFormat::GithubOutput => SelectionFormat::GithubOutput,
            OutputFormat::Sarif | OutputFormat::Github => {
                return Err(Error::config(
                    "--list-changed-projects prints text, json or github-output; pick one of those with --format",
                ));
            }
        };
        let checked = gate_host::check(Path::new("."), &request)?;
        if let Some(notice) = &checked.notice {
            eprintln!("gate: {notice}");
        }
        write_out(&render_selection(&checked.report.selection, format)?)?;
        return Ok(0);
    }

    let format = match arguments.format {
        OutputFormat::Text => Format::Text,
        OutputFormat::Json => Format::Json,
        OutputFormat::Sarif => Format::Sarif,
        OutputFormat::Github => Format::Github,
        OutputFormat::GithubOutput => {
            return Err(Error::config(
                "--format github-output lists the changed projects; add --list-changed-projects, or use text, json, sarif or github",
            ));
        }
    };

    let checked = gate_host::check(Path::new("."), &request)?;

    if let Some(notice) = &checked.notice {
        eprintln!("gate: {notice}");
    }
    if let Some(warning) = &checked.cache_warning {
        eprintln!("gate: warning: {warning}");
    }
    if arguments.commit_message.is_some() && checked.report.rules == 0 {
        eprintln!(
            "gate: warning: no selected rule reads the commit message, so nothing checked it; enable a rule that declares READS_MESSAGE, such as git/commit-message, or name one with --rule"
        );
    }
    if arguments.run.timings {
        print_timings(&checked);
    }

    write_out(&checked.report.render(format)?)?;
    Ok(exit_byte(checked.report.exit_code()))
}

/// Opens the working tree's workspace. A configuration this core refuses because it is another
/// core's is said to be that.
fn open() -> Result<Workspace, Error> {
    gate_host::lock::open(Path::new("."), gate_host::lock::CORE_VERSION)
}

/// [`open`] for a command that reads the workspace, run by the core it pins.
fn workspace() -> Result<Workspace, Error> {
    let workspace = open()?;
    gate_host::lock::check_core(&workspace, gate_host::lock::CORE_VERSION)?;
    Ok(workspace)
}

/// The `--timings` lines of a check, on standard error.
fn print_timings(checked: &gate_host::Checked) {
    let line = checked
        .timings
        .iter()
        .map(|timing| format!("{} {} ms", timing.phase, timing.duration.as_millis()))
        .collect::<Vec<_>>()
        .join(", ");
    eprintln!("timings: {line}");
    for line in load_timings(&checked.loads) {
        eprintln!("timings: {line}");
    }
    for call in &checked.reads {
        eprintln!("timings: {}", call_timing(call));
        // A call of one invocation already said its time and fuel.
        if call.invocations.len() > 1 || call.invocations.iter().any(|run| run.rules.len() > 1) {
            for run in &call.invocations {
                eprintln!(
                    "timings:   rules {}: {} ms, fuel {}",
                    run.rules.join(", "),
                    run.elapsed.as_millis(),
                    run.fuel_used
                );
            }
        }
    }
    let states = checked.sync_states;
    if states.computed + states.stored > 0 {
        eprintln!(
            "timings: sync-state: {} computed, {} from the cache",
            states.computed, states.stored
        );
    }
    let answers = checked.git_answers;
    if answers.asked + answers.stored > 0 {
        eprintln!(
            "timings: git answers: {} asked, {} from the cache",
            answers.asked, answers.stored
        );
    }
    let generated = checked.generated;
    if generated.ran + generated.stored > 0 {
        eprintln!(
            "timings: generators: {} ran, {} from the cache",
            generated.ran, generated.stored
        );
    }
}

/// The `--timings` lines of the plugins' loads: one per plugin loaded, the plugins every call of
/// which came from the result cache, and what reading the plugins and their modules took.
fn load_timings(loads: &gate_host::Loads) -> Vec<String> {
    let mut lines: Vec<String> = loads
        .loaded
        .iter()
        .map(|(name, time)| {
            format!(
                "load {name}: module {} ms, describe {} ms",
                time.module.as_millis(),
                time.describe.as_millis()
            )
        })
        .collect();
    if !loads.not_loaded.is_empty() {
        lines.push(format!(
            "load: not loaded, every call cached: {}",
            loads.not_loaded.join(", ")
        ));
    }
    if !loads.loaded.is_empty() || loads.for_sync_state > 0 {
        let mut summary = format!(
            "load: {} read and verified in {} ms; modules: {} from the cache, {} compiled",
            loads.loaded.len(),
            loads.fetch.as_millis(),
            loads.from_cache,
            loads.compiled
        );
        if loads.for_sync_state > 0 {
            let _ = write!(
                summary,
                " ({} of the {} for sync-state)",
                loads.for_sync_state,
                loads.from_cache + loads.compiled
            );
        }
        if loads.compiled > 0 {
            let _ = write!(
                summary,
                "; {} ms compiling, not counted toward --warn-after and --fail-after",
                loads.compiling.as_millis()
            );
        }
        lines.push(summary);
    }
    lines
}

/// One plugin call of `--timings`: whether it ran or came from the result cache, its time, the
/// fuel it used, and the host's share by kind of host call, the largest first.
fn call_timing(call: &gate_host::PluginReads) -> String {
    let scope = call.project.as_deref().unwrap_or("repository");
    if call.from_cache {
        return format!(
            "call {} {scope}: cached, checked in {} ms",
            call.plugin,
            call.time.elapsed.as_millis()
        );
    }
    let mut host: Vec<_> = call.time.host.iter().collect();
    host.sort_by(|left, right| right.1.time.cmp(&left.1.time).then(left.0.cmp(right.0)));
    let host = host
        .iter()
        .map(|(kind, spent)| format!("{kind} {} ms in {}", spent.time.as_millis(), spent.calls))
        .collect::<Vec<_>>();
    let mut line = format!(
        "call {} {scope}: ran {} ms, fuel {}",
        call.plugin,
        call.time.elapsed.as_millis(),
        call.fuel_used
    );
    if !host.is_empty() {
        line.push_str("; host ");
        line.push_str(&host.join(", "));
    }
    if let Some(stale) = &call.stale {
        line.push_str("; its stored result no longer holds: ");
        line.push_str(stale);
    }
    line
}

fn list(arguments: &ListArgs) -> Result<u8, Error> {
    let workspace = workspace()?;
    let presets = list::Presets::read(&workspace, &arguments.plugins);
    let text = match arguments.format {
        ListFormat::Text => list::text(&workspace, &presets, arguments.origin),
        ListFormat::Json => list::json(&workspace, &presets)?,
    };
    write_out(&text)?;
    Ok(0)
}

fn explain(rule: &str, plugins: &[PluginOverride]) -> Result<u8, Error> {
    let subject = list::Subject::parse(rule).map_err(Error::config)?;
    let workspace = workspace()?;
    let presets = list::Presets::read(&workspace, plugins);
    write_out(&list::explain(&workspace, &presets, &subject, rule))?;
    Ok(0)
}

fn baseline_write() -> Result<u8, Error> {
    let written = gate_host::write_baseline(Path::new("."))?;
    let count = written.baseline.len();
    let noun = if count == 1 { "finding" } else { "findings" };
    let mut text = format!("wrote {}: {count} {noun}\n", gate_host::BASELINE_FILE);
    if !written.tracked {
        text.push_str("gate reads tracked files only; run git add ");
        text.push_str(gate_host::BASELINE_FILE);
        text.push('\n');
    }
    write_out(&text)?;
    Ok(0)
}

fn baseline_prune() -> Result<u8, Error> {
    let pruned = gate_host::prune_baseline(Path::new("."))?;
    let file = gate_host::BASELINE_FILE;
    let mut text = String::new();
    for entry in &pruned.rekeyed {
        let _ = writeln!(
            text,
            "re-keyed {} at {}: {}",
            entry.rule_with_aspect(),
            entry.path.as_deref().unwrap_or("(no path)"),
            entry.key.as_deref().unwrap_or_default()
        );
    }
    for entry in &pruned.removed {
        let _ = writeln!(
            text,
            "removed {} at {}: {}",
            entry.rule_with_aspect(),
            entry.path.as_deref().unwrap_or("(no path)"),
            entry.message
        );
    }
    let _ = writeln!(
        text,
        "{file}: re-keyed {}, removed {}, added none; {} kept",
        pruned.rekeyed.len(),
        pruned.removed.len(),
        pruned.kept
    );
    if pruned.unaccepted > 0 {
        let noun = if pruned.unaccepted == 1 {
            "finding is not in the baseline and stays"
        } else {
            "findings are not in the baseline and stay"
        };
        let _ = writeln!(
            text,
            "{} {noun} reported; prune adds none",
            pruned.unaccepted
        );
    }
    write_out(&text)?;
    Ok(0)
}

fn schema(arguments: &SchemaArgs) -> Result<u8, Error> {
    let schema = if arguments.exceptions {
        gate_host::config::exceptions_json_schema()
    } else {
        gate_host::config::json_schema()
    };
    let mut text = serde_json::to_string_pretty(&schema)
        .map_err(|error| Error::environment(error.to_string()))?;
    text.push('\n');
    write_out(&text)?;
    Ok(0)
}

/// The first line, counted from 1, where `generated` and `committed` differ, with each one's text
/// of it (empty past its end).
fn first_difference<'text>(
    generated: &'text str,
    committed: &'text str,
) -> (usize, &'text str, &'text str) {
    let mut generated_lines = generated.split('\n');
    let mut committed_lines = committed.split('\n');
    let mut number = 1;
    loop {
        match (generated_lines.next(), committed_lines.next()) {
            (Some(left), Some(right)) if left == right => number += 1,
            (left, right) => {
                return (number, left.unwrap_or_default(), right.unwrap_or_default());
            }
        }
    }
}

/// `gate sync --take-pins`: the pins the committed workflow moved, written into `gate.toml` in
/// place. Writes nothing when the workflow differs in anything else or when a key has no place.
/// `gate.toml` is put back when the edited file does not load or does not generate the committed
/// workflow byte for byte.
fn take_pins(plugins: &[PluginOverride]) -> Result<Vec<sync::pins::MovedPin>, Error> {
    let workspace = open()?;
    if workspace
        .root_config()
        .file()
        .ci
        .as_ref()
        .and_then(|ci| ci.github.as_ref())
        .is_none()
    {
        return Err(Error::config(
            "--take-pins takes pins of the [ci.github] workflow, and gate.toml has no [ci.github]; run gate sync without it",
        ));
    }
    let generators = gate_host::PluginGenerators::load(&workspace, plugins)?;
    let outputs = sync::core_outputs(&workspace, &generators)?;
    let Some(output) = outputs.iter().find(|output| output.item == "ci") else {
        return Ok(Vec::new());
    };
    let path = &output.path;
    let Some(committed) = workspace.snapshot().read(path)? else {
        return Err(Error::config(format!(
            "--take-pins: {path} is missing, so it holds no pin to take; run gate sync without --take-pins"
        )));
    };
    let moved = match sync::moved_workflow_pins(&workspace, output, &committed) {
        Some(Ok(moved)) => moved,
        Some(Err(reason)) => {
            return Err(Error::config(format!(
                "--take-pins: {path} differs from what gate sync writes in more than pins of actions gate.toml names ({reason}); change gate.toml instead, then run gate sync"
            )));
        }
        None => Vec::new(),
    };
    if moved.is_empty() {
        return Ok(moved);
    }

    let file = workspace.snapshot().git().root().join("gate.toml");
    let original = std::fs::read_to_string(&file)
        .map_err(|error| Error::environment(format!("cannot read {}: {error}", file.display())))?;
    let edited = sync::pins::take(&original, &moved)
        .map_err(|message| Error::config(format!("--take-pins: {message}")))?;
    let path = path.clone();
    drop(generators);
    drop(workspace);
    gate_host::files::replace(&file, edited.as_bytes())?;

    // `why` and what to do, once gate.toml is put back; a failed put-back is said as such.
    let put_back = |why: String, then: &str| match gate_host::files::replace(
        &file,
        original.as_bytes(),
    ) {
        Ok(()) => Error::config(format!(
            "--take-pins: {why}, so gate.toml was put back as it was; {then}"
        )),
        Err(error) => Error::environment(format!(
            "--take-pins: {why}, and gate.toml could not be put back, so it still holds the taken pins: {}: {}",
            file.display(),
            error.message()
        )),
    };
    let regenerated = Workspace::open(Path::new("."), Source::WorkTree)
        .map_err(|error| {
            format!(
                "gate.toml with the taken pins does not load ({})",
                error.message()
            )
        })
        .and_then(|workspace| {
            let outputs = gate_host::PluginGenerators::load(&workspace, plugins)
                .and_then(|generators| sync::core_outputs(&workspace, &generators));
            outputs.map_err(|error| {
                format!(
                    "gate.toml with the taken pins generates nothing ({})",
                    error.message()
                )
            })
        });
    let outputs = match regenerated {
        Ok(outputs) => outputs,
        Err(why) => {
            return Err(put_back(
                why,
                "set the pins in gate.toml by hand, then run gate sync",
            ));
        }
    };
    let generated = outputs
        .iter()
        .find(|output| output.item == "ci" && output.path == path)
        .map(|output| output.contents.as_slice());
    if generated != Some(&committed[..]) {
        let generated = String::from_utf8_lossy(generated.unwrap_or_default());
        let committed = String::from_utf8_lossy(&committed);
        let (number, generated, committed) = first_difference(&generated, &committed);
        return Err(put_back(
            format!(
                "gate.toml with the taken pins writes line {number} of {path} as {generated:?} where it holds {committed:?}"
            ),
            "write that line as gate sync writes it, or set the pins in gate.toml by hand, then run gate sync",
        ));
    }
    Ok(moved)
}

fn sync(arguments: &SyncArgs) -> Result<u8, Error> {
    if arguments.check && arguments.take_pins {
        return Err(Error::config(
            "--take-pins writes gate.toml and --check writes nothing; drop one of the two",
        ));
    }
    let taken = if arguments.take_pins {
        take_pins(&arguments.plugins)?
    } else {
        Vec::new()
    };
    let workspace = open()?;
    let generators = gate_host::PluginGenerators::load(&workspace, &arguments.plugins)?;
    let outputs = sync::plan(&workspace, &generators)?;
    let owned = sync::owned(&workspace, &generators)?;
    if let Some(warning) = generators.cache_warning() {
        eprintln!("gate: warning: {warning}");
    }
    // What the generators reported fails the run as a rule at level error does.
    let mut reported = generators.take_findings();
    gate_host::attach_core_norms(&mut reported, workspace.repository());
    let reported_line = if reported.is_empty() {
        String::new()
    } else {
        format!(", {} reported by generators", reported.len())
    };
    // A seed is the project's file once written: `--check` never reports it, and the counts are
    // of the generated files.
    let seeds = outputs.iter().filter(|output| output.seed).count();
    let generated = outputs.len() - seeds;

    if arguments.check {
        let mut findings = sync::check(&workspace, &outputs, &owned)?;
        gate_host::attach_core_norms(&mut findings, workspace.repository());
        let out_of_date = findings.len();
        findings.extend(reported);
        findings.sort();
        let mut text = findings.iter().map(render_finding).collect::<String>();
        let _ = writeln!(
            text,
            "gate sync --check: {generated} generated {}, {out_of_date} out of date{reported_line}{}",
            if generated == 1 { "file" } else { "files" },
            override_lines(&generators)
        );
        write_out(&text)?;
        return Ok(u8::from(!findings.is_empty()));
    }

    // A pin update in the workflow that this sync puts back: each pin is named after the write.
    let mut reverted = Vec::new();
    for output in &outputs {
        if let Some(committed) = workspace.snapshot().read(&output.path)?
            && let Some(Ok(moved)) = sync::moved_workflow_pins(&workspace, output, &committed)
        {
            reverted.extend(moved.into_iter().map(|pin| (output.path.clone(), pin)));
        }
    }

    let synced = sync::write(&workspace, &outputs, &owned)?;
    for (path, pin) in &reverted {
        eprintln!(
            "gate: {path}: wrote {} where it held {}, since gate.toml names the first; to take the second, restore {path} and run gate sync --take-pins",
            pin.from, pin.to
        );
    }
    let mut text = reported.iter().map(render_finding).collect::<String>();
    for pin in &taken {
        let _ = writeln!(text, "took {pin} into gate.toml");
    }
    for path in &synced.written {
        let _ = writeln!(text, "wrote {path}");
    }
    for path in &synced.removed {
        let _ = writeln!(text, "removed {path} (no longer generated)");
    }
    if let Some(previous) = &synced.hooks_path {
        let was = if previous.is_empty() {
            "it was not set".to_owned()
        } else {
            format!("it was {previous}")
        };
        let _ = writeln!(
            text,
            "set core.hooksPath to {} ({was})",
            sync::HOOKS_DIRECTORY
        );
    }
    if !synced.untracked.is_empty() {
        let _ = writeln!(
            text,
            "gate reads tracked files only; run git add {}",
            synced.untracked.join(" ")
        );
    }
    let seeds_line = if seeds == 0 {
        String::new()
    } else {
        format!(", {seeds} {}", if seeds == 1 { "seed" } else { "seeds" })
    };
    let _ = writeln!(
        text,
        "gate sync: {generated} generated{seeds_line}, {} written, {} removed{reported_line}{}",
        synced.written.len(),
        synced.removed.len(),
        override_lines(&generators)
    );
    write_out(&text)?;
    Ok(u8::from(!reported.is_empty()))
}

/// `; override <line>` for each `--plugin` build the run uses, as the check report names them.
fn override_lines(generators: &gate_host::PluginGenerators<'_>) -> String {
    generators
        .overrides()
        .iter()
        .fold(String::new(), |mut text, line| {
            let _ = write!(text, "; override {line}");
            text
        })
}

fn run(arguments: &RunCommandArgs) -> Result<u8, Error> {
    if let Some(refusal) =
        target_ref_without_push(arguments.target_ref.as_deref(), arguments.push.as_deref())
    {
        return Err(Error::config(refusal));
    }
    let changes = if let Some(range) = &arguments.push {
        ChangeRequest::Push {
            range: range.clone(),
            target_ref: arguments.target_ref.clone(),
        }
    } else if let Some(base) = arguments.base.as_ref().filter(|_| arguments.changed) {
        ChangeRequest::Since(base.clone())
    } else if arguments.staged {
        ChangeRequest::Staged
    } else {
        ChangeRequest::All
    };
    let input = if arguments.stdin {
        let mut input = Vec::new();
        std::io::Read::read_to_end(&mut std::io::stdin(), &mut input)
            .map_err(|error| Error::environment(format!("standard input: {error}")))?;
        Some(input)
    } else {
        None
    };
    let workspace = open()?;
    let request = run::RunRequest {
        name: arguments.name.clone(),
        changes,
        heavy_wrapper_env: std::env::var("GATE_HEAVY_WRAPPER").ok(),
        arguments: arguments.arguments.clone(),
        input,
        commit_hook: std::env::var_os("GIT_INDEX_FILE").is_some(),
    };
    let declared = &workspace.root_config().file().tools;
    let mut fetcher = None;
    let mut install = |names: &std::collections::BTreeSet<gate_host::config::Name>|
     -> gate_host::Result<Option<PathBuf>> {
        let wanted = declared
            .iter()
            .filter(|(name, _)| names.contains(*name))
            .map(|(name, tool)| (name.clone(), tool.clone()))
            .collect();
        let fetcher = match &mut fetcher {
            Some(fetcher) => fetcher,
            None => fetcher.insert(Fetcher::from_env()?),
        };
        Ok(tools::install(&wanted, fetcher)?.map(|installed| installed.bin))
    };

    let report = run::run(&workspace, &request, &mut install, &mut |line| {
        eprintln!("{line}");
    })?;

    let mut text: String = report.refused.iter().map(render_finding).collect();
    for step in &report.steps {
        let _ = writeln!(
            text,
            "{} {}: {} ({:.2} s)",
            step.scope,
            step.step,
            step.outcome,
            step.duration.as_secs_f64()
        );
    }
    for decision in report
        .selection
        .skipped
        .iter()
        .filter(|_| request.changes != ChangeRequest::All && report.refused.is_empty())
    {
        let _ = writeln!(text, "skipped {}: {}", decision.project, decision.reason);
    }
    let _ = writeln!(text, "{}", report.summary());
    write_out(&text)?;
    Ok(exit_byte(report.exit_code()))
}

fn doctor() -> Result<u8, Error> {
    let workspace = open()?;
    let cache = Cache::from_env().ok();
    let checks = doctor::doctor(
        &workspace,
        cache.as_ref(),
        distribution::LAUNCHER.as_bytes(),
    );
    let mut text = checks.iter().fold(String::new(), |mut text, check| {
        let _ = writeln!(text, "{check}");
        text
    });
    let healthy = doctor::healthy(&checks);
    let _ = writeln!(
        text,
        "gate doctor: {}",
        if healthy {
            "ready"
        } else {
            "fix the lines marked fix"
        }
    );
    write_out(&text)?;
    Ok(u8::from(!healthy))
}
