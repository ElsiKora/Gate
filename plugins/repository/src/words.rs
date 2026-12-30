//! Words in text, split where a reader splits them: at a character that is no letter and no digit,
//! between a letter and a digit, and at a capital (`acmeLogo`, `ACMELogo`).

use gate_sdk::{Error, Result};
use regex::Regex;

/// How far into a file a NUL byte marks it as binary, as git decides.
const BINARY_PROBE: usize = 8000;

/// Whether `bytes` are a binary file's.
pub(crate) fn is_binary(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(BINARY_PROBE)].contains(&0)
}

/// One word to look for.
pub(crate) struct Word {
    /// The word as the folder or the options write it.
    pub(crate) written: String,
    /// The index of the name it belongs to.
    pub(crate) owner: usize,
    pattern: Regex,
}

/// The words to look for.
pub(crate) struct Words {
    words: Vec<Word>,
    /// Any of the words, whole or as a part of a longer one: most files have none.
    any: Option<Regex>,
}

/// Where a word stands: the bytes `start..end`.
struct Place {
    start: usize,
    end: usize,
    word: usize,
}

/// The words that take the same bytes of a text; the first one starts them.
pub(crate) struct Hit {
    pub(crate) start: usize,
    /// Indexes into the words, ascending, at least one.
    pub(crate) words: Vec<usize>,
}

impl Words {
    /// `written` as words, each with the index of its name.
    ///
    /// # Errors
    /// When a word has no letter and no digit, or the words are too many for one pattern.
    pub(crate) fn new(written: Vec<(String, usize)>) -> Result<Self> {
        let mut words = Vec::new();
        let mut sources = Vec::new();
        for (written, owner) in written {
            let source = source(&written).ok_or_else(|| {
                Error::config(format!(
                    "the word {written:?} has no letter and no digit; write the word that belongs to the folder"
                ))
            })?;
            let pattern = compiled(&source)?;
            sources.push(source);
            words.push(Word {
                written,
                owner,
                pattern,
            });
        }
        let any = if sources.is_empty() {
            None
        } else {
            Some(compiled(&sources.join("|"))?)
        };
        Ok(Self { words, any })
    }

    pub(crate) fn get(&self, index: usize) -> &Word {
        &self.words[index]
    }

    /// The words of `text` in its order. Of two that overlap, the one that starts first counts, and
    /// of two that start together the longer.
    pub(crate) fn hits(&self, text: &str) -> Vec<Hit> {
        if self.any.as_ref().is_none_or(|any| !any.is_match(text)) {
            return Vec::new();
        }
        let mut places: Vec<Place> = self
            .words
            .iter()
            .enumerate()
            .flat_map(|(index, word)| word.places(text, index))
            .collect();
        places.sort_by(|one, other| {
            (one.start, other.end, one.word).cmp(&(other.start, one.end, other.word))
        });

        let mut hits: Vec<Hit> = Vec::new();
        let mut taken = 0;
        for place in places {
            if place.start >= taken {
                taken = place.end;
                hits.push(Hit {
                    start: place.start,
                    words: vec![place.word],
                });
            } else if let Some(hit) = hits.last_mut()
                && hit.start == place.start
                && taken == place.end
            {
                hit.words.push(place.word);
            }
        }
        hits
    }
}

impl Word {
    /// Where the word stands in `text`; `word` is its own index.
    fn places(&self, text: &str, word: usize) -> Vec<Place> {
        let mut places = Vec::new();
        let mut from = 0;
        while let Some(found) = self.pattern.find_at(text, from) {
            let (start, end) = (found.start(), found.end());
            if starts(text, start) && splits(text, end) {
                places.push(Place { start, end, word });
                from = end;
            } else {
                from = start + text[start..].chars().next().map_or(1, char::len_utf8);
            }
        }
        places
    }
}

/// The letters and digits of `word`; a shorter name stands in too much text to be looked for.
pub(crate) fn letters(word: &str) -> usize {
    word.chars()
        .filter(|character| character.is_alphanumeric())
        .count()
}

/// The pattern of `word`: its parts, joined by nothing, by one of `-`, `_`, `.` and a space, or by
/// what the word itself has there. `None` when it has no part.
fn source(word: &str) -> Option<String> {
    let mut source = String::new();
    let mut gap = String::new();
    for (at, character) in word.char_indices() {
        if !character.is_alphanumeric() {
            gap.push(character);
            continue;
        }
        if !source.is_empty() && splits(word, at) {
            if gap.is_empty() {
                source.push_str("[-_. ]?");
            } else {
                source.push_str("(?:[-_. ]|");
                source.push_str(&regex::escape(&gap));
                source.push_str(")?");
            }
        }
        gap.clear();
        source.push_str(&regex::escape(character.encode_utf8(&mut [0; 4])));
    }
    (!source.is_empty()).then_some(source)
}

/// `source`, whatever the case.
fn compiled(source: &str) -> Result<Regex> {
    Regex::new(&format!("(?i:{source})")).map_err(|error| {
        Error::config(format!(
            "the words do not build one pattern: {error}; look for fewer or shorter words"
        ))
    })
}

/// Whether a part of a word ends before the byte `at` and another starts there; true at both ends
/// of the text.
fn splits(text: &str, at: usize) -> bool {
    let mut after = text[at..].chars();
    let (Some(previous), Some(next)) = (text[..at].chars().next_back(), after.next()) else {
        return true;
    };
    if !previous.is_alphanumeric() || !next.is_alphanumeric() {
        return true;
    }
    if previous.is_numeric() != next.is_numeric() {
        return true;
    }
    next.is_uppercase()
        && (!previous.is_uppercase() || after.next().is_some_and(char::is_lowercase))
}

