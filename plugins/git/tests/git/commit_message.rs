use gate_sdk::Finding;

use crate::repo::Repo;

/// The aspects `git/commit-message` reports for `message` with `options`.
fn aspects(message: Option<&str>, options: &str) -> Vec<String> {
    findings(message, options)
        .iter()
        .map(|finding| finding.aspect.clone())
        .collect()
}

fn findings(message: Option<&str>, options: &str) -> Vec<Finding> {
    let mut repo = Repo::default();
    let root = repo.commit(&[], "init", &[("README.md", Some("# r\n"))]);
    repo.set_ref("refs/heads/main", &root);
    repo.set_hook(true);
    repo.set_message(message);
    repo.check("commit-message", "{}", options).expect("runs")
}

const GOOD: &str = "feat(core): add the thing\n\nThe body says why.\n\nCloses #12\nBREAKING CHANGE: the old call is gone\n";

#[test]
fn a_conventional_message_passes_every_check() {
    assert_eq!(aspects(Some(GOOD), "{}"), Vec::<String>::new());
    let limits = [
        // header at 100, subject at 80, scope at 30
        format!("refactor({}): {}", "s".repeat(8), "a".repeat(80)),
        format!("feat({}): add the thing", "a".repeat(30)),
        // subject at 3, several scopes, a quoted capital, an ellipsis is no full stop
        "feat(core): add".to_owned(),
        "feat(core, api/web): add the thing".to_owned(),
        "feat(core): add the `README` file".to_owned(),
        // a long body line with a URL
        format!(
            "fix(core): mend the link\n\nSee https://example.test/{} for it.",
            "p".repeat(100)
        ),
    ];
    for message in &limits {
        assert_eq!(
            aspects(Some(message), "{}"),
            Vec::<String>::new(),
            "{message}"
        );
    }
}

#[test]
fn each_header_type_and_scope_check_fails_as_the_reference_fails_it() {
    let cases: Vec<(String, &str, Vec<&str>)> = vec![
        (
            "feat(core): add the thing ".to_owned(),
            "{}",
            vec!["header-trim"],
        ),
        (
            format!("refactor({}): {}", "s".repeat(15), "a".repeat(80)),
            "{}",
            vec!["header-max-length"],
        ),
        (
            "fix(core): add x y".to_owned(),
            r#"{"header-min-length": 20}"#,
            vec!["header-min-length"],
        ),
        (
            "feat(core): add the Thing".to_owned(),
            "{}",
            vec!["header-case", "subject-case"],
        ),
        (
            "feat(core): add the thing.".to_owned(),
            "{}",
            vec!["header-full-stop", "subject-full-stop"],
        ),
        (
            "feat(core): add the thing...".to_owned(),
            "{}",
            vec!["header-full-stop"],
        ),
        ("(core): add the thing".to_owned(), "{}", vec!["type-empty"]),
        (
            "FEAT(core): add the thing".to_owned(),
            "{}",
            vec!["header-case", "type-case", "type-enum"],
        ),
        (
            "feature(core): add the thing".to_owned(),
            "{}",
            vec!["type-enum"],
        ),
        ("feat: add the thing".to_owned(), "{}", vec!["scope-empty"]),
        (
            "feat(Core): add the thing".to_owned(),
            "{}",
            vec!["header-case", "scope-case"],
        ),
        (
            format!("feat({}): add the thing", "a".repeat(31)),
            "{}",
            vec!["scope-max-length"],
        ),
    ];
    for (message, options, expected) in &cases {
        assert_eq!(aspects(Some(message), options), *expected, "{message:?}");
    }
}

#[test]
fn a_header_without_the_form_is_one_finding_that_says_so() {
    let found = findings(Some("wip"), "{}");
    let parts: Vec<&Finding> = found
        .iter()
        .filter(|finding| finding.aspect.ends_with("-empty"))
        .collect();
    assert_eq!(parts.len(), 1, "{found:?}");
    assert_eq!(parts[0].aspect, "type-empty");
    assert_eq!(
        parts[0].message,
        "the header \"wip\" does not have the form <type>(<scope>): <subject>"
    );
    // A header with the form and an empty part still names the part.
    assert_eq!(
        findings(Some("feat(core): "), "{}")
            .iter()
            .map(|finding| (finding.aspect.as_str(), finding.message.as_str()))
            .filter(|(aspect, _)| aspect.ends_with("-empty"))
            .collect::<Vec<_>>(),
        [(
            "subject-empty",
            "the header \"feat(core): \" has no subject"
        )]
    );
}

#[test]
fn each_subject_body_and_footer_check_fails_as_the_reference_fails_it() {
    let long_body = format!("{}.", "b".repeat(100));
    let cases: Vec<(String, &str, Vec<&str>)> = vec![
        (
            "feat(core): ".to_owned(),
            "{}",
            vec!["header-trim", "subject-empty"],
        ),
        (
            "feat(core) add the thing".to_owned(),
            "{}",
            vec!["type-empty"],
        ),
        (
            "feat(core): ab".to_owned(),
            "{}",
            vec!["subject-min-length"],
        ),
        (
            format!("feat(core): {}", "a".repeat(81)),
            "{}",
            vec!["subject-max-length"],
        ),
        // JavaScript's length: the emoji is two UTF-16 code units.
        (
            format!("feat(core): {}\u{1F600}", "a".repeat(79)),
            "{}",
            vec!["subject-max-length"],
        ),
        (
            "feat(core): add the thing\nThe body.".to_owned(),
            "{}",
            vec!["body-leading-blank"],
        ),
        (
            format!("feat(core): add the thing\n\n{long_body}"),
            "{}",
            vec!["body-max-line-length"],
        ),
        (
            "feat(core): add the thing\n\nThe body".to_owned(),
            "{}",
            vec!["body-full-stop"],
        ),
        (
            "feat(core): add the thing\n\nThe body.\nCloses #12".to_owned(),
            "{}",
            vec!["footer-leading-blank"],
        ),
        (
            format!(
                "feat(core): add the thing\n\nThe body.\n\nRefs #1 {}",
                "f".repeat(100)
            ),
            "{}",
            vec!["footer-max-line-length"],
        ),
        (
            "fix(core): add the thing".to_owned(),
            r#"{"types": ["feat"]}"#,
            vec!["type-enum"],
        ),
    ];
    for (message, options, expected) in &cases {
        assert_eq!(aspects(Some(message), options), *expected, "{message:?}");
    }
}

#[test]
fn the_findings_say_what_is_wrong_and_name_the_header() {
    let found = findings(Some("feature(core): add the thing"), "{}");
    assert_eq!(found.len(), 1);
    assert_eq!(
        found[0].message,
        "type feature is not a commit type; the commit types: feat, fix, docs, style, refactor, \
         perf, test, build, ci, chore, revert, wip"
    );
    assert_eq!(
        found[0].target.as_deref(),
        Some("feature(core): add the thing")
    );
    assert_eq!(found[0].location, None);

    let short = findings(Some("ci(a): x"), "{}");
    let messages: Vec<(&str, &str)> = short
        .iter()
        .map(|finding| (finding.aspect.as_str(), finding.message.as_str()))
        .collect();
    assert_eq!(
        messages,
        [
            (
                "header-min-length",
                "the header is 8 characters long, shorter than header-min-length 10"
            ),
            (
                "subject-min-length",
                "the subject is 1 characters long, shorter than subject-min-length 3"
            ),
        ]
    );
}

#[test]
fn the_warning_checks_are_aspects_of_their_own() {
    let info = gate_sdk::describe(&git::PLUGIN);
    let rule = info
        .rules
        .iter()
        .find(|rule| rule.name == "commit-message")
        .expect("declared");
    for aspect in ["header-min-length", "scope-max-length"] {
        assert!(rule.aspects.iter().any(|known| known == aspect), "{aspect}");
    }
    assert_eq!(rule.aspects.len(), 23);
    assert_eq!(
        aspects(Some(&format!("feat({}): add x", "a".repeat(31))), "{}"),
        ["scope-max-length"]
    );
}

#[test]
fn comment_lines_and_the_scissors_section_are_not_part_of_the_message() {
    let edited = format!(
        "feat(core): add the thing\n\nThe body says why.\n\n# Please enter the commit message for your changes.\n# {}\n#\n# On branch feature/x\n",
        "c".repeat(120)
    );
    assert_eq!(aspects(Some(&edited), "{}"), Vec::<String>::new());

    let verbose = format!(
        "fix(core): mend the thing\n# ------------------------ >8 ------------------------\n# Do not modify or remove the line above.\ndiff --git a/x b/x\n+{}\n",
        "d".repeat(120)
    );
    assert_eq!(aspects(Some(&verbose), "{}"), Vec::<String>::new());

    // Without the comment filter, the second line would not be blank.
    let commented = "feat(core): add the thing\n# a note\n\nThe body.";
    assert_eq!(aspects(Some(commented), "{}"), ["body-leading-blank"]);

    assert_eq!(
        aspects(Some("# only a comment\n# and another\n"), "{}"),
        Vec::<String>::new()
    );
}

