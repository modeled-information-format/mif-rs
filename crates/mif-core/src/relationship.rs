//! The core relationship types (MIF specification, section 8.2).

/// Each core type with its inverse. A symmetric one is its own.
const CORE: [(&str, &str); 9] = [
    ("relates-to", "relates-to"),
    ("derived-from", "derives"),
    ("supersedes", "superseded-by"),
    ("conflicts-with", "conflicts-with"),
    ("part-of", "contains"),
    ("implements", "implemented-by"),
    ("uses", "used-by"),
    ("created", "created-by"),
    ("mentioned-in", "mentions"),
];

/// The core relationship types, as documents write them. Every record may use them, and
/// no ontology and no bundle changes whether one is symmetric, or its inverse.
///
/// # Examples
///
/// ```
/// assert!(mif_core::core_relationship_types().any(|name| name == "part-of"));
/// ```
pub fn core_relationship_types<'a>() -> impl Iterator<Item = &'a str> {
    CORE.iter().map(|(name, _)| *name)
}

/// The inverse of `kind`, if it is a core relationship type. A symmetric one is its own.
///
/// # Examples
///
/// ```
/// assert_eq!(mif_core::core_inverse("part-of"), Some("contains"));
/// assert_eq!(mif_core::core_inverse("relates-to"), Some("relates-to"));
/// assert_eq!(mif_core::core_inverse("moors-at"), None);
/// ```
#[must_use]
pub fn core_inverse(kind: &str) -> Option<&'static str> {
    let of_kind = CORE.iter().find(|(name, _)| *name == kind);
    of_kind.map(|(_, inverse)| *inverse)
}
