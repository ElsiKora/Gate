//! The list of files of a tsconfig: against the table of cases `tsc --listFilesOnly` is held to as
//! well, and for what `tsc` does not say, an option nothing settles and a base outside the project.

use std::collections::{BTreeMap, BTreeSet};

use gate_sdk::serde::Deserialize;
use gate_sdk::{Tree, TreeHost, serde_json};

use super::config::{Fault, Paths, Reader};
use super::listed;

/// The table: trees, their tsconfigs, and the files `tsc` lists for each, in order, or `"refused"`.
/// Under `unknown` stand the files of a list that `tsc` can know and the rule cannot.
const CASES: &str = include_str!("../../tests/tsconfig_parts/cases.json");

#[derive(Deserialize)]
#[serde(crate = "gate_sdk::serde", deny_unknown_fields)]
struct Case {
    name: String,
    files: Vec<String>,
    configs: BTreeMap<String, String>,
    expect: BTreeMap<String, serde_json::Value>,
}

/// Tracked files and their text, by their path relative to the project.
#[derive(Default)]
struct Files(BTreeMap<String, String>);

impl Files {
    fn new(files: &[(&str, &str)]) -> Self {
        Self(
            files
                .iter()
                .map(|(path, text)| ((*path).to_owned(), (*text).to_owned()))
                .collect(),
        )
    }

    /// The files the tsconfig at `path` names, in a project at `project`.
    fn named(&self, project: &str, path: &str) -> Result<Vec<String>, Fault> {
        let reader = Reader {
            tree: Tree::new(self),
            paths: Paths::new(project),
        };
        let tracked: BTreeSet<String> = self
            .0
            .keys()
            .filter(|path| !path.starts_with("../"))
            .map(|path| reader.paths.in_repository(path))
            .collect();
        let config = reader.read(path)?;
        listed(&reader, &config, path, path, &tracked).map(|files| files.into_iter().collect())
    }
}

impl TreeHost for Files {
    fn list(&self, prefix: &str) -> Vec<String> {
        self.0
            .keys()
            .filter(|path| path.starts_with(prefix))
            .cloned()
            .collect()
    }

    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.get(path).map(|text| text.clone().into_bytes())
    }

    fn changed(&self) -> Option<Vec<String>> {
        None
    }
}

