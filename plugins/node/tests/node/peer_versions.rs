//! `node/peer-versions` against synthetic lockfiles of each format.

use crate::fixture::{Fixture, lines, message};

const RULE: &str = "peer-versions";

/// npm's lockfile with `packages` after the root entry, one place per line from line 4.
fn npm(version: u8, packages: &[&str]) -> String {
    format!(
        "{{\n\"lockfileVersion\": {version},\n\"packages\": {{ \"\": {{ \"peerDependencies\": {{ \"absent\": \"1\" }} }},\n{}\n}}\n}}\n",
        packages.join(",\n")
    )
}

fn check(path: &str, text: &str) -> Vec<String> {
    Fixture::new("service", &[(path, text)]).lines(RULE)
}

/// The shared configuration of the npm tests: one required peer and one optional one.
const CONFIG: &str = r#""node_modules/@acme/config": { "version": "2.0.0", "peerDependencies": { "plugin-a": "^5.8.3", "plugin-b": "^2.0.0-rc.15" }, "peerDependenciesMeta": { "plugin-b": { "optional": true } } }"#;

#[test]
fn npm_peers_are_judged_in_both_lockfile_versions_and_both_files() {
    for version in [2, 3] {
        for file in [
            "package-lock.json",
            "npm-shrinkwrap.json",
            "apps/a/package-lock.json",
        ] {
            let of = |packages: &[&str]| check(file, &npm(version, packages));
            assert_eq!(
                of(&[CONFIG, r#""node_modules/plugin-a": { "version": "5.9.0" }"#]),
                [""; 0],
                "the optional peer may be absent"
            );
            assert_eq!(
                of(&[CONFIG]),
                [format!("missing {file}:4 @acme/config>plugin-a")]
            );
            assert_eq!(
                of(&[
                    CONFIG,
                    r#""node_modules/plugin-a": { "version": "1.53.1" }"#,
                    r#""node_modules/plugin-b": { "version": "1.0.5" }"#,
                ]),
                [
                    format!("version {file}:4 @acme/config>plugin-a"),
                    format!("version {file}:4 @acme/config>plugin-b"),
                ]
            );
            assert_eq!(
                of(&[
                    CONFIG,
                    r#""node_modules/plugin-a": { "version": "5.8.3" }"#,
                    r#""node_modules/plugin-b": { "version": "2.0.0-rc.16" }"#,
                ]),
                [""; 0]
            );
        }
    }
}

#[test]
fn messages_name_the_package_the_peer_and_both_versions() {
    let missing = Fixture::new("service", &[("package-lock.json", &npm(3, &[CONFIG]))]);
    assert_eq!(
        message(&missing, RULE),
        "package-lock.json locks @acme/config 2.0.0 without its peer plugin-a, which it asks for in \"^5.8.3\""
    );
    let old = npm(
        3,
        &[
            CONFIG,
            r#""node_modules/plugin-a": { "version": "1.53.1" }"#,
        ],
    );
    let old = Fixture::new("service", &[("package-lock.json", &old)]);
    assert_eq!(
        message(&old, RULE),
        "package-lock.json locks plugin-a 1.53.1, but its peer range in @acme/config 2.0.0 is \"^5.8.3\""
    );
    let findings = old.check(RULE, "{}").expect("the rule runs");
    assert_eq!(
        findings[0].target.as_deref(),
        Some("package-lock.json:@acme/config>plugin-a")
    );
}

/// The nearest `node_modules` decides: a right version at the root does not help a package that
/// loads a wrong one, a wrong one at the root does not harm a package that has its own, and a
/// version in a place the package cannot load is not there.
#[test]
fn an_npm_peer_is_the_nearest_one_going_up() {
    let nested = r#""node_modules/app/node_modules/ui": { "version": "1.0.0", "peerDependencies": { "core": "^2" } }"#;
    let of = |packages: &[&str]| check("package-lock.json", &npm(3, packages));
    let (old, new) = (
        r#""node_modules/core": { "version": "1.0.0" }"#,
        r#""node_modules/core": { "version": "2.0.0" }"#,
    );
    let beside_old = r#""node_modules/app/node_modules/core": { "version": "1.5.0" }"#;
    let beside_new = r#""node_modules/app/node_modules/core": { "version": "2.5.0" }"#;
    assert_eq!(of(&[nested, new]), [""; 0]);
    assert_eq!(of(&[nested, old, beside_new]), [""; 0]);
    assert_eq!(
        of(&[nested, new, beside_old]),
        ["version package-lock.json:4 ui>core"]
    );
    assert_eq!(
        of(&[
            nested,
            r#""node_modules/other/node_modules/core": { "version": "2.0.0" }"#
        ]),
        ["missing package-lock.json:4 ui>core"]
    );
}

/// A package nested in a workspace member looks there first, then at the root.
#[test]
fn an_npm_package_nested_in_a_workspace_member_is_judged() {
    let member = r#""packages/a": { "version": "1.0.0", "peerDependencies": { "absent": "1" } }"#;
    let nested = r#""packages/a/node_modules/ui": { "version": "1.0.0", "peerDependencies": { "core": "^2" } }"#;
    let core = |place: &str, version: &str| {
        format!(r#""{place}node_modules/core": {{ "version": "{version}" }}"#)
    };
    let of = |cores: &[String]| {
        let mut packages = vec![member, nested];
        packages.extend(cores.iter().map(String::as_str));
        check("package-lock.json", &npm(3, &packages))
    };
    assert_eq!(of(&[core("", "2.0.0")]), [""; 0]);
    assert_eq!(
        of(&[core("", "2.0.0"), core("packages/a/", "1.0.0")]),
        ["version package-lock.json:5 ui>core"]
    );
    assert_eq!(
        of(&[core("packages/b/", "2.0.0")]),
        ["missing package-lock.json:5 ui>core"]
    );
}

#[test]
fn an_npm_link_an_alias_and_an_own_dependency_are_read_as_npm_does() {
    let ui = r#""node_modules/ui": { "version": "1.0.0", "peerDependencies": { "core": "^2" } }"#;
    let link = r#""node_modules/core": { "resolved": "packages/core", "link": true }"#;
    let with = |version: &str| {
        let project = format!(r#""packages/core": {{ "name": "core", "version": "{version}" }}"#);
        check("package-lock.json", &npm(3, &[ui, link, &project]))
    };
    assert_eq!(with("2.1.0"), [""; 0]);
    assert_eq!(with("1.0.0"), ["version package-lock.json:4 ui>core"]);
    // Without an entry of its own, the project's package.json says the version.
    let linked = npm(3, &[ui, link]);
    let tree = [
        ("web/package-lock.json", linked.as_str()),
        (
            "web/packages/core/package.json",
            r#"{ "version": "1.0.0" }"#,
        ),
    ];
    assert_eq!(
        Fixture::new("service", &tree).lines(RULE),
        ["version web/package-lock.json:4 ui>core"]
    );
    assert_eq!(
        check("package-lock.json", &linked),
        [""; 0],
        "no version, not judged"
    );

    let alias = r#""node_modules/old-ui": { "name": "ui", "version": "1.0.0", "peerDependencies": { "core": "^2" } }"#;
    assert_eq!(
        check("package-lock.json", &npm(3, &[alias])),
        ["missing package-lock.json:4 ui>core"]
    );
    let own = r#""node_modules/ui": { "version": "1.0.0", "dependencies": { "core": "1" }, "peerDependencies": { "core": "^2" } }"#;
    let core = r#""node_modules/core": { "version": "1.0.0" }"#;
    assert_eq!(check("package-lock.json", &npm(3, &[own, core])), [""; 0]);
}

/// A project's own peers are what it asks of its users; a tag is no range; `.npmrc` says nothing.
#[test]
fn projects_tags_and_install_settings_do_not_decide() {
    let member = r#""packages/ui": { "version": "1.0.0", "peerDependencies": { "core": "^2" } }"#;
    let tag =
        r#""node_modules/ui": { "version": "1.0.0", "peerDependencies": { "core": "next" } }"#;
    let core = r#""node_modules/core": { "version": "1.0.0" }"#;
    assert_eq!(
        check("package-lock.json", &npm(3, &[member, tag, core])),
        [""; 0]
    );

    let lock = npm(3, &[CONFIG]);
    let tree = [
        ("package-lock.json", lock.as_str()),
        (".npmrc", "legacy-peer-deps=true\n"),
    ];
    assert_eq!(
        Fixture::new("service", &tree).lines(RULE),
        ["missing package-lock.json:4 @acme/config>plugin-a"]
    );
}

/// One package version in two places is one finding for each version of the peer it loads.
#[test]
fn a_repeated_mismatch_is_one_finding() {
    let ui = |place: &str| {
        format!(
            r#""{place}node_modules/ui": {{ "version": "1.0.0", "peerDependencies": {{ "core": "^2" }} }}"#
        )
    };
    let lock = npm(
        3,
        &[
            &ui(""),
            &ui("node_modules/a/"),
            &ui("node_modules/b/"),
            r#""node_modules/core": { "version": "1.0.0" }"#,
            r#""node_modules/b/node_modules/core": { "version": "1.1.0" }"#,
        ],
    );
    assert_eq!(
        check("package-lock.json", &lock),
        [
            "version package-lock.json:4 ui>core",
            "version package-lock.json:6 ui>core",
        ]
    );
}

/// A pnpm 9 lockfile where `@acme/config` got `resolved` (lines of its snapshot).
fn pnpm9(suffix: &str, resolved: &str) -> String {
    format!(
        "lockfileVersion: '9.0'

importers:

  .: {{}}

packages:

  '@acme/config@2.0.0':
    resolution: {{integrity: sha512-a}}
    peerDependencies:
      plugin-a: ^5.8.3
      plugin-b: ^2.0.0-rc.15
    peerDependenciesMeta:
      plugin-b:
        optional: true

snapshots:

  '@acme/config@2.0.0{suffix}':
    dependencies:
      other: 1.0.0
{resolved}"
    )
}

/// The same package in a pnpm 6 lockfile.
fn pnpm6(suffix: &str, resolved: &str) -> String {
    format!(
        "lockfileVersion: '6.0'

packages:

  /@acme/config@2.0.0{suffix}:
    resolution: {{integrity: sha512-a}}
    peerDependencies:
      plugin-a: ^5.8.3
      plugin-b: ^2.0.0-rc.15
    peerDependenciesMeta:
      plugin-b:
        optional: true
    dependencies:
      other: 1.0.0
{resolved}"
    )
}

#[test]
fn pnpm_peers_are_judged_in_both_lockfile_versions() {
    let a = |version: &str| format!("      plugin-a: {version}\n");
    let both = |a: &str, b: &str| {
        format!("      plugin-a: {a}\n    optionalDependencies:\n      plugin-b: {b}\n")
    };
    for (write, line) in [(pnpm9 as fn(&str, &str) -> String, 12), (pnpm6, 8)] {
        let of = |suffix: &str, resolved: &str| check("pnpm-lock.yaml", &write(suffix, resolved));
        assert_eq!(of("(plugin-a@5.9.0)", &a("5.9.0")), [""; 0]);
        assert_eq!(of("(plugin-a@5.9.0)", &a("5.9.0(eslint@9.0.0)")), [""; 0]);
        assert_eq!(
            of("", ""),
            [format!(
                "missing pnpm-lock.yaml:{line} @acme/config>plugin-a"
            )]
        );
        assert_eq!(
            of(
                "(plugin-a@1.53.1)(plugin-b@1.0.5)",
                &both("1.53.1", "1.0.5")
            ),
            [
                format!("version pnpm-lock.yaml:{line} @acme/config>plugin-a"),
                format!("version pnpm-lock.yaml:{} @acme/config>plugin-b", line + 1),
            ]
        );
        assert_eq!(
            of("(plugin-a@5.8.3)", &both("5.8.3", "2.0.0-rc.16")),
            [""; 0]
        );
    }
}

#[test]
fn a_pnpm_alias_a_tarball_and_a_link_give_their_version() {
    for (nine, line) in [(true, 12), (false, 8)] {
        let wrong = [format!(
            "version pnpm-lock.yaml:{line} @acme/config>plugin-a"
        )];
        let of = |reference: &str, more: &str, files: &[(&str, &str)]| {
            let resolved = format!("      plugin-a: {reference}\n");
            let lock = if nine {
                pnpm9("(x)", &resolved).replace("\nsnapshots:", &format!("\n{more}snapshots:"))
            } else {
                format!("{}\n{more}", pnpm6("(x)", &resolved))
            };
            let mut tree = vec![("pnpm-lock.yaml", lock.as_str())];
            tree.extend_from_slice(files);
            Fixture::new("service", &tree).lines(RULE)
        };
        // 6 starts the key of a package from the registry with `/`, and names a tarball's package
        // in its entry; 9 does so in the key.
        let slash = if nine { "" } else { "/" };
        let alias = |package: &str| format!("'{slash}@acme/fork@{package}'");
        assert_eq!(of(&alias("1.0.0(eslint@9.0.0)"), "", &[]), wrong);
        assert_eq!(of(&alias("5.9.0"), "", &[]), [""; 0]);
        let tarball = |version: &str| {
            if nine {
                format!("  plugin-a@file:vendor/a.tgz:\n    version: {version}\n\n")
            } else {
                format!("  file:vendor/a.tgz:\n    name: plugin-a\n    version: {version}\n\n")
            }
        };
        assert_eq!(of("file:vendor/a.tgz", &tarball("1.0.0"), &[]), wrong);
        assert_eq!(of("file:vendor/a.tgz", &tarball("5.8.4"), &[]), [""; 0]);
        let manifest = |text: &'static str| [("packages/a/package.json", text)];
        let link = |files: &[(&str, &str)]| of("link:packages/a", "", files);
        assert_eq!(link(&manifest(r#"{ "version": "1.0.0" }"#)), wrong);
        assert_eq!(link(&manifest(r#"{ "version": "5.8.4" }"#)), [""; 0]);
        assert_eq!(link(&[]), [""; 0], "no version, not judged");
    }
}

/// `core` is a project of the workspace that pnpm installs as a copy (`injected`), `ui` a package
/// from a directory outside the workspace; pnpm writes no version for either.
const DIRECTORIES_9: &str = "lockfileVersion: '9.0'

importers:

  packages/app:
    dependencies:
      core:
        specifier: workspace:*
        version: file:packages/core
      ui:
        specifier: file:../../vendor/ui
        version: file:vendor/ui(core@file:packages/core)
    dependenciesMeta:
      core:
        injected: true

  packages/core: {}

packages:

  core@file:packages/core:
    resolution: {directory: packages/core, type: directory}
    peerDependencies:
      absent: ^5

  ui@file:vendor/ui:
    resolution: {directory: vendor/ui, type: directory}
    peerDependencies:
      core: ^2

snapshots:

  core@file:packages/core: {}

  ui@file:vendor/ui(core@file:packages/core):
    dependencies:
      core: file:packages/core
";

/// The same install in a pnpm 6 lockfile.
const DIRECTORIES_6: &str = "lockfileVersion: '6.0'

importers:

  packages/app:
    dependencies:
      core:
        specifier: workspace:*
        version: file:packages/core
      ui:
        specifier: file:../../vendor/ui
        version: file:vendor/ui(core@1.0.0)
    dependenciesMeta:
      core:
        injected: true

  packages/core: {}

packages:

  file:packages/core:
    resolution: {directory: packages/core, type: directory}
    name: core
    peerDependencies:
      absent: ^5
    dev: false

  file:vendor/ui(core@1.0.0):
    resolution: {directory: vendor/ui, type: directory}
    id: file:vendor/ui
    name: ui
    peerDependencies:
      core: ^2
    dependencies:
      core: file:packages/core
    dev: false
";

/// The version of a directory is in its `package.json`; a project's own peers are not judged,
/// injected or not, and those of a directory outside the workspace are.
#[test]
fn a_pnpm_directory_is_a_peer_by_its_manifest_and_a_package_unless_it_is_a_project() {
    for lock in [DIRECTORIES_9, DIRECTORIES_6] {
        let line = 1 + lock
            .lines()
            .position(|line| line == "      core: ^2")
            .expect("the peer's line");
        let with = |lock: &str, files: &[(&str, &str)]| {
            let mut tree = vec![("web/pnpm-lock.yaml", lock)];
            tree.extend_from_slice(files);
            Fixture::new("service", &tree)
        };
        let core = |text: &'static str| ("web/packages/core/package.json", text);
        let ui = ("web/vendor/ui/package.json", r#"{ "version": "3.0.0" }"#);

        let old = with(lock, &[core(r#"{ "version": "1.0.0" }"#), ui]);
        assert_eq!(
            old.lines(RULE),
            [format!("version web/pnpm-lock.yaml:{line} ui>core")]
        );
        assert_eq!(
            message(&old, RULE),
            "web/pnpm-lock.yaml locks core 1.0.0, but its peer range in ui 3.0.0 is \"^2\""
        );
        let met = with(lock, &[core(r#"{ "version": "2.1.0" }"#), ui]);
        assert_eq!(met.lines(RULE), [""; 0]);
        for unversioned in [with(lock, &[ui]), with(lock, &[core("{}"), ui])] {
            assert_eq!(unversioned.lines(RULE), [""; 0], "no version, not judged");
        }

        let without = lock.replace("    dependencies:\n      core: file:packages/core\n", "");
        assert_ne!(without, lock);
        assert_eq!(
            message(&with(&without, &[]), RULE),
            "web/pnpm-lock.yaml locks ui file:vendor/ui without its peer core, which it asks for in \"^2\""
        );
    }
}

/// Each set of peers a package is installed with is judged; the document about pnpm itself is not.
#[test]
fn every_pnpm_variant_is_judged_and_only_the_last_document() {
    let mut lock = pnpm9("(plugin-a@5.9.0)", "      plugin-a: 5.9.0\n");
    lock.push_str(
        "\n  '@acme/config@2.0.0(plugin-a@1.0.0)':\n    dependencies:\n      plugin-a: 1.0.0\n",
    );
    assert_eq!(
        check("pnpm-lock.yaml", &lock),
        ["version pnpm-lock.yaml:12 @acme/config>plugin-a"]
    );
    let own = pnpm9("", "");
    let clean = pnpm9("(plugin-a@5.9.0)", "      plugin-a: 5.9.0\n");
    assert_eq!(
        check("pnpm-lock.yaml", &format!("---\n{own}\n---\n{clean}")),
        [""; 0]
    );
    let first = format!("---\n{clean}\n---\n");
    let line = first.lines().count() + 12;
    assert_eq!(
        check("pnpm-lock.yaml", &format!("{first}{own}")),
        [format!(
            "missing pnpm-lock.yaml:{line} @acme/config>plugin-a"
        )]
    );
}

/// A lockfile the rule does not read is a finding, not silence and not a stop.
#[test]
fn a_lockfile_the_rule_does_not_read_is_reported() {
    let cases = [
        (
            "package-lock.json",
            "{ \"lockfileVersion\": 1 }",
            "lockfileVersion 1",
        ),
        (
            "package-lock.json",
            "{ \"lockfileVersion\": 4 }",
            "lockfileVersion 4",
        ),
        ("npm-shrinkwrap.json", "{}", "without a lockfileVersion"),
        (
            "pnpm-lock.yaml",
            "lockfileVersion: 5.4\n",
            "lockfileVersion 5.4",
        ),
        (
            "pnpm-lock.yaml",
            "lockfileVersion: '10.0'\n",
            "lockfileVersion 10.0",
        ),
        ("pnpm-lock.yaml", "", "without a lockfileVersion"),
        ("yarn.lock", "# yarn lockfile v1\n", "a lockfile of Yarn"),
        ("bun.lock", "{}", "a lockfile of Bun"),
        ("bun.lockb", "\u{1}", "a lockfile of Bun"),
    ];
    for (path, text, what) in cases {
        let fixture = Fixture::new("service", &[(path, text)]);
        assert_eq!(fixture.lines(RULE), [format!("unread {path} {path}")]);
        let message = message(&fixture, RULE);
        assert!(message.contains(what), "{message}");
    }
    let tree = [("a/node_modules/b/yarn.lock", ""), ("package.json", "{}")];
    assert_eq!(Fixture::new("service", &tree).lines(RULE), [""; 0]);
}

/// A lockfile that says nothing about what its project installs is reported; one of a project that
/// installs nothing is not.
#[test]
fn a_lockfile_without_its_packages_is_reported_when_the_project_has_dependencies() {
    let manifest = r#"{ "devDependencies": { "a": "1" } }"#;
    let importer = |version: &str| {
        format!(
            "lockfileVersion: '9.0'\nimporters:\n  .:\n    dependencies:\n      a:\n        specifier: '1'\n        version: {version}\n"
        )
    };
    let (npm, pnpm) = ("package-lock.json", "pnpm-lock.yaml");
    let nine = "lockfileVersion: '9.0'\n";
    let cases: [(&str, String, &str, Option<&str>); 13] = [
        (
            npm,
            r#"{ "lockfileVersion": 3 }"#.into(),
            manifest,
            Some("packages"),
        ),
        (npm, r#"{ "lockfileVersion": 3 }"#.into(), "{}", None),
        (
            npm,
            r#"{ "lockfileVersion": 3, "packages": {} }"#.into(),
            "{}",
            None,
        ),
        (
            npm,
            r#"{ "lockfileVersion": 2, "dependencies": { "a": { "version": "1.0.0" } } }"#.into(),
            "{}",
            Some("packages"),
        ),
        (
            npm,
            r#"{ "lockfileVersion": 3, "packages": { "": { "dependencies": { "a": "1" } } } }"#
                .into(),
            "{}",
            Some("packages"),
        ),
        (
            npm,
            r#"{ "lockfileVersion": 3, "packages": { "": {} } }"#.into(),
            "{}",
            None,
        ),
        (pnpm, nine.into(), "{}", None),
        (pnpm, importer("1.0.0"), "{}", Some("packages")),
        (pnpm, importer("link:packages/a"), "{}", None),
        (
            pnpm,
            format!("{nine}packages:\n  a@1.0.0:\n    resolution: {{integrity: sha512-a}}\n"),
            "{}",
            Some("snapshots"),
        ),
        (
            pnpm,
            format!("{nine}snapshots:\n  a@1.0.0: {{}}\n"),
            "{}",
            Some("packages"),
        ),
        (
            pnpm,
            "lockfileVersion: '6.0'\ndependencies:\n  a:\n    specifier: '1'\n    version: 1.0.0\n"
                .into(),
            "{}",
            Some("packages"),
        ),
        (pnpm, "lockfileVersion: '6.0'\n".into(), "{}", None),
    ];
    for (path, text, manifest, section) in cases {
        let tree = [(path, text.as_str()), ("package.json", manifest)];
        let fixture = Fixture::new("service", &tree);
        let Some(section) = section else {
            assert_eq!(fixture.lines(RULE), [""; 0], "{text}");
            continue;
        };
        assert_eq!(
            fixture.lines(RULE),
            [format!("unread {path} {path}")],
            "{text}"
        );
        let message = message(&fixture, RULE);
        assert!(
            message.contains(&format!("{path} has nothing under {section}, ")),
            "{message}"
        );
    }
}

#[test]
fn a_broken_lockfile_stops_the_run_and_is_named() {
    for (path, text, expected) in [
        (
            "package-lock.json",
            "{ \"lockfileVersion\": 3,",
            "package-lock.json is not JSON",
        ),
        (
            "pnpm-lock.yaml",
            "lockfileVersion: [",
            "pnpm-lock.yaml is not YAML",
        ),
    ] {
        let error = Fixture::new("service", &[(path, text)])
            .check(RULE, "{}")
            .expect_err(path);
        assert!(error.message().contains(expected), "{}", error.message());
    }
}

#[test]
fn ignore_leaves_lockfiles_out_and_a_glob_that_matches_none_is_reported() {
    let lock = npm(3, &[CONFIG]);
    let tree = [
        ("package-lock.json", lock.as_str()),
        ("tests/fixtures/a/yarn.lock", ""),
        ("tests/fixtures/a/b/package-lock.json", lock.as_str()),
    ];
    let of = |options: &str| Fixture::new("service", &tree).check(RULE, options);
    assert_eq!(
        lines(&of(r#"{ "ignore": ["tests/fixtures/**"] }"#).expect("the rule runs")),
        ["missing package-lock.json:4 @acme/config>plugin-a"]
    );
    assert_eq!(
        lines(
            &of(r#"{ "ignore": ["package-lock.json", "tests/*/yarn.lock", "tests/**"] }"#)
                .expect("the rule runs")
        ),
        ["stale-ignore gate.toml tests/*/yarn.lock"]
    );
    for (options, expected) in [
        (r#"{ "ignore": ["a[" ] }"#, "\"a[\" is not a glob"),
        (r#"{ "ignore": [" "] }"#, "a glob is empty"),
        (r#"{ "ignore": ["b", "a", "a"] }"#, "\"a\" is listed twice"),
        (r#"{ "skip": [] }"#, "unknown field `skip`"),
    ] {
        let error = of(options).expect_err(options);
        assert!(error.is_config(), "{options}");
        assert!(error.message().contains(expected), "{}", error.message());
    }
}

/// Neither a comment nor a longer glob that holds the same text takes the finding. The fixture names
/// no configuration file, as the host does for the repository's call when the root is a project: the
/// finding is still in the root `gate.toml`, and an exception can name it by that file.
#[test]
fn a_stale_glob_is_reported_on_the_line_that_lists_it() {
    let config =
        "# \"yarn.lock\" is left out below\nignore = [\n  \"a/yarn.lock\",\n  \"yarn.lock\",\n]\n";
    let fixture = Fixture::new("service", &[("a/yarn.lock", ""), ("gate.toml", config)]);
    let findings = fixture
        .check(RULE, r#"{ "ignore": ["a/yarn.lock", "yarn.lock"] }"#)
        .expect("the rule runs");
    assert_eq!(lines(&findings), ["stale-ignore gate.toml:4 yarn.lock"]);
    assert_eq!(findings[0].target.as_deref(), Some("gate.toml:yarn.lock"));
}
