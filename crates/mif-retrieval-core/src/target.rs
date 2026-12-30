//! Target resolution, ported from the Obsidian plugin's `resolveTarget`
//! (`src/engine/relationships.ts` at the commit in `eval/plugin.lock`), which
//! in turn follows MIF's `okf_validate._resolve`.

use mif_resolve::Identifier;

use crate::kebab::is_js_space;

/// What a relationship, citation, or lineage target names.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Target {
    /// A bundle-relative path without a leading slash, such as `sub/c.md`.
    Path(String),
    /// A concept identifier `urn:mif:<uuid>`, lowercased.
    ConceptUrn(String),
    /// An entity identifier `urn:mif:entity:<type>:<name>`, in the one spelling
    /// that identifiers are compared in.
    Entity(String),
    /// Any other `urn:`, as written: another namespace, a form that MIF
    /// reserves, or one that is malformed.
    OtherUrn(String),
    /// An `http`, `https`, or `mailto` target, or a path escaping the bundle.
    ///
    /// The text is kept so that two different external targets differ.
    External(String),
    /// Nothing left after removing the fragment and whitespace.
    Empty,
}

/// Normalizes `.` and `..` segments and drops empty ones; `None` when the
/// path escapes the bundle root.
///
/// ```
/// use mif_retrieval_core::normalize_bundle_path;
///
/// assert_eq!(normalize_bundle_path("a/./b/../c.md").as_deref(), Some("a/c.md"));
/// assert_eq!(normalize_bundle_path("/x//y.md").as_deref(), Some("x/y.md"));
/// assert_eq!(normalize_bundle_path("../x.md"), None);
/// ```
pub fn normalize_bundle_path(path: &str) -> Option<String> {
    let mut out: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {},
            ".." => {
                out.pop()?;
            },
            s => out.push(s),
        }
    }
    Some(out.join("/"))
}

/// Characters JavaScript's `decodeURI` leaves encoded: the reserved set and `#`.
const DECODE_URI_RESERVED: &[u8] = b";/?:@&=+$,#";

/// Decodes percent-escapes as JavaScript's `decodeURI` does.
///
/// Escapes of the reserved characters `; / ? : @ & = + $ , #` stay as written.
/// Returns `None` where `decodeURI` throws: a `%` without two hexadecimal
/// digits, or escapes that do not form valid UTF-8.
///
/// ```
/// use mif_retrieval_core::decode_uri;
///
/// assert_eq!(decode_uri("space%20name.md").as_deref(), Some("space name.md"));
/// assert_eq!(decode_uri("a%2Fb").as_deref(), Some("a%2Fb"));
/// assert_eq!(decode_uri("caf%C3%A9").as_deref(), Some("café"));
/// assert_eq!(decode_uri("100%"), None);
/// ```
pub fn decode_uri(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'%' {
            out.push(bytes[i]);
            i += 1;
            continue;
        }
        let first = hex_byte(bytes, i)?;
        if first < 0x80 {
            if DECODE_URI_RESERVED.contains(&first) {
                out.extend_from_slice(&bytes[i..i + 3]);
            } else {
                out.push(first);
            }
            i += 3;
            continue;
        }
        let len = match first {
            0xC0..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF7 => 4,
            _ => return None,
        };
        let mut seq = vec![first];
        let mut j = i + 3;
        for _ in 1..len {
            if bytes.get(j) != Some(&b'%') {
                return None;
            }
            seq.push(hex_byte(bytes, j)?);
            j += 3;
        }
        out.extend_from_slice(std::str::from_utf8(&seq).ok()?.as_bytes());
        i = j;
    }
    String::from_utf8(out).ok()
}

/// The byte encoded by `%XX` at `at`.
fn hex_byte(bytes: &[u8], at: usize) -> Option<u8> {
    let hi = char::from(*bytes.get(at + 1)?).to_digit(16)?;
    let lo = char::from(*bytes.get(at + 2)?).to_digit(16)?;
    u8::try_from(hi * 16 + lo).ok()
}

fn has_scheme_ci(t: &str, scheme: &str) -> bool {
    t.get(..scheme.len())
        .is_some_and(|p| p.eq_ignore_ascii_case(scheme))
}