#[test]
fn a_run_without_a_message_or_with_a_blank_one_checks_nothing() {
    assert_eq!(aspects(None, "{}"), Vec::<String>::new());
    assert_eq!(aspects(Some(""), "{}"), Vec::<String>::new());
    assert_eq!(aspects(Some(" \n\n"), "{}"), Vec::<String>::new());
}

#[test]
fn merges_reverts_fixups_and_releases_are_not_checked() {
    for message in [
        "Merge branch 'feature/x' into main",
        "Merge pull request #3 from someone/branch",
        "Merge tag 'v1.0.0'",
        "Merge remote-tracking branch 'origin/main'",
        "Revert \"feat(core): add the thing\"\n\nThis reverts commit abc.",
        "fixup! feat(core): add the thing",
        "squash! feat(core): add the thing",
        "amend! feat(core): add the thing",
        "chore(release): 1.2.0 [skip ci]",
        "v1.2.3",
        "Merged in feature/x (pull request #3)",
        "Automatic merge from release",
        "Auto-merged one into two",
    ] {
        assert_eq!(
            aspects(Some(message), "{}"),
            Vec::<String>::new(),
            "{message}"
        );
    }
    // Close to an ignored form, but not one.
    assert_eq!(
        aspects(Some("Merging things in"), "{}"),
        ["header-case", "type-empty"]
    );
    assert_eq!(
        aspects(Some("chore(Release): 1.2"), "{}"),
        ["header-case", "scope-case"]
    );
    assert_eq!(
        aspects(Some("chore(Release): 1.2.0"), "{}"),
        Vec::<String>::new()
    );
}

#[test]
fn a_default_ignore_reads_the_header_only() {
    // A body line in each form the reference finds at the start of any line.
    for line in [
        "Merge this into that",
        "Merge branch 'feature/x'",
        "Merge pull request #3 from someone/branch",
        "Merge tag 'v1.0.0'",
    ] {
        let message = format!("update things\n\n{line}");
        assert!(
            aspects(Some(&message), "{}").contains(&"type-empty".to_owned()),
            "{message}"
        );
        assert_eq!(aspects(Some(line), "{}"), Vec::<String>::new(), "{line}");
    }
    // A merge header wrapped before its `into`.
    assert!(aspects(Some("Merge a long name\ninto main"), "{}").contains(&"type-empty".to_owned()));
    // In the message being written, git may drop a comment or blank line above the header.
    for message in [
        "# a comment\nfixup! feat(core): add the thing",
        "\nfixup! feat(core): add the thing",
        "# a comment\n\nMerge branch 'feature/x'",
        "# a comment\n\nMerge pull request #3 from someone/branch",
    ] {
        assert_eq!(
            aspects(Some(message), "{}"),
            Vec::<String>::new(),
            "{message}"
        );
    }
}

#[test]
fn the_options_are_checked() {
    let mut repo = Repo::default();
    let root = repo.commit(&[], "init", &[("README.md", Some("# r\n"))]);
    repo.set_ref("refs/heads/main", &root);
    repo.set_message(Some(GOOD));
    let error = repo
        .check("commit-message", "{}", r#"{"type-enum": ["feat"]}"#)
        .expect_err("unknown option");
    assert!(
        error.message().contains("unknown field `type-enum`"),
        "{error}"
    );
}

/// A policy written as one header expression: eleven types, an optional lower-case scope or
/// comma-separated scopes of `[a-z0-9-]`, an optional `!`, then `: ` and a subject. Merges and
/// `Revert "..."` are skipped by its own ignores, and nothing else is.
const HEADER_POLICY: &str = r#"{
    "types": ["build", "chore", "ci", "docs", "feat", "fix", "perf", "refactor", "revert", "style", "test"],
    "header-pattern": "^(?<type>\\w*)(?:\\((?<scope>[a-z0-9-]+(?:,[a-z0-9-]+)*)\\))?!?: (?<subject>.+)$",
    "ignores": ["^Merge ", "^Revert \""],
    "default-ignores": false,
    "header-max-length": 0, "header-min-length": 0, "scope-max-length": 0,
    "subject-max-length": 0, "subject-min-length": 0,
    "body-max-line-length": 0, "footer-max-line-length": 0
}"#;

/// The aspects the policy keeps on; it turns the others off with `levels`.
const POLICY_ASPECTS: &[&str] = &[
    "header-trim",
    "header-max-length",
    "header-min-length",
    "type-empty",
    "type-case",
    "type-enum",
    "scope-case",
    "subject-empty",
];

/// Whether `message` passes the policy.
fn passes_policy(message: &str) -> bool {
    aspects(Some(message), HEADER_POLICY)
        .iter()
        .all(|aspect| !POLICY_ASPECTS.contains(&aspect.as_str()))
}

#[test]
fn a_header_pattern_with_its_own_ignores_gives_the_policy_s_verdicts() {
    let long = format!("feat(a,b,c): {}", "word ".repeat(30).trim_end());
    let cases: [(&str, bool); 30] = [
        ("feat: add x", true),
        ("feat(core): add x", true),
        ("feat(a,b): add x", true),
        ("feat(a-1)!: add x", true),
        ("refactor!: drop x", true),
        (long.as_str(), true),
        ("feat: Add X.", true),
        ("feat: x\nbody without a blank line", true),
        ("# a comment\nfeat: add x", true),
        ("\n\nfeat: add x", true),
        ("Merge branch 'x'", true),
        ("Merge tag 'v1'", true),
        ("Merge commit 'abc'", true),
        ("Merge x", true),
        ("Revert \"feat: x\"", true),
        ("chore(release): 1.2.3 and more", true),
        // The reference reads the blank line after the comment as the header, as commitlint
        // does; a policy that skips blank lines would pass it.
        ("# a comment\n\nfeat: add x", false),
        ("Feat: add x", false),
        ("wip: add x", false),
        ("feat(Core): add x", false),
        ("feat:add x", false),
        ("feat: ", false),
        (" feat: add x", false),
        ("feat(a_b): add x", false),
        ("feat(a/b): add x", false),
        ("feat(a b): add x", false),
        ("feat(): add x", false),
        ("fixup! feat: x", false),
        ("squash! feat: x", false),
        ("Reapply \"feat: x\"", false),
    ];
    for (message, passes) in cases {
        assert_eq!(passes_policy(message), passes, "{message:?}");
    }
    // The header pattern alone decides the header, a breaking `!` included.
    assert!(passes_policy("feat(a)!: add x"));
    assert!(!passes_policy("feat(a_b)!: add x"));
}

#[test]
fn a_header_pattern_reads_word_characters_as_ascii() {
    // Only an ASCII `\w` refuses the scope `é`; a Unicode one would read it as a word.
    let word_scope =
        r#"{"header-pattern": "^(?<type>\\w+)(?:\\((?<scope>\\w+)\\))?: (?<subject>.+)$"}"#;
    let ascii = aspects(Some("feat(e): add the thing"), word_scope);
    assert!(!ascii.contains(&"type-empty".to_owned()), "{ascii:?}");
    let accented = aspects(Some("feat(\u{e9}): add the thing"), word_scope);
    assert!(accented.contains(&"type-empty".to_owned()), "{accented:?}");
}

