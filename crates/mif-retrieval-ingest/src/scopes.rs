//! Which scope a document belongs to (design decision D20).

use std::path::Path;

use globset::{GlobBuilder, GlobMatcher};
use mif_core::comparable_namespace;
use mif_retrieval_core::Scope;
use serde::Deserialize;

use crate::{IngestError, NoticeKind};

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

    /// The scope of the document at bundle path `path`; `None` when no rule matches and
    /// there is no default, or when the rules contradict each other for its namespace.
    pub fn scope(&self, path: &str, namespace: Option<&str>) -> Option<&Scope> {
        self.assign(path, namespace).ok()
    }

    /// The scope of the document at bundle path `path`.
    ///
    /// # Errors
    ///
    /// Fails when no rule matches and there is no default. Fails too when the spelling of
    /// the base type alone decides which of two scopes the document gets: more people
    /// could then read it than was meant.
    pub(crate) fn assign(
        &self,
        path: &str,
        namespace: Option<&str>,
    ) -> Result<&Scope, IngestError> {
        let first = self.first(path, namespace, is_within_either);
        let as_written = self.first(path, namespace, is_within);
        if let Some((matcher, scope)) = first {
            let loses = as_written.is_some_and(|(_, own)| own != scope);
            if loses || self.hides(matcher, scope, namespace) {
                return Err(IngestError::ScopesDiffer {
                    path: path.to_string(),
                    namespace: namespace.unwrap_or_default().to_string(),
                });
            }
        }
        let scope = first.map(|(_, scope)| scope).or(self.default.as_ref());
        scope.ok_or_else(|| IngestError::NoScope {
            path: path.to_string(),
        })
    }

    /// What to say of a document that only a rule in the other spelling of its namespace
    /// matches, when that gives another scope than it would have without the rule.
    pub(crate) fn notice(&self, path: &str, namespace: Option<&str>) -> Option<NoticeKind> {
        let (_, scope) = self.first(path, namespace, is_within_either)?;
        let is_as_written = self.first(path, namespace, is_within).is_some();
        let is_new = !is_as_written && self.default.as_ref() != Some(scope);
        is_new.then(|| NoticeKind::ScopeOfOtherSpelling {
            namespace: namespace.unwrap_or_default().to_string(),
            scope: scope.to_string(),
        })
    }

    /// The first rule that matches, where `is_in` says whether a namespace is in the one
    /// of a rule.
    fn first(
        &self,
        path: &str,
        namespace: Option<&str>,
        is_in: fn(&str, &str) -> bool,
    ) -> Option<&(Matcher, Scope)> {
        self.rules.iter().find(|(matcher, _)| match matcher {
            Matcher::Path(glob) => glob.is_match(path),
            Matcher::Namespace(prefix) => namespace.is_some_and(|name| is_in(name, prefix)),
        })
    }

    /// Whether the rule `winner`, which gives `scope`, hides one for the same or a
    /// narrower namespace that is in the other spelling and gives another scope.
    fn hides(&self, winner: &Matcher, scope: &Scope, namespace: Option<&str>) -> bool {
        let (Matcher::Namespace(wide), Some(name)) = (winner, namespace) else {
            return false;
        };
        let is_plain = |name: &str| comparable_namespace(name) == name;
        self.rules.iter().any(|(matcher, other)| {
            let Matcher::Namespace(narrow) = matcher else {
                return false;
            };
            let is_below = is_within_either(narrow, wide);
            let is_for_it = is_within_either(name, narrow);
            is_below && is_for_it && is_plain(narrow) != is_plain(wide) && other != scope
        })
    }
}

/// The same as [`is_within`], in either spelling of a base type.
fn is_within_either(name: &str, prefix: &str) -> bool {
    is_within(comparable_namespace(name), comparable_namespace(prefix))
}

/// Whether the namespace `name` is `prefix` or below it.
fn is_within(name: &str, prefix: &str) -> bool {
    name.strip_prefix(prefix)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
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
            Ok(Matcher::Namespace(prefix.to_string()))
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

    /// Else a private document could get the scope of a wider rule unnoticed.
    #[test]
    fn a_rule_in_the_other_spelling_takes_no_document_from_another_rule() {
        let first = |rules: &[(&str, &str, &str)], namespace: &str| {
            let rule = |(kind, pattern, scope): &(&str, &str, &str)| {
                format!("[[rules]]\n{kind} = \"{pattern}\"\nscope = \"{scope}\"\n")
            };
            let rules: String = rules.iter().map(rule).collect();
            let rules = format!("default = \"a/none\"\n{rules}");
            scope(&rules, "plans/x.md", Some(namespace))
        };
        let names = ["semantic/plans", "_semantic/plans"];
        for (wide, narrow) in [
            ("semantic", "_semantic/plans"),
            ("_semantic", "semantic/plans"),
            ("semantic/plans", "_semantic/plans"),
        ] {
            let wide = ("namespace", wide, "a/wide");
            let narrow = |scope| ("namespace", narrow, scope);
            for name in names {
                assert_eq!(first(&[wide, narrow("a/own")], name), None, "{name}");
                let same = first(&[wide, narrow("a/wide")], name);
                assert_eq!(same.as_deref(), Some("a/wide"));
            }
        }
        let wide = ("namespace", "semantic", "a/wide");
        let own = ("namespace", "_semantic/plans", "a/own");
        assert_eq!(first(&[own, wide], names[1]).as_deref(), Some("a/own"));
        // The rule for this document as written is the second, and could be the private one.
        assert_eq!(first(&[own, wide], names[0]), None);
        // A rule for paths does not depend on the spelling, so the order decides for a
        // document in the spelling of the rule before it.
        let path = ("path", "plans/**", "a/own");
        for name in names {
            assert_eq!(first(&[path, wide], name).as_deref(), Some("a/own"));
        }
        assert_eq!(first(&[wide, path], names[0]).as_deref(), Some("a/wide"));
        assert_eq!(first(&[wide, path], names[1]), None);
        // Each rule in both spellings, as was needed before.
        let both = [
            ("namespace", "semantic/plans", "a/own"),
            ("namespace", "_semantic/plans", "a/own"),
            wide,
            ("namespace", "_semantic", "a/wide"),
        ];
        // In one spelling, a rule that comes too late has no effect, as before.
        let late = [wide, ("namespace", "semantic/plans", "a/own")];
        for name in names {
            assert_eq!(first(&both, name).as_deref(), Some("a/own"));
            assert_eq!(first(&late, name).as_deref(), Some("a/wide"));
        }
    }

    /// The default may have kept the document private.
    #[test]
    fn a_scope_by_the_other_spelling_alone_is_said() {
        let rules = "default = \"a/none\"\n\
                     [[rules]]\nnamespace = \"semantic\"\nscope = \"a/wide\"";
        let rules = ScopeRules::parse(rules, "test").unwrap();
        let notice = rules.notice("x.md", Some("_semantic/plans"));
        let expected = NoticeKind::ScopeOfOtherSpelling {
            namespace: "_semantic/plans".to_string(),
            scope: "a/wide".to_string(),
        };
        assert_eq!(notice, Some(expected));
        for namespace in [Some("semantic/plans"), Some("_episodic"), None] {
            assert_eq!(rules.notice("x.md", namespace), None);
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