/// Resolves a relationship target written in the document at bundle path
/// `from` (for example `sub/c.md`).
///
/// The rules, in order: drop a `#fragment` and trim; a `urn:` is what
/// [`mif_resolve`] reads it as, a concept, an entity, or another one, which is
/// kept as written; `http:`, `https:`, and
/// `mailto:` are external; otherwise strip a leading `<` and a trailing `>`,
/// decode as `decodeURI` does (keeping the text when that fails), join to the
/// bundle root when it starts with `/` or to the source's folder otherwise,
/// and normalize. A path that escapes the root is external.
///
/// ```
/// use mif_retrieval_core::{Target, resolve_target};
///
/// assert_eq!(resolve_target("/sub/c.md", "a.md"), Target::Path("sub/c.md".into()));
/// assert_eq!(resolve_target("../a.md", "sub/c.md"), Target::Path("a.md".into()));
/// assert!(matches!(resolve_target("https://x.org/a.md", "a.md"), Target::External(_)));
/// ```
pub fn resolve_target(raw: &str, from: &str) -> Target {
    let head = raw.split('#').next().unwrap_or_default();
    let target = head.trim_matches(is_js_space);
    if target.is_empty() {
        return Target::Empty;
    }
    let identifier = Identifier::parse(target).identifier;
    let urn = identifier.as_ref().ok().and_then(Identifier::urn);
    match (identifier, urn) {
        (Ok(Identifier::NotAUrn), _) => {},
        (Ok(Identifier::Concept(_)), Some(urn)) => return Target::ConceptUrn(urn),
        (_, Some(urn)) => return Target::Entity(urn),
        (_, None) => return Target::OtherUrn(target.to_string()),
    }
    if ["http:", "https:", "mailto:"]
        .iter()
        .any(|s| has_scheme_ci(target, s))
    {
        return Target::External(target.to_string());
    }
    let unbracketed = target.strip_prefix('<').unwrap_or(target);
    let unbracketed = unbracketed.strip_suffix('>').unwrap_or(unbracketed);
    let decoded = decode_uri(unbracketed).unwrap_or_else(|| target.to_string());
    let joined = if decoded.starts_with('/') {
        decoded
    } else {
        let dir = from.rfind('/').map_or("", |k| &from[..k]);
        format!("{dir}/{decoded}")
    };
    normalize_bundle_path(&joined)
        .map_or_else(|| Target::External(target.to_string()), Target::Path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(p: &str) -> Target {
        Target::Path(p.into())
    }

    /// The plugin's `tests/relationships.test.ts` "resolves like
    /// `okf_validate._resolve`" expectations.
    #[test]
    fn plugin_parity() {
        assert_eq!(resolve_target("/sub/c.md", "a.md"), path("sub/c.md"));
        assert_eq!(resolve_target("../a.md", "sub/c.md"), path("a.md"));
        assert_eq!(resolve_target("b.md#heading", "a.md"), path("b.md"));
        assert_eq!(
            resolve_target("/space%20name.md", "a.md"),
            path("space name.md")
        );
        assert_eq!(
            resolve_target("urn:mif:C3C3C3C3-0000-4000-8000-000000000003", "a.md"),
            Target::ConceptUrn("urn:mif:c3c3c3c3-0000-4000-8000-000000000003".into())
        );
        assert!(matches!(
            resolve_target("urn:mif:entity:person:x", "a.md"),
            Target::Entity(_)
        ));
        assert!(matches!(
            resolve_target("https://x.org/a.md", "a.md"),
            Target::External(_)
        ));
        assert!(matches!(
            resolve_target("../../escape.md", "sub/c.md"),
            Target::External(_)
        ));
    }

    #[test]
    fn edge_cases() {
        assert_eq!(resolve_target("", "a.md"), Target::Empty);
        assert_eq!(resolve_target("  #frag", "a.md"), Target::Empty);
        assert!(matches!(
            resolve_target("MAILTO:x@y.z", "a.md"),
            Target::External(_)
        ));
        assert!(matches!(
            resolve_target("HTTPS://x", "a.md"),
            Target::External(_)
        ));
        assert_eq!(resolve_target("<b c.md>", "d/a.md"), path("d/b c.md"));
        assert_eq!(resolve_target("<b%20c.md>", "d/a.md"), path("d/b c.md"));
        // decodeURI throws on a lone `%`; the text is kept as written, brackets included.
        assert_eq!(resolve_target("<100%.md>", "a.md"), path("<100%.md>"));
        assert_eq!(resolve_target("a%2Fb.md", "a.md"), path("a%2Fb.md"));
        assert_eq!(resolve_target("./x/../y.md", "p/q/a.md"), path("p/q/y.md"));
        assert_eq!(resolve_target("\u{FEFF} b.md \t", "a.md"), path("b.md"));
        // The letter case of `urn` does not count (RFC 8141, section 3.1). The
        // plugin takes this one for a path.
        assert_eq!(
            resolve_target("URN:x", "a.md"),
            Target::OtherUrn("URN:x".into())
        );
        assert_eq!(
            resolve_target("URN:MIF:entity:person:x", "a.md"),
            Target::Entity("urn:mif:entity:person:x".into())
        );
        for other in ["urn:mif:agent:x", "urn:mif:entity:x", "urn:mif:my-note"] {
            assert_eq!(
                resolve_target(other, "a.md"),
                Target::OtherUrn(other.into())
            );
        }
    }

    #[test]
    fn decode_uri_rules() {
        assert_eq!(decode_uri("%41%42").as_deref(), Some("AB"));
        assert_eq!(decode_uri("%23%3f").as_deref(), Some("%23%3f"));
        assert_eq!(decode_uri("%E2%82%AC").as_deref(), Some("€"));
        assert_eq!(decode_uri("%E2%82"), None);
        assert_eq!(decode_uri("%C0%80"), None); // overlong
        assert_eq!(decode_uri("%ED%A0%80"), None); // surrogate
        assert_eq!(decode_uri("%FF"), None);
        assert_eq!(decode_uri("%zz"), None);
        assert_eq!(decode_uri("é%20").as_deref(), Some("é "));
    }
}
