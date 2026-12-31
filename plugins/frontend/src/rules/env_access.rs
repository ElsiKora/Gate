//! `frontend/env-access`: one module reads the environment, each key by a literal member, with the
//! pack's public prefix in the module the browser loads; Next.js and `TanStack` Start keep server
//! keys in a second module, which starts with their server-only import; a library reads no
//! environment. Next.js's `instrumentation.ts` may read the one key its guide reads there.

use gate_sdk::{NoOptions, Rule, Run};
use gate_typescript::SourceFile;
use gate_typescript::call::TypeScriptCall;
use gate_typescript::oxc_ast::AstKind;
use gate_typescript::oxc_ast::ast::{BindingPattern, Expression, Statement};
use gate_typescript::oxc_span::{GetSpan, Span};
use gate_typescript::value::string_like;

use crate::code::{Project, is_global};
use crate::options::{PACK, Pack};
use crate::rules::server_boundary::START_SERVER_ONLY;
use crate::rules::{Found, report};

/// The rule.
#[derive(Debug, Default)]
pub struct EnvAccess;

/// A module that reads the environment.
#[derive(Debug)]
struct Module {
    path: &'static str,
    /// The syntax it reads with.
    syntax: Syntax,
    /// For a module of keys only the server may see, the import it starts with, which fails a
    /// browser build that reaches it; `None` for the module the browser loads.
    guard: Option<&'static str>,
}

/// The environment module the browser loads. Its name is written out because common lint rules refuse
/// the abbreviation `env` in a file name.
const ENVIRONMENT: &str = "src/shared/config/environment.ts";

/// The module of the keys only the server may see.
const SERVER_ENVIRONMENT: &str = "src/shared/config/server-environment.ts";

/// The environment module of a Vite app.
const VITE_MODULES: [Module; 1] = [Module {
    path: ENVIRONMENT,
    syntax: Syntax::ImportMeta,
    guard: None,
}];

/// The environment modules of a `TanStack` Start app.
const START_MODULES: [Module; 2] = [
    Module {
        path: ENVIRONMENT,
        syntax: Syntax::ImportMeta,
        guard: None,
    },
    Module {
        path: SERVER_ENVIRONMENT,
        syntax: Syntax::Process,
        guard: Some(START_SERVER_ONLY),
    },
];

/// The environment modules of a Next.js app.
const NEXT_MODULES: [Module; 2] = [
    Module {
        path: ENVIRONMENT,
        syntax: Syntax::Process,
        guard: None,
    },
    Module {
        path: SERVER_ENVIRONMENT,
        syntax: Syntax::Process,
        guard: Some("server-only"),
    },
];

/// The keys Vite sets itself, without its public prefix.
const VITE_BUILT_INS: [&str; 5] = ["BASE_URL", "DEV", "MODE", "PROD", "SSR"];

/// The keys Next.js inlines without its public prefix.
const NEXT_BUILT_INS: [&str; 1] = ["NODE_ENV"];

/// The file whose code Next.js runs in each of its runtimes, at the root of a project with a root
/// `app/`. It compares [`NEXT_RUNTIME`] to import what only one of them supports:
/// <https://nextjs.org/docs/app/guides/instrumentation#importing-runtime-specific-code>.
const NEXT_INSTRUMENTATION: &str = "instrumentation.ts";

/// The key that names the runtime, which Next.js sets itself.
const NEXT_RUNTIME: &str = "NEXT_RUNTIME";

impl Rule<TypeScriptCall> for EnvAccess {
    type Options = NoOptions;

    const NAME: &'static str = "env-access";
    const TITLE: &'static str =
        "One module reads the environment, each key by a literal member with the public prefix";
    const ASPECTS: &'static [&'static str] = &["outside", "dynamic", "prefix", "server-guard"];
    const LANGUAGES: &'static [&'static str] = &["typescript"];
    const NEEDS: &'static [gate_sdk::Need] = &[PACK];

    fn check(&self, run: &mut Run<'_, NoOptions, TypeScriptCall>) -> gate_sdk::Result<()> {
        run.with_call(|run, shared| {
            let project = Project::new(run, shared)?;
            let found = check(&project)?;
            report(run, found);
            Ok(())
        })
    }
}

/// How a read reaches the environment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Syntax {
    /// `import.meta.env`, Vite's.
    ImportMeta,
    /// `process.env`, Node's and Next.js's.
    Process,
}

impl Syntax {
    fn text(self) -> &'static str {
        match self {
            Self::ImportMeta => "import.meta.env",
            Self::Process => "process.env",
        }
    }
}