/// Whether a word can start at the byte `at`: where the text splits, or after an escape, whose letters
/// are no part of the word after it: `\n`, `\r` and `\t` in a string, `%2F` in an address. Not at the
/// last letter of such an escape.
fn starts(text: &str, at: usize) -> bool {
    let bytes = text.as_bytes();
    let escape_ends = |end: usize| match &bytes[..end] {
        [.., b'%', high, low] if high.is_ascii_hexdigit() && low.is_ascii_hexdigit() => true,
        [rest @ .., b'n' | b'r' | b't'] => {
            let backslashes = rest.iter().rev().take_while(|byte| **byte == b'\\').count();
            backslashes % 2 == 1
        }
        _ => false,
    };
    let last_of_escape = at < bytes.len() && escape_ends(at + 1);
    !last_of_escape && (splits(text, at) || escape_ends(at))
}

#[cfg(test)]
mod tests {
    use super::Words;

    /// Whether `word` stands in `text`.
    fn stands(word: &str, text: &str) -> bool {
        let words = Words::new(vec![(word.to_owned(), 0)]).expect("a word");
        !words.hits(text).is_empty()
    }

    /// The words of `text`, each with the byte it starts at.
    fn hits(words: &[&str], text: &str) -> Vec<(usize, String)> {
        let written = words
            .iter()
            .enumerate()
            .map(|(name, word)| ((*word).to_owned(), name))
            .collect();
        let words = &Words::new(written).expect("words");
        words
            .hits(text)
            .iter()
            .flat_map(|hit| {
                hit.words
                    .iter()
                    .map(move |index| (hit.start, words.get(*index).written.clone()))
            })
            .collect()
    }

    #[test]
    fn a_word_starts_and_ends_where_a_reader_splits_the_text() {
        for text in [
            "acme",
            "acme.example",
            "https://www.acme.example/a",
            "help@acme.example",
            "AcmeLogo",
            "ACMELogo",
            "isAcme",
            "ACME_ID",
            "acme_id",
            "acme2",
            "4acme",
            "aCme",
            "Acme's",
            "\"title\\nacme\"",
            "?to=https%3A%2F%2Facme.example",
        ] {
            assert!(stands("acme", text), "{text}");
        }
        for text in [
            "pacmen",
            "acmeology",
            "acmeshop.example",
            "myacme",
            "acmes",
            "ac-me",
            "a cme",
            "C:\\\\nacme",
        ] {
            assert!(!stands("acme", text), "{text}");
        }
        // The last letter of an escape is no part of the word after it.
        assert!(!stands("fable", "a%2Fable"));
        assert!(!stands("nova", "\"a\\nova\""));
        assert!(stands("nova", "\"a\\\\nova\""));
        assert!(stands("nova", "\"a\\nnova\""));
        assert!(stands("acme", "100%acme and %ACME%"));
        // A `%` before an escape of a string is a percent sign.
        assert!(stands("acme", "up 50%\\nacme"));
        assert!(!stands("nova", "50%\\nova"));
    }

    #[test]
    fn the_parts_of_a_word_are_joined_by_nothing_or_by_one_character() {
        for text in [
            "paper-kite",
            "paper_kite",
            "PaperKite",
            "paperKite",
            "PAPER_KITE",
            "Paper Kite",
            "paper.kite",
            "paperkite.example",
        ] {
            assert!(stands("paper-kite", text), "{text}");
            assert!(stands("PaperKite", text), "{text}");
        }
        for text in ["paper", "kite", "paper  kite", "paper/kite", "paperkites"] {
            assert!(!stands("paper-kite", text), "{text}");
        }
        assert!(stands("paper/kite", "a/paper/kite/b"));
        assert!(stands("paper & kite", "Paper & Kite"));
        assert!(stands("b2b", "B2B-shop"));
        assert!(!stands("b2b", "ab2b"));
    }

    #[test]
    fn letters_of_another_alphabet_are_letters() {
        assert!(stands("été", "ÉTÉ 2026"));
        assert!(!stands("été", "étés"));
        assert_eq!(hits(&["acme"], "é acme"), [(3, "acme".to_owned())]);
    }

    #[test]
    fn of_two_words_that_start_together_the_longer_counts() {
        let words = ["acme", "acme-shop"];
        assert_eq!(
            hits(&words, "acme-shop and acme"),
            [(0, "acme-shop".to_owned()), (14, "acme".to_owned())]
        );
        // The longer one does not end here, so the shorter one stands.
        assert_eq!(hits(&words, "acme-shopping"), [(0, "acme".to_owned())]);
        assert_eq!(
            hits(&["acme", "Acme"], "acme"),
            [(0, "acme".to_owned()), (0, "Acme".to_owned())]
        );
    }

    #[test]
    fn a_word_without_a_letter_or_a_digit_is_a_configuration_error() {
        let error = Words::new(vec![("--".to_owned(), 0)])
            .err()
            .expect("no word");
        assert!(error.is_config());
        assert!(error.message().contains("\"--\" has no letter"), "{error}");
        assert_eq!(hits(&[], "acme"), Vec::<(usize, String)>::new());
    }
}
