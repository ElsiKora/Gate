//! The ranges `peerDependencies` writes, read as npm reads them: `node-semver` in its loose mode,
//! prereleases included. [`crate::semver`] reads `engines.node`, which has no use for prereleases.

use std::cmp::Ordering;

/// The largest number `node-semver` accepts in a version (`Number.MAX_SAFE_INTEGER`).
const LARGEST: u64 = 9_007_199_254_740_991;

/// One identifier of a prerelease part; a number sorts below a text.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Identifier {
    Number(u64),
    Text(String),
}

/// A version with its prerelease part; the build part is dropped, as it never decides.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Version {
    core: [u64; 3],
    pre: Vec<Identifier>,
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.core.cmp(&other.core).then_with(|| {
            // A release sorts above every prerelease of it.
            match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                _ => self.pre.cmp(&other.pre),
            }
        })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Version {
    /// `text` as one full version; `None` when it is not one npm reads.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let partial = Partial::parse(&without_build(text.trim())).ok()??;
        partial.full()
    }

    /// The version `core`.
    fn release(core: [u64; 3]) -> Self {
        Self {
            core,
            pre: Vec::new(),
        }
    }

    /// The lowest prerelease of `core`: `<2.0.0-0` keeps the prereleases of 2.0.0 out.
    fn lowest(core: [u64; 3]) -> Self {
        Self {
            core,
            pre: vec![Identifier::Number(0)],
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Op {
    Greater,
    GreaterOrEqual,
    Less,
    LessOrEqual,
    Equal,
}

#[derive(Clone, Debug)]
struct Comparator {
    op: Op,
    version: Version,
}

impl Comparator {
    fn admits(&self, version: &Version) -> bool {
        match self.op {
            Op::Greater => *version > self.version,
            Op::GreaterOrEqual => *version >= self.version,
            Op::Less => *version < self.version,
            Op::LessOrEqual => *version <= self.version,
            Op::Equal => *version == self.version,
        }
    }
}

/// A peer range.
#[derive(Clone, Debug)]
pub(crate) struct Range(Admits);

#[derive(Clone, Debug)]
enum Admits {
    /// Every version, prereleases included: npm reads only a bare `*`, or an empty range, so.
    Any,
    /// Alternatives joined by `||`, each a set of comparators that all hold; an empty set (`x`,
    /// `>=0.0.0`) holds for every release.
    Alternatives(Vec<Vec<Comparator>>),
}

/// A number too large for npm: the whole range is then not a range.
#[derive(Debug)]
struct TooLarge;

impl Range {
    /// The range a peer specifier writes. `workspace:` and `npm:<name>@` are taken off first.
    /// `None` for a specifier that is not a range: a tag, a URL, a git or a file specifier.
    pub(crate) fn of(specifier: &str) -> Option<Self> {
        if !specifier.is_empty() && specifier.trim().is_empty() {
            // Blanks alone are no `*` for npm: they admit every release and no prerelease.
            return Some(Self(Admits::Alternatives(vec![Vec::new()])));
        }
        let specifier = specifier.trim();
        if let Some(range) = specifier.strip_prefix("workspace:") {
            return match range {
                "*" | "^" | "~" => Some(Self(Admits::Any)),
                range => Self::parse(range),
            };
        }
        if let Some(alias) = specifier.strip_prefix("npm:") {
            // A scoped name starts with `@`, so the search starts after the first character.
            return match alias.get(1..).and_then(|rest| rest.split_once('@')) {
                Some((_, range)) => Self::parse(range),
                None => Some(Self(Admits::Any)),
            };
        }
        Self::parse(specifier)
    }

    /// Parses `text`; `None` when npm would not read it as a range.
    fn parse(text: &str) -> Option<Self> {
        if matches!(text.trim(), "" | "*") {
            return Some(Self(Admits::Any));
        }
        let mut alternatives = Vec::new();
        let mut readable = false;
        let mut everything = false;
        for alternative in text.split("||") {
            match alternative_of(alternative).ok()? {
                Alternative::Unreadable => {}
                Alternative::Nothing => readable = true,
                Alternative::Set(set) => {
                    readable = true;
                    everything |= set.is_empty();
                    alternatives.push(set);
                }
            }
        }
        // npm then drops the other alternatives, and with them the prereleases they admit.
        if everything {
            alternatives = vec![Vec::new()];
        }
        readable.then_some(Self(Admits::Alternatives(alternatives)))
    }

    /// Whether npm says that `version` meets the range. A prerelease does so only when a
    /// comparator of the same alternative has a prerelease of the same `x.y.z`.
    pub(crate) fn admits(&self, version: &Version) -> bool {
        match &self.0 {
            Admits::Any => true,
            Admits::Alternatives(alternatives) => alternatives.iter().any(|set| {
                set.iter().all(|comparator| comparator.admits(version))
                    && (version.pre.is_empty()
                        || set.iter().any(|comparator| {
                            !comparator.version.pre.is_empty()
                                && comparator.version.core == version.core
                        }))
            }),
        }
    }
}

/// What one alternative of a range admits.
enum Alternative {
    /// No part of it reads as a comparator; npm drops it.
    Unreadable,
    /// Nothing, as `<*` does.
    Nothing,
    /// What every comparator admits; without one, everything.
    Set(Vec<Comparator>),
}

/// What one token of an alternative admits.
enum Token {
    Unreadable,
    Any,
    Nothing,
    Comparators(Vec<Comparator>),
}

fn alternative_of(text: &str) -> Result<Alternative, TooLarge> {
    let text = without_build(text);
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return Ok(Alternative::Set(Vec::new()));
    }
    let tokens = match hyphen(&words)? {
        Some(tokens) => tokens,
        None => joined(&words)?
            .iter()
            .map(|word| token(word))
            .collect::<Result<_, _>>()?,
    };
    let mut readable = false;
    let mut nothing = false;
    let mut set = Vec::new();
    for token in tokens {
        match token {
            Token::Unreadable => continue,
            Token::Any => {}
            Token::Nothing => nothing = true,
            Token::Comparators(found) => set.extend(found),
        }
        readable = true;
    }
    Ok(if !readable {
        Alternative::Unreadable
    } else if nothing {
        Alternative::Nothing
    } else {
        Alternative::Set(set)
    })
}

/// Whether npm joins the version after `word` to it: `word` is a comparison operator, or ends in
/// one (`>=1.0.0,<`). In `==` and `v=` npm reads the last `=` as part of the version.
fn ends_in_operator(word: &str) -> bool {
    let before = word.strip_suffix('=').unwrap_or(word);
    before.ends_with(['<', '>']) || (before.len() < word.len() && !before.ends_with(['v', '=']))
}

/// `words` with each operator written apart from its version joined to it (`>= 1.2`).
fn joined(words: &[&str]) -> Result<Vec<String>, TooLarge> {
    let mut out: Vec<String> = Vec::new();
    let mut words = words.iter().peekable();
    while let Some(word) = words.next() {
        let mut word = (*word).to_owned();
        match word.as_str() {
            "^" | "~" | "~>" => word.push_str(words.next().unwrap_or(&"")),
            operator if ends_in_operator(operator) => {
                if let Some(next) = words.peek()
                    && Partial::parse(next)?.is_some()
                {
                    word.push_str(next);
                    words.next();
                }
            }
            _ => {}
        }
        out.push(word);
    }
    Ok(out)
}

/// The tokens of `a - b`, when `words` is a hyphen range.
fn hyphen(words: &[&str]) -> Result<Option<Vec<Token>>, TooLarge> {
    let [low, "-", high] = words else {
        return Ok(None);
    };
    let (Some(low), Some(high)) = (Partial::parse(low)?, Partial::parse(high)?) else {
        return Ok(None);
    };
    let low = match low.parts() {
        0 => Token::Any,
        3 => comparator(Op::GreaterOrEqual, low.version()),
        _ => comparator(Op::GreaterOrEqual, Version::release(low.zeroed())),
    };
    let high = match high.parts() {
        0 => Token::Any,
        3 => comparator(Op::LessOrEqual, high.version()),
        parts => comparator(Op::Less, Version::lowest(high.next(parts)?)),
    };
    Ok(Some(vec![low, high]))
}

fn comparator(op: Op, version: Version) -> Token {
    if op == Op::GreaterOrEqual && version == Version::release([0; 3]) {
        return Token::Any;
    }
    Token::Comparators(vec![Comparator { op, version }])
}

fn between(low: Version, high: [u64; 3]) -> Token {
    Token::Comparators(vec![
        Comparator {
            op: Op::GreaterOrEqual,
            version: low,
        },
        Comparator {
            op: Op::Less,
            version: Version::lowest(high),
        },
    ])
}

fn token(word: &str) -> Result<Token, TooLarge> {
    if let Some(rest) = word.strip_prefix('^') {
        return Ok(match Partial::parse(rest)? {
            None => Token::Unreadable,
            Some(partial) => match partial.parts() {
                0 => Token::Any,
                parts => {
                    // The leftmost part that is not zero may not change; `^0.0` holds 0.0.
                    let fixed = match partial.zeroed() {
                        [0, 0, _] if parts == 3 => 3,
                        [0, _, _] if parts >= 2 => 2,
                        _ => 1,
                    };
                    between(partial.version(), partial.next(fixed)?)
                }
            },
        });
    }
    if let Some(rest) = word.strip_prefix('~') {
        let rest = rest.strip_prefix('>').unwrap_or(rest);
        return Ok(match Partial::parse(rest)? {
            None => Token::Unreadable,
            Some(partial) => match partial.parts() {
                0 => Token::Any,
                parts => between(partial.version(), partial.next(parts.min(2))?),
            },
        });
    }
    let (op, rest) = [
        (">=", Op::GreaterOrEqual),
        ("<=", Op::LessOrEqual),
        (">", Op::Greater),
        ("<", Op::Less),
    ]
    .iter()
    .find_map(|(prefix, op)| word.strip_prefix(prefix).map(|rest| (*op, rest)))
    .unwrap_or((Op::Equal, word));
    let Some(partial) = Partial::parse(rest)? else {
        return Ok(Token::Unreadable);
    };
    if partial.is_out_of_order() {
        return Ok(Token::Unreadable);
    }
    Ok(match (op, partial.parts()) {
        (op, 3) => comparator(op, partial.version()),
        (Op::Greater | Op::Less, 0) => Token::Nothing,
        (_, 0) => Token::Any,
        (Op::Greater, parts) => {
            comparator(Op::GreaterOrEqual, Version::release(partial.next(parts)?))
        }
        (Op::GreaterOrEqual, _) => {
            comparator(Op::GreaterOrEqual, Version::release(partial.zeroed()))
        }
        (Op::Less, _) => comparator(Op::Less, Version::lowest(partial.zeroed())),
        (Op::LessOrEqual, parts) => comparator(Op::Less, Version::lowest(partial.next(parts)?)),
        (Op::Equal, parts) => between(Version::release(partial.zeroed()), partial.next(parts)?),
    })
}

/// A version with one to three parts, each a number or a placeholder (`x`, `X`, `*`, or absent).
struct Partial {
    numbers: [Option<u64>; 3],
    pre: Vec<Identifier>,
}

impl Partial {
    /// Parses `text`, with any leading `v` and `=`; `Ok(None)` when it is not a version.
    fn parse(text: &str) -> Result<Option<Self>, TooLarge> {
        let mut rest = text.trim_start_matches(['v', '=']);
        let mut numbers = [None; 3];
        let mut last = 0;
        for (index, number) in numbers.iter_mut().enumerate() {
            if index > 0 {
                match rest.strip_prefix('.') {
                    Some(after) => rest = after,
                    None => break,
                }
            }
            last = index;
            if let Some(after) = rest.strip_prefix(['x', 'X', '*']) {
                rest = after;
                continue;
            }
            let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            if digits == 0 {
                return Ok(None);
            }
            *number = Some(number_of(&rest[..digits])?);
            rest = &rest[digits..];
        }
        if rest.is_empty() {
            return Ok(Some(Self {
                numbers,
                pre: Vec::new(),
            }));
        }
        if last < 2 {
            return Ok(None);
        }
        // Loose reading: the hyphen before the prerelease may be missing (`1.2.3beta`).
        let pre = match rest.strip_prefix('-') {
            Some(after) if !after.is_empty() => after,
            _ => rest,
        };
        let mut identifiers = Vec::new();
        for part in pre.split('.') {
            if part.is_empty() || !part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                return Ok(None);
            }
            // npm compares any run of digits as a number, whatever its size.
            identifiers.push(if part.chars().all(|c| c.is_ascii_digit()) {
                Identifier::Number(part.parse().unwrap_or(u64::MAX))
            } else {
                Identifier::Text(part.to_owned())
            });
        }
        Ok(Some(Self {
            numbers,
            pre: identifiers,
        }))
    }

    /// How many parts are numbers before the first placeholder.
    fn parts(&self) -> usize {
        self.numbers
            .iter()
            .take_while(|number| number.is_some())
            .count()
    }

    /// Whether a number follows a placeholder (`1.x.3`).
    fn is_out_of_order(&self) -> bool {
        self.numbers[self.parts()..].iter().any(Option::is_some)
    }

    /// The numbers before the first placeholder, and zeros after them.
    fn zeroed(&self) -> [u64; 3] {
        let parts = self.parts();
        let mut core = [0; 3];
        for (index, number) in self.numbers.iter().enumerate().take(parts) {
            core[index] = number.unwrap_or_default();
        }
        core
    }

    /// The first version after every one that shares the first `parts` numbers.
    fn next(&self, parts: usize) -> Result<[u64; 3], TooLarge> {
        let mut core = self.zeroed();
        core[parts - 1] += 1;
        if core[parts - 1] > LARGEST {
            return Err(TooLarge);
        }
        core[parts..].fill(0);
        Ok(core)
    }

    /// The version, with its prerelease when all three parts are numbers.
    fn version(&self) -> Version {
        Version {
            core: self.zeroed(),
            pre: if self.parts() == 3 {
                self.pre.clone()
            } else {
                Vec::new()
            },
        }
    }

    fn full(&self) -> Option<Version> {
        (self.parts() == 3).then(|| self.version())
    }
}