/// One read of the environment.
struct Read {
    syntax: Syntax,
    line: u32,
    /// Its key when it is a literal member, the one form a bundler replaces.
    key: Option<String>,
    /// The keys it names in any form: a member, a literal in brackets, or what it destructures; empty
    /// when the source does not show them.
    named: Vec<String>,
}

/// The environment modules of `pack`, the one the browser loads first.
fn modules(pack: Pack) -> &'static [Module] {
    match pack {
        Pack::ReactVite => &VITE_MODULES,
        Pack::TanstackStart => &START_MODULES,
        Pack::Nextjs => &NEXT_MODULES,
        Pack::ReactLibrary => &[],
    }
}

fn check(project: &Project<'_, '_>) -> gate_sdk::Result<Vec<Found>> {
    let pack = project.pack;
    let mut found = Vec::new();

    for path in project.all_code() {
        let Some(file) = project.parse(path)? else {
            continue;
        };
        let module = modules(pack).iter().find(|module| module.path == path);

        if let Some(guard) = module.and_then(|module| module.guard)
            && !guarded(&file, guard)
        {
            found.push(Found::at(
                "server-guard",
                path,
                format!("{path} does not start with import \"{guard}\""),
                format!(
                    "start the module with import \"{guard}\", so a client bundle that imports it fails to build"
                ),
            ));
        }

        found.extend(reads(&file).iter().filter_map(|read| match module {
            Some(module) => inside(pack, module, read),
            None if read.syntax == Syntax::Process
                && read.key.is_some()
                && names_the_runtime(pack, path, read) =>
            {
                None
            }
            None => Some(outside(pack, path, read)),
        }));
    }

    Ok(found)
}

/// Whether `read` of `path` takes [`NEXT_RUNTIME`] and nothing else, in any form, in the one file that
/// may read it.
fn names_the_runtime(pack: Pack, path: &str, read: &Read) -> bool {
    pack == Pack::Nextjs
        && path == NEXT_INSTRUMENTATION
        && !read.named.is_empty()
        && read.named.iter().all(|key| key == NEXT_RUNTIME)
}

/// The finding about one read of `path`, which is no environment module.
fn outside(pack: Pack, path: &str, read: &Read) -> Found {
    let text = read.syntax.text();
    let modules = modules(pack);
    let same: Vec<&Module> = modules
        .iter()
        .filter(|module| module.syntax == read.syntax)
        .collect();
    // The module that reads with the same syntax, or else the one the browser loads.
    let Some(home) = same.first().copied().or(modules.first()) else {
        return Found::at(
            "outside",
            path,
            format!("{path} reads {text}; a library reads no environment"),
            "take the value from the caller, through props or a setup function",
        )
        .line(read.line)
        .named(text);
    };
    let paths: Vec<&str> = modules.iter().map(|module| module.path).collect();
    let message = format!("{path} reads {text} outside {}", paths.join(" and "));

    // Where both modules read with one syntax, the keys decide between them. A key without the public
    // prefix may lack it by mistake, but only a value that may be public takes it.
    let prefix = public_prefix(pack);
    let public_keys = read.named.iter().filter(|key| public(pack, key)).count();
    let help = match same.as_slice() {
        _ if names_the_runtime(pack, path, read) => {
            format!("read it here as process.env.{NEXT_RUNTIME}")
        }
        [browser, server] if public_keys == 0 && !read.named.is_empty() => format!(
            "read the key in {} and import the typed value in server code; only if the value may be public, name the key {prefix}<KEY> and read it in {}",
            server.path, browser.path
        ),
        [browser, server] if public_keys < read.named.len() || read.named.is_empty() => format!(
            "read each key by its name, a {prefix}<KEY> in {} and any other in {}, and import the typed value from there",
            browser.path, server.path
        ),
        _ => format!(
            "read the key in {} and import the typed value from there",
            home.path
        ),
    };
    Found::at("outside", path, message, help)
        .line(read.line)
        .named(text)
}

