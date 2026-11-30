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
) -> Result<Vec<MovedPin>, String> {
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

/// The pin strings of the root `gate.toml`, with their byte spans, and the spans of the `[ci]` and
/// `[ci.github]` tables: an inline table's starts at its `{`.
#[derive(Deserialize)]
struct Root {
    ci: Option<Spanned<Ci>>,
}

#[derive(Deserialize)]
struct Ci {
    github: Option<Spanned<Github>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Github {
    checkout: Option<Spanned<String>>,
    cache: Option<Spanned<bool>>,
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

/// Whether the table whose span is `span` is an inline table, in any layout.
fn inline(text: &str, span: &Range<usize>) -> bool {
    text.as_bytes().get(span.start) == Some(&b'{')
}

/// Where key lines go after the line of `key`, whose value spans `value`: the offset of the next
/// line (`None` at the end of a file with no final line break), the key prefix written before
/// `key` there (indentation and dotted keys, as `github.`), and the line ending. `None` unless that
/// line holds `<prefix><key> = <value>` alone, a comment at most after it, with the value on that
/// one line and the key and its prefix bare keys.
fn anchor<'text>(
    text: &'text str,
    key: &str,
    value: &Range<usize>,
) -> Option<(Option<usize>, &'text str, &'static str)> {
    if text[value.clone()].contains('\n') {
        return None;
    }
    let line_start = text[..value.start].rfind('\n').map_or(0, |at| at + 1);
    let line_end = text[value.end..].find('\n').map(|at| value.end + at);
    let tail = text[value.end..line_end.unwrap_or(text.len())].trim();
    if !tail.is_empty() && !tail.starts_with('#') {
        return None;
    }
    let prefix = text[line_start..value.start]
        .trim_end()
        .strip_suffix('=')?
        .trim_end()
        .strip_suffix(key)?;
    let bare = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
    };
    let dotted = prefix.trim();
    if !dotted.is_empty()
        && !dotted
            .strip_suffix('.')
            .is_some_and(|parts| parts.split('.').all(|part| bare(part.trim())))
    {
        return None;
    }
    let crlf = match line_end {
        Some(at) => text[..at].ends_with('\r'),
        None => text.contains("\r\n"),
    };
    Some((
        line_end.map(|at| at + 1),
        prefix,
        if crlf { "\r\n" } else { "\n" },
    ))
}

/// `text`, the root `gate.toml`, with each pin of `moved` in place of the one it moved from: every
/// pin value (`checkout`, `cache-restore`, `cache-save`, a `uses` of `setup` or of a job's `steps`
/// or `after`) that holds `from` becomes `to`, written as a basic string; no other byte of the
/// file changes. With `cache = true`, a cache pin that `gate.toml` only defaults gets a key line of
/// its own, after the line of `checkout`, else after the line of `cache` ([`anchor`]).
///
/// # Errors
/// When the file cannot be read for its pins, no key holds a moved pin, or the keys to add have no
/// unambiguous place (an inline table, say): one sentence that says what to do, with every key and
/// value to add by hand.
pub fn take(text: &str, moved: &[MovedPin]) -> Result<String, String> {
    let root: Root = toml::from_str(text)
        .map_err(|error| format!("cannot read the pins of gate.toml: {}", error.message()))?;
    let no_table = || "gate.toml has no [ci.github] table".to_owned();
    let ci = root.ci.ok_or_else(no_table)?;
    let ci_inline = inline(text, &ci.span());
    let github = ci.into_inner().github.ok_or_else(no_table)?;
    let inline_table = ci_inline || inline(text, &github.span());
    let github = github.into_inner();
    let cache = github.cache.as_ref().is_some_and(|cache| *cache.get_ref());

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
                edits.push((value.span(), basic_string(&pin.to)));
                found = true;
            }
        }
        // Without the cache, a pin equal to a cache default is no pin of a cache key.
        let defaults = [
            ("cache-restore", &github.cache_restore, CACHE_RESTORE),
            ("cache-save", &github.cache_save, CACHE_SAVE),
        ];
        for (key, set, default) in defaults.into_iter().filter(|_| cache) {
            if set.is_none() && pin.from == default {
                added.push((key, &pin.to));
                found = true;
            }
        }
        if !found {
            return Err(format!(
                "no key of [ci.github] in gate.toml holds {}; set it to {} there by hand, then run gate sync --take-pins",
                pin.from,
                basic_string(&pin.to)
            ));
        }
    }

    if !added.is_empty() {
        let place = if inline_table {
            None
        } else {
            let after = |key: &str, value: Option<Range<usize>>| {
                value.and_then(|value| anchor(text, key, &value))
            };
            after("checkout", github.checkout.as_ref().map(Spanned::span))
                .or_else(|| after("cache", github.cache.as_ref().map(Spanned::span)))
        };
        let Some((at, prefix, eol)) = place else {
            let names = added
                .iter()
                .map(|(key, _)| *key)
                .collect::<Vec<_>>()
                .join(" and ");
            let lines = added
                .iter()
                .map(|(key, to)| format!("{key} = {}", basic_string(to)))
                .collect::<Vec<_>>()
                .join(" and ");
            return Err(format!(
                "gate.toml has no unambiguous place for {names}; add {lines} to [ci.github] by hand, then run gate sync --take-pins"
            ));
        };
        let lines = added
            .iter()
            .map(|(key, to)| format!("{prefix}{key} = {}", basic_string(to)))
            .collect::<Vec<_>>();
        let (at, lines) = match at {
            Some(at) => (
                at,
                lines.iter().map(|line| format!("{line}{eol}")).collect(),
            ),
            None => (text.len(), format!("{eol}{}", lines.join(eol))),
        };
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

    /// [`CACHE_RESTORE`] and [`CACHE_SAVE`] moved to the commit `3333...`.
    fn cache_moved() -> (String, String) {
        let commit = "55cc8345863c7cc4c66a329aec7e433d2d1c52a9";
        (
            CACHE_RESTORE.replace(commit, &"3".repeat(40)),
            CACHE_SAVE.replace(commit, &"3".repeat(40)),
        )
    }

    #[test]
    fn with_no_checkout_line_a_defaulted_cache_pin_goes_after_the_cache_line() {
        let (_, to) = cache_moved();
        // A key written with an escape is still `checkout`, but its line is no anchor; a
        // multi-line string after `cache` does not take the new key in.
        let text = format!(
            "[ci.github]\nworkflow = \"w.yml\"\n\"check\\u006Fut\" = \"{OLD}\"\ncache = true\nname = \"\"\"Gate\n#\"\"\"\n\n# the jobs\n[ci.github.jobs.a]\nname = \"A\"\n"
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
    fn a_key_line_added_at_the_end_of_a_file_with_no_final_line_break_keeps_it_so() {
        let (to, _) = cache_moved();
        let text = format!("[ci.github]\ncache = true\ncheckout = \"{OLD}\"");
        assert_eq!(
            take(&text, &moved(CACHE_RESTORE, &to)).expect("take"),
            format!("{text}\ncache-restore = \"{to}\"")
        );
    }

    #[test]
    fn an_inline_table_in_any_layout_or_no_bare_key_line_has_no_place_for_a_new_key() {
        let (restore, save) = cache_moved();
        let refusal = |names: &str, lines: &str| {
            format!(
                "gate.toml has no unambiguous place for {names}; add {lines} to [ci.github] by hand, then run gate sync --take-pins"
            )
        };
        for text in [
            format!(
                "[ci]\ngithub = {{ workflow = \"w.yml\", checkout = \"{OLD}\", cache = true }}\n"
            ),
            // TOML 1.1: an inline table over several lines, `checkout` last.
            format!(
                "[ci]\ngithub = {{\n  workflow = \"w.yml\",\n  cache = true,\n  checkout = \"{OLD}\"\n}}\n"
            ),
            // `[ci.github]` dotted inside an inline `[ci]` over several lines.
            format!("ci = {{\n  github.checkout = \"{OLD}\",\n  github.cache = true\n}}\n"),
            // `checkout` over two lines and `cache` quoted: no line holds a bare key alone.
            format!("[ci.github]\ncheckout = \"\"\"\n{OLD}\"\"\"\n\"cache\" = true\n"),
        ] {
            assert_eq!(
                take(&text, &moved(CACHE_RESTORE, &restore)).expect_err(&text),
                refusal("cache-restore", &format!("cache-restore = \"{restore}\"")),
                "{text}"
            );
        }

        // Dependabot moves both cache actions in one update: the refusal names both keys.
        let text = format!("[ci]\ngithub = {{ checkout = \"{OLD}\", cache = true }}\n");
        let both = [
            MovedPin {
                from: CACHE_RESTORE.to_owned(),
                to: restore.clone(),
            },
            MovedPin {
                from: CACHE_SAVE.to_owned(),
                to: save.clone(),
            },
        ];
        assert_eq!(
            take(&text, &both).expect_err("both"),
            refusal(
                "cache-restore and cache-save",
                &format!("cache-restore = \"{restore}\" and cache-save = \"{save}\"")
            )
        );
    }

    #[test]
    fn without_the_cache_a_cache_default_in_a_step_is_taken_as_that_step_pin_alone() {
        let (_, to) = cache_moved();
        let text = format!(
            "[ci.github]\ncheckout = \"{OLD}\"\n\n[ci.github.jobs.a]\nafter = [{{ uses = \"{CACHE_SAVE}\" }}]\n"
        );
        assert_eq!(
            take(&text, &moved(CACHE_SAVE, &to)).expect("take"),
            text.replace(CACHE_SAVE, &to)
        );
        let text = format!("[ci.github]\ncheckout = \"{OLD}\"\ncache = false\n");
        assert_eq!(
            take(&text, &moved(CACHE_SAVE, &to)).expect_err("no key"),
            format!(
                "no key of [ci.github] in gate.toml holds {CACHE_SAVE}; set it to \"{to}\" there by hand, then run gate sync --take-pins"
            )
        );
    }

    #[test]
    fn a_crlf_file_with_escaped_and_multi_line_values_keeps_its_line_endings() {
        let (to, _) = cache_moved();
        let escaped = OLD.replace('/', "\\u002F");
        let text = format!(
            "[ci.github]\r\ncheckout = \"{escaped}\"\r\ncache = true\r\nsetup = [\r\n  {{ uses = \"\"\"\r\n{OLD}\"\"\" }},\r\n  {{ uses = '''{OLD}''' }},\r\n]\r\n"
        );
        let both = [
            MovedPin {
                from: OLD.to_owned(),
                to: NEW.to_owned(),
            },
            MovedPin {
                from: CACHE_RESTORE.to_owned(),
                to: to.clone(),
            },
        ];
        assert_eq!(
            take(&text, &both).expect("take"),
            format!(
                "[ci.github]\r\ncheckout = \"{NEW}\"\r\ncache-restore = \"{to}\"\r\ncache = true\r\nsetup = [\r\n  {{ uses = \"{NEW}\" }},\r\n  {{ uses = \"{NEW}\" }},\r\n]\r\n"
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
