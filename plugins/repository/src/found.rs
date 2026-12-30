//! The findings of the rules about folders before they are reported, and the folders their options
//! name.

use std::collections::BTreeSet;

use gate_sdk::{Location, Report, Result};

use crate::paths::{Tracked, glob};

/// One finding before it is reported.
pub(crate) struct Found {
    pub(crate) aspect: &'static str,
    pub(crate) location: Option<Location>,
    pub(crate) message: String,
    pub(crate) target: String,
    pub(crate) help: String,
    pub(crate) key: String,
}

impl Found {
    /// The entry `entry` of `option` does nothing: `why`, after "which" or "and".
    pub(crate) fn unmatched(option: &str, entry: &str, why: &str) -> Self {
        let target = format!("{option}:{entry}");
        Self {
            aspect: "unmatched",
            location: None,
            message: format!("{option} names {entry}, {why}"),
            target: target.clone(),
            help: "fix the entry, or remove it".to_owned(),
            key: target,
        }
    }
}

/// Reports `found`.
pub(crate) fn report(report: &mut Report, found: Vec<Found>) {
    for finding in found {
        report
            .finding(finding.aspect, finding.location, finding.message)
            .target(finding.target)
            .help(finding.help)
            .key(finding.key);
    }
}

/// The folders the globs `folders` match, without those the globs `except` match, with a finding for
/// each glob that does nothing: it matches none, or `except` takes all it matches.
///
/// # Errors
/// When a glob does not parse.
pub(crate) fn kept_folders<'p>(
    folders: &[String],
    except: &[String],
    tracked: &Tracked<'p>,
    found: &mut Vec<Found>,
) -> Result<BTreeSet<&'p str>> {
    let mut kept = BTreeSet::new();
    let mut by_entry = Vec::new();
    for entry in folders {
        let matched = tracked.folders(&glob("folders", entry)?);
        if matched.is_empty() {
            found.push(Found::unmatched(
                "folders",
                entry,
                "which matches no folder",
            ));
        }
        kept.extend(matched.iter().copied());
        by_entry.push((entry, matched));
    }
    let mut left_out = BTreeSet::new();
    for entry in except {
        let glob = glob("except", entry)?;
        let matched: Vec<&str> = kept
            .iter()
            .copied()
            .filter(|folder| glob.is_match(folder))
            .collect();
        if matched.is_empty() {
            found.push(Found::unmatched(
                "except",
                entry,
                "which matches no folder that folders matches",
            ));
        }
        left_out.extend(matched);
    }
    kept.retain(|folder| !left_out.contains(folder));
    for (entry, matched) in by_entry {
        if !matched.is_empty() && !matched.iter().any(|folder| kept.contains(folder)) {
            found.push(Found::unmatched(
                "folders",
                entry,
                "and except takes every folder it matches",
            ));
        }
    }
    Ok(kept)
}
