//! The calls of `import.meta.glob` a file holds, and the tracked files each of their patterns
//! matches, as Vite reads them (its `importMetaGlob.ts`, and picomatch without extended globs).

use std::collections::BTreeSet;

use gate_typescript::oxc_ast::ast::{
    Argument, ArrayExpressionElement, CallExpression, Expression, ObjectExpression,
    ObjectPropertyKind,
};
use gate_typescript::oxc_ast_visit::{Visit, walk};
use gate_typescript::value::{string_like, unwrap};
use gate_typescript::{SOURCE_EXTENSIONS, SourceFile, TypeScript};
use globset::{GlobBuilder, GlobMatcher, escape};

use super::parent;

/// One call of `import.meta.glob` whose arguments are written out.
pub(super) struct GlobCall {
    /// The patterns as written, those with `!` in front included.
    patterns: Vec<String>,
    options: Options,
    /// The one-based line of the call.
    pub(super) line: usize,
}

/// What the second argument of the call says about the files and the names.
struct Options {
    /// Where `./` and `../` start instead of the importing file's folder.
    base: Option<String>,
    /// The name taken from each file; `None` for the whole module.
    import: Option<String>,
    /// Whether names that start with a dot match too.
    exhaustive: bool,
    case_sensitive: bool,
    /// Whether the files are read as text or addresses, not as modules.
    query: bool,
}

/// One pattern of a call and the tracked files it matches, in path order.
pub(super) struct Matched<'p, 'a> {
    /// The pattern as written.
    pub(super) pattern: &'p str,
    pub(super) files: Vec<&'a str>,
}

/// Every call of `import.meta.glob` in `file` that loads modules and whose arguments are literals,
/// which Vite requires. `Object.keys(import.meta.glob(…))` loads none: Vite writes the keys alone. A
/// file whose text has no call is not walked.
pub(super) fn glob_calls(file: &SourceFile<'_>) -> Vec<GlobCall> {
    if !(file.source().contains("meta") && file.source().contains("glob")) {
        return Vec::new();
    }
    let mut finder = Finder {
        file,
        calls: Vec::new(),
        keys_only: Vec::new(),
    };
    finder.visit_program(file.program());
    finder.calls
}

struct Finder<'f, 'a> {
    file: &'f SourceFile<'a>,
    calls: Vec<GlobCall>,
    /// The starts of the calls whose keys alone are read.
    keys_only: Vec<u32>,
}

impl<'a> Visit<'a> for Finder<'_, 'a> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if object_keys(call)
            && let Some(Expression::CallExpression(inner)) = call
                .arguments
                .first()
                .and_then(Argument::as_expression)
                .map(unwrap)
        {
            self.keys_only.push(inner.span.start);
        }
        if let Expression::StaticMemberExpression(member) = &call.callee
            && member.property.name == "glob"
            && matches!(member.object, Expression::ImportMeta(_))
            && !self.keys_only.contains(&call.span.start)
            && let Some((patterns, options)) = arguments(call)
            && !options.query
        {
            self.calls.push(GlobCall {
                patterns,
                options,
                line: usize::try_from(self.file.line(call.span.start)).unwrap_or(usize::MAX),
            });
        }

        walk::walk_call_expression(self, call);
    }
}

/// Whether `call` is `Object.keys(…)`.
fn object_keys(call: &CallExpression<'_>) -> bool {
    matches!(
        &call.callee,
        Expression::StaticMemberExpression(member)
            if member.property.name == "keys"
                && matches!(&member.object, Expression::Identifier(object) if object.name == "Object")
    )
}

/// The patterns and the options of `call`; `None` when one of them is not written out.
fn arguments(call: &CallExpression<'_>) -> Option<(Vec<String>, Options)> {
    let (patterns, options) = match call.arguments.as_slice() {
        [patterns] => (patterns, None),
        [patterns, options] => (patterns, Some(options)),
        _ => return None,
    };
    let patterns = match unwrap(patterns.as_expression()?) {
        Expression::ArrayExpression(list) => list
            .elements
            .iter()
            .filter(|element| !matches!(element, ArrayExpressionElement::Elision(_)))
            .map(|element| element.as_expression().map(unwrap).and_then(string_like))
            .collect::<Option<Vec<_>>>()?,
        single => vec![string_like(single)?],
    };
    let options = match options.map(Argument::as_expression) {
        None => Options::read(None)?,
        Some(options) => match unwrap(options?) {
            Expression::ObjectExpression(object) => Options::read(Some(object))?,
            _ => return None,
        },
    };
    Some((patterns, options))
}

