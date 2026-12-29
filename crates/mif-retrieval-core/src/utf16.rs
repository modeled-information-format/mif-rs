//! String ordering by UTF-16 code units (design decision D18).

use std::cmp::Ordering;

/// Compares two strings by their UTF-16 code units, as JavaScript's `<` does.
///
/// Rust's `str` ordering compares bytes, which equals Unicode scalar order.
/// UTF-16 order differs from it only for characters above U+FFFF against
/// characters in U+E000 to U+FFFF: a surrogate pair (`0xD800` to `0xDFFF`)
/// sorts before those. The plugin sorts with `<`, so parity needs this order.
///
/// ```
/// use std::cmp::Ordering;
/// use mif_retrieval_core::cmp_utf16;
///
/// assert_eq!(cmp_utf16("a", "b"), Ordering::Less);
/// // U+1F600 is a surrogate pair in UTF-16 and sorts before U+FF21.
/// assert_eq!(cmp_utf16("\u{1F600}", "\u{FF21}"), Ordering::Less);
/// assert_eq!("\u{1F600}".cmp("\u{FF21}"), Ordering::Greater);
/// ```
pub fn cmp_utf16(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_and_prefix() {
        assert_eq!(cmp_utf16("", ""), Ordering::Equal);
        assert_eq!(cmp_utf16("ab", "ab"), Ordering::Equal);
        assert_eq!(cmp_utf16("ab", "abc"), Ordering::Less);
        assert_eq!(cmp_utf16("B", "a"), Ordering::Less);
    }

    #[test]
    fn supplementary_sorts_before_high_bmp() {
        assert_eq!(cmp_utf16("\u{10000}", "\u{E000}"), Ordering::Less);
        assert_eq!(cmp_utf16("\u{E000}", "\u{10000}"), Ordering::Greater);
        // Below U+D800 both orders agree.
        assert_eq!(cmp_utf16("\u{D7FF}", "\u{10000}"), Ordering::Less);
    }
}
