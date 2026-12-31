//! What JavaScript, and so the Obsidian plugin, takes for white space.

/// JavaScript's `\s`: Unicode `White_Space` plus U+FEFF, without U+0085.
pub(crate) const fn is_js_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{FEFF}'
}