impl Options {
    /// The options `object` writes out, Vite's defaults without one; `None` when a key, or a value
    /// that matters here, is not a literal.
    fn read(object: Option<&ObjectExpression<'_>>) -> Option<Self> {
        let mut options = Self {
            base: None,
            import: None,
            exhaustive: false,
            case_sensitive: true,
            query: false,
        };

        for property in object.into_iter().flat_map(|object| &object.properties) {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                return None;
            };
            let value = unwrap(&property.value);
            let key = property.key.static_name()?;
            match &*key {
                "base" => options.base = Some(string_like(value)?),
                "import" => options.import = Some(string_like(value)?).filter(|name| name != "*"),
                "exhaustive" => options.exhaustive = boolean(value)?,
                "caseSensitive" => options.case_sensitive = boolean(value)?,
                "query" | "as" => {
                    options.query = string_like(value).is_none_or(|query| !query.is_empty());
                }
                _ => {}
            }
        }

        Some(options)
    }
}

/// The value of a boolean literal.
fn boolean(expression: &Expression<'_>) -> Option<bool> {
    match expression {
        Expression::BooleanLiteral(literal) => Some(literal.value),
        _ => None,
    }
}

impl GlobCall {
    /// The name the call takes from each file it matches; `None` for the whole module.
    pub(super) fn name(&self) -> Option<&str> {
        self.options.import.as_deref()
    }

    /// The patterns that match files, with the files a static import from `importer` could name
    /// among them. Nothing when a pattern with `!` in front cannot be read: the call then matches
    /// fewer files than the others say.
    ///
    /// # Errors
    /// When the tsconfig cannot be read.
    pub(super) fn matched<'a>(
        &self,
        typescript: &TypeScript<'a>,
        importer: &str,
    ) -> gate_sdk::Result<Vec<Matched<'_, 'a>>> {
        let mut without = Vec::new();
        for pattern in self
            .patterns
            .iter()
            .filter_map(|written| written.strip_prefix('!'))
        {
            let matchers = self.matchers(typescript, importer, pattern)?;
            if matchers.is_empty() {
                return Ok(Vec::new());
            }
            // A list may write the dot beside a wildcard, `{*,.*}`, and then takes the name away.
            let listed = pattern.contains('{');
            without.extend(matchers.into_iter().map(|one| Matcher {
                exhaustive: one.exhaustive || listed,
                ..one
            }));
        }

        let mut taken = Vec::new();
        for pattern in self
            .patterns
            .iter()
            .filter(|written| !written.starts_with('!'))
        {
            let matchers = self.matchers(typescript, importer, pattern)?;
            if matchers.is_empty() {
                continue;
            }
            let mut files = BTreeSet::new();
            for one in &matchers {
                files.extend(
                    typescript
                        .source()
                        .paths_with_prefix(&one.prefix)
                        .filter(|path| {
                            importable(path)
                                && one.matches(path)
                                && !without.iter().any(|other| other.matches(path))
                        }),
                );
            }
            let files = files.into_iter().collect();
            taken.push(Matched { pattern, files });
        }
        Ok(taken)
    }

    /// The matchers of `pattern`, written without its `!`: one, or one for each path the tsconfig
    /// maps its alias to. None for a pattern that leaves the project, starts with an alias the
    /// tsconfig does not know, or cannot be read as Vite reads it ([`readable`]).
    fn matchers(
        &self,
        typescript: &TypeScript<'_>,
        importer: &str,
        pattern: &str,
    ) -> gate_sdk::Result<Vec<Matcher>> {
        if !readable(pattern) {
            return Ok(Vec::new());
        }
        let pattern = with_literal_brackets(pattern);
        let relative = pattern.starts_with("./") || pattern.starts_with("../");
        let globs: Vec<String> = if let Some(rooted) = pattern.strip_prefix('/') {
            joined("", rooted).into_iter().collect()
        } else if relative {
            self.start(importer)
                .and_then(|start| joined(&start, &pattern))
                .into_iter()
                .collect()
        } else if pattern.starts_with("**") {
            vec![pattern]
        } else {
            // A `baseUrl` maps the alias of another tool too; a folder that the pattern writes out and
            // that is there tells it from a path below the `baseUrl`.
            let written = !fixed_folder(&pattern).is_empty();
            let there = |glob: &String| {
                written
                    && typescript
                        .source()
                        .paths_with_prefix(&fixed_folder(glob))
                        .next()
                        .is_some()
            };
            typescript
                .alias_targets(importer, &pattern)?
                .into_iter()
                .find_map(|mut targets| {
                    if !targets.named {
                        targets.paths.retain(there);
                    }
                    (!targets.paths.is_empty()).then_some(targets.paths)
                })
                .unwrap_or_default()
        };

        Ok(globs
            .iter()
            .filter_map(|text| {
                let glob = GlobBuilder::new(text)
                    .literal_separator(true)
                    .empty_alternates(true)
                    .case_insensitive(!self.options.case_sensitive)
                    .build()
                    .ok()?
                    .compile_matcher();
                Some(Matcher {
                    glob,
                    prefix: if self.options.case_sensitive {
                        fixed_folder(text)
                    } else {
                        String::new()
                    },
                    exhaustive: self.options.exhaustive,
                })
            })
            .collect())
    }

    /// The folder `./` starts at, as a glob: the importing file's, or the option `base`. `None` when
    /// `base` leaves the project, has a form Vite refuses, or is not [`readable`].
    fn start(&self, importer: &str) -> Option<String> {
        let folder = escape(parent(importer));
        let Some(base) = self.options.base.as_deref() else {
            return Some(folder);
        };
        if !readable(base) {
            return None;
        }
        let base = with_literal_brackets(base);
        if let Some(rooted) = base.strip_prefix('/') {
            joined("", rooted)
        } else if base.starts_with("./") || base.starts_with("../") {
            joined(&folder, &base)
        } else {
            None
        }
    }
}

