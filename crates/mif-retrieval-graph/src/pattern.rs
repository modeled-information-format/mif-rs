//! Regular expressions as JavaScript reads them, so that the plugin's can be
//! used as they are written there.

use std::borrow::Cow;

use fancy_regex::{Captures, Regex};

/// A JavaScript regular expression.
pub struct Pattern(Option<Regex>);

impl Pattern {
    /// Reads `source`. What `\b`, `\w`, and `\d` match is ASCII only, as in
    /// JavaScript. One that cannot be read matches nothing, which a test rules
    /// out for each.
    pub fn new(source: &str) -> Self {
        Self(Regex::new(&translated(source)).ok())
    }

    /// Whether it matches in `text`.
    pub fn is_match(&self, text: &str) -> bool {
        let found = self.0.as_ref().and_then(|r| r.is_match(text).ok());
        found.unwrap_or(false)
    }

    /// Every match in `text`.
    pub fn all<'t>(&'t self, text: &'t str) -> impl Iterator<Item = Captures<'t, str>> {
        let found = self.0.iter().flat_map(|r| r.captures_iter(text));
        found.map_while(Result::ok)
    }

    /// `text` with `to` in place of every match.
    pub fn replace<'t>(&self, text: &'t str, to: &str) -> Cow<'t, str> {
        let replaced = self.0.as_ref().map(|r| r.try_replacen(text, 0, to));
        replaced.and_then(Result::ok).unwrap_or(Cow::Borrowed(text))
    }

    /// Whether the expression could be read.
    #[cfg(test)]
    pub const fn is_readable(&self) -> bool {
        self.0.is_some()
    }
}

/// `source` with JavaScript's meaning of its classes written out.
fn translated(source: &str) -> String {
    const WORD: &str = "A-Za-z0-9_";
    const BOUNDARY: &str =
        "(?:(?<![A-Za-z0-9_])(?=[A-Za-z0-9_])|(?<=[A-Za-z0-9_])(?![A-Za-z0-9_]))";
    let mut out = String::with_capacity(source.len() * 2);
    let mut in_class = false;
    let mut chars = source.chars();
    while let Some(c) = chars.next() {
        match c {
            '[' => in_class = true,
            ']' => in_class = false,
            '\\' => {
                let Some(next) = chars.next() else { break };
                let set = match next {
                    'w' => WORD,
                    'd' => "0-9",
                    's' => r"\s\x{FEFF}",
                    'S' if !in_class => {
                        out.push_str(r"[^\s\x{FEFF}]");
                        continue;
                    },
                    'b' if !in_class => {
                        out.push_str(BOUNDARY);
                        continue;
                    },
                    _ => {
                        out.extend(['\\', next]);
                        continue;
                    },
                };
                if in_class {
                    out.push_str(set);
                } else {
                    out.extend(["[", set, "]"]);
                }
                continue;
            },
            _ => {},
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes_are_ascii_and_boundaries_are_those_of_javascript() {
        let word = Pattern::new(r"\b\w+\b");
        let all = |p: &Pattern, text: &str| -> Vec<String> {
            p.all(text).map(|m| m[0].to_string()).collect()
        };
        assert_eq!(all(&word, "caf\u{e9} x_1"), ["caf", "x_1"]);
        assert_eq!(all(&Pattern::new(r"\d"), "1\u{661}"), ["1"]);
        assert_eq!(all(&Pattern::new(r"[\w-]+"), "a-b c"), ["a-b", "c"]);
        assert_eq!(Pattern::new(r"\S+").replace("a b", "-"), "- -");
        assert!(!Pattern::new("(").is_match("("));
    }
}
