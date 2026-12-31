//! Which scope a document belongs to (design decision D20).

use std::path::Path;

use globset::{GlobBuilder, GlobMatcher};
use mif_core::comparable_namespace;
use mif_retrieval_core::Scope;
use serde::Deserialize;

use crate::IngestError;

/// The rules used when there is no `scopes.toml`.
pub const DEFAULT_SCOPES: &str = r#"default = "local/_local"

[[rules]]
path = "_shared/**"
scope = "local/_shared"
"#;

/// The rules that give each document its scope. The first that matches wins.
#[derive(Debug, Clone)]
pub struct ScopeRules {
    rules: Vec<(Matcher, Scope)>,
    default: Option<Scope>,
}

#[derive(Debug, Clone)]
enum Matcher {
    Namespace(String),
    Path(GlobMatcher),
}

/// `scopes.toml` as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    default: Option<Scope>,
    #[serde(default)]
    rules: Vec<Rule>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    namespace: Option<String>,
    path: Option<String>,
    scope: Scope,
}

impl ScopeRules {
    /// Reads the rules from `file`, or takes [`DEFAULT_SCOPES`] when there is
    /// no such file.
    ///
    /// Any other failure is an error: a document must not end up in the
    /// default scope because the rules could not be read.
    pub fn load(file: &Path) -> Result<Self, IngestError> {
        let name = file.display().to_string();
        match std::fs::read_to_string(file) {
            Ok(text) => Self::parse(&text, &name),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                Self::parse(DEFAULT_SCOPES, "the default scope rules")
            },
            Err(e) => Err(invalid(&name, &e.to_string())),
        }
    }

    /// Reads the rules from the text of a `scopes.toml`. `name` is for messages.
    pub fn parse(text: &str, name: &str) -> Result<Self, IngestError> {
        let file: File = toml::from_str(text).map_err(|e| invalid(name, &e.to_string()))?;
        if let Some(reason) = contradiction(&file.rules) {
            return Err(invalid(name, &reason));
        }
        let rules = file
            .rules
            .into_iter()
            .map(|rule| {
                let matcher = matcher(rule.namespace, rule.path).map_err(|e| invalid(name, &e))?;
                Ok((matcher, rule.scope))
            })
            .collect::<Result<_, IngestError>>()?;
        Ok(Self {
            rules,
            default: file.default,
        })
    }

    /// The scope of the document at bundle path `path`; `None` when no rule
    /// matches and there is no default.
    pub fn scope(&self, path: &str, namespace: Option<&str>) -> Option<&Scope> {
        let matches = |matcher: &Matcher| match matcher {
            Matcher::Path(glob) => glob.is_match(path),
            Matcher::Namespace(prefix) => {
                namespace.is_some_and(|name| is_within(comparable_namespace(name), prefix))
            },
        };
        let rule = self.rules.iter().find(|(matcher, _)| matches(matcher));
        rule.map(|(_, scope)| scope).or(self.default.as_ref())
    }
}

