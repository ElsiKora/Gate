//! Answers to git questions about full commit ids (architecture §9). Such a question answers the
//! same for good, so a run reads back what earlier runs asked and asks git only what is new; a
//! history rule that reruns because main moved by one commit asks about that commit only.
//!
//! A run writes the answers it learned to one new file under `git/answers/<FORMAT>/`, named by
//! the digest of its content, and reads every file there on its first question. When the files
//! pass [`MERGE_AT`], a run writes them all to one file and removes the ones it read. A file that
//! cannot be read or does not parse is skipped: its questions are asked again.
//!
//! A line holds one answer and its mark, the second of its last use, which `gate cache prune
//! --older-than` bounds. A line without one, as a core before 0.3.12 writes it, was used when its
//! file was. The mark of an answer is set again once it is older than [`MARK_EVERY`]: when an answer
//! a run used has such a mark, or a line has none, the run merges the files whatever their number
//! and sets the marks of all it used as it writes them. Otherwise it only sets the times of the files
//! it read.
//!
//! A `read-at` answer is the id of the blob a path names at a commit; the blob's content is stored
//! once by its id under `git/blobs/`, so a later run reads it without git.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use super::{Cache, Sha256Sum};
use crate::error::{Error, Result};

/// Raised when an answer written before would be read differently.
const FORMAT: u32 = 1;

/// How many answer files make a run merge them into one.
const MERGE_AT: usize = 16;

/// How old the mark of a used answer gets before a run sets it again. The prune gives each answer
/// as much more time than its bound, so none goes earlier than the bound says.
const MARK_EVERY: Duration = Duration::from_hours(24);

/// A question: its kind and its arguments, every argument a full object id or a fixed value.
pub(crate) type Question = (&'static str, Vec<String>);

/// What a question answered.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Answer {
    /// `changed-paths`.
    Paths(Vec<String>),
    /// `tree`, and `merge-tree` (`None` when the parents conflict).
    Tree(Option<String>),
    /// `is-ancestor`.
    Holds(bool),
    /// `read-at`: the id of the blob the path names (`None` when it names nothing).
    Blob(Option<String>),
}

/// An answer from the cache, with the second of its last use.
#[derive(Debug)]
struct Known {
    answer: Answer,
    used: u64,
}

/// The answers known to a run: read from the cache, and learned in the run.
#[derive(Debug, Default)]
pub(crate) struct Answers {
    /// Read from the cache.
    stored: HashMap<Question, Known>,
    /// Learned in this run.
    learned: HashMap<Question, Answer>,
    /// The stored answers this run used.
    used: HashSet<Question>,
    /// Whether a line read had no mark.
    unmarked: bool,
    /// The files read, removed when this run merges them.
    read: Vec<PathBuf>,
}

impl Answers {
    /// Every answer stored in `cache`; of one stored twice, the later use counts.
    pub(crate) fn load(cache: &Cache) -> Self {
        let mut answers = Self::default();
        for file in stored_files(cache).files {
            for line in file.lines {
                let used = line.last_use(file.time);
                answers.unmarked |= line.mark.is_none();
                let known = answers.stored.entry(line.question).or_insert(Known {
                    answer: line.answer,
                    used,
                });
                known.used = known.used.max(used);
            }
            answers.read.push(file.path);
        }
        answers
    }

    /// The answer to `question`, when known, and whether this is the first use in this run of
    /// an answer from the cache.
    pub(crate) fn get(&mut self, question: &Question) -> Option<(Answer, bool)> {
        if let Some(known) = self.stored.get(question) {
            let first_use = self.used.insert(question.clone());
            return Some((known.answer.clone(), first_use));
        }
        self.learned
            .get(question)
            .map(|answer| (answer.clone(), false))
    }

    /// Records what `question` answered.
    pub(crate) fn learn(&mut self, question: Question, answer: Answer) {
        if !self.stored.contains_key(&question) {
            self.learned.insert(question, answer);
        }
    }

    /// Writes what this run learned to `cache` and says that it used the stored files; merges
    /// them, with the marks of what it used set to now, when a mark is due or they are many.
    ///
    /// # Errors
    /// When what the run learned cannot be written or moved into place. A mark that cannot be
    /// written is no error: the files keep their old marks and get their times set.
    pub(crate) fn store(&self, cache: &Cache) -> Result<()> {
        self.store_at(cache, seconds(SystemTime::now()))
    }