/// The finding about one read of the environment module `module`; `None` when the read is as the
/// pack wants it.
fn inside(pack: Pack, module: &Module, read: &Read) -> Option<Found> {
    let path = module.path;
    let text = read.syntax.text();
    let expected = module.syntax.text();

    if read.syntax != module.syntax {
        let other = modules(pack)
            .iter()
            .find(|other| other.syntax == read.syntax);
        let (message, help) = match other {
            Some(other) => (
                format!("{path} reads {text}, which belongs in {}", other.path),
                format!(
                    "read the key in {}, or here as {expected}.<KEY>",
                    other.path
                ),
            ),
            None => (
                format!(
                    "{path} reads {text}; the {} pack reads {expected}",
                    pack.name()
                ),
                format!("read the key as {expected}.<KEY>"),
            ),
        };
        return Some(
            Found::at("prefix", path, message, help)
                .line(read.line)
                .named(text),
        );
    }

    let Some(key) = &read.key else {
        // Start's server reads the real process.env; everywhere else a bundler replaces the reads.
        let why = if pack == Pack::TanstackStart && module.guard.is_some() {
            "the module lists every key the server needs by its name".to_owned()
        } else {
            format!("the bundler replaces only {text}.<KEY>")
        };
        return Some(
            Found::at(
                "dynamic",
                path,
                format!("{path} reads {text} other than by a literal member; {why}"),
                format!("read each key as {text}.<KEY>"),
            )
            .line(read.line)
            .named(text),
        );
    };

    if module.guard.is_some() || public(pack, key) {
        return None;
    }
    let prefix = public_prefix(pack);
    let server = modules(pack).iter().find(|other| other.guard.is_some());
    let help = match server {
        Some(server) => format!(
            "read a server key in {}; only if the value may be public, name the key {prefix}<KEY>",
            server.path
        ),
        None => format!(
            "only if the value may be public, name the key {prefix}<KEY>; Vite exposes no other key to the browser"
        ),
    };
    Some(
        Found::at(
            "prefix",
            path,
            format!("{path} reads {key}, which has no {prefix} prefix"),
            help,
        )
        .line(read.line)
        .named(key),
    )
}

/// The prefix of a key that reaches the browser in `pack`.
fn public_prefix(pack: Pack) -> &'static str {
    if pack.vite() { "VITE_" } else { "NEXT_PUBLIC_" }
}

/// Whether `key` reaches the browser in `pack`.
fn public(pack: Pack, key: &str) -> bool {
    match pack {
        Pack::ReactVite | Pack::TanstackStart => {
            key.starts_with("VITE_") || VITE_BUILT_INS.contains(&key)
        }
        Pack::Nextjs => key.starts_with("NEXT_PUBLIC_") || NEXT_BUILT_INS.contains(&key),
        Pack::ReactLibrary => false,
    }
}

/// Whether the first statement of `file` is `import "<guard>"`.
fn guarded(file: &SourceFile<'_>, guard: &str) -> bool {
    matches!(
        file.program().body.first(),
        Some(Statement::ImportDeclaration(import))
            if import.source.value.as_str() == guard && import.specifiers.is_none()
    )
}

/// The reads of the environment in `file`.
fn reads(file: &SourceFile<'_>) -> Vec<Read> {
    let nodes = file.semantic().nodes();
    let mut found = Vec::new();

    for node in nodes.iter() {
        let AstKind::StaticMemberExpression(member) = node.kind() else {
            continue;
        };
        if member.property.name.as_str() != "env" {
            continue;
        }
        let syntax = match &member.object {
            Expression::ImportMeta(_) => Syntax::ImportMeta,
            Expression::Identifier(object)
                if object.name.as_str() == "process" && is_global(file, object) =>
            {
                Syntax::Process
            }
            _ => continue,
        };
        let parent = nodes.parent_kind(node.id());
        let key = match parent {
            AstKind::StaticMemberExpression(outer) if outer.object.span() == member.span => {
                Some(outer.property.name.as_str().to_owned())
            }
            _ => None,
        };
        let named = key
            .as_ref()
            .map_or_else(|| named(parent, member.span), |key| vec![key.clone()]);
        found.push(Read {
            syntax,
            line: file.line(member.span.start),
            key,
            named,
        });
    }

    found
}

/// The keys `parent` takes from the environment read at `env` other than by a literal member: a
/// literal in brackets, or the names of an object pattern without a rest. Empty for any other form.
fn named(parent: AstKind<'_>, env: Span) -> Vec<String> {
    match parent {
        AstKind::ComputedMemberExpression(outer) if outer.object.span() == env => {
            string_like(&outer.expression).into_iter().collect()
        }
        AstKind::VariableDeclarator(declarator)
            if declarator
                .init
                .as_ref()
                .is_some_and(|init| init.span() == env) =>
        {
            let BindingPattern::ObjectPattern(pattern) = &declarator.id else {
                return Vec::new();
            };
            if pattern.rest.is_some() {
                return Vec::new();
            }
            pattern
                .properties
                .iter()
                .map(|property| property.key.static_name().map(|name| name.to_string()))
                .collect::<Option<_>>()
                .unwrap_or_default()
        }
        _ => Vec::new(),
    }
}