#[test]
fn an_ignore_is_searched_in_the_whole_message_and_its_caret_anchors_at_the_start() {
    let message = "wip x\n\nWIP";
    let checked = aspects(Some(message), "{}");
    assert!(checked.contains(&"type-empty".to_owned()), "{checked:?}");
    // `WIP` in the body skips the message: the whole message is searched.
    assert_eq!(
        aspects(Some(message), r#"{"ignores": ["WIP"]}"#),
        Vec::<String>::new()
    );
    // `^` anchors at the start of the message, not at each line.
    let start = r#"{"ignores": ["^WIP"]}"#;
    assert_eq!(aspects(Some("WIP x"), start), Vec::<String>::new());
    assert_eq!(aspects(Some(message), start), checked);
}

#[test]
fn without_the_default_ignores_a_fixup_is_checked() {
    assert_eq!(aspects(Some("fixup! x"), "{}"), Vec::<String>::new());
    assert_eq!(
        aspects(Some("fixup! x"), r#"{"default-ignores": false}"#),
        ["header-min-length", "type-empty"]
    );
    // The repository's own ignores are added to the defaults.
    assert_eq!(
        aspects(Some("Merge x"), r#"{"ignores": ["^Merge "]}"#),
        Vec::<String>::new()
    );
    assert_eq!(
        aspects(Some("fixup! x"), r#"{"ignores": ["^Merge "]}"#),
        Vec::<String>::new()
    );
}

#[test]
fn a_header_pattern_or_an_ignore_that_cannot_work_fails_closed() {
    let mut repo = Repo::default();
    let root = repo.commit(&[], "init", &[("README.md", Some("# r\n"))]);
    repo.set_ref("refs/heads/main", &root);
    repo.set_message(Some(GOOD));
    for (options, expected) in [
        (
            r#"{"header-pattern": "("}"#,
            "git/commit-message header-pattern \"(\" is not a valid regular expression; write a \
             JavaScript regular expression without lookaround or backreferences, with the named \
             groups type, scope and subject",
        ),
        (
            r#"{"header-pattern": "^(?<kind>\\w+): (?<subject>.+)$"}"#,
            "git/commit-message header-pattern \"^(?<kind>\\\\w+): (?<subject>.+)$\" has no group \
             named type; write a JavaScript regular expression without lookaround",
        ),
        (
            r#"{"header-pattern": "^(\\w+): (.+)$"}"#,
            "has no group named type",
        ),
        (
            r#"{"ignores": ["["]}"#,
            "git/commit-message ignores \"[\" has a [ whose class is not closed, which the rule \
             does not read",
        ),
        (
            r#"{"header-pattern": "^(?<type>\\w+)(?=:): (?<subject>.+)$"}"#,
            "has a lookaround (?=, (?!, (?<= or (?<!, which the rule does not read",
        ),
        (
            r#"{"ignores": ["(a)\\1"]}"#,
            "has the backreference or octal escape \\1",
        ),
    ] {
        let error = repo
            .check("commit-message", "{}", options)
            .expect_err(options);
        assert!(error.message().contains(expected), "{options}: {error}");
        assert!(error.is_config(), "a configuration error: {options}");
    }
}

/// A policy that refuses an AI co-author trailer, in either case of its token.
const NO_AGENT: &str = r#"{"prohibited-trailers": ["^[Cc]o-[Aa]uthored-[Bb]y: .*\\b[Aa]gent\\b"]}"#;

/// The trailers `git/commit-message` refuses in `message` under `options`.
fn refused(message: &str, options: &str) -> Vec<String> {
    findings(Some(message), options)
        .into_iter()
        .filter(|finding| finding.aspect == "prohibited-trailers")
        .filter_map(|finding| finding.target)
        .collect()
}

#[test]
fn a_prohibited_trailer_in_the_trailer_block_fails_and_is_named() {
    let message = "feat(core): add the thing\n\nThe body says why.\n\nReviewed-by: A Person\nCo-Authored-By: Example Agent\n";
    let found: Vec<_> = findings(Some(message), NO_AGENT)
        .into_iter()
        .filter(|finding| finding.aspect == "prohibited-trailers")
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0].message,
        "the trailer \"Co-Authored-By: Example Agent\" is prohibited: it matches \
         prohibited-trailers \"^[Cc]o-[Aa]uthored-[Bb]y: .*\\\\b[Aa]gent\\\\b\""
    );
    assert_eq!(
        found[0].target.as_deref(),
        Some("Co-Authored-By: Example Agent")
    );
    // Each refused trailer is a finding of its own, and an ignored message is checked too.
    let two = "fixup! feat(core): add the thing\n\nCo-authored-by: Example Agent\nCo-authored-by: Other Agent\n";
    assert_eq!(
        aspects(Some(two), NO_AGENT),
        ["prohibited-trailers", "prohibited-trailers"]
    );
    // A comment line in the block is not part of it: kept, it would be prose, and the block no
    // trailer block. A trailing old-style Conflicts: block is not part of the message, as in git.
    for message in [
        "feat(core): add the thing\n\nThe body says why.\n\nCo-authored-by: Example Agent\n# a note\nReviewed-by: A Person\n",
        "feat(core): add the thing\n\nThe body says why.\n\nCo-authored-by: Example Agent\n\nConflicts:\n\tsrc/a.rs\n\tsrc/b.rs\n",
    ] {
        assert_eq!(
            refused(message, NO_AGENT),
            ["Co-authored-by: Example Agent"],
            "{message:?}"
        );
    }
}

#[test]
fn the_same_text_outside_the_trailer_block_passes() {
    for message in [
        // A paragraph above the last.
        "feat(core): add the thing\n\nCo-authored-by: Example Agent\n\nThe body says why.\n",
        // The last paragraph, but with prose in it, so not a trailer block.
        "feat(core): add the thing\n\nThe body says why.\nCo-authored-by: Example Agent\n",
        // The title.
        "Co-authored-by: Example Agent\n",
    ] {
        assert_eq!(
            refused(message, NO_AGENT),
            Vec::<String>::new(),
            "{message:?}"
        );
    }
}

#[test]
fn a_trailer_no_pattern_matches_passes() {
    let message = "feat(core): add the thing\n\nThe body says why.\n\nSigned-off-by: A Person\nCo-authored-by: Another Person\nAgent: none\n";
    assert_eq!(refused(message, NO_AGENT), Vec::<String>::new());
    // Without the option nothing is refused.
    let agent =
        "feat(core): add the thing\n\nThe body says why.\n\nCo-authored-by: Example Agent\n";
    assert_eq!(refused(agent, "{}"), Vec::<String>::new());
    assert_eq!(refused(agent, NO_AGENT), ["Co-authored-by: Example Agent"]);
}

#[test]
fn a_prohibited_trailer_pattern_that_cannot_work_fails_closed() {
    let mut repo = Repo::default();
    let root = repo.commit(&[], "init", &[("README.md", Some("# r\n"))]);
    repo.set_ref("refs/heads/main", &root);
    repo.set_message(Some(GOOD));
    for (options, expected) in [
        (
            r#"{"prohibited-trailers": ["("]}"#,
            "git/commit-message prohibited-trailers \"(\" is not a valid regular expression; \
             write a JavaScript regular expression without lookaround or backreferences that the \
             trailers to refuse match",
        ),
        (
            r#"{"prohibited-trailers": [""]}"#,
            "git/commit-message prohibited-trailers has an empty pattern, which refuses every \
             trailer",
        ),
        (
            r#"{"prohibited-trailers": ["^Co-authored-by: (?!Person)"]}"#,
            "git/commit-message prohibited-trailers \"^Co-authored-by: (?!Person)\" has a \
             lookaround",
        ),
    ] {
        let error = repo
            .check("commit-message", "{}", options)
            .expect_err(options);
        assert!(error.message().contains(expected), "{options}: {error}");
        assert!(error.is_config(), "a configuration error: {options}");
    }
}

/// A policy that refuses a body line saying the message was generated, in either case.
const NO_GENERATED: &str = r#"{"prohibited-body-lines": ["^[Gg]enerated (with|by) "]}"#;

/// The body lines `git/commit-message` refuses in `message` under `options`.
fn refused_lines(message: &str, options: &str) -> Vec<String> {
    findings(Some(message), options)
        .into_iter()
        .filter(|finding| finding.aspect == "prohibited-body-lines")
        .filter_map(|finding| finding.target)
        .collect()
}

#[test]
fn a_prohibited_body_line_fails_and_is_named() {
    let message = "feat(core): add the thing\n\nThe body says why.\nGenerated with an assistant.\n\nCo-authored-by: A Person\n";
    let found: Vec<_> = findings(Some(message), NO_GENERATED)
        .into_iter()
        .filter(|finding| finding.aspect == "prohibited-body-lines")
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0].message,
        "the body line \"Generated with an assistant.\" is prohibited: it matches \
         prohibited-body-lines \"^[Gg]enerated (with|by) \""
    );
    assert_eq!(
        found[0].target.as_deref(),
        Some("Generated with an assistant.")
    );
    assert_eq!(
        found[0].help.as_deref(),
        Some("remove the line from the message")
    );
    // Each refused line is a finding of its own, in any paragraph, the second line of the
    // message included, and an ignored message is checked too.
    for (message, expected) in [
        (
            "feat(core): add the thing\nGenerated by a tool.\n\nThe body says why.\n\ngenerated with an assistant\n",
            vec!["Generated by a tool.", "generated with an assistant"],
        ),
        (
            "fixup! feat(core): add the thing\n\nGenerated with an assistant\n",
            vec!["Generated with an assistant"],
        ),
        (
            "Merge branch 'topic'\n\nGenerated with an assistant\n",
            vec!["Generated with an assistant"],
        ),
    ] {
        assert_eq!(
            refused_lines(message, NO_GENERATED),
            expected,
            "{message:?}"
        );
    }
}

