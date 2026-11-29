//! The action pins of the generated workflow, and `gate sync --take-pins`: a committed workflow
//! that differs from the generated text only in pins of actions `gate.toml` names or defaults (as a
//! Dependabot update leaves it) is told apart from any other difference, and its pins are written
//! into `gate.toml` in place.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::ops::Range;

use serde::Deserialize;
use toml::Spanned;

use super::github::{CACHE_RESTORE, CACHE_SAVE, restore_pin, save_pin};
use crate::config::CiGithub;

/// One pin the committed workflow moved: every line that `gate.toml`'s pin `from` generates holds
/// `to` instead.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MovedPin {
    /// The pin `gate.toml` names or defaults, as the workflow writes it:
    /// `<action>@<commit> # <release>`.
    pub from: String,
    /// The pin the committed workflow holds in its place, its release comment included.
    pub to: String,
}

impl std::fmt::Display for MovedPin {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{} -> {}", self.from, self.to)
    }
}

/// Every pin the workflow of `github` writes on a `uses:` line, as `gate.toml` names or defaults
/// it.
fn configured(github: &CiGithub) -> Vec<&str> {
    let mut pins = vec![github.checkout.as_str()];
    if github.cache {
        pins.push(restore_pin(github));
        pins.push(save_pin(github));
    }
    let steps = github.setup.iter().chain(
        github
            .jobs
            .values()
            .flat_map(|job| job.steps.iter().chain(&job.after)),
    );
    pins.extend(steps.filter_map(|step| step.uses.as_deref()));
    pins
}

/// The `uses:` value of a workflow line, with what comes before it (`        uses: ` or
/// `      - uses: `), or `None` for any other line.
fn uses_line(line: &str) -> Option<(&str, &str)> {
    let rest = line.trim_start_matches(' ');
    let rest = rest.strip_prefix("- ").unwrap_or(rest);
    let value = rest.strip_prefix("uses: ")?;
    Some((&line[..line.len() - value.len()], value.trim_end()))
}

/// A `uses:` value as `gate.toml` writes it: the pin, then ` # ` and the release when the line has
/// a comment.
fn normalized(value: &str) -> String {
    match value.split_once('#') {
        Some((pin, release)) if !release.trim().is_empty() => {
            format!("{} # {}", pin.trim_end(), release.trim())
        }
        Some((pin, _)) => pin.trim_end().to_owned(),
        None => value.to_owned(),
    }
}

/// The pins `committed` moved against `generated`, the workflow `github` writes: empty when the
/// two hold the same pins. A difference is a pin move only when the two have the same lines but
/// `uses:` lines of the same action, each holding in `generated` a pin `gate.toml` names or
/// defaults, each such pin moved to one value, at every line that holds it.
///
/// # Errors
/// On any other difference: why it is not a pin move, as a clause.
pub fn moved_pins(
    github: &CiGithub,
    generated: &str,
    committed: &str,
) -> std::result::Result<Vec<MovedPin>, String> {
    let pins = configured(github);
    let generated_lines: Vec<&str> = generated.split('\n').collect();
    let committed_lines: Vec<&str> = committed.split('\n').collect();
    if generated_lines.len() != committed_lines.len() {
        return Err(format!(
            "it has {} lines where gate sync writes {}",
            committed_lines.len(),
            generated_lines.len()
        ));
    }

    // Each generated pin that moved, with its new value and first line; each that stayed.
    let mut moved: BTreeMap<&str, (String, usize)> = BTreeMap::new();
    let mut kept: BTreeMap<&str, usize> = BTreeMap::new();
    for (index, (generated, committed)) in generated_lines.iter().zip(&committed_lines).enumerate()
    {
        let number = index + 1;
        let generated_uses = uses_line(generated);
        let committed_uses = uses_line(committed);
        if generated == committed {
            if let Some((_, value)) = generated_uses {
                kept.entry(value).or_insert(number);
            }
            continue;
        }
        let (Some((before, from)), Some((committed_before, to))) = (generated_uses, committed_uses)
        else {
            return Err(format!("line {number} differs and is not a uses: line"));
        };
        let action = from.split_once('@').map_or(from, |(action, _)| action);
        if before != committed_before || !to.starts_with(&format!("{action}@")) {
            return Err(format!(
                "line {number} differs in more than the pin of {action}"
            ));
        }
        if !pins.contains(&from) {
            return Err(format!(
                "line {number} moves {from}, which gate.toml does not name"
            ));
        }
        let to = normalized(to);
        match moved.get(from) {
            Some((first, at)) if *first != to => {
                return Err(format!(
                    "{from} moved to {first} at line {at} and to {to} at line {number}"
                ));
            }
            Some(_) => {}
            None => {
                moved.insert(from, (to, number));
            }
        }
    }

    let mut taken = Vec::new();
    for (from, (to, at)) in moved {
        if let Some(line) = kept.get(from) {
            return Err(format!(
                "{from} moved at line {at} but not at line {line}, and one key of gate.toml writes both"
            ));
        }
        if normalized(from) == to {
            continue;
        }
        crate::config::check_pinned(&to).map_err(|message| format!("line {at}: {message}"))?;
        taken.push(MovedPin {
            from: from.to_owned(),
            to,
        });
    }
    Ok(taken)
}

