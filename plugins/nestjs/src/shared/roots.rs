//! Owner roots: path prefixes that may nest, the deepest one owning a file.

/// The index of the deepest of `roots` that `path` lies below, a root being a path prefix; none
/// when it lies below no root.
#[must_use]
pub fn deepest<'r>(path: &str, roots: impl IntoIterator<Item = &'r str>) -> Option<usize> {
    roots
        .into_iter()
        .enumerate()
        .filter(|(_, root)| path.starts_with(root))
        .max_by_key(|(_, root)| root.len())
        .map(|(index, _)| index)
}