#[test]
fn the_same_text_in_the_header_the_trailer_block_or_a_comment_passes() {
    let any = r#"{"prohibited-body-lines": ["[Gg]enerated"]}"#;
    for message in [
        // The header.
        "feat(core): generated with care\n\nThe body says why.\n",
        // The trailer block, which prohibited-trailers reads.
        "feat(core): add the thing\n\nThe body says why.\n\nGenerated-with: an assistant\n",
        // A comment line and the scissors section are not part of the message.
        "feat(core): add the thing\n\nThe body says why.\n# Generated with an assistant\n",
        "feat(core): add the thing\n\nThe body says why.\n# ------------------------ >8 ------------------------\nGenerated with an assistant\n",
    ] {
        assert_eq!(
            refused_lines(message, any),
            Vec::<String>::new(),
            "{message:?}"
        );
    }
    // The same block with a line of prose in it is no trailer block: every line is a body line.
    assert_eq!(
        refused_lines(
            "feat(core): add the thing\n\nThe body says why.\n\nGenerated-with: an assistant\nand more prose\n",
            any
        ),
        ["Generated-with: an assistant"]
    );
}

#[test]
fn prose_that_git_lets_a_trailer_block_hold_is_read_as_body_lines() {
    // With a line git writes itself, a quarter of trailers makes the paragraph a trailer block,
    // prose included; that prose, an indented line after it too, is still read.
    let anywhere = r#"{"prohibited-body-lines": ["[Gg]enerated (with|by) "]}"#;
    assert_eq!(
        refused_lines(
            "feat(core): add the thing\n\nThe body says why.\n\nGenerated with an assistant\nSigned-off-by: A Person\n",
            NO_GENERATED
        ),
        ["Generated with an assistant"]
    );
    assert_eq!(
        refused_lines(
            "feat(core): add the thing\n\nThe body says why.\n\nA note.\n  generated by a tool\nSigned-off-by: A Person\n",
            anywhere
        ),
        ["  generated by a tool"]
    );
    // The paragraph is still the trailer block: its trailer is read by prohibited-trailers.
    assert_eq!(
        refused(
            "feat(core): add the thing\n\nThe body says why.\n\nGenerated with an assistant\nSigned-off-by: A Person\n",
            r#"{"prohibited-trailers": ["^Signed-off-by: "]}"#
        ),
        ["Signed-off-by: A Person"]
    );
    // An indented line after a trailer continues it: it is part of that trailer, unfolded, and
    // prohibited-trailers reads it there.
    let continued = "feat(core): add the thing\n\nThe body says why.\n\nSigned-off-by: A Person\n  Generated with an assistant\n";
    assert_eq!(refused_lines(continued, anywhere), Vec::<String>::new());
    assert_eq!(
        refused(
            continued,
            r#"{"prohibited-trailers": ["[Gg]enerated (with|by) "]}"#
        ),
        ["Signed-off-by: A Person Generated with an assistant"]
    );
}

#[test]
fn a_body_line_no_pattern_matches_passes() {
    let message = "feat(core): add the thing\n\nThe body says why, and what was generated.\nA generator writes it with care.\n";
    assert_eq!(refused_lines(message, NO_GENERATED), Vec::<String>::new());
    // Without the option nothing is refused.
    let generated = "feat(core): add the thing\n\nGenerated with an assistant.\n";
    assert_eq!(refused_lines(generated, "{}"), Vec::<String>::new());
    assert_eq!(
        refused_lines(generated, NO_GENERATED),
        ["Generated with an assistant."]
    );
}

#[test]
fn a_prohibited_body_line_pattern_that_cannot_work_fails_closed() {
    let mut repo = Repo::default();
    let root = repo.commit(&[], "init", &[("README.md", Some("# r\n"))]);
    repo.set_ref("refs/heads/main", &root);
    repo.set_message(Some(GOOD));
    for (options, expected) in [
        (
            r#"{"prohibited-body-lines": ["("]}"#,
            "git/commit-message prohibited-body-lines \"(\" is not a valid regular expression; \
             write a JavaScript regular expression without lookaround or backreferences that the \
             body lines to refuse match",
        ),
        (
            r#"{"prohibited-body-lines": [""]}"#,
            "git/commit-message prohibited-body-lines has an empty pattern, which refuses every \
             body line",
        ),
        (
            r#"{"prohibited-body-lines": ["^Generated (?!by hand)"]}"#,
            "git/commit-message prohibited-body-lines \"^Generated (?!by hand)\" has a \
             lookaround",
        ),
    ] {
        let error = repo
            .check("commit-message", "{}", options)
            .expect_err(options);
        assert!(error.message().contains(expected), "{options}: {error}");
        assert!(error.is_config(), "a configuration error: {options}");
    }
}

#[test]
fn body_full_stop_judges_the_body_above_the_trailer_block() {
    for (message, expected) in [
        // A full stop above a person's co-author passes.
        (
            "feat(core): add the thing\n\nThe body says why.\n\nCo-authored-by: A Person\n",
            Vec::<&str>::new(),
        ),
        // A body that is only a trailer block has nothing to end with a full stop.
        (
            "feat(core): add the thing\n\nCo-authored-by: A Person\nSigned-off-by: A Person\n",
            vec![],
        ),
        // Without a full stop above the block the body still fails.
        (
            "feat(core): add the thing\n\nThe body says why\n\nCo-authored-by: A Person\n",
            vec!["body-full-stop"],
        ),
        // A last paragraph with prose in it is no trailer block, so it is the body's end.
        (
            "feat(core): add the thing\n\nThe body says why.\n\nCo-authored-by: A Person\nand a line of prose\n",
            vec!["body-full-stop"],
        ),
        // Prose that the quarter rule keeps in the block is not judged as the body's end.
        (
            "feat(core): add the thing\n\nThe body says why.\n\nA note\nSigned-off-by: A Person\n",
            vec![],
        ),
        // A trailer-shaped paragraph above the last is body, and the last one ends it.
        (
            "feat(core): add the thing\n\nCo-authored-by: A Person\n\nThe body says why\n",
            vec!["body-full-stop"],
        ),
    ] {
        assert_eq!(aspects(Some(message), "{}"), expected, "{message:?}");
    }
}

#[test]
fn body_full_stop_reads_above_a_trailer_block_whose_reference_starts_the_footer() {
    // The parser ends the body at the issue reference, inside the trailer block.
    let full_stop = |message: &str| {
        aspects(Some(message), "{}")
            .into_iter()
            .filter(|aspect| aspect == "body-full-stop")
            .count()
    };
    let block = "\n\nCo-authored-by: A Person\nRefs: #12\n";
    assert_eq!(
        full_stop(&format!(
            "feat(core): add the thing\n\nDo the thing.{block}"
        )),
        0
    );
    assert_eq!(
        full_stop(&format!("feat(core): add the thing\n\nDo the thing{block}")),
        1
    );
    // The same with carriage returns.
    let crlf = format!("feat(core): add the thing\n\nDo the thing.{block}").replace('\n', "\r\n");
    assert_eq!(full_stop(&crlf), 0);
    let crlf = format!("feat(core): add the thing\n\nDo the thing{block}").replace('\n', "\r\n");
    assert_eq!(full_stop(&crlf), 1);
    // Text with more than one byte per character above the block.
    assert_eq!(
        full_stop(&format!(
            "feat(core): add the thing\n\nDo the thing \u{2014} twice.{block}"
        )),
        0
    );
}

#[test]
fn a_pushed_commit_s_prohibited_body_line_is_reported_on_that_commit() {
    let (mut repo, base, [_, _, third]) = branch([
        "feat(core): add the thing",
        "fix(core): mend the thing",
        "fix(core): mend it again\n\nThe body says why.\nGenerated with an assistant.",
    ]);
    repo.set_push(Some(&base), &third, "refs/heads/main");
    let found = pushed(&repo, NO_GENERATED);
    assert_eq!(found.len(), 1, "{found:?}");
    let (aspect, location, target, key, message) = &found[0];
    assert_eq!(aspect, "prohibited-body-lines");
    assert_eq!(
        *location,
        format!("{:?}", Some(gate_sdk::Location::commit(third.clone())))
    );
    assert_eq!(*target, third);
    assert_eq!(*key, format!("{third} Generated with an assistant."));
    assert!(
        message.starts_with(&format!("{}: the body line", &third[..12])),
        "{message}"
    );
}