/// The pin strings of the root `gate.toml`, with their byte spans.
#[derive(Deserialize)]
struct Root {
    ci: Option<Ci>,
}

#[derive(Deserialize)]
struct Ci {
    github: Option<Github>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Github {
    checkout: Option<Spanned<String>>,
    cache_restore: Option<Spanned<String>>,
    cache_save: Option<Spanned<String>>,
    #[serde(default)]
    setup: Vec<Step>,
    #[serde(default)]
    jobs: BTreeMap<String, Job>,
}

#[derive(Deserialize)]
struct Job {
    #[serde(default)]
    steps: Vec<Step>,
    #[serde(default)]
    after: Vec<Step>,
}

#[derive(Deserialize)]
struct Step {
    uses: Option<Spanned<String>>,
}

/// A TOML basic string holding `text`.
fn basic_string(text: &str) -> String {
    let mut quoted = String::from("\"");
    for character in text.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            control if control.is_control() => {
                let _ = write!(quoted, "\\u{:04X}", u32::from(control));
            }
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}

/// The span of a string value's literal, its quotes included.
fn literal(text: &str, span: Range<usize>) -> Range<usize> {
    let quoted = |at: usize| matches!(text.as_bytes().get(at), Some(b'"' | b'\''));
    if quoted(span.start) || span.start == 0 || !quoted(span.start - 1) {
        span
    } else {
        span.start - 1..span.end + 1
    }
}

/// Where a key `[ci.github]` lacks goes, with the key prefix to write before it: after the line of
/// `checkout` (its span `checkout`), with the prefix written before `checkout` there, when that
/// line holds the key alone; else at the end of the `[ci.github]` table, before the next header or
/// the end of the file, with none. `None` when neither is a place: an inline table, say.
fn insertion(text: &str, checkout: &Range<usize>) -> Option<(usize, String)> {
    let line_start = text[..checkout.start].rfind('\n').map_or(0, |at| at + 1);
    let line_end = text[checkout.end..]
        .find('\n')
        .map_or(text.len(), |at| checkout.end + at);
    let tail = text[checkout.end..line_end].trim();
    let key = text[line_start..checkout.start]
        .trim_end()
        .strip_suffix('=')
        .map(str::trim_end);
    let prefix = key.and_then(|key| {
        ["checkout", "\"checkout\"", "'checkout'"]
            .iter()
            .find_map(|name| key.strip_suffix(name))
    });
    if let Some(prefix) = prefix
        && (tail.is_empty() || tail.starts_with('#'))
        && !prefix.contains(['{', '[', ',', '"', '\''])
    {
        let at = (line_end + 1).min(text.len());
        return Some((at, prefix.to_owned()));
    }

    let mut offset = 0;
    let mut end = None;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            if end.is_some() {
                break;
            }
            let header = trimmed
                .split('#')
                .next()
                .unwrap_or_default()
                .replace(' ', "");
            if header == "[ci.github]" {
                end = Some(offset + line.len());
            }
        } else if end.is_some() && !trimmed.is_empty() && !trimmed.starts_with('#') {
            end = Some(offset + line.len());
        }
        offset += line.len();
    }
    end.map(|at| (at, String::new()))
}