    /// [`Answers::store`] at the second `now`.
    fn store_at(&self, cache: &Cache, now: u64) -> Result<()> {
        let many = !self.learned.is_empty() && self.read.len() + 1 > MERGE_AT;
        if !many && !self.mark_due(now) {
            self.set_times();
            if self.learned.is_empty() {
                return Ok(());
            }
            return write(cache, &content(self.learned_lines(now)), None).map(drop);
        }
        let merged = self
            .stored
            .iter()
            .map(|(question, known)| Line {
                question: question.clone(),
                answer: known.answer.clone(),
                mark: Some(if self.used.contains(question) {
                    now
                } else {
                    known.used
                }),
            })
            .chain(self.learned_lines(now))
            .collect();
        match write(cache, &content(merged), None) {
            Ok(written) => {
                for file in &self.read {
                    // The file just written has the name of its content, so it can be one of those
                    // read. Another run may have merged and removed a file already.
                    if file.file_name() != written.file_name() {
                        let _gone = std::fs::remove_file(file);
                    }
                }
                Ok(())
            }
            Err(error) => {
                self.set_times();
                if self.learned.is_empty() {
                    Ok(())
                } else {
                    Err(error)
                }
            }
        }
    }

    /// Whether a line has no mark, or an answer this run used was marked more than
    /// [`MARK_EVERY`] before `now`.
    fn mark_due(&self, now: u64) -> bool {
        self.unmarked
            || self
                .used
                .iter()
                .filter_map(|question| self.stored.get(question))
                .any(|known| now.saturating_sub(known.used) > MARK_EVERY.as_secs())
    }

    /// Sets the times of the files read to now: a run used them. As far as it can.
    pub(crate) fn set_times(&self) {
        for file in &self.read {
            super::touch(file);
        }
    }

    fn learned_lines(&self, now: u64) -> Vec<Line> {
        self.learned
            .iter()
            .map(|(question, answer)| Line {
                question: question.clone(),
                answer: answer.clone(),
                mark: Some(now),
            })
            .collect()
    }
}

/// The text of an answer file with `lines`, in the order of their questions.
fn content(mut lines: Vec<Line>) -> String {
    lines.sort_by(|left, right| left.question.cmp(&right.question));
    lines.iter().fold(String::new(), |mut text, line| {
        let _ = writeln!(text, "{line}");
        text
    })
}

/// Writes `content` as an answer file of `cache`, named by its digest, and returns its path. With
/// `time`, the file gets that time, or keeps its own when it is there already with a later one.
fn write(cache: &Cache, content: &str, time: Option<SystemTime>) -> Result<PathBuf> {
    let digest = Sha256Sum::from_digest(&Sha256::digest(content.as_bytes()));
    let mut temporary = cache.temporary()?;
    let there = std::fs::metadata(cache.answer(&kind(), &digest))
        .and_then(|metadata| metadata.modified())
        .ok();
    let file = temporary.file();
    file.write_all(content.as_bytes())
        .and_then(|()| match time {
            Some(time) => file.set_modified(there.map_or(time, |there| there.max(time))),
            None => Ok(()),
        })
        .map_err(|error| {
            Error::environment(format!(
                "cannot write {}: {error}",
                temporary.path().display()
            ))
        })?;
    cache.insert_answer(temporary, &kind(), &digest)
}

/// `time` in seconds since the epoch.
fn seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// The kind of [`Cache::answer`] the files are stored under.
fn kind() -> String {
    format!("answers/{FORMAT}")
}

fn directory(cache: &Cache) -> PathBuf {
    cache.git().join(kind())
}

/// One line of an answer file.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Line {
    question: Question,
    answer: Answer,
    /// The second of the answer's last use; `None` in a line of a core before 0.3.12.
    mark: Option<u64>,
}

impl Line {
    /// The second of the answer's last use, in a file whose time is `time`: no answer was used after
    /// its file, and one without a mark was used when its file was.
    fn last_use(&self, time: u64) -> u64 {
        self.mark.map_or(time, |mark| mark.min(time))
    }
}

