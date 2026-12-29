//! `[staged] whole-files`: what a commit leaves out of step with the files a tool reads.
//!
//! A run on the staged change reads the index, and a step reads the working tree. The two agree
//! only when every staged path is staged whole and the commit is made from the repository's own
//! index, so once the root `gate.toml` sets the key, anything else is a finding of the core's own
//! rule `gate/whole-files`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::findings::{Finding, Level, Location, WHOLE_FILES_RULE};
use crate::git::Git;
use crate::run::quote;
use crate::workspace::Workspace;

/// The options every listing takes. A submodule is compared by its commit: what is changed inside
/// it is not this repository's to stage, and an `ignore` setting must not hide a moved commit.
const LISTING: &[&str] = &[
    "--name-only",
    "-z",
    "--no-renames",
    "--ignore-submodules=dirty",
];

/// One finding for each path that is not staged whole and one for a temporary index; none, without
/// asking git, unless the root `gate.toml` sets `[staged] whole-files`.
///
/// # Errors
/// Fails when git fails.
pub(crate) fn refusals(workspace: &Workspace) -> Result<Vec<Finding>> {
    let wanted = workspace
        .root_config()
        .file()
        .staged
        .as_ref()
        .is_some_and(|section| section.whole_files);
    if !wanted {
        return Ok(Vec::new());
    }

    let git = workspace.snapshot().git();
    let mut findings = Vec::new();
    if let Some(index) = temporary_index(git)? {
        findings.push(finding(
            "temporary-index",
            format!(
                "the commit uses a temporary index, {}, not the repository's own; git commit <path>, -a, -i, -o and -p make one",
                index.display()
            ),
            None,
            "stage whole files with git add <file>, then commit with plain git commit".to_owned(),
        ));
    }

    let staged = listing(git, &["--cached", "--ita-invisible-in-index"])?;
    let named = listing(git, &["--cached", "--ita-visible-in-index"])?;
    let edited = listing(git, &[])?;
    for path in staged.intersection(&edited) {
        findings.push(path_finding(
            "partly-staged",
            "the staged content differs from the working tree, so a tool that reads the file checks content the commit does not hold",
            path,
        ));
    }
    for path in named.difference(&staged) {
        findings.push(path_finding(
            "intent-to-add",
            "the index names the file without its content (git add -N), so the commit leaves it out",
            path,
        ));
    }
    Ok(findings)
}

fn listing(git: &Git, arguments: &[&str]) -> Result<BTreeSet<String>> {
    let arguments = [&["diff"][..], arguments, LISTING].concat();
    Ok(git.paths(&arguments)?.into_iter().collect())
}

fn path_finding(aspect: &str, message: &str, path: &str) -> Finding {
    finding(
        aspect,
        message.to_owned(),
        Some(Location::File {
            path: path.to_owned(),
            span: None,
        }),
        format!(
            "stage the whole file with git add {}, then commit with plain git commit",
            quote(path)
        ),
    )
}

fn finding(aspect: &str, message: String, location: Option<Location>, help: String) -> Finding {
    Finding {
        rule: WHOLE_FILES_RULE.to_owned(),
        aspect: aspect.to_owned(),
        level: Level::Error,
        message,
        location,
        target: None,
        help: Some(help),
        norm: None,
        project: None,
        key: None,
    }
}

/// The index git uses when it is not the repository's own, relative to the repository when it is
/// inside it. `GIT_INDEX_FILE` being set says nothing alone: a plain `git commit` sets it to the
/// repository's own index for its hooks.
fn temporary_index(git: &Git) -> Result<Option<PathBuf>> {
    let used = git
        .try_text(&["rev-parse", "--git-path", "index"])?
        .ok_or_else(|| Error::environment("git rev-parse --git-path index failed"))?;
    // A relative answer is relative to the repository top, where git runs.
    let used = git.root().join(used);
    let own = git.git_dir()?.join("index");
    if resolved(&used) == resolved(&own) {
        return Ok(None);
    }
    Ok(Some(
        used.strip_prefix(git.root())
            .map_or_else(|_| used.clone(), Path::to_path_buf),
    ))
}

/// `path` without symbolic links; for a file that does not exist, its directory's.
fn resolved(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| {
        match (path.parent().map(Path::canonicalize), path.file_name()) {
            (Some(Ok(directory)), Some(name)) => directory.join(name),
            _ => path.to_path_buf(),
        }
    })
}
