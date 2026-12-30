//! Finding locations, where a rule's options are written, and a collector that reports each distinct
//! finding once.

use gate_sdk::{Location, Run};

/// A location in `path`: the line when there is one, the whole file otherwise.
#[must_use]
pub fn location(path: &str, line: Option<usize>) -> Location {
    match line {
        Some(line) => Location::line(path, line),
        None => Location::file(path),
    }
}

/// The file a finding is in, or none for a finding about options no file of the project holds.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Place(Option<String>);

impl Place {
    /// Where the options of the run's rule are written: its options file, else the project's own
    /// configuration file. A project that profiles of the root alone describe has neither, and a
    /// finding about its options has no location, since no path of the project names one.
    ///
    /// The host does not say where inline options came from. In a project with a configuration file
    /// of its own, those a profile gives are placed at that file too.
    #[must_use]
    pub fn of_options<O>(run: &Run<'_, O, crate::Nest>) -> Self {
        Self(run.options_file().or(run.config_file()).map(str::to_owned))
    }

    /// The file.
    #[must_use]
    pub fn file(&self) -> Option<&str> {
        self.0.as_deref()
    }

    /// The location of `line` in the file, or of the whole file without a line.
    #[must_use]
    pub fn at(&self, line: Option<usize>) -> Option<Location> {
        self.file().map(|path| location(path, line))
    }
}

impl From<&str> for Place {
    fn from(path: &str) -> Self {
        Self(Some(path.to_owned()))
    }
}

impl From<String> for Place {
    fn from(path: String) -> Self {
        Self(Some(path))
    }
}

impl From<&String> for Place {
    fn from(path: &String) -> Self {
        Self(Some(path.clone()))
    }
}

impl From<&Self> for Place {
    fn from(place: &Self) -> Self {
        place.clone()
    }
}

/// One finding before it is reported: aspect, place, line and message.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Pending {
    /// The aspect, or empty.
    pub aspect: &'static str,
    /// The file.
    pub place: Place,
    /// The one-based line, or `None` for the whole file.
    pub line: Option<u32>,
    /// The message.
    pub message: String,
    /// The stable key of what the finding is about, when the message embeds a path or an option
    /// value; see `gate_sdk::Finding::key`.
    pub key: Option<String>,
}

/// The findings of a run in the order they were found, each distinct one kept once: two checks
/// that find the same thing report it once.
#[derive(Debug, Default)]
pub struct Findings {
    pending: Vec<Pending>,
}

impl Findings {
    /// Adds a finding unless an identical one is already collected.
    pub fn push(
        &mut self,
        aspect: &'static str,
        place: impl Into<Place>,
        line: Option<u32>,
        message: impl Into<String>,
    ) {
        self.add(Pending {
            aspect,
            place: place.into(),
            line,
            message: message.into(),
            key: None,
        });
    }

    /// Adds a finding with the stable key `key` unless an identical one is already collected.
    pub fn push_keyed(
        &mut self,
        aspect: &'static str,
        place: impl Into<Place>,
        line: Option<u32>,
        key: impl Into<String>,
        message: impl Into<String>,
    ) {
        self.add(Pending {
            aspect,
            place: place.into(),
            line,
            message: message.into(),
            key: Some(key.into()),
        });
    }

    fn add(&mut self, finding: Pending) {
        if !self.pending.contains(&finding) {
            self.pending.push(finding);
        }
    }

    /// Reports the collected findings on `run`, each with the help `help` gives for its aspect.
    pub fn report<O>(self, run: &mut Run<'_, O, crate::Nest>, help: impl Fn(&str) -> &'static str) {
        for finding in self.pending {
            let help = help(finding.aspect);
            let location = finding
                .place
                .at(finding.line.and_then(|line| usize::try_from(line).ok()));
            let reported = run
                .report()
                .finding(finding.aspect, location, finding.message)
                .help(help);
            if let Some(key) = finding.key {
                reported.key(key);
            }
        }
    }
}