/// The line's JSON, its keys always in this order, with or without the `preserve_order` of
/// `serde_json`, which the workspace turns on: a file is named by its text.
impl std::fmt::Display for Line {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let answer = match &self.answer {
            Answer::Paths(paths) => json!({ "paths": paths }),
            Answer::Tree(tree) => json!({ "tree": tree }),
            Answer::Holds(holds) => json!({ "holds": holds }),
            Answer::Blob(blob) => json!({ "blob": blob }),
        };
        let (kind, of) = (json!(self.question.0), json!(self.question.1));
        write!(formatter, r#"{{"kind":{kind},"of":{of},"answer":{answer}"#)?;
        if let Some(mark) = self.mark {
            write!(formatter, r#","used":{mark}"#)?;
        }
        formatter.write_str("}")
    }
}

/// An answer file that parses.
#[derive(Debug)]
pub(super) struct AnswerFile {
    path: PathBuf,
    /// Its time, in seconds.
    time: u64,
    lines: Vec<Line>,
}

/// What an answer file is without the answers a bound removes.
#[derive(Debug, Eq, PartialEq)]
pub(super) struct Trimmed {
    /// The text that stays; empty when every answer goes.
    pub(super) keeps: String,
    /// How many answers go.
    pub(super) removed: usize,
    /// How many there were.
    pub(super) of: usize,
}

impl AnswerFile {
    /// Where it is.
    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    /// The file without the answers last used more than `bound` before `now`, and [`MARK_EVERY`]
    /// more, by which a mark can lag behind; `None` when every answer stays. The marks of those
    /// that stay are written out: the new file may get another time.
    pub(super) fn without_unused(&self, bound: Duration, now: SystemTime) -> Option<Trimmed> {
        let limit = bound.saturating_add(MARK_EVERY).as_secs();
        let now = seconds(now);
        let kept: Vec<Line> = self
            .lines
            .iter()
            .map(|line| (line, line.last_use(self.time)))
            .filter(|(_, used)| now.saturating_sub(*used) <= limit)
            .map(|(line, used)| Line {
                mark: Some(used),
                ..line.clone()
            })
            .collect();
        (kept.len() < self.lines.len()).then(|| Trimmed {
            removed: self.lines.len() - kept.len(),
            of: self.lines.len(),
            keeps: content(kept),
        })
    }

    /// The stored contents its `read-at` answers name.
    pub(super) fn blob_files(&self, cache: &Cache) -> impl Iterator<Item = PathBuf> {
        self.lines
            .iter()
            .filter_map(move |line| match &line.answer {
                Answer::Blob(Some(id)) => Some(blob_file(cache, id)),
                _ => None,
            })
    }
}

/// Puts `keeps`, planned from the answer file `file`, in its place, with the file's time. The new
/// file is there before the old one goes. A file that is gone by now was merged by a run or pruned
/// by another prune, which put its answers elsewhere or removed them: nothing is written for it.
/// Files that came since the plan are not looked at.
///
/// # Errors
/// When the new file cannot be written or the old one not removed.
pub(super) fn replace(cache: &Cache, file: &Path, keeps: &str) -> Result<()> {
    let failed = |what: &str, error: &std::io::Error| {
        Error::environment(format!("cannot {what} {}: {error}", file.display()))
    };
    let time = match std::fs::symlink_metadata(file).and_then(|metadata| metadata.modified()) {
        Ok(time) => time,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(failed("read", &error)),
    };
    let written = write(cache, keeps, Some(time))?;
    if written.file_name() == file.file_name() {
        return Ok(());
    }
    match std::fs::remove_file(file) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(failed("remove", &error)),
        _ => Ok(()),
    }
}

/// The answer files of a cache, as [`stored_files`] read them.
#[derive(Debug, Default)]
struct Stored {
    /// Each file that parses; one that does not is skipped.
    files: Vec<AnswerFile>,
    /// The first file or directory that could not be read; one a run removed meanwhile (an
    /// answer file it merged) is not counted.
    unread: Option<(PathBuf, std::io::Error)>,
}

impl Stored {
    /// The paths in `directory`; none when it cannot be read.
    fn listed(&mut self, directory: &Path) -> Vec<PathBuf> {
        match std::fs::read_dir(directory) {
            Ok(entries) => entries
                .filter_map(|entry| match entry {
                    Ok(entry) => Some(entry.path()),
                    Err(error) => {
                        self.failed(directory, error);
                        None
                    }
                })
                .collect(),
            Err(error) => {
                self.failed(directory, error);
                Vec::new()
            }
        }
    }

    fn failed(&mut self, path: &Path, error: std::io::Error) {
        if error.kind() != std::io::ErrorKind::NotFound && self.unread.is_none() {
            self.unread = Some((path.to_path_buf(), error));
        }
    }
}

/// Every answer file of `cache`, with its answers.
fn stored_files(cache: &Cache) -> Stored {
    let mut stored = Stored::default();
    // The files sit two levels down, as every answer of the cache does: `<2 hex>/<digest>`.
    for shard in stored.listed(&directory(cache)) {
        if !shard.is_dir() {
            continue;
        }
        for path in stored.listed(&shard) {
            if path.is_dir() {
                continue;
            }
            match read(&path) {
                Ok((bytes, time)) => {
                    if let Some(lines) = parse(&bytes) {
                        stored.files.push(AnswerFile { path, time, lines });
                    }
                }
                Err(error) => stored.failed(&path, error),
            }
        }
    }
    stored
}

