//! What `gate sync` reads of a step's shell command, to choose a job's checkout. It reads plain
//! commands only: whoever asks takes the whole history for the rest.

use std::path::Path;

/// Whether `program`, a word of a command, is `gate` in any directory.
pub(super) fn is_gate(program: &str) -> bool {
    Path::new(program)
        .file_name()
        .is_some_and(|file| file == "gate")
}

/// Whether `text` calls `gate check` or `gate run` anywhere, in a quoted text too. Whatever cannot
/// be part of a program's path separates words, so it may also see a call where there is none.
pub(super) fn calls_gate(text: &str) -> bool {
    let words: Vec<&str> = text
        .split(|character: char| !(character.is_alphanumeric() || "/._-".contains(character)))
        .filter(|word| !word.is_empty())
        .collect();
    words
        .windows(2)
        .any(|pair| is_gate(pair[0]) && matches!(pair[1], "check" | "run"))
}

/// The commands of `text`, each as its words without their quotes. `None` when `text` holds a
/// comment, an expansion, an escape or a redirection, which are not read.
pub(super) fn commands(text: &str) -> Option<Vec<Vec<String>>> {
    if text.contains(['#', '$', '`', '\\', '<', '>']) {
        return None;
    }
    let mut commands = vec![Vec::new()];
    let mut word = String::new();
    let mut quote = None;
    for character in text.chars() {
        match quote {
            Some(open) if character == open => quote = None,
            Some(_) => word.push(character),
            None if matches!(character, '\'' | '"') => quote = Some(character),
            None if character.is_whitespace() || ";&|()".contains(character) => {
                end_word(&mut commands, &mut word);
                if !matches!(character, ' ' | '\t') {
                    commands.push(Vec::new());
                }
            }
            None => word.push(character),
        }
    }
    end_word(&mut commands, &mut word);
    Some(commands)
}

/// Gives the last command the word read so far, if there is one.
fn end_word(commands: &mut [Vec<String>], word: &mut String) {
    if let Some(command) = commands.last_mut()
        && !word.is_empty()
    {
        command.push(std::mem::take(word));
    }
}