/// One glob of project paths.
struct Matcher {
    glob: GlobMatcher,
    /// What every path it matches starts with: the folder the glob writes out, with a slash at the
    /// end, or nothing.
    prefix: String,
    /// Whether a wildcard matches a leading dot.
    exhaustive: bool,
}

impl Matcher {
    fn matches(&self, path: &str) -> bool {
        self.glob.is_match(path) && (self.exhaustive || self.writes_dots(path))
    }

    /// Whether the glob writes out the dot of each folder and file of `path` that starts with one. A
    /// glob that also matches with another character in the dot's place, or in front of it, has a
    /// wildcard there.
    fn writes_dots(&self, path: &str) -> bool {
        const OTHER: char = '\u{e000}';
        path.char_indices()
            .filter(|&(index, character)| {
                character == '.' && (index == 0 || path[..index].ends_with('/'))
            })
            .all(|(index, _)| {
                let (before, name) = path.split_at(index);
                !self.glob.is_match(format!("{before}{OTHER}{name}"))
                    && !self.glob.is_match(format!("{before}{OTHER}{}", &name[1..]))
            })
    }
}

/// Whether the glob library reads `pattern` as picomatch does. A parenthesis or a `|` outside a
/// backslash makes a group there, with extended globs turned off too, and `{1..3}` counts.
fn readable(pattern: &str) -> bool {
    let mut escaped = false;
    for character in pattern.chars() {
        if !escaped && matches!(character, '(' | '|') {
            return false;
        }
        escaped = character == '\\' && !escaped;
    }
    !pattern.split('{').skip(1).any(|rest| {
        rest.split('}')
            .next()
            .is_some_and(|list| list.contains(".."))
    })
}

/// `pattern` with each bracket that holds plain text matching that text in brackets as well: `[id]` is
/// one of the two letters and the folder `[id]`, as in picomatch.
fn with_literal_brackets(pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut rest = pattern;
    while let Some(open) = rest.find(['[', '\\']) {
        let (before, bracket) = rest.split_at(open);
        out.push_str(before);
        if bracket.starts_with('\\') {
            let length: usize = bracket.chars().take(2).map(char::len_utf8).sum();
            out.push_str(&bracket[..length]);
            rest = &bracket[length..];
            continue;
        }
        let Some(close) = bracket.find(']') else {
            rest = bracket;
            break;
        };
        let (class, after) = bracket.split_at(close + 1);
        let text = &class[1..close];
        let plain = !text.is_empty()
            && !text.starts_with('!')
            && !text.contains([
                '-', '*', '+', '?', '.', '^', '$', '{', '}', '(', '|', ')', '[', '\\', '/',
            ]);
        if plain {
            let literal = text.replace(',', "[,]");
            for piece in ["{", class, ",[[]", &literal, "[]]}"] {
                out.push_str(piece);
            }
        } else {
            out.push_str(class);
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// The folder `glob` writes out before its first wildcard, with a slash at the end; empty when it
/// starts with one.
fn fixed_folder(glob: &str) -> String {
    let fixed = glob
        .find(['*', '?', '[', ']', '{', '}', '\\'])
        .map_or(glob, |wildcard| &glob[..wildcard]);
    fixed
        .rfind('/')
        .map_or_else(String::new, |slash| fixed[..=slash].to_owned())
}

/// Whether a static import can name the tracked file `path`: TypeScript, JavaScript or JSON of the
/// project, outside `node_modules`.
fn importable(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, extension)| extension == "json" || SOURCE_EXTENSIONS.contains(&extension))
        && !path.starts_with("../")
        && !path.split('/').any(|segment| segment == "node_modules")
}

/// `path` below `folder`, with `.` and `..` applied; `None` when it leaves the project.
fn joined(folder: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in folder.split('/').chain(path.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}
