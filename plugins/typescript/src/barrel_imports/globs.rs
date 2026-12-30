//! The calls of `import.meta.glob` a file holds, and the tracked files each of their patterns
//! matches, as Vite reads them (its `importMetaGlob.ts`).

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
/// which Vite requires. A file whose text has none is not walked.
pub(super) fn glob_calls(file: &SourceFile<'_>) -> Vec<GlobCall> {
    if !(file.source().contains("meta") && file.source().contains("glob")) {
        return Vec::new();
    }
    let mut finder = Finder {
        file,
        calls: Vec::new(),
    };
    finder.visit_program(file.program());
    finder.calls
}

struct Finder<'f, 'a> {
    file: &'f SourceFile<'a>,
    calls: Vec<GlobCall>,
}

impl<'a> Visit<'a> for Finder<'_, 'a> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Expression::StaticMemberExpression(member) = &call.callee
            && member.property.name == "glob"
            && matches!(member.object, Expression::ImportMeta(_))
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
            without.extend(matchers);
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
            let files = typescript
                .source()
                .paths()
                .filter(|path| {
                    *path != importer
                        && importable(path)
                        && matchers.iter().any(|one| one.matches(path))
                        && !without.iter().any(|one| one.matches(path))
                })
                .collect();
            taken.push(Matched { pattern, files });
        }
        Ok(taken)
    }

    /// The matchers of `pattern`, written without its `!`: one, or one for each path the tsconfig
    /// maps its alias to. None for a pattern that leaves the project, starts with an alias the
    /// tsconfig does not know, or is no glob.
    fn matchers(
        &self,
        typescript: &TypeScript<'_>,
        importer: &str,
        pattern: &str,
    ) -> gate_sdk::Result<Vec<Matcher>> {
        let relative = pattern.starts_with("./") || pattern.starts_with("../");
        let globs: Vec<String> = if let Some(rooted) = pattern.strip_prefix('/') {
            joined("", rooted).into_iter().collect()
        } else if relative {
            self.start(importer)
                .and_then(|start| joined(&start, pattern))
                .into_iter()
                .collect()
        } else if pattern.starts_with("**") {
            vec![pattern.to_owned()]
        } else {
            typescript.alias_targets(pattern)?
        };

        Ok(globs
            .iter()
            .filter_map(|glob| {
                let matcher = GlobBuilder::new(glob)
                    .literal_separator(true)
                    .empty_alternates(true)
                    .case_insensitive(!self.options.case_sensitive)
                    .build()
                    .ok()?
                    .compile_matcher();
                Some(Matcher {
                    matcher,
                    dotted: self.options.exhaustive || glob.split('/').any(hidden),
                })
            })
            .collect())
    }

    /// The folder `./` starts at, as a glob: the importing file's, or the option `base`. `None` when
    /// `base` leaves the project or has a form Vite refuses.
    fn start(&self, importer: &str) -> Option<String> {
        let folder = escape(parent(importer));
        match self.options.base.as_deref() {
            None => Some(folder),
            Some(base) => match base.strip_prefix('/') {
                Some(rooted) => joined("", rooted),
                None if base.starts_with("./") || base.starts_with("../") => joined(&folder, base),
                None => None,
            },
        }
    }
}

/// One glob of project paths.
struct Matcher {
    matcher: GlobMatcher,
    /// Whether a name that starts with a dot matches: with `exhaustive`, or when the glob writes
    /// one out.
    dotted: bool,
}

impl Matcher {
    fn matches(&self, path: &str) -> bool {
        (self.dotted || !path.split('/').any(hidden)) && self.matcher.is_match(path)
    }
}

/// Whether `segment` of a path or a glob starts with a dot.
fn hidden(segment: &str) -> bool {
    segment.starts_with('.')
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