/// A remote main at `base` and a branch of three commits on it, with `messages`, oldest first:
/// the repository, `base` and the three ids, oldest first.
fn branch(messages: [&str; 3]) -> (Repo, String, [String; 3]) {
    let mut repo = Repo::default();
    let base = repo.commit(&[], "chore: init", &[("README.md", Some("# r\n"))]);
    repo.set_ref("refs/heads/main", &base);
    let first = repo.commit(&[&base], messages[0], &[("a.txt", Some("a\n"))]);
    let second = repo.commit(&[&first], messages[1], &[("b.txt", Some("b\n"))]);
    let third = repo.commit(&[&second], messages[2], &[("c.txt", Some("c\n"))]);
    repo.set_head(&third);
    (repo, base, [first, second, third])
}

/// The `[plugins.git] options` of a push: main is the remote's main, else the local one.
const MAIN: &str = r#"{"main": ["refs/remotes/origin/main", "refs/heads/main"]}"#;

/// The findings of `repo` as aspect, location, target, key and message.
fn pushed(repo: &Repo, options: &str) -> Vec<(String, String, String, String, String)> {
    repo.check("commit-message", MAIN, options)
        .expect("runs")
        .into_iter()
        .map(|finding| {
            (
                finding.aspect,
                format!("{:?}", finding.location),
                finding.target.unwrap_or_default(),
                finding.key.unwrap_or_default(),
                finding.message,
            )
        })
        .collect()
}

const PUSH_GOOD: [&str; 3] = [
    "feat(core): add the thing",
    "fix(core): mend the thing",
    "docs(guide): say how the thing works",
];

#[test]
fn a_push_whose_commits_all_pass_passes() {
    let (mut repo, base, [.., head]) = branch(PUSH_GOOD);
    repo.set_push(Some(&base), &head, "refs/heads/main");
    assert_eq!(pushed(&repo, NO_AGENT), []);
}

#[test]
fn each_pushed_commit_that_fails_is_reported_on_that_commit() {
    let (mut repo, base, [first, second, third]) = branch([
        "feature(core): add the thing",
        "fix(core): mend the thing",
        "fix(core): mend it again\n\nThe body says why.\n\nCo-authored-by: Example Agent",
    ]);
    repo.set_push(Some(&base), &third, "refs/heads/main");
    let found = pushed(&repo, NO_AGENT);
    let short = |id: &str| id[..12].to_owned();
    assert_eq!(
        found
            .iter()
            .map(|(aspect, location, target, key, _)| (
                aspect.as_str(),
                location.clone(),
                target.clone(),
                key.clone()
            ))
            .collect::<Vec<_>>(),
        [
            (
                "type-enum",
                format!("{:?}", Some(gate_sdk::Location::commit(first.clone()))),
                first.clone(),
                first.clone(),
            ),
            // The body ends with a full stop above the trailer block, so it passes.
            (
                "prohibited-trailers",
                format!("{:?}", Some(gate_sdk::Location::commit(third.clone()))),
                third.clone(),
                format!("{third} Co-authored-by: Example Agent"),
            ),
        ]
    );
    assert!(
        found[0]
            .4
            .starts_with(&format!("{}: type feature", short(&first))),
        "{found:?}"
    );
    assert!(
        found[1]
            .4
            .starts_with(&format!("{}: the trailer", short(&third))),
        "{found:?}"
    );
    assert!(
        !found
            .iter()
            .any(|(.., message)| message.contains(&short(&second)))
    );
}

