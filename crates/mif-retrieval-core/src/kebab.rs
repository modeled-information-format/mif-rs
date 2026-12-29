//! Relationship-type normalization to lowercase kebab-case.

/// Normalizes a relationship type to the kebab-case token, as the plugin's
/// `kebab` and MIF's `okf_validate._kebab` do.
///
/// A hyphen goes before every ASCII capital except the first character and
/// one right after a `:` namespace separator; each run of whitespace or
/// underscores becomes one hyphen; the result is lowercased. So `DerivedFrom`
/// (specification section 8.2) and `derived-from` (section 8.5 and the schema)
/// are one type.
///
/// ```
/// use mif_retrieval_core::kebab;
///
/// assert_eq!(kebab("DerivedFrom"), "derived-from");
/// assert_eq!(kebab("farm:BreedsWith"), "farm:breeds-with");
/// assert_eq!(kebab("relates_to"), "relates-to");
/// assert_eq!(kebab("XMLParser"), "x-m-l-parser");
/// ```
pub fn kebab(value: &str) -> String {
    // Step 1: `(?<!^)(?<!:)(?=[A-Z])` → "-".
    let mut hyphenated = String::with_capacity(value.len() + 4);
    let mut prev: Option<char> = None;
    for c in value.chars() {
        if c.is_ascii_uppercase() && prev.is_some_and(|p| p != ':') {
            hyphenated.push('-');
        }
        hyphenated.push(c);
        prev = Some(c);
    }
    // Step 2: `[\s_]+` → "-".
    let mut out = String::with_capacity(hyphenated.len());
    let mut in_run = false;
    for c in hyphenated.chars() {
        if is_js_space(c) || c == '_' {
            if !in_run {
                out.push('-');
            }
            in_run = true;
        } else {
            out.push(c);
            in_run = false;
        }
    }
    // Step 3: lowercase.
    out.to_lowercase()
}

/// JavaScript's `\s`: Unicode `White_Space` plus U+FEFF, without U+0085.
pub(crate) const fn is_js_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{FEFF}'
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The plugin's golden table (`tests/golden/kebab.json` at the commit in
    /// `eval/plugin.lock`), copied to `tests/data/kebab.json`.
    #[test]
    fn matches_plugin_golden() {
        let golden: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(include_str!("../tests/data/kebab.json")).unwrap();
        assert!(!golden.is_empty());
        for (input, want) in golden {
            assert_eq!(kebab(&input), want.as_str().unwrap(), "{input}");
        }
    }

    #[test]
    fn spec_rule_examples() {
        let got: Vec<String> = [
            "DerivedFrom",
            "ConflictsWith",
            "Uses",
            "HttpProxy",
            "HTTPProxy",
        ]
        .iter()
        .map(|s| kebab(s))
        .collect();
        assert_eq!(
            got,
            [
                "derived-from",
                "conflicts-with",
                "uses",
                "http-proxy",
                "h-t-t-p-proxy"
            ]
        );
        assert_eq!(kebab("a \t_ b"), "a-b");
    }
}
