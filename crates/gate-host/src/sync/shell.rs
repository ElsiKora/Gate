//! What `gate sync` reads of a step's shell command, to see whether it starts `gate`.

/// The simple commands of `text`, each as its words without their quotes. It splits as `sh` does at
/// spaces, at the operators `;`, `&` and `|`, at parentheses and at line ends, and keeps what a
/// quote or a backslash protects. It expands nothing: `$RULE` stays as it is written. A quote that
/// does not end takes the rest.
pub(super) fn commands(text: &str) -> Vec<Vec<String>> {
    let mut commands = vec![Vec::new()];
    // `None` between two words: `''` is a word too.
    let mut word: Option<String> = None;
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        match character {
            '\'' => {
                let word = word.get_or_insert_default();
                word.extend(characters.by_ref().take_while(|next| *next != '\''));
            }
            '"' => {
                let word = word.get_or_insert_default();
                while let Some(next) = characters.next() {
                    match next {
                        '"' => break,
                        '\\' => word.extend(characters.next()),
                        _ => word.push(next),
                    }
                }
            }
            '\\' => match characters.next() {
                // The line goes on.
                None | Some('\n') => {}
                Some(next) => word.get_or_insert_default().push(next),
            },
            ';' | '&' | '|' | '(' | ')' | '\n' => {
                end(&mut commands, &mut word);
                commands.push(Vec::new());
            }
            _ if character.is_whitespace() => end(&mut commands, &mut word),
            _ => word.get_or_insert_default().push(character),
        }
    }
    end(&mut commands, &mut word);
    commands.retain(|words| !words.is_empty());
    commands
}

/// Ends the word being read, if there is one: the last command gets it.
fn end(commands: &mut [Vec<String>], word: &mut Option<String>) {
    if let (Some(command), Some(word)) = (commands.last_mut(), word.take()) {
        command.push(word);
    }
}

#[cfg(test)]
mod tests {
    use super::commands;

    #[test]
    fn words_lose_their_quotes_and_operators_split_commands() {
        for (text, expected) in [
            ("bin/gate check", vec![vec!["bin/gate", "check"]]),
            (
                "gate check --rule 'git/*' --rule=\"a/b\"",
                vec![vec!["gate", "check", "--rule", "git/*", "--rule=a/b"]],
            ),
            (
                "cd a&&gate check | tee 'a; b'; echo \"it's\"",
                vec![
                    vec!["cd", "a"],
                    vec!["gate", "check"],
                    vec!["tee", "a; b"],
                    vec!["echo", "it's"],
                ],
            ),
            (
                "a \\\n  b\\ c '' \"\\\"\"",
                vec![vec!["a", "b c", "", "\""]],
            ),
            (
                "gate check --rule \"$RULE\"\n(b)",
                vec![vec!["gate", "check", "--rule", "$RULE"], vec!["b"]],
            ),
            ("a 'b c", vec![vec!["a", "b c"]]),
            (" ; ", vec![]),
        ] {
            assert_eq!(commands(text), expected, "{text}");
        }
    }
}