/// `text`, the root `gate.toml`, with each pin of `moved` in place of the one it moved from: every
/// pin value (`checkout`, `cache-restore`, `cache-save`, a `uses` of `setup` or of a job's `steps`
/// or `after`) that holds `from` becomes `to`, written as a basic string; no other byte of the
/// file changes. A cache pin that `gate.toml` only defaults gets a key line of its own.
///
/// # Errors
/// When the file cannot be read for its pins, no key holds a moved pin, or a key to add has no
/// unambiguous place: one sentence that says what to do, with the key and value to add by hand.
pub fn take(text: &str, moved: &[MovedPin]) -> std::result::Result<String, String> {
    let root: Root = toml::from_str(text)
        .map_err(|error| format!("cannot read the pins of gate.toml: {}", error.message()))?;
    let github = root
        .ci
        .and_then(|ci| ci.github)
        .ok_or_else(|| "gate.toml has no [ci.github] table".to_owned())?;

    let steps = github.setup.iter().chain(
        github
            .jobs
            .values()
            .flat_map(|job| job.steps.iter().chain(&job.after)),
    );
    let values: Vec<&Spanned<String>> = github
        .checkout
        .iter()
        .chain(&github.cache_restore)
        .chain(&github.cache_save)
        .chain(steps.filter_map(|step| step.uses.as_ref()))
        .collect();

    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    let mut added: Vec<(&str, &str)> = Vec::new();
    for pin in moved {
        let mut found = false;
        for value in &values {
            if value.get_ref() == &pin.from {
                edits.push((literal(text, value.span()), basic_string(&pin.to)));
                found = true;
            }
        }
        for (key, set, default) in [
            ("cache-restore", &github.cache_restore, CACHE_RESTORE),
            ("cache-save", &github.cache_save, CACHE_SAVE),
        ] {
            if set.is_none() && pin.from == default {
                added.push((key, &pin.to));
                found = true;
            }
        }
        if !found {
            return Err(format!(
                "no key of [ci.github] in gate.toml holds {}; set the pin there by hand, then run gate sync",
                pin.from
            ));
        }
    }

    if let Some((key, to)) = added.first() {
        let place = github
            .checkout
            .as_ref()
            .and_then(|value| insertion(text, &literal(text, value.span())));
        let Some((at, prefix)) = place else {
            return Err(format!(
                "gate.toml has no unambiguous place for {key}; add {key} = {} to [ci.github] by hand, then run gate sync",
                basic_string(to)
            ));
        };
        let mut lines = String::new();
        if !text[..at].ends_with('\n') && at > 0 {
            lines.push('\n');
        }
        for (key, to) in &added {
            let _ = writeln!(lines, "{prefix}{key} = {}", basic_string(to));
        }
        edits.push((at..at, lines));
    }

    edits.sort_by_key(|(span, _)| std::cmp::Reverse(span.start));
    let mut edited = text.to_owned();
    for (span, replacement) in edits {
        edited.replace_range(span, &replacement);
    }
    Ok(edited)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "actions/checkout@1111111111111111111111111111111111111111 # v1.0.0";
    const NEW: &str = "actions/checkout@2222222222222222222222222222222222222222 # v1.1.0";

    fn moved(from: &str, to: &str) -> Vec<MovedPin> {
        vec![MovedPin {
            from: from.to_owned(),
            to: to.to_owned(),
        }]
    }

    #[test]
    fn a_taken_pin_changes_only_its_values_and_keeps_comments_and_order() {
        let text = format!(
            "# The repository's configuration.\n[gate]\nversion = \"0.0.0\"\n\n[ci.github] # the workflow\nworkflow = \".github/workflows/gate.yml\"\ncheckout = '{OLD}'   # pinned\n\n[ci.github.jobs.a]\nname = \"A\"\nsteps = [ {{ uses = \"{OLD}\" }} ]  # same action\n"
        );
        let edited = take(&text, &moved(OLD, NEW)).expect("take");
        let expected = text
            .replace(&format!("'{OLD}'"), &format!("\"{NEW}\""))
            .replace(&format!("\"{OLD}\""), &format!("\"{NEW}\""));
        assert_eq!(edited, expected);
    }

    #[test]
    fn a_defaulted_cache_pin_goes_after_the_checkout_line_with_its_prefix() {
        let to = CACHE_RESTORE.replace("55cc8345863c7cc4c66a329aec7e433d2d1c52a9", &"3".repeat(40));
        let text = format!(
            "[ci]\ngithub.workflow = \"w.yml\"\ngithub.checkout = \"{OLD}\" # pinned\ngithub.cache = true\n"
        );
        assert_eq!(
            take(&text, &moved(CACHE_RESTORE, &to)).expect("dotted"),
            format!(
                "[ci]\ngithub.workflow = \"w.yml\"\ngithub.checkout = \"{OLD}\" # pinned\ngithub.cache-restore = \"{to}\"\ngithub.cache = true\n"
            )
        );
    }

    #[test]
    fn a_defaulted_cache_pin_with_no_checkout_line_goes_at_the_end_of_the_table() {
        let to = CACHE_SAVE.replace("55cc8345863c7cc4c66a329aec7e433d2d1c52a9", &"4".repeat(40));
        // A key written with an escape is still `checkout`, but its line is no anchor.
        let text = format!(
            "[ci.github]\nworkflow = \"w.yml\"\n\"check\\u006Fut\" = \"{OLD}\"\ncache = true\n\n# the jobs\n[ci.github.jobs.a]\nname = \"A\"\n"
        );
        assert_eq!(
            take(&text, &moved(CACHE_SAVE, &to)).expect("take"),
            text.replace(
                "cache = true\n",
                &format!("cache = true\ncache-save = \"{to}\"\n")
            )
        );
    }

    #[test]
    fn an_inline_ci_github_table_has_no_place_for_a_new_key() {
        let to = CACHE_RESTORE.replace("55cc8345863c7cc4c66a329aec7e433d2d1c52a9", &"3".repeat(40));
        let text = format!(
            "[ci]\ngithub = {{ workflow = \"w.yml\", checkout = \"{OLD}\", cache = true }}\n"
        );
        assert_eq!(
            take(&text, &moved(CACHE_RESTORE, &to)).expect_err("inline"),
            format!(
                "gate.toml has no unambiguous place for cache-restore; add cache-restore = \"{to}\" to [ci.github] by hand, then run gate sync"
            )
        );
    }

    #[test]
    fn a_uses_line_and_its_comment_are_read_as_the_workflow_writes_them() {
        assert_eq!(
            uses_line("        uses: a/b@c # v1  "),
            Some(("        uses: ", "a/b@c # v1"))
        );
        assert_eq!(
            uses_line("      - uses: a/b@c"),
            Some(("      - uses: ", "a/b@c"))
        );
        assert_eq!(uses_line("        run: uses: x"), None);
        assert_eq!(normalized("a/b@c   #   v2.0.0"), "a/b@c # v2.0.0");
        assert_eq!(normalized("a/b@c"), "a/b@c");
    }
}