/// The content of the answer file `path` and its time in seconds; a time that cannot be read is now,
/// so its answers count as recent.
fn read(path: &Path) -> std::io::Result<(Vec<u8>, u64)> {
    let mut file = std::fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let time = file
        .metadata()
        .and_then(|metadata| metadata.modified())
        .unwrap_or_else(|_| SystemTime::now());
    Ok((bytes, seconds(time)))
}

/// Every answer file of `cache`, for `gate cache prune`; nothing is touched.
///
/// # Errors
/// When an answer file or its directory cannot be read: the contents it names are unknown.
pub(super) fn for_prune(cache: &Cache) -> Result<Vec<AnswerFile>> {
    let stored = stored_files(cache);
    if let Some((path, error)) = stored.unread {
        return Err(Error::environment(format!(
            "cannot read {}: {error}; gate cache prune needs every stored answer to tell which stored file contents are in use, so nothing was pruned. Make it readable, or remove {} (gate asks git again)",
            path.display(),
            directory(cache).display()
        )));
    }
    Ok(stored.files)
}

/// The answers of one file; `None` when any line does not parse.
fn parse(bytes: &[u8]) -> Option<Vec<Line>> {
    let text = std::str::from_utf8(bytes).ok()?;
    text.lines()
        .filter(|line| !line.is_empty())
        .map(|line| {
            let value: Value = serde_json::from_str(line).ok()?;
            let kind = KINDS
                .iter()
                .copied()
                .find(|kind| value.get("kind").and_then(Value::as_str) == Some(*kind))?;
            let of = value
                .get("of")?
                .as_array()?
                .iter()
                .map(|argument| argument.as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()?;
            let answer = value.get("answer")?;
            let answer = if let Some(paths) = answer.get("paths") {
                Answer::Paths(
                    paths
                        .as_array()?
                        .iter()
                        .map(|path| path.as_str().map(str::to_owned))
                        .collect::<Option<Vec<_>>>()?,
                )
            } else if let Some(tree) = answer.get("tree") {
                Answer::Tree(match tree {
                    Value::Null => None,
                    Value::String(tree) => Some(tree.clone()),
                    _ => return None,
                })
            } else if let Some(blob) = answer.get("blob") {
                Answer::Blob(match blob {
                    Value::Null => None,
                    Value::String(blob) => Some(blob.clone()),
                    _ => return None,
                })
            } else {
                Answer::Holds(answer.get("holds")?.as_bool()?)
            };
            well_formed(kind, &of, &answer).then_some(Line {
                question: (kind, of),
                answer,
                mark: value.get("used").and_then(Value::as_u64),
            })
        })
        .collect()
}

/// Whether `answer` is the kind of answer a `kind` question about `of` gets, every argument that
/// names an object a full id, and a blob a full id: a line written otherwise was not written by
/// this core, and its file is skipped.
fn well_formed(kind: &str, of: &[String], answer: &Answer) -> bool {
    let id = |text: &String| crate::git::is_object_id(text);
    match (kind, of, answer) {
        ("changed-paths", [parent, commit], Answer::Paths(_)) => id(parent) && id(commit),
        ("tree", [commit], Answer::Tree(tree)) => id(commit) && tree.as_ref().is_none_or(id),
        ("merge-tree", [first, second, _version], Answer::Tree(tree)) => {
            id(first) && id(second) && tree.as_ref().is_none_or(id)
        }
        ("is-ancestor", [ancestor, descendant], Answer::Holds(_)) => id(ancestor) && id(descendant),
        ("read-at", [commit, _path], Answer::Blob(blob)) => {
            id(commit) && blob.as_ref().is_none_or(id)
        }
        _ => false,
    }
}

/// The kinds of question stored.
pub(crate) const KINDS: [&str; 5] = [
    "changed-paths",
    "tree",
    "merge-tree",
    "is-ancestor",
    "read-at",
];

/// Where the content of the blob `id` is stored.
fn blob_file(cache: &Cache, id: &str) -> PathBuf {
    cache.answer(
        "blobs",
        &Sha256Sum::from_digest(&Sha256::digest(id.as_bytes())),
    )
}

/// The content of the blob `id` an earlier run stored; `None` when none is, or it cannot be read.
/// A content read counts as used now.
pub(crate) fn blob(cache: &Cache, id: &str) -> Option<Vec<u8>> {
    let file = blob_file(cache, id);
    let content = std::fs::read(&file).ok()?;
    super::touch(&file);
    Some(content)
}

/// Stores the content of the blob `id`, unless a run stored it already.
///
/// # Errors
/// Fails when the cache cannot be written.
pub(crate) fn store_blob(cache: &Cache, id: &str, content: &[u8]) -> Result<()> {
    let file = blob_file(cache, id);
    if file.exists() {
        return Ok(());
    }
    let mut temporary = cache.temporary()?;
    temporary.file().write_all(content).map_err(|error| {
        Error::environment(format!(
            "cannot write {}: {error}",
            temporary.path().display()
        ))
    })?;
    cache.insert_answer(
        temporary,
        "blobs",
        &Sha256Sum::from_digest(&Sha256::digest(id.as_bytes())),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_read_back_as_they_were_written() {
        let answers = [
            (
                ("changed-paths", vec!["a".repeat(40), "b".repeat(40)]),
                Answer::Paths(vec!["docs/x.md".to_owned(), "line\nbreak".to_owned()]),
            ),
            (
                ("tree", vec!["c".repeat(40)]),
                Answer::Tree(Some("d".repeat(40))),
            ),
            (
                (
                    "merge-tree",
                    vec![
                        "e".repeat(40),
                        "f".repeat(40),
                        "git version 2.50.1".to_owned(),
                    ],
                ),
                Answer::Tree(None),
            ),
            (
                ("is-ancestor", vec!["1".repeat(40), "2".repeat(40)]),
                Answer::Holds(false),
            ),
            (
                ("read-at", vec!["3".repeat(40), "docs/a b.md".to_owned()]),
                Answer::Blob(Some("4".repeat(40))),
            ),
            (
                ("read-at", vec!["3".repeat(40), "absent".to_owned()]),
                Answer::Blob(None),
            ),
        ];
        // With a mark, and without one, as a core before 0.3.12 writes a line.
        let lines: Vec<Line> = answers
            .into_iter()
            .enumerate()
            .map(|(index, (question, answer))| Line {
                question,
                answer,
                mark: (index % 2 == 0).then_some(1_798_675_200),
            })
            .collect();
        let text: Vec<String> = lines.iter().map(ToString::to_string).collect();
        assert_eq!(parse(text.join("\n").as_bytes()), Some(lines));
        assert_eq!(
            text[1],
            format!(
                r#"{{"kind":"tree","of":["{}"],"answer":{{"tree":"{}"}}}}"#,
                "c".repeat(40),
                "d".repeat(40)
            )
        );
        assert!(text[0].ends_with(r#","used":1798675200}"#), "{}", text[0]);

        // A line of the wrong shape for its kind makes its file a miss.
        let commit = "5".repeat(40);
        let blob = |id: Value| json!({ "blob": id });
        for (kind, of, answer) in [
            ("read-at", json!([commit, "a.md"]), json!({ "holds": true })),
            ("read-at", json!([commit]), blob(Value::Null)),
            ("read-at", json!([commit, "a.md", "b"]), blob(Value::Null)),
            ("read-at", json!(["HEAD", "a.md"]), blob(Value::Null)),
            ("read-at", json!([commit, "a.md"]), blob(json!("abc"))),
            ("tree", json!([commit]), blob(Value::Null)),
            (
                "is-ancestor",
                json!([commit, commit]),
                json!({ "paths": [] }),
            ),
        ] {
            let wrong = json!({ "kind": kind, "of": of, "answer": answer });
            let file = format!("{}\n{wrong}\n", text[0]);
            assert_eq!(parse(file.as_bytes()), None, "{wrong}");
        }
        assert_eq!(
            parse(b"{\"kind\": \"tree\"}\n"),
            None,
            "a broken line fails its file"
        );
    }

    #[test]
    fn the_answer_files_a_run_loads_and_the_contents_it_reads_count_as_used() {
        let directory = tempfile::tempdir().expect("cache");
        let cache = Cache::at(directory.path());
        let id = "4".repeat(40);
        store_blob(&cache, &id, b"content\n").expect("store the content");
        let mut learned = Answers::default();
        learned.learn(
            ("read-at", vec!["3".repeat(40), "a.txt".to_owned()]),
            Answer::Blob(Some(id.clone())),
        );
        learned.store(&cache).expect("store the answer");
        let answer_files: Vec<PathBuf> = stored_files(&cache)
            .files
            .into_iter()
            .map(|file| file.path)
            .collect();
        assert_eq!(answer_files.len(), 1, "{answer_files:?}");
        let content = blob_file(&cache, &id);
        super::super::used_days_ago(&answer_files[0], 40);
        super::super::used_days_ago(&content, 40);
        assert_eq!(
            super::super::older_than_30(&cache),
            [answer_files[0].clone(), content.clone()],
            "both last used 40 days ago"
        );

        let loaded = Answers::load(&cache);
        loaded.store(&cache).expect("nothing to store");
        assert_eq!(
            super::super::older_than_30(&cache),
            std::slice::from_ref(&content),
            "the run read the answer file"
        );
        assert_eq!(blob(&cache, &id), Some(b"content\n".to_vec()));
        assert_eq!(
            super::super::older_than_30(&cache),
            Vec::<PathBuf>::new(),
            "the run read the content"
        );
    }
    const DAY: u64 = 24 * 60 * 60;

    /// The question for the tree of the commit whose id repeats `digit`.
    fn question(digit: char) -> Question {
        ("tree", vec![digit.to_string().repeat(40)])
    }

    fn answer() -> Answer {
        Answer::Tree(Some("d".repeat(40)))
    }

    /// The answer to [`question`] of `digit`, with `mark`.
    fn line(digit: char, mark: Option<u64>) -> Line {
        Line {
            question: question(digit),
            answer: answer(),
            mark,
        }
    }

    fn now() -> u64 {
        seconds(SystemTime::now())
    }

    fn set_time(path: &Path, second: u64) {
        std::fs::File::options()
            .write(true)
            .open(path)
            .and_then(|file| file.set_modified(UNIX_EPOCH + Duration::from_secs(second)))
            .expect("set the time");
    }

    /// Stores a file with `lines` whose time is the second `time`.
    fn put(cache: &Cache, lines: Vec<Line>, time: u64) -> PathBuf {
        let path = write(cache, &content(lines), None).expect("write");
        set_time(&path, time);
        path
    }

    /// Every answer file with its time and its lines, sorted by path.
    fn stored(cache: &Cache) -> Vec<(PathBuf, u64, Vec<Line>)> {
        let mut files: Vec<_> = stored_files(cache)
            .files
            .into_iter()
            .map(|file| (file.path, file.time, file.lines))
            .collect();
        files.sort_by(|left, right| left.0.cmp(&right.0));
        files
    }

    /// How many files a run at `now` that uses `uses` and learns `learns` writes, sets the time of
    /// and removes.
    fn run(cache: &Cache, uses: &str, learns: &str, now: u64) -> (usize, usize, usize) {
        let before = stored(cache);
        let mut answers = Answers::load(cache);
        for digit in uses.chars() {
            assert!(answers.get(&question(digit)).is_some(), "{digit} is stored");
        }
        for digit in learns.chars() {
            answers.learn(question(digit), answer());
        }
        answers.store_at(cache, now).expect("store");
        let after = stored(cache);
        let old = |path: &PathBuf| before.iter().find(|file| file.0 == *path);
        let written = after.iter().filter(|file| old(&file.0).is_none()).count();
        let times = after
            .iter()
            .filter(|file| old(&file.0).is_some_and(|old| old.1 != file.1))
            .count();
        (written, times, before.len() + written - after.len())
    }

    #[test]
    fn a_run_marks_what_it_used_once_a_day_and_writes_and_sets_no_more_than_before() {
        let directory = tempfile::tempdir().expect("cache");
        let cache = Cache::at(directory.path());
        assert_eq!(run(&cache, "", "", now()), (0, 0, 0), "nothing is stored");

        // Three files, marked twelve hours ago: no mark is due.
        let recent = now() - DAY / 2;
        for digit in ['a', 'b', 'c'] {
            put(&cache, vec![line(digit, Some(recent))], recent);
        }
        assert_eq!(run(&cache, "a", "", now()), (0, 3, 0), "only the times");
        for (path, ..) in stored(&cache) {
            set_time(&path, recent);
        }
        assert_eq!(run(&cache, "a", "e", now()), (1, 3, 0), "what it learned");

        // Two days later the marks are due, whether or not the run learned something.
        let later = now() + 2 * DAY;
        for (path, ..) in stored(&cache) {
            set_time(&path, later - DAY / 2);
        }
        assert_eq!(run(&cache, "ae", "", later), (1, 0, 4), "one file for four");
        let marked = |digit| (question(digit), answer());
        let files = stored(&cache);
        let [(path, _, lines)] = &files[..] else {
            panic!("one file is left");
        };
        assert_eq!(
            lines
                .iter()
                .map(|line| ((line.question.clone(), line.answer.clone()), line.mark))
                .collect::<Vec<_>>(),
            [
                (marked('a'), Some(later)),
                (marked('b'), Some(recent)),
                (marked('c'), Some(recent)),
                (marked('e'), Some(later)),
            ],
            "used now, or when they were used before"
        );
        set_time(path, later + 60);
        assert_eq!(run(&cache, "ae", "", later + DAY), (0, 1, 0), "a day old");
        for (path, ..) in stored(&cache) {
            set_time(&path, later + 60);
        }
        let due = later + DAY + 1;
        assert_eq!(
            run(&cache, "a", "f", due),
            (1, 0, 1),
            "with what it learned"
        );
    }

    #[test]
    fn a_run_that_learns_beside_sixteen_files_merges_them_though_no_mark_is_due() {
        let directory = tempfile::tempdir().expect("cache");
        let cache = Cache::at(directory.path());
        let recent = now() - DAY / 2;
        let digits: Vec<char> = "0123456789abcdef".chars().collect();
        for digit in &digits[..15] {
            put(&cache, vec![line(*digit, Some(recent))], recent);
        }
        assert_eq!(run(&cache, "0", "", now()), (0, 15, 0), "nothing learned");
        for (path, ..) in stored(&cache) {
            set_time(&path, recent);
        }
        // The sixteenth file, still beside the others; the next run would make a seventeenth.
        assert_eq!(run(&cache, "0", "f", now()), (1, 15, 0));
        for (path, ..) in stored(&cache) {
            set_time(&path, recent);
        }
        let mut answers = Answers::load(&cache);
        let next: Question = ("tree", vec!["0123".repeat(10)]);
        answers.learn(next.clone(), answer());
        answers.store(&cache).expect("store");
        let files = stored(&cache);
        assert_eq!(files.len(), 1, "one file for sixteen");
        assert_eq!(files[0].2.len(), 17);
        assert!(files[0].2.iter().any(|line| line.question == next));
    }

    #[test]
    fn a_mark_that_cannot_be_written_is_no_error_and_leaves_every_file() {
        let directory = tempfile::tempdir().expect("cache");
        let cache = Cache::at(directory.path());
        let old = now() - 5 * DAY;
        put(&cache, vec![line('a', Some(old))], old);
        put(&cache, vec![line('b', None)], old);
        // No temporary file can be made: a file stands where their directory belongs.
        std::fs::remove_dir_all(directory.path().join("tmp")).expect("remove tmp");
        std::fs::write(directory.path().join("tmp"), "").expect("block tmp");

        let before = stored(&cache);
        let lines = |files: &[(PathBuf, u64, Vec<Line>)]| -> Vec<(PathBuf, Vec<Line>)> {
            files
                .iter()
                .map(|(path, _, lines)| (path.clone(), lines.clone()))
                .collect()
        };
        assert_eq!(run(&cache, "a", "", now()), (0, 2, 0), "the times are set");
        assert_eq!(lines(&stored(&cache)), lines(&before));

        let mut answers = Answers::load(&cache);
        answers.learn(question('c'), answer());
        let error = answers.store(&cache).expect_err("the answer is lost");
        assert!(error.message().contains("tmp"), "{error}");
        assert_eq!(lines(&stored(&cache)), lines(&before));
    }

    #[test]
    fn a_merge_keeps_the_file_whose_content_it_writes() {
        let directory = tempfile::tempdir().expect("cache");
        let cache = Cache::at(directory.path());
        let old = now() - 2 * DAY;
        let whole = put(
            &cache,
            vec![line('a', Some(old)), line('b', Some(old))],
            old,
        );
        // The line without a mark makes the run merge, into the content of the first file.
        let part = put(&cache, vec![line('a', None)], old);
        Answers::load(&cache).store(&cache).expect("store");
        assert!(whole.exists() && !part.exists());
        assert_eq!(stored(&cache)[0].2.len(), 2);
    }

    #[test]
    fn of_two_runs_that_mark_the_same_files_no_mark_is_lost() {
        let directory = tempfile::tempdir().expect("cache");
        let cache = Cache::at(directory.path());
        let old = now() - 5 * DAY;
        put(
            &cache,
            vec![line('a', Some(old)), line('b', Some(old))],
            old,
        );
        let mut first = Answers::load(&cache);
        let mut second = Answers::load(&cache);
        first.get(&question('a'));
        second.get(&question('b'));
        let time = now();
        first.store_at(&cache, time - 60).expect("store");
        second.store_at(&cache, time).expect("store");
        assert_eq!(stored(&cache).len(), 2, "one file of each");

        let both = Answers::load(&cache);
        assert_eq!(both.stored[&question('a')].used, time - 60);
        assert_eq!(both.stored[&question('b')].used, time);
    }

    #[test]
    fn an_answer_goes_a_day_after_the_bound_and_the_marks_of_the_others_are_written_out() {
        let file = |time: u64, lines: Vec<Line>| AnswerFile {
            path: PathBuf::new(),
            time,
            lines,
        };
        let now = 1_000 * DAY;
        let bound = Duration::from_secs(30 * DAY);
        let at = |now: u64| UNIX_EPOCH + Duration::from_secs(now);
        let mixed = file(
            now - DAY,
            vec![
                line('1', Some(now - 32 * DAY)),
                line('2', Some(now - 31 * DAY)),
                line('3', Some(now - 31 * DAY - 1)),
                line('4', None),
                // Later than its file: the file's time counts.
                line('5', Some(now + DAY)),
            ],
        );
        assert_eq!(
            mixed.without_unused(bound, at(now)),
            Some(Trimmed {
                keeps: content(vec![
                    line('2', Some(now - 31 * DAY)),
                    line('4', Some(now - DAY)),
                    line('5', Some(now - DAY)),
                ]),
                removed: 2,
                of: 5,
            })
        );
        let young = file(now, vec![line('1', Some(now - 31 * DAY)), line('2', None)]);
        assert_eq!(young.without_unused(bound, at(now)), None);
        let unused = file(now, vec![line('1', Some(0))]);
        assert_eq!(
            unused
                .without_unused(bound, at(now))
                .map(|trimmed| trimmed.keeps),
            Some(String::new())
        );
    }

    #[test]
    fn a_cache_of_an_older_core_is_marked_by_the_first_run_and_its_unused_answers_go_later() {
        let directory = tempfile::tempdir().expect("cache");
        let cache = Cache::at(directory.path());
        // The last run of the older core was three days ago.
        let last = now() - 3 * DAY;
        put(&cache, vec![line('a', None), line('b', None)], last);
        assert_eq!(run(&cache, "a", "", now()), (1, 0, 1));
        assert_eq!(super::super::older_than_30(&cache), Vec::<PathBuf>::new());

        let files = stored_files(&cache).files;
        let bound = Duration::from_secs(30 * DAY);
        let after = |days: u64| UNIX_EPOCH + Duration::from_secs(last + days * DAY);
        assert_eq!(files[0].without_unused(bound, after(31)), None);
        let trimmed = files[0].without_unused(bound, after(32)).expect("one goes");
        assert_eq!((trimmed.removed, trimmed.of), (1, 2));
        assert!(trimmed.keeps.contains(&"a".repeat(40)), "{}", trimmed.keeps);
    }

    #[test]
    fn a_replaced_file_keeps_its_time_and_a_later_one_of_the_same_content_stays_later() {
        let directory = tempfile::tempdir().expect("cache");
        let cache = Cache::at(directory.path());
        let old = now() - 5 * DAY;
        let keeps = content(vec![line('a', Some(old))]);
        let whole = || vec![line('a', Some(old)), line('b', Some(old - 40 * DAY))];

        let file = put(&cache, whole(), old);
        replace(&cache, &file, &keeps).expect("replace");
        let files = stored(&cache);
        let [(path, time, lines)] = &files[..] else {
            panic!("one file is left");
        };
        assert_eq!((*time, lines.len()), (old, 1));

        // The content is there already, used later; then earlier.
        for (there, expected) in [(old + DAY, old + DAY), (old - DAY, old)] {
            set_time(path, there);
            let file = put(&cache, whole(), old);
            replace(&cache, &file, &keeps).expect("replace");
            assert!(!file.exists());
            assert_eq!(stored(&cache), [(path.clone(), expected, lines.clone())]);
        }

        // What stays cannot be written: the file with all its answers is still there.
        let file = put(&cache, whole(), old);
        let tmp = directory.path().join("tmp");
        std::fs::remove_dir_all(&tmp).expect("remove tmp");
        std::fs::write(&tmp, "").expect("block tmp");
        replace(&cache, &file, &keeps).expect_err("no temporary file can be made");
        assert!(file.exists());
        std::fs::remove_file(&tmp).expect("free tmp");
        std::fs::remove_file(&file).expect("remove");

        // A file replaced by its own content stays.
        replace(&cache, path, &keeps).expect("replace");
        assert!(path.exists());

        // A file that is gone was merged or pruned by another: nothing is written for it.
        std::fs::remove_file(path).expect("remove");
        let merged = put(&cache, vec![line('c', Some(old))], old);
        replace(&cache, &file, &keeps).expect("nothing to do");
        assert_eq!(stored(&cache).len(), 1);
        assert_eq!(stored(&cache)[0].0, merged, "a new file is not looked at");
    }
}
