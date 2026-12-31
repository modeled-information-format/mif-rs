//! The two spellings of a namespace.

/// The roots that mean the same with and without an underscore in front.
const BASE_ROOTS: [&str; 3] = ["semantic", "episodic", "procedural"];

/// `path` in the one spelling to compare and to write namespaces in.
///
/// The roots `_semantic`, `_episodic`, and `_procedural` mean the same as
/// `semantic`, `episodic`, and `procedural` (MIF specification, section 10.2).
/// In any other place an underscore makes another name.
///
/// # Examples
///
/// ```
/// use mif_core::comparable_namespace;
///
/// assert_eq!(comparable_namespace("_semantic/harbors"), "semantic/harbors");
/// assert_eq!(comparable_namespace("semantic/harbors"), "semantic/harbors");
/// assert_eq!(comparable_namespace("_shared/harbors"), "_shared/harbors");
/// ```
#[must_use]
pub fn comparable_namespace(path: &str) -> &str {
    let plain = path.strip_prefix('_').filter(|plain| has_base_root(plain));
    plain.unwrap_or(path)
}

/// Every spelling of `path`, to look for it where namespaces are kept as they
/// were written. The first is that of [`comparable_namespace`].
///
/// # Examples
///
/// ```
/// use mif_core::namespace_spellings;
///
/// let both = ["semantic/harbors", "_semantic/harbors"];
/// assert_eq!(namespace_spellings("semantic/harbors"), both);
/// assert_eq!(namespace_spellings("_semantic/harbors"), both);
/// assert_eq!(namespace_spellings("harbors"), ["harbors"]);
/// ```
#[must_use]
pub fn namespace_spellings(path: &str) -> Vec<String> {
    let plain = comparable_namespace(path);
    let mut spellings = vec![plain.to_string()];
    if has_base_root(plain) {
        spellings.push(format!("_{plain}"));
    }
    spellings
}

fn has_base_root(path: &str) -> bool {
    path.split('/')
        .next()
        .is_some_and(|root| BASE_ROOTS.contains(&root))
}