/// Whether the namespace `name` is `prefix` or below it.
fn is_within(name: &str, prefix: &str) -> bool {
    name.strip_prefix(prefix)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Why two of `rules` cannot be told apart. Both spellings of a base type mean the
/// same, so a rule can take the documents that one in the other spelling was for, and
/// give them a wider scope. In one spelling, their order says what is meant.
fn contradiction(rules: &[Rule]) -> Option<String> {
    let named = |rule: &Rule| Some((rule.namespace.clone()?, rule.scope.clone()));
    let named: Vec<(String, Scope)> = rules.iter().filter_map(named).collect();
    let pairs = (1..).zip(&named).flat_map(|(next, first)| {
        let later = named.get(next..).unwrap_or_default();
        later.iter().map(move |second| (first, second))
    });
    let mut pairs = pairs.filter(|((first, one), (second, other))| {
        let [a, b] = [first, second].map(|name| name.strip_suffix('/').unwrap_or(name));
        let (plain_a, plain_b) = (comparable_namespace(a), comparable_namespace(b));
        let is_spelled_alike = (a == plain_a) == (b == plain_b);
        let overlap = is_within(plain_a, plain_b) || is_within(plain_b, plain_a);
        one != other && !is_spelled_alike && overlap
    });
    pairs.next().map(|((first, _), (second, _))| {
        format!(
            "the rules for '{first}' and '{second}' are for the same documents, since a base \
             type means the same with and without an underscore: write both without it, with \
             the rule that is to win first"
        )
    })
}

fn matcher(namespace: Option<String>, path: Option<String>) -> Result<Matcher, String> {
    match (namespace, path) {
        (Some(prefix), None) => {
            let prefix = prefix.strip_suffix('/').unwrap_or(&prefix);
            // What the MIF schema lets a segment of a namespace hold.
            let named = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
            if prefix
                .split('/')
                .any(|s| s.is_empty() || !s.chars().all(named))
            {
                return Err(format!(
                    "no document can have the namespace '{prefix}': write a plain prefix, \
                     without wildcards or a leading slash, as in 'board/notes'"
                ));
            }
            Ok(Matcher::Namespace(comparable_namespace(prefix).to_string()))
        },
        (None, Some(glob)) => {
            // Its documents would get the default scope without a word.
            if glob.split('/').any(|s| matches!(s, "" | "." | "..")) {
                return Err(format!(
                    "no document has a path like '{glob}': write it from the root of the \
                     bundle, without a leading or trailing slash, as in 'board/**'"
                ));
            }
            GlobBuilder::new(&glob)
                .literal_separator(true)
                .build()
                .map(|glob| Matcher::Path(glob.compile_matcher()))
                .map_err(|e| e.to_string())
        },
        _ => Err("each rule needs either a namespace or a path".to_string()),
    }
}

fn invalid(name: &str, reason: &str) -> IngestError {
    IngestError::Scopes {
        name: name.to_string(),
        reason: reason.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(rules: &str, path: &str, namespace: Option<&str>) -> Option<String> {
        let rules = ScopeRules::parse(rules, "test").unwrap();
        rules.scope(path, namespace).map(Scope::to_string)
    }

    #[test]
    fn the_first_rule_that_matches_wins() {
        let rules = r#"
            [[rules]]
            path = "board/public/*.md"
            scope = "local/open"
            [[rules]]
            namespace = "board/"
            scope = "local/board"
            [[rules]]
            path = "board/**"
            scope = "local/other"
        "#;
        for (path, namespace, expected) in [
            ("board/public/a.md", Some("board/notes"), Some("local/open")),
            // One star stays within a folder.
            (
                "board/public/x/a.md",
                Some("board/notes"),
                Some("local/board"),
            ),
            ("elsewhere/a.md", Some("board"), Some("local/board")),
            // A prefix matches whole segments.
            ("board/a.md", Some("boarding"), Some("local/other")),
            ("board/a.md", None, Some("local/other")),
            ("elsewhere/a.md", Some("growers/board"), None),
            ("x/board/a.md", None, None),
        ] {
            let found = scope(rules, path, namespace);
            assert_eq!(found.as_deref(), expected, "{path} {namespace:?}");
        }
    }

    #[test]
    fn a_folder_may_have_an_unusual_name() {
        for (glob, path) in [
            (" drafts/**", " drafts/a.md"),
            ("* /a.md", "b /a.md"),
            ("{a,b}/*", "b/a.md"),
        ] {
            let rules = format!("[[rules]]\npath = \"{glob}\"\nscope = \"a/b\"");
            assert_eq!(scope(&rules, path, None).as_deref(), Some("a/b"), "{glob}");
        }
        let rules = "[[rules]]\nnamespace = \"_shared/a-B_2\"\nscope = \"a/b\"";
        assert!(scope(rules, "x", Some("_shared/a-B_2/c")).is_some());
        assert!(scope(rules, "x", Some("shared/a-B_2/c")).is_none());
    }

    /// Else a document gets the default scope without a word.
    #[test]
    fn a_base_type_is_the_same_with_and_without_an_underscore() {
        for rule in ["semantic/plans", "_semantic/plans"] {
            let rules = format!("[[rules]]\nnamespace = \"{rule}\"\nscope = \"a/b\"");
            for namespace in ["semantic/plans", "_semantic/plans/x"] {
                let found = scope(&rules, "x", Some(namespace));
                assert_eq!(found.as_deref(), Some("a/b"), "{rule} {namespace}");
            }
            assert_eq!(scope(&rules, "x", Some("semantic/_plans")), None);
        }
    }

    /// Else a private document could get the scope of the wider rule unnoticed.
    #[test]
    fn rules_in_both_spellings_must_not_contradict_each_other() {
        let parsed = |first: &str, second: &str, scope: &str| {
            let rules = format!(
                "[[rules]]\nnamespace = \"{first}\"\nscope = \"a/b\"\n\
                 [[rules]]\nnamespace = \"{second}\"\nscope = \"{scope}\""
            );
            ScopeRules::parse(&rules, "test")
        };
        for (first, second) in [
            ("semantic", "_semantic/plans"),
            ("_semantic/plans", "semantic/"),
            ("semantic/plans", "_semantic/plans"),
        ] {
            let refusal = parsed(first, second, "a/c").unwrap_err().to_string();
            assert!(refusal.contains(first), "{refusal}");
            parsed(first, second, "a/b").unwrap();
        }
        for (first, second) in [
            ("semantic/plans", "semantic"),
            ("_semantic/plans", "_semantic"),
            ("semantic/plans", "_semantic/plan"),
            ("semantic", "_episodic"),
        ] {
            parsed(first, second, "a/c").unwrap();
        }
    }

    #[test]
    fn without_a_file_shared_documents_are_shared_and_the_rest_private() {
        let rules = ScopeRules::load(Path::new("no/such/scopes.toml")).unwrap();
        let of = |path| rules.scope(path, None).cloned();
        assert_eq!(of("_shared/a/b.md"), Some(Scope::local_shared()));
        assert_eq!(of("notes/_shared/b.md"), Some(Scope::local_private()));
        assert_eq!(of("a.md"), Some(Scope::local_private()));
    }

    #[test]
    fn rules_that_cannot_be_read_are_refused() {
        for rules in [
            "default = \"local\"",
            "defualt = \"local/_local\"",
            "[[rules]]\nscope = \"a/b\"",
            "[[rules]]\npath = \"a\"\nnamespace = \"a\"\nscope = \"a/b\"",
            "[[rules]]\nnamespace = \"/\"\nscope = \"a/b\"",
            "[[rules]]\npath = \"a[\"\nscope = \"a/b\"",
            "[[rules]]\npath = \"a\"",
            // These would match nothing, and leave documents to the default.
            "[[rules]]\nnamespace = \"/board\"\nscope = \"a/b\"",
            "[[rules]]\nnamespace = \" board\"\nscope = \"a/b\"",
            "[[rules]]\nnamespace = \"board//x\"\nscope = \"a/b\"",
            "[[rules]]\nnamespace = \"board/**\"\nscope = \"a/b\"",
            "[[rules]]\nnamespace = \"board/*\"\nscope = \"a/b\"",
            "[[rules]]\npath = \"/board/**\"\nscope = \"a/b\"",
            "[[rules]]\npath = \"./board/**\"\nscope = \"a/b\"",
            "[[rules]]\npath = \"board/../x/**\"\nscope = \"a/b\"",
            "[[rules]]\npath = \"board/\"\nscope = \"a/b\"",
            "[[rules]]\npath = \"\"\nscope = \"a/b\"",
        ] {
            assert!(ScopeRules::parse(rules, "test").is_err(), "{rules}");
        }
        // A folder is there, and is not a file.
        assert!(ScopeRules::load(Path::new(env!("CARGO_MANIFEST_DIR"))).is_err());
    }
}
