//! The migrations a release has installed, as the option `installed` lists them: each file keeps the
//! hash it was installed with and loads no value from another module, the generated history has at
//! least one of them, and no other generated migration sorts before the last of them.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use gate_sdk::schemars::JsonSchema;
use gate_sdk::serde::Deserialize;
use gate_sdk::{Location, Run};
use gate_typescript::loads::file_loads;
use sha2::{Digest as _, Sha256};

use super::{Migration, Options, migration_file, parse_name};
use crate::shared::{paths, project};

/// One migration that a release has installed.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(crate = "gate_sdk::serde", deny_unknown_fields)]
#[schemars(crate = "gate_sdk::schemars")]
pub struct Installed {
    /// Its file, relative to the project root.
    pub file: String,
    /// The SHA-256 of the file as it was installed: 64 lower-case hex digits.
    pub sha256: String,
    /// The first release that installed it.
    pub release: String,
}

/// Checks that the list can be used as written: every entry names a source file once, with a
/// SHA-256 and a release, and none is listed while the baseline still changes in place.
pub(super) fn validate(options: &Options) -> gate_sdk::Result<()> {
    let mut files = BTreeSet::new();

    for (index, entry) in options.installed.iter().enumerate() {
        let option = format!("installed[{index}].file");
        paths::check(&option, &entry.file, paths::Form::File)?;
        gate_typescript::check_source_option(&option, &entry.file)?;

        if !is_sha256(&entry.sha256) {
            return Err(gate_sdk::Error::config(format!(
                "option `installed[{index}].sha256` is {:?}, which is not a SHA-256; write its 64 lower-case hex digits",
                entry.sha256
            )));
        }

        if entry.release.trim().is_empty() {
            return Err(gate_sdk::Error::config(format!(
                "option `installed[{index}].release` is empty; name the release that installed the file"
            )));
        }

        if !files.insert(entry.file.as_str()) {
            return Err(gate_sdk::Error::config(format!(
                "option `installed` lists {} twice; keep the entry of the release that installed it first",
                entry.file
            )));
        }
    }

    if options.single_baseline && !options.installed.is_empty() {
        return Err(gate_sdk::Error::config(
            "option `installed` lists migrations while `single-baseline` is on, but an installed migration cannot change in place; turn `single-baseline` off, or empty `installed` until the first release",
        ));
    }

    Ok(())
}

/// Whether `value` is a SHA-256 as the list writes it.
fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// The SHA-256 of `bytes` in lower-case hex.
fn sha256(bytes: &[u8]) -> String {
    let mut hex = String::with_capacity(64);

    for byte in &Sha256::digest(bytes) {
        // Writing to a `String` cannot fail.
        let _ = write!(hex, "{byte:02x}");
    }

    hex
}

/// Reports each listed file that is missing, that differs from what was installed, or that loads a
/// value from another module, once per module. The finding of a changed file never shows the hash
/// it has now: the way back is the file, not the list.
pub(super) fn unchanged(
    run: &mut Run<'_, Options, crate::Nest>,
    shared: &project::Sources<'_>,
    installed: &[Installed],
) -> gate_sdk::Result<()> {
    for Installed {
        file,
        sha256: expected,
        release,
    } in installed
    {
        let Some(bytes) = shared.source().bytes(file)? else {
            run.report()
                .finding(
                    "installed",
                    Location::file(file),
                    format!("Installed migration {file} is missing; {release} installed it"),
                )
                .help(format!("restore the file as {release} installed it"))
                .key("missing");
            continue;
        };

        if sha256(&bytes) != *expected {
            run.report()
                .finding(
                    "installed",
                    Location::file(file),
                    format!("Installed migration {file} differs from what {release} installed"),
                )
                .help(format!(
                    "restore the file as {release} installed it, and make the change in a new migration"
                ))
                .key("changed");
        }

        let Some(source) = project::parsed(shared.typescript()?, file)? else {
            continue;
        };
        let mut reported = BTreeSet::new();

        for load in file_loads(&source, &[]) {
            if load.type_only || !reported.insert(load.specifier.clone()) {
                continue;
            }

            run.report()
                .finding(
                    "installed-import",
                    Location::line(file, load.line),
                    format!(
                        "Installed migration {file} imports a value from \"{}\", so a change outside the file can change it",
                        load.specifier
                    ),
                )
                .target(format!("{file}:{}", load.specifier))
                .help("write the value into the migration before you list it, or import only types")
                .key(load.specifier);
        }
    }

    Ok(())
}

/// Reports a generated history of which nothing is listed, and each generated migration that is
/// not listed and sorts before the last listed one.
pub(super) fn history(
    run: &mut Run<'_, Options, crate::Nest>,
    generated: &str,
    barrel: &str,
    installed: &[Installed],
    ordered: &[Migration],
) {
    if ordered.is_empty() {
        return;
    }

    let digits = run.options().timestamp_digits;
    // The listed files of the generated history, each with its timestamp when its name has one.
    let listed: BTreeMap<&str, Option<u64>> = installed
        .iter()
        .filter_map(|entry| {
            let name = migration_file(&entry.file, generated, barrel)?;
            let timestamp = parse_name(name, digits).map(|(timestamp, _)| timestamp);

            Some((entry.file.as_str(), timestamp))
        })
        .collect();

    if listed.is_empty() {
        let place = if generated.is_empty() {
            "the project root"
        } else {
            generated
        };
        run.report()
            .finding(
                "installed-list",
                Location::file(generated),
                format!(
                    "No migration of {place} is listed in `installed`, so an edit of one that production has run passes"
                ),
            )
            .help("list each migration a release has installed; before the first release, turn on `single-baseline` or record an exception")
            .key("none");
        return;
    }

    let Some((newest, last)) = listed
        .iter()
        .filter_map(|(file, timestamp)| timestamp.map(|timestamp| (timestamp, *file)))
        .max()
    else {
        return;
    };

    for migration in ordered {
        let earlier =
            parse_name(&migration.file, digits).is_some_and(|(timestamp, _)| timestamp < newest);

        if earlier && !listed.contains_key(migration.path.as_str()) {
            run.report()
                .finding(
                    "installed-order",
                    Location::file(&migration.path),
                    format!(
                        "Migration {} is not listed in `installed` and sorts before the installed {last}",
                        migration.path
                    ),
                )
                .help("add it to `installed` if a release has installed it, else generate it again with a later timestamp")
                .key(migration.class.as_str());
        }
    }
}