#[test]
fn the_list_is_the_one_tsc_gives() {
    let cases: Vec<Case> = serde_json::from_str(CASES).expect("the table is JSON");
    let mut wrong = Vec::new();
    for case in &cases {
        let mut files = Files::default();
        for path in &case.files {
            files.0.insert(path.clone(), "{}".to_owned());
        }
        files.0.extend(case.configs.clone());
        for (path, expected) in &case.expect {
            // Of a path above the repository the rule knows no list, and `tsc` has one.
            let above = expected.get("unknown");
            let list: Option<Vec<String>> = above.or(Some(expected)).and_then(|list| {
                let list = list.as_array()?.iter();
                Some(
                    list.map(|file| file.as_str().expect("a path").to_owned())
                        .collect(),
                )
            });
            for project in ["", "apps/api"] {
                let found = files.named(project, path).map_err(|fault| fault.message);
                let right = match (&found, above) {
                    // Below another folder of the repository the same path may lead into it.
                    (Err(_), Some(_)) => true,
                    (Ok(_), Some(_)) if project.is_empty() => false,
                    (found, _) => found.as_ref().ok() == list.as_ref(),
                };
                if !right {
                    wrong.push(format!(
                        "{}: {path} in {project:?}\n  tsc  {expected}\n  rule {found:?}",
                        case.name
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn an_option_nothing_settles_matters_only_when_the_list_depends_on_it() {
    let package = r#"{"extends":"@tsconfig/node24/tsconfig.json","include":["src"]}"#;
    let key = |files: &[(&str, &str)]| {
        Files::new(files)
            .named("", "tsconfig.json")
            .map_err(|fault| fault.key)
    };
    let typescript: Result<Vec<String>, String> = Ok(vec!["src/a.ts".to_owned()]);

    // The package may turn `allowJs` on.
    assert_eq!(
        key(&[("tsconfig.json", package), ("src/a.ts", "")]),
        typescript
    );
    assert_eq!(
        key(&[
            ("tsconfig.json", package),
            ("src/a.ts", ""),
            ("src/b.js", "")
        ]),
        Err("allowJs".to_owned())
    );
    for (options, expected) in [
        (r#"{"allowJs":false}"#, typescript.clone()),
        (r#"{"allowJs":null}"#, Err("allowJs".to_owned())),
        (r#"{"allowJs":null,"checkJs":false}"#, typescript.clone()),
        (r#"{"checkJs":true}"#, Err("allowJs".to_owned())),
        (
            r#"{"allowJs":true}"#,
            Ok(vec!["src/a.ts".to_owned(), "src/b.js".to_owned()]),
        ),
    ] {
        let tsconfig = format!(
            r#"{{"extends":"@tsconfig/node24/tsconfig.json","include":["src"],"compilerOptions":{options}}}"#
        );
        assert_eq!(
            key(&[
                ("tsconfig.json", tsconfig.as_str()),
                ("src/a.ts", ""),
                ("src/b.js", "")
            ]),
            expected,
            "{options}"
        );
    }

    // The default of `resolveJsonModule` is not the same in every version.
    let json = r#"{"include":["src","src/*.json"]}"#;
    assert_eq!(
        key(&[("tsconfig.json", json), ("src/a.ts", "")]),
        typescript
    );
    assert_eq!(
        key(&[
            ("tsconfig.json", json),
            ("src/a.ts", ""),
            ("src/b.json", "")
        ]),
        Err("resolveJsonModule".to_owned())
    );
}

#[test]
fn a_package_that_may_say_which_files_are_meant_leaves_the_list_open() {
    for (extends, rest, expected) in [
        (r#""@acme/tsconfig""#, "", Err("include")),
        (r#"["./own.json","@acme/tsconfig"]"#, "", Err("include")),
        // What comes after the package settles it.
        (r#"["@acme/tsconfig","./own.json"]"#, "", Ok("src/a.ts")),
        (
            r#""@acme/tsconfig""#,
            r#","include":["src"]"#,
            Ok("src/a.ts"),
        ),
        (r#""@acme/tsconfig""#, r#","files":["b.ts"]"#, Ok("b.ts")),
        (
            r#"["./own.json","@acme/tsconfig","./own.json"]"#,
            "",
            Ok("src/a.ts"),
        ),
        // The package may leave the list of a base before it, or replace it.
        (
            r#"["./own.json","@acme/tsconfig"]"#,
            r#","files":["b.ts"]"#,
            Err("include"),
        ),
        (
            r#"["./files.json","@acme/tsconfig"]"#,
            r#","include":["src"]"#,
            Err("files"),
        ),
        (r#"["./both.json"]"#, r#","files":["b.ts"]"#, Err("include")),
        (
            r#"["./own.json","@acme/tsconfig"]"#,
            r#","include":["src"]"#,
            Ok("src/a.ts"),
        ),
    ] {
        let tsconfig = format!(r#"{{"extends":{extends}{rest}}}"#);
        let found = Files::new(&[
            ("own.json", r#"{"include":["src"]}"#),
            ("files.json", r#"{"files":["b.ts"]}"#),
            (
                "both.json",
                r#"{"extends":["./own.json","@acme/tsconfig"]}"#,
            ),
            ("tsconfig.json", tsconfig.as_str()),
            ("src/a.ts", ""),
            ("b.ts", ""),
        ])
        .named("", "tsconfig.json")
        .map_err(|fault| fault.key);
        assert_eq!(
            found,
            expected
                .map(|file| vec![file.to_owned()])
                .map_err(str::to_owned),
            "{tsconfig}"
        );
    }
}

#[test]
fn a_path_whose_place_is_not_known_is_never_left_out_in_silence() {
    for (text, message) in [
        (
            r#"{"include":["src","../**/*"]}"#,
            "tsconfig.json holds \"../**/*\" in include, which leads above the repository, whose place the plugin does not know",
        ),
        (
            r#"{"include":["src"],"exclude":["../**/unit"]}"#,
            "tsconfig.json holds \"../**/unit\" in exclude, which leads above the repository, whose place the plugin does not know",
        ),
        (
            r#"{"files":["../clone/src/a.ts"]}"#,
            "tsconfig.json holds \"../clone/src/a.ts\" in files, which leads above the repository, whose place the plugin does not know",
        ),
        (
            r#"{"include":["src"],"compilerOptions":{"outDir":".."}}"#,
            "tsconfig.json holds \"..\" in outDir, which is excluded and may hold the whole repository",
        ),
        (
            r#"{"include":["","src"]}"#,
            "tsconfig.json holds \"\" in include, an empty entry, which versions of tsc read differently",
        ),
        (
            r#"{"include":["${CONFIGDIR}/src","src"]}"#,
            "tsconfig.json holds \"${CONFIGDIR}/src\" in include, where tsc does not replace the folder, which it knows as ${configDir}",
        ),
    ] {
        let fault = Files::new(&[("tsconfig.json", text), ("src/a.ts", "")])
            .named("", "tsconfig.json")
            .expect_err(text);
        assert_eq!(fault.message, message);
    }

    // With an exclude, the output folder excludes nothing.
    assert_eq!(
        Files::new(&[
            (
                "tsconfig.json",
                r#"{"include":["src"],"exclude":[],"compilerOptions":{"outDir":".."}}"#
            ),
            ("src/a.ts", "")
        ])
        .named("", "tsconfig.json"),
        Ok(vec!["src/a.ts".to_owned()])
    );
}

#[test]
fn a_wildcard_that_two_versions_read_differently_is_reported_when_the_list_depends_on_it() {
    let list = |include: &str, rest: &str| {
        let tsconfig = format!(
            r#"{{"include":["src/b.ts","{include}"],"compilerOptions":{{"allowJs":true}}{rest}}}"#
        );
        Files::new(&[
            ("tsconfig.json", tsconfig.as_str()),
            ("src/.c.js", ""),
            ("src/a.min.js", ""),
            ("src/b.ts", ""),
            ("lib/d.min.js/e.ts", ""),
        ])
        .named("", "tsconfig.json")
        .map_err(|fault| (fault.key, fault.message))
    };
    let only = |files: &[&str]| -> Result<Vec<String>, (String, String)> {
        Ok(files.iter().map(|file| (*file).to_owned()).collect())
    };
    for (include, path) in [
        ("src/a.*.js", "src/a.min.js"),
        ("src/a?min.js", "src/a.min.js"),
        ("src/*.c.js", "src/.c.js"),
        ("lib/*/e.ts", "lib/d.min.js/e.ts"),
    ] {
        assert_eq!(
            list(include, ""),
            Err((
                "versions".to_owned(),
                format!(
                    "tsconfig.json names other files to TypeScript 6 than to TypeScript 7, which read a wildcard differently beside a first . and a last .min.js: {path} is one"
                )
            )),
            "{include}"
        );
    }
    // Both versions agree here, or what they differ on is excluded.
    for (include, rest, files) in [
        ("src/*", "", only(&["src/b.ts"])),
        ("src/*.min.js", "", only(&["src/a.min.js", "src/b.ts"])),
        ("src/a.min.js", "", only(&["src/a.min.js", "src/b.ts"])),
        ("lib", "", only(&["lib/d.min.js/e.ts", "src/b.ts"])),
        (
            "src/a.*.js",
            r#","exclude":["**/*.min.js"]"#,
            only(&["src/b.ts"]),
        ),
    ] {
        assert_eq!(list(include, rest), files, "{include}");
    }
}

#[test]
fn a_null_list_is_refused_because_versions_read_it_differently() {
    for name in ["include", "exclude", "files"] {
        let tsconfig = format!(r#"{{"extends":"./base.json","{name}":null}}"#);
        let fault = Files::new(&[
            ("base.json", r#"{"include":["src"]}"#),
            ("tsconfig.json", tsconfig.as_str()),
            ("src/a.ts", ""),
        ])
        .named("", "tsconfig.json")
        .expect_err(name);
        assert_eq!(
            fault.message,
            format!("tsconfig.json holds {name}, which is not a list of strings")
        );
    }
}

#[test]
fn a_base_outside_the_project_is_read_when_it_is_granted() {
    let tsconfig = r#"{"extends":"../../tsconfig.base.json"}"#;
    let list = |files: &[(&str, &str)]| Files::new(files).named("apps/api", "tsconfig.json");

    // Its paths lead back into the project; a file of another project is in no list.
    assert_eq!(
        list(&[
            (
                "../../tsconfig.base.json",
                r#"{"include":["apps/api/src","packages/shared"],"files":["packages/shared/b.ts"]}"#
            ),
            ("../../packages/shared/b.ts", ""),
            ("tsconfig.json", tsconfig),
            ("src/a.ts", ""),
        ]),
        Ok(vec!["src/a.ts".to_owned()])
    );

    let missing = list(&[("tsconfig.json", tsconfig), ("src/a.ts", "")]).expect_err("no base");
    assert_eq!(missing.site.as_deref(), Some("tsconfig.json"));
    assert_eq!(
        missing.message,
        "tsconfig.json extends \"../../tsconfig.base.json\", which is no file the plugin can read"
    );
    assert!(
        missing.help.contains("reads = [\"tsconfig.base.json\"]"),
        "{}",
        missing.help
    );

    // A fault of the base is reported at the project's file that extends it.
    let broken = list(&[
        ("../../tsconfig.base.json", "[]"),
        ("tsconfig.json", tsconfig),
        ("src/a.ts", ""),
    ])
    .expect_err("a broken base");
    assert_eq!(broken.site.as_deref(), Some("tsconfig.json"));
    assert_eq!(broken.target, "../../tsconfig.base.json");
}