fn number_of(digits: &str) -> Result<u64, TooLarge> {
    digits
        .parse()
        .ok()
        .filter(|number| *number <= LARGEST)
        .ok_or(TooLarge)
}

/// `text` without its build parts (`+build.5`).
fn without_build(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('+') {
        let after = &rest[at + 1..];
        let build = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '.')))
            .unwrap_or(after.len());
        out.push_str(&rest[..at]);
        if build == 0 {
            out.push('+');
        }
        rest = &after[build..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::{Range, Version};

    #[test]
    fn ranges_admit_what_npm_admits() {
        let cases = [
            ("^5.8.3", "5.8.3", true),
            ("^5.8.3", "1.53.1", false),
            ("^5.8.3", "6.0.0-alpha", false),
            ("^0.2.3", "0.3.0", false),
            ("^0.0.3", "0.0.4", false),
            ("^0.0", "0.0.9", true),
            ("~1.2", "1.3.0", false),
            ("~>1.2.3", "1.2.9", true),
            ("16 || 17 - 18", "18.9.9", true),
            ("1.2.3 - 2.0.0", "2.0.1", false),
            ("1.x", "1.9.0", true),
            (">= 4.9.1 < 6", "5.0.0", true),
            (">= 4.9.1 < 6", "6.0.0", false),
            (">=1.0.0, < 2.0.0", "2.0.0", false),
            (">1", "1.9.0", false),
            ("<=1.2", "1.2.9", true),
            ("<*", "1.0.0", false),
            ("", "1.0.0", true),
            ("v1.2.3", "1.2.3+build.5", true),
            ("workspace:^1.2.0", "1.3.0", true),
            ("workspace:^1.2.0", "2.0.0", false),
            ("workspace:^", "0.0.1", true),
            ("npm:@scope/other@^2.0.0", "1.0.0", false),
            ("npm:other", "1.0.0", true),
        ];
        for (range, version, admitted) in cases {
            assert_eq!(admits(range, version), admitted, "{range:?} at {version}");
        }
    }

    /// A prerelease needs a comparator of its own alternative with the same `x.y.z`.
    #[test]
    fn a_prerelease_is_admitted_only_beside_a_prerelease_of_its_version() {
        let cases = [
            ("^2.0.0-rc.15", "1.0.5", false),
            ("^2.0.0-rc.15", "2.0.0-rc.2", false),
            ("^2.0.0-rc.15", "2.0.0-rc.16", true),
            ("^2.0.0-rc.15", "2.0.0", true),
            ("^2.0.0-rc.15", "2.1.0-rc.1", false),
            ("^18 || ^19", "19.0.0-rc.1", false),
            ("^18 || ^19.0.0-rc", "19.0.0-rc.1", true),
            (">=1.0.0", "2.0.0-beta", false),
            ("x", "2.0.0-beta", false),
            ("*", "2.0.0-beta", true),
            ("", "2.0.0-beta", true),
            (" ", "2.0.0-beta", false),
            (" ", "2.0.0", true),
        ];
        for (range, version, admitted) in cases {
            assert_eq!(admits(range, version), admitted, "{range:?} at {version}");
        }
    }

    #[test]
    fn a_tag_a_url_and_a_number_too_large_are_not_ranges() {
        for specifier in [
            "latest",
            "https://example.com/a.tgz",
            "github:owner/repo",
            "file:../a",
            "^99999999999999999999",
            ">=1.0.0,< 2.0.0",
        ] {
            assert!(Range::of(specifier).is_none(), "{specifier}");
        }
        for version in ["1.2", "x", "", "1.2.3.beta", "link:../a"] {
            assert!(Version::parse(version).is_none(), "{version}");
        }
    }

    fn admits(range: &str, version: &str) -> bool {
        let version = Version::parse(version).expect("a version");
        Range::of(range).expect(range).admits(&version)
    }
}