#[test]
fn a_merge_and_a_fixup_in_a_push_are_skipped_by_the_default_ignores() {
    let (mut repo, base, [first, second, third]) = branch([
        "feat(core): add the thing",
        "fixup! feat(core): add the thing",
        "Merge branch 'main' into feat/the-thing",
    ]);
    repo.set_push(Some(&base), &third, "refs/heads/main");
    assert_eq!(pushed(&repo, "{}"), []);
    // Without the default ignores both are checked, oldest first.
    let keys: Vec<String> = pushed(&repo, r#"{"default-ignores": false}"#)
        .into_iter()
        .map(|(.., key, _)| key)
        .collect();
    assert!(!keys.contains(&first), "{keys:?}");
    let at = |id: &String| keys.iter().position(|key| key == id);
    assert!(
        at(&second).zip(at(&third)).is_some_and(|(s, t)| s < t),
        "{keys:?}"
    );
}

#[test]
fn a_pushed_commit_s_subject_may_start_with_a_hash_and_its_body_ignores_nothing() {
    let messages = [
        "#12 Fix it\n\nRevert the cache change, it was slow.",
        "#12 Fix it\n\nMerge this into that",
        "#12 Fix it\n\nfixup! the cache",
    ];
    let (mut repo, base, ids) = branch(messages);
    repo.set_push(Some(&base), &ids[2], "refs/heads/feat/the-thing");
    let mut untyped: Vec<String> = pushed(&repo, "{}")
        .into_iter()
        .filter(|(aspect, ..)| aspect == "type-empty")
        .map(|(.., key, _)| key)
        .collect();
    untyped.dedup();
    assert_eq!(untyped, ids);
    // The same text as the message being written: the `#` line may be a comment git drops.
    for message in messages {
        assert_eq!(
            aspects(Some(message), "{}"),
            Vec::<String>::new(),
            "{message}"
        );
    }
}

/// The findings on a pushed commit with `message`.
fn stored(message: &str, options: &str) -> Vec<Finding> {
    let (mut repo, base, [first, _, head]) = branch([
        message,
        "fix(core): mend the thing",
        "fix(core): mend it again",
    ]);
    repo.set_push(Some(&base), &head, "refs/heads/feat/the-thing");
    let found = repo.check("commit-message", MAIN, options).expect("runs");
    assert!(
        found
            .iter()
            .all(|finding| finding.target.as_deref() == Some(first.as_str())),
        "{found:?}"
    );
    found
}

/// The aspects of [`stored`].
fn stored_aspects(message: &str, options: &str) -> Vec<String> {
    stored(message, options)
        .into_iter()
        .map(|finding| finding.aspect)
        .collect()
}

/// The line `git commit --verbose` writes above the diff.
const SCISSORS: &str = "# ------------------------ >8 ------------------------";

#[test]
fn a_hash_line_is_a_comment_in_the_message_being_written_and_text_in_a_stored_one() {
    const HEADER: &str = "feat(core): add the thing";
    let untyped = ["type-empty", "body-leading-blank", "body-full-stop"];
    // The message, what it fails while it is written, and what it fails once stored.
    let cases: [(String, &[&str], &[&str]); 14] = [
        ("#12 Fix it".to_owned(), &[], &["type-empty"]),
        (format!("#12 Fix it\n{HEADER}"), &[], &untyped),
        (format!("{HEADER}\n# a note."), &[], &["body-leading-blank"]),
        (
            format!("{HEADER}\n\nThe body.\n# {}.", "b".repeat(100)),
            &[],
            &["body-max-line-length"],
        ),
        (
            format!("{HEADER}\n\nThe body.\n\n#12 {}", "b".repeat(100)),
            &[],
            &["footer-max-line-length"],
        ),
        (
            format!("{HEADER}\n\nThe body.\n# a note"),
            &[],
            &["body-full-stop"],
        ),
        (
            format!("{HEADER}\n\nThe body\n# a note."),
            &["body-full-stop"],
            &[],
        ),
        // A Markdown heading is no issue reference.
        (format!("{HEADER}\n\n## Why\n\nIt was slow."), &[], &[]),
        // An issue reference starts the footer.
        (
            format!("{HEADER}\n\nThe body.\n#12 had the same cause"),
            &[],
            &["footer-leading-blank"],
        ),
        (
            format!("{HEADER}\n\nThe body.\n\n#12 had the same cause"),
            &[],
            &[],
        ),
        (
            format!("{HEADER}\n\nThe body.\n{SCISSORS}\nno full stop"),
            &[],
            &["body-full-stop"],
        ),
        // A `#` in the middle of a line reads the same in both.
        (
            format!("{HEADER}\n\nThe body.\nSee repo#12\nfor more."),
            &["footer-leading-blank"],
            &["footer-leading-blank"],
        ),
        (
            format!("{HEADER}\n\nThe body names repo#12.\nIt ends."),
            &[],
            &[],
        ),
        // The parser drops a `gpg:` line of both.
        ("gpg: rotate the key".to_owned(), &[], &[]),
    ];
    for (message, written, pushed) in &cases {
        assert_eq!(aspects(Some(message), "{}"), *written, "{message}");
        assert_eq!(stored_aspects(message, "{}"), *pushed, "{message}");
    }
}

/// The conflict block git writes at the end of a message it stores with `--no-edit`.
const CONFLICTS: &str = "# Conflicts:\n#\tsrc/a.rs\n#\tsrc/b.rs";

#[test]
fn the_conflict_blocks_git_writes_at_the_end_of_a_stored_message_are_not_judged() {
    let options = r#"{"prohibited-body-lines": ["src/", "ignored"]}"#;
    // With `commit.cleanup = scissors` git writes these lines above the block.
    let scissors = format!(
        "{SCISSORS}\n# Do not modify or remove the line above.\n\
         # Everything below it will be ignored.\n#\n{CONFLICTS}"
    );
    for message in [
        format!("feat(core): add the thing\n\n{CONFLICTS}\n"),
        format!("feat(core): add the thing\n\nThe body.\n\n{CONFLICTS}\n"),
        format!("feat(core): add the thing\n\nThe body.\n\nSigned-off-by: A\n\n{CONFLICTS}\n"),
        format!("feat(core): add the thing\n\nThe body.\n\n{scissors}\n"),
        // The commit conflicted twice.
        format!("feat(core): add the thing\n\nThe body.\n\n{CONFLICTS}\n\n{CONFLICTS}\n"),
        format!("feat(core): add the thing\n\nThe body.\n\n{scissors}\n\n{scissors}\n"),
    ] {
        assert_eq!(
            stored_aspects(&message, options),
            Vec::<String>::new(),
            "{message}"
        );
    }
    // A merge whose header no default ignore skips fails for its header alone.
    assert_eq!(
        stored_aspects(&format!("Merge commit 'abc'\n\n{CONFLICTS}\n"), options),
        ["header-case", "type-empty"]
    );
}

#[test]
fn a_conflict_block_with_text_below_it_or_none_above_it_is_text() {
    for more in ["# and more", "and more"] {
        assert_eq!(
            stored_aspects(
                &format!("feat(core): add the thing\n\n{CONFLICTS}\n{more}"),
                "{}"
            ),
            ["body-full-stop"],
            "{more}"
        );
    }
    assert_eq!(
        stored_aspects(CONFLICTS, "{}"),
        ["type-empty", "body-leading-blank", "body-full-stop"]
    );
    // The scissors line and `#` lines are git's own only above a conflict block.
    assert_eq!(
        stored_aspects(
            &format!("feat(core): add the thing\n\nThe body.\n{SCISSORS}\n# a note"),
            "{}"
        ),
        ["body-full-stop"]
    );
}

#[test]
fn prohibited_body_lines_reads_below_a_stored_scissors_line_but_no_old_conflicts_block() {
    let options = r#"{"prohibited-body-lines": ["src/"]}"#;
    let below = format!("feat(core): add the thing\n\nThe body.\n{SCISSORS}\nSee src/a.rs.");
    assert_eq!(aspects(Some(&below), options), Vec::<String>::new());
    assert_eq!(stored_aspects(&below, options), ["prohibited-body-lines"]);
    // Git's old form of the block: its paths are no body lines, but they still end the body, unless
    // a trailer block stands above them.
    let old = "Conflicts:\n\tsrc/a.rs\n";
    assert_eq!(
        stored_aspects(
            &format!("feat(core): add the thing\n\nThe body.\n\n{old}"),
            options
        ),
        ["body-full-stop"]
    );
    assert_eq!(
        stored_aspects(
            &format!("feat(core): add the thing\n\nThe body.\n\nSigned-off-by: A\n\n{old}"),
            options
        ),
        Vec::<String>::new()
    );
}

#[test]
fn the_trailer_block_is_found_across_hash_lines_in_both_messages() {
    let message = |stop: &str| {
        format!(
            "feat(core): add the thing\n\nThe body{stop}\n# one of an assistant.\n\n\
             Co-authored-by: An assistant\n# two of an assistant\nReviewed-by: A Person\n\n\
             # three of an assistant\n"
        )
    };
    let options =
        r#"{"prohibited-trailers": ["assistant"], "prohibited-body-lines": ["assistant"]}"#;
    let texts = |found: Vec<Finding>| -> Vec<(String, String)> {
        found
            .into_iter()
            .map(|finding| {
                let key = finding.key.unwrap_or_default();
                // A pushed commit's key starts with its id.
                let text = key.split_once(' ').map_or("", |(_, text)| text).to_owned();
                (finding.aspect, text)
            })
            .collect()
    };
    let trailer = "Co-authored-by: An assistant";
    let written = findings(Some(&message(".")), options);
    assert_eq!(written.len(), 1, "{written:?}");
    assert_eq!(written[0].aspect, "prohibited-trailers");
    assert_eq!(written[0].key.as_deref(), Some(trailer));
    let line = |text: &str| ("prohibited-body-lines".to_owned(), text.to_owned());
    assert_eq!(
        texts(stored(&message("."), options)),
        [
            line("# one of an assistant."),
            line("# two of an assistant"),
            line("# three of an assistant"),
            ("prohibited-trailers".to_owned(), trailer.to_owned()),
        ]
    );
    // The body is judged above the block, whose `#` lines need no full stop.
    assert_eq!(aspects(Some(&message("")), "{}"), ["body-full-stop"]);
    assert_eq!(stored_aspects(&message(""), "{}"), Vec::<String>::new());
    assert_eq!(
        stored_aspects(
            "feat(core): add the thing\n\nThe body\n\nReviewed-by: A Person\n# a note.",
            "{}"
        ),
        ["body-full-stop"]
    );
}

#[test]
fn an_excepted_commit_is_judged_as_a_stored_message() {
    let (repo, _, [first, ..]) = branch([
        "#12 Fix it",
        "fix(core): mend the thing",
        "fix(core): mend it again",
    ]);
    assert_eq!(
        judged(&repo, &[first.as_str()]),
        (Vec::new(), vec![first.clone()], vec![first])
    );
}

/// The keys of `repo`'s findings, in their order.
fn pushed_keys(repo: &Repo) -> Vec<String> {
    pushed(repo, "{}")
        .into_iter()
        .map(|(.., key, _)| key)
        .collect()
}

/// Three commits on main, the second with a type no policy names.
const ONE_BAD: [&str; 3] = [
    "feat(core): add the thing",
    "feature(core): mend the thing",
    "Merge branch 'feat/the-thing'",
];

#[test]
fn a_push_to_main_judges_the_pushed_range_before_and_after_main_holds_it() {
    let (mut repo, base, [_, second, third]) = branch(ONE_BAD);
    repo.set_push(Some(&base), &third, "refs/heads/main");
    // The hook: the remote's main is still at the old tip.
    repo.set_ref("refs/remotes/origin/main", &base);
    assert_eq!(pushed_keys(&repo), std::slice::from_ref(&second));
    // CI after the push: it is at the pushed head.
    repo.set_ref("refs/remotes/origin/main", &third);
    assert_eq!(pushed_keys(&repo), std::slice::from_ref(&second));
    // A late or repeated job: a later push has moved it on, and its commit is not this push's.
    let later = repo.commit(&[&third], "feature(core): later", &[("d.txt", Some("d\n"))]);
    repo.set_ref("refs/remotes/origin/main", &later);
    assert_eq!(pushed_keys(&repo), std::slice::from_ref(&second));
    // Commits below the base are not judged.
    repo.set_push(Some(&second), &third, "refs/heads/main");
    assert_eq!(pushed_keys(&repo), Vec::<String>::new());
}

/// A push of main's head to main: who holds it, and the old tip of the target.
#[derive(Clone, Copy)]
struct Held {
    /// The reference of main that is at the head.
    main: &'static str,
    hook: bool,
    /// The target's old tip is the first commit, before the activation commit; else there is none.
    based: bool,
}

/// The findings of the push `push` with `settings`, as key and help, and the commits: the first,
/// `START`, one with a type no policy names, and the head.
fn held_push(settings: &str, push: Held) -> (Vec<(String, String)>, [String; 4]) {
    let mut repo = Repo::default();
    let old = repo.commit(&[], "start", &[("README.md", Some("# r\n"))]);
    let start = repo.commit(&[&old], "activate", &[("a.txt", Some("a\n"))]);
    let bad = repo.commit(&[&start], ONE_BAD[1], &[("b.txt", Some("b\n"))]);
    let head = repo.commit(&[&bad], ONE_BAD[0], &[("c.txt", Some("c\n"))]);
    repo.set_ref(push.main, &head);
    repo.set_head(&head);
    repo.set_hook(push.hook);
    repo.set_push(push.based.then_some(old.as_str()), &head, "refs/heads/main");
    let settings = settings.replace("START", &start);
    let mut found: Vec<(String, String)> = repo
        .check("commit-message", &settings, "{}")
        .expect("runs")
        .into_iter()
        .map(|finding| {
            (
                finding.key.unwrap_or_default(),
                finding.help.unwrap_or_default(),
            )
        })
        .collect();
    found.dedup_by(|next, kept| next.0 == kept.0);
    (found, [old, start, bad, head])
}

/// CI after the push; the hook of a first push, where the only main is the local one; the hook of
/// a push to a second remote, where the first remote's main is at the head.
const HOLDERS: [(&str, bool); 3] = [
    ("refs/remotes/origin/main", false),
    ("refs/heads/main", true),
    ("refs/remotes/origin/main", true),
];

/// `MAIN` with `activation`.
fn activated(activation: &str) -> String {
    MAIN.replace('}', &format!(r#", "activation": "{activation}"}}"#))
}

/// An activation no history here holds.
fn foreign() -> String {
    "0123456789".repeat(4)
}

#[test]
fn a_push_to_main_without_a_base_judges_main_since_activation_or_all_of_it() {
    for (main, hook) in HOLDERS {
        let held = Held {
            main,
            hook,
            based: false,
        };
        let (found, [_, _, bad, _]) = held_push(&activated("START"), held);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, bad);
        assert!(!found[0].1.contains("activation"), "{found:?}");

        let (found, [old, start, bad, _]) = held_push(MAIN, held);
        let keys: Vec<&String> = found.iter().map(|(key, _)| key).collect();
        assert_eq!(keys, [&old, &start, &bad]);
        assert!(
            found
                .iter()
                .all(|(_, help)| help.contains("set activation in [plugins.git] options")),
            "{found:?}"
        );
        // The first commit has no parent to rebase onto.
        assert!(found[0].1.contains("git rebase -i --root "), "{found:?}");
        assert!(
            found[1]
                .1
                .contains(&format!("git rebase -i {}^ ", &start[..12])),
            "{found:?}"
        );

        // An activation the head's history does not hold bounds nothing, and the help says why.
        let (found, [old, start, bad, _]) = held_push(&activated(&foreign()), held);
        let keys: Vec<&String> = found.iter().map(|(key, _)| key).collect();
        assert_eq!(keys, [&old, &start, &bad]);
        assert_missing_activation(&found);
    }
}

#[test]
fn a_push_to_main_from_a_base_before_activation_judges_main_since_activation() {
    for (main, hook) in HOLDERS {
        let held = Held {
            main,
            hook,
            based: true,
        };
        let (found, [_, _, bad, _]) = held_push(&activated("START"), held);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, bad);
        assert!(!found[0].1.contains("activation"), "{found:?}");

        // Without it, the base alone bounds the push.
        let (found, [_, start, bad, _]) = held_push(MAIN, held);
        let keys: Vec<&String> = found.iter().map(|(key, _)| key).collect();
        assert_eq!(keys, [&start, &bad]);
        assert!(
            found.iter().all(|(_, help)| !help.contains("activation")),
            "{found:?}"
        );

        let (found, [_, start, bad, _]) = held_push(&activated(&foreign()), held);
        let keys: Vec<&String> = found.iter().map(|(key, _)| key).collect();
        assert_eq!(keys, [&start, &bad]);
        assert_missing_activation(&found);
    }
}

/// Every help says that the activation commit is missing, and none to set one.
fn assert_missing_activation(found: &[(String, String)]) {
    let missing = format!(
        "the activation commit {} is not in this history: fetch the full history (fetch-depth: \
         0), or correct activation in [plugins.git] options",
        foreign()
    );
    assert!(
        found
            .iter()
            .all(|(_, help)| help.contains(&missing) && !help.contains("set activation")),
        "{found:?}"
    );
}

#[test]
fn a_pull_request_s_run_leaves_out_main_s_commits_however_old_its_base() {
    let (mut repo, base, [first, ..]) = branch([
        "feature(core): add the thing",
        "fix(core): mend the thing",
        "fix(core): mend it again",
    ]);
    // Main gained a web edit after the base the run names; the head merges the branch into it.
    let web = repo.commit(
        &[&base],
        "Update README.md",
        &[("README.md", Some("# s\n"))],
    );
    repo.set_ref("refs/remotes/origin/main", &web);
    let merge = repo.commit(&[&web, &first], &format!("Merge {first} into {web}"), &[]);
    repo.set_push(Some(&base), &merge, "refs/heads/main");
    assert_eq!(pushed_keys(&repo), [first]);
}

#[test]
fn a_pushed_branch_whose_head_main_holds_checks_nothing() {
    let (mut repo, base, [.., third]) = branch(ONE_BAD);
    repo.set_ref("refs/remotes/origin/main", &third);
    for old in [None, Some(base.as_str())] {
        repo.set_push(old, &third, "refs/heads/feat/the-thing");
        assert_eq!(pushed_keys(&repo), Vec::<String>::new());
    }
}

#[test]
fn a_new_branch_judges_every_commit_it_adds_to_main_and_none_of_main() {
    let (mut repo, base, [first, second, third]) = branch([
        "feature(core): add the thing",
        "feature(core): mend the thing",
        "feature(core): mend it again",
    ]);
    // Main moves on with a commit of another form, which the branch then merges.
    let web = repo.commit(
        &[&base],
        "Update README.md",
        &[("README.md", Some("# s\n"))],
    );
    repo.set_ref("refs/remotes/origin/main", &web);
    let merge = repo.commit(
        &[&third, &web],
        "Merge branch 'main' into feat/the-thing",
        &[],
    );
    repo.set_push(None, &merge, "refs/heads/feat/the-thing");
    assert_eq!(pushed_keys(&repo), [first, second, third]);
}

#[test]
fn a_merge_of_main_into_a_pushed_branch_judges_only_the_branch_s_new_commits() {
    let (mut repo, base, [first, ..]) = branch([
        "feature(core): add the thing",
        "fix(core): mend the thing",
        "fix(core): mend it again",
    ]);
    // The remote branch is at `first`; main gets a web edit; the branch merges main and adds one.
    let web = repo.commit(
        &[&base],
        "Update README.md",
        &[("README.md", Some("# s\n"))],
    );
    repo.set_ref("refs/remotes/origin/main", &web);
    let merge = repo.commit(
        &[&first, &web],
        "Merge branch 'main' into feat/the-thing",
        &[],
    );
    let next = repo.commit(
        &[&merge],
        "feature(core): the next thing",
        &[("d.txt", Some("d\n"))],
    );
    repo.set_push(Some(&first), &next, "refs/heads/feat/the-thing");
    assert_eq!(pushed_keys(&repo), [next]);
}

#[test]
fn a_rebase_and_force_push_judges_only_the_branch_s_rewritten_commits() {
    let (mut repo, base, [first, ..]) = branch([
        "feature(core): add the thing",
        "fix(core): mend the thing",
        "fix(core): mend it again",
    ]);
    // The remote branch is at `first`; main gets a web edit; the branch is rebased onto it.
    let web = repo.commit(
        &[&base],
        "Update README.md",
        &[("README.md", Some("# s\n"))],
    );
    repo.set_ref("refs/remotes/origin/main", &web);
    let rebased = repo.commit(
        &[&web],
        "feature(core): add the thing",
        &[("a.txt", Some("a\n"))],
    );
    repo.set_push(Some(&first), &rebased, "refs/heads/feat/the-thing");
    assert_eq!(pushed_keys(&repo), [rebased]);
}

#[test]
fn a_pushed_tag_checks_nothing() {
    let (mut repo, base, [.., third]) = branch([
        "feature(core): add the thing",
        "feature(core): mend the thing",
        "feature(core): mend it again",
    ]);
    repo.set_push(None, &third, "refs/tags/v1.0.0");
    assert_eq!(pushed_keys(&repo), Vec::<String>::new());
    repo.set_push(Some(&base), &third, "refs/tags/v1.0.0");
    assert_eq!(pushed_keys(&repo), Vec::<String>::new());
}

#[test]
fn a_pushed_commit_s_help_says_how_to_reword_it_or_except_it() {
    let (mut repo, base, [first, ..]) = branch([
        "feature(core): add the thing",
        "fix(core): mend the thing",
        "fix(core): mend it again",
    ]);
    repo.set_push(Some(&base), &first, "refs/heads/feat/the-thing");
    let found = repo.check("commit-message", MAIN, "{}").expect("runs");
    let help = found
        .first()
        .and_then(|finding| finding.help.clone())
        .unwrap_or_default();
    assert!(
        help.contains(&format!("git rebase -i {}^", &first[..12]))
            && help.contains("an exception for its id"),
        "{help}"
    );
    // The message being written keeps the help of the message alone.
    repo.set_range(&first, None);
    repo.set_message(Some("feature(core): the next thing\n"));
    let found = repo.check("commit-message", MAIN, "{}").expect("runs");
    let help = found
        .first()
        .and_then(|finding| finding.help.clone())
        .unwrap_or_default();
    assert!(!help.contains("git rebase"), "{help}");
}

#[test]
fn a_rev_run_and_a_run_with_neither_range_nor_message_check_nothing() {
    let (mut repo, _, [.., head]) = branch([
        "feature(core): add the thing",
        "feature(core): mend the thing",
        "feature(core): mend it again",
    ]);
    assert_eq!(pushed(&repo, "{}"), []);
    repo.set_range(&head, None);
    assert_eq!(pushed(&repo, "{}"), []);
}

#[test]
fn the_message_being_written_and_a_push_are_checked_in_one_run() {
    let (mut repo, base, [first, _, third]) = branch([
        "feature(core): add the thing",
        "fix(core): mend the thing",
        "fix(core): mend it again",
    ]);
    repo.set_push(Some(&base), &third, "refs/heads/main");
    repo.set_message(Some("feature(core): the next thing\n"));
    let found: Vec<(String, String, String)> = pushed(&repo, "{}")
        .into_iter()
        .map(|(aspect, location, target, ..)| (aspect, location, target))
        .collect();
    assert_eq!(
        found,
        [
            (
                "type-enum".to_owned(),
                "None".to_owned(),
                "feature(core): the next thing".to_owned()
            ),
            (
                "type-enum".to_owned(),
                format!("{:?}", Some(gate_sdk::Location::commit(first.clone()))),
                first,
            ),
        ]
    );
}

/// What `git/commit-message` judges in `repo` with the exceptions `excepted`: the targets it
/// judged in full, those it re-judged for its exceptions only, and the targets of its findings.
fn judged(repo: &Repo, excepted: &[&str]) -> (Vec<String>, Vec<String>, Vec<String>) {
    let output = repo
        .check_excepted("commit-message", MAIN, "{}", excepted)
        .expect("runs");
    let [judged] = output.judged.as_slice() else {
        panic!(
            "the rule narrows its view in every run: {:?}",
            output.judged
        );
    };
    assert_eq!(judged.rule, "commit-message");
    let targets = output
        .findings
        .iter()
        .map(|finding| finding.target.clone().unwrap_or_default())
        .collect();
    (judged.targets.clone(), judged.rejudged.clone(), targets)
}

#[test]
fn a_run_without_range_or_message_re_judges_the_excepted_commits_only() {
    let (mut repo, _, [first, second, head]) = branch([
        "feature(core): add the thing",
        "fix(core): mend the thing",
        "fix(core): mend it again",
    ]);
    let gone = format!("d{}", "0".repeat(39));
    // The exception of a commit the history holds is checked again, read alone: the bad one keeps
    // its finding, which the exception accepts; the good one has none, so its exception is stale.
    // A commit the history no longer holds has no finding. A header text is not judged here.
    let excepted = [
        first.as_str(),
        second.as_str(),
        gone.as_str(),
        "fix(core): mend it",
    ];
    assert_eq!(
        judged(&repo, &excepted),
        (
            Vec::new(),
            vec![first.clone(), second.clone(), gone.clone()],
            vec![first.clone()]
        )
    );
    // Without exceptions it judges nothing: the exceptions of other subjects are not due.
    assert_eq!(judged(&repo, &[]), (Vec::new(), Vec::new(), Vec::new()));
    // A `--rev` run judges from its head, as a plain run judges from HEAD.
    repo.set_range(&head, None);
    assert_eq!(judged(&repo, &[first.as_str()]).1, [first]);
}

#[test]
fn an_excepted_commit_outside_the_head_s_history_has_no_finding() {
    let (mut repo, base, [first, ..]) = branch([
        "feature(core): add the thing",
        "fix(core): mend the thing",
        "fix(core): mend it again",
    ]);
    // HEAD is main: the branch's bad commit is not in its history.
    repo.set_head(&base);
    assert_eq!(
        judged(&repo, &[first.as_str()]),
        (Vec::new(), vec![first], Vec::new())
    );
}

#[test]
fn a_push_judges_its_commits_with_their_line_keys_and_a_message_its_header_body_and_trailers() {
    let (mut repo, base, [first, second, third]) = branch([
        "feature(core): add the thing",
        "fix(core): mend the thing\n\nThe body says why.\n\nSigned-off-by: A Person\n",
        "fix(core): mend it again",
    ]);
    repo.set_push(Some(&first), &third, "refs/heads/feat/the-thing");
    repo.set_ref("refs/heads/main", &base);
    // A pushed commit's body line and trailer are judged by the key a finding on them carries,
    // which a baseline entry records.
    let pushed = vec![
        second.clone(),
        format!("{second} The body says why."),
        format!("{second} Signed-off-by: A Person"),
        third.clone(),
    ];
    assert_eq!(
        judged(&repo, &[]).0,
        pushed,
        "the commits already on the remote are not judged"
    );
    // An excepted commit the push holds is judged in full, once; another is re-judged.
    let (targets, rejudged, _) = judged(&repo, &[third.as_str(), first.as_str()]);
    assert_eq!((targets, rejudged), (pushed, vec![first]));

    repo.set_message(Some(
        "feat(core): add the next thing\n\nThe body says why.\n\nSigned-off-by: A Person\n",
    ));
    let (targets, _, _) = judged(&repo, &[]);
    assert_eq!(
        targets[..3],
        [
            "feat(core): add the next thing".to_owned(),
            "The body says why.".to_owned(),
            "Signed-off-by: A Person".to_owned(),
        ]
    );
}

#[test]
fn an_exception_with_a_short_or_upper_case_commit_id_is_a_configuration_error() {
    let (repo, _, [first, ..]) = branch([
        "feature(core): add the thing",
        "fix(core): mend the thing",
        "fix(core): mend it again",
    ]);
    let short_upper = first[..12].to_uppercase();
    for target in [&first[..7], &first[..12], short_upper.as_str()] {
        let error = repo
            .check_excepted("commit-message", MAIN, "{}", &[target])
            .expect_err("a short id of a commit is refused");
        let message = error.to_string();
        assert!(
            message.contains(&format!("{target:?} is a short commit id"))
                && message.contains(&format!("full id ({first})")),
            "{message}"
        );
    }
    let upper = first.to_uppercase();
    let error = repo
        .check_excepted("commit-message", MAIN, "{}", &[upper.as_str()])
        .expect_err("a full-length upper-case id is refused");
    let message = error.to_string();
    assert!(
        message.contains(&format!("{upper:?} reads as an upper-case commit id"))
            && message.contains(&format!("lower case ({first})")),
        "{message}"
    );
    // A full lower-case id and a header text are taken as they are.
    assert!(
        repo.check_excepted(
            "commit-message",
            MAIN,
            "{}",
            &[first.as_str(), "fix(core): mend it"]
        )
        .is_ok()
    );
}

#[test]
fn a_hex_exception_target_that_names_no_commit_is_text_and_passes() {
    let (mut repo, _, _) = branch([
        "feature(core): add the thing",
        "fix(core): mend the thing",
        "fix(core): mend it again",
    ]);
    repo.set_message(Some(
        "feat(core): add the thing\n\nThe body says why.\n20261121\n",
    ));
    let output = repo
        .check_excepted(
            "commit-message",
            MAIN,
            r#"{"prohibited-body-lines": ["^\\d+$"]}"#,
            &["20261121", "deadbeef0"],
        )
        .expect("a hex target that names no commit is no commit id");
    let lines: Vec<_> = output
        .findings
        .iter()
        .filter(|finding| finding.aspect == "prohibited-body-lines")
        .filter_map(|finding| finding.target.as_deref())
        .collect();
    assert_eq!(lines, ["20261121"], "the exception's target names the line");
}

#[test]
fn a_hex_exception_target_that_names_a_tag_or_branch_is_text_and_passes() {
    let (mut repo, _, [first, second, _]) = branch([
        "feature(core): add the thing",
        "fix(core): mend the thing",
        "fix(core): mend it again",
    ]);
    // git reads a ref before an abbreviated id: a release tag named by its date and a branch
    // named in hex resolve to commits whose ids do not begin with their names.
    repo.set_ref("refs/tags/20261121", &first);
    repo.set_ref("refs/heads/deadbeef", &second);
    repo.set_message(Some(
        "feat(core): add the thing\n\nThe body says why.\n20261121\n",
    ));
    let output = repo
        .check_excepted(
            "commit-message",
            MAIN,
            r#"{"prohibited-body-lines": ["^\\d+$"]}"#,
            &["20261121", "deadbeef"],
        )
        .expect("a hex target that names a tag or branch is no commit id");
    let lines: Vec<_> = output
        .findings
        .iter()
        .filter(|finding| finding.aspect == "prohibited-body-lines")
        .filter_map(|finding| finding.target.as_deref())
        .collect();
    assert_eq!(lines, ["20261121"], "the exception's target names the line");
}
