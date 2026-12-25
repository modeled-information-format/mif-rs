use serde::{Deserialize, Serialize};

/// A reference to the ontology a MIF memory conforms to.
///
/// Corresponds to `$defs.OntologyReference` in `mif.schema.json`. `id` must
/// match the `ontology.id` declared in the referenced ontology definition
/// (see the resolution chain driven by each ontology's own `extends` list,
/// such as `mif-base` -> `shared-traits` -> a domain ontology; a chain may
/// be any depth).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OntologyReference {
    /// JSON-LD type marker. Always `"OntologyReference"` when present;
    /// preserved verbatim across round-trips rather than re-derived, since
    /// the schema declares it optional.
    #[serde(rename = "@type", skip_serializing_if = "Option::is_none")]
    pub r#type: Option<String>,
    /// Ontology identifier (`^[a-z][a-z0-9-]*$`).
    pub id: String,
    /// Ontology version: a semantic version, or the literal `latest`
    /// ([`OntologyReference::LATEST`]) for the version of the definition
    /// loaded for this `id` (`^(latest|\d+\.\d+\.\d+.*)$`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// URI to the ontology definition.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uri: Option<String>,
}

impl OntologyReference {
    /// The `version` value that means "the version of the ontology
    /// definition loaded for this `id`" (MIF 1.5.0, SPECIFICATION.md §4.3).
    pub const LATEST: &'static str = "latest";

    /// Creates a new reference to the ontology identified by `id`.
    #[must_use]
    pub const fn new(id: String) -> Self {
        Self {
            r#type: None,
            id,
            version: None,
            uri: None,
        }
    }

    /// Sets the ontology version.
    #[must_use]
    pub fn with_version(mut self, version: String) -> Self {
        self.version = Some(version);
        self
    }

    /// Sets the URI to the ontology definition.
    #[must_use]
    pub fn with_uri(mut self, uri: String) -> Self {
        self.uri = Some(uri);
        self
    }

    /// Whether the reference's version is [`OntologyReference::LATEST`].
    ///
    /// The comparison is exact and case-sensitive, as the schema's is.
    #[must_use]
    pub fn follows_latest(&self) -> bool {
        self.version.as_deref() == Some(Self::LATEST)
    }

    /// The exact version this reference stands for, given the version of the
    /// ontology definition loaded for its `id`.
    ///
    /// - A reference with no version makes no version statement: `None`.
    /// - `latest` resolves to `loaded_version`.
    /// - A semantic version is returned as written, whether or not it equals
    ///   `loaded_version`; use [`OntologyReference::agrees_with`] to compare.
    ///
    /// A consumer that produces a durable artifact records this value, never
    /// the word `latest`.
    ///
    /// The written version is returned as it is, without checking it. It is
    /// an exact version only when the document is schema-valid, so validate
    /// the document before recording the result.
    ///
    /// # Examples
    ///
    /// ```
    /// use mif_core::OntologyReference;
    ///
    /// let follows = OntologyReference::new("orchard".to_string()).with_version("latest".to_string());
    /// assert_eq!(follows.resolved_version("2.1.0"), Some("2.1.0"));
    ///
    /// let pinned = OntologyReference::new("orchard".to_string()).with_version("2.0.0".to_string());
    /// assert_eq!(pinned.resolved_version("2.1.0"), Some("2.0.0"));
    ///
    /// let silent = OntologyReference::new("orchard".to_string());
    /// assert_eq!(silent.resolved_version("2.1.0"), None);
    /// ```
    #[must_use]
    pub fn resolved_version<'a>(&'a self, loaded_version: &'a str) -> Option<&'a str> {
        match self.version.as_deref() {
            None => None,
            Some(Self::LATEST) => Some(loaded_version),
            Some(version) => Some(version),
        }
    }

    /// Whether the reference agrees with a loaded definition of version
    /// `loaded_version`: it names no version, it follows `latest`, or it
    /// names exactly that version.
    ///
    /// A consumer must not report a version mismatch for a reference that
    /// follows `latest`; this is the check to report from.
    #[must_use]
    pub fn agrees_with(&self, loaded_version: &str) -> bool {
        self.resolved_version(loaded_version)
            .is_none_or(|version| version == loaded_version)
    }
}

#[cfg(test)]
mod tests {
    use super::OntologyReference;

    #[test]
    fn round_trips_through_json() {
        let reference = OntologyReference::new("grazing-plan".to_string())
            .with_version("1.0.0".to_string())
            .with_uri("https://mif-spec.dev/ontologies/grazing-plan".to_string());
        let json = serde_json::to_string(&reference).unwrap();
        let parsed: OntologyReference = serde_json::from_str(&json).unwrap();
        assert_eq!(reference, parsed);
    }

    #[test]
    fn latest_resolves_to_the_loaded_version() {
        let reference = OntologyReference::new("orchard".to_string())
            .with_version(OntologyReference::LATEST.to_string());
        assert!(reference.follows_latest());
        assert_eq!(reference.resolved_version("2.1.0"), Some("2.1.0"));
        assert!(reference.agrees_with("2.1.0"));
        assert!(reference.agrees_with("9.0.0"));
    }

    #[test]
    fn a_pinned_version_is_kept_and_compared() {
        let reference =
            OntologyReference::new("orchard".to_string()).with_version("2.0.0".to_string());
        assert!(!reference.follows_latest());
        assert_eq!(reference.resolved_version("2.1.0"), Some("2.0.0"));
        assert!(!reference.agrees_with("2.1.0"));
        assert!(reference.agrees_with("2.0.0"));
    }

    #[test]
    fn an_absent_version_makes_no_statement() {
        let reference = OntologyReference::new("orchard".to_string());
        assert!(!reference.follows_latest());
        assert_eq!(reference.resolved_version("2.1.0"), None);
        assert!(reference.agrees_with("2.1.0"));
    }

    #[test]
    fn latest_is_case_sensitive() {
        let reference =
            OntologyReference::new("orchard".to_string()).with_version("Latest".to_string());
        assert!(!reference.follows_latest());
        assert_eq!(reference.resolved_version("2.1.0"), Some("Latest"));
    }

    #[test]
    fn latest_round_trips_through_json() {
        let reference =
            OntologyReference::new("orchard".to_string()).with_version("latest".to_string());
        let json = serde_json::to_value(&reference).unwrap();
        assert_eq!(json["version"], "latest");
        let parsed: OntologyReference = serde_json::from_value(json).unwrap();
        assert_eq!(reference, parsed);
    }

    #[test]
    fn omits_absent_optional_fields() {
        let reference = OntologyReference::new("mif-base".to_string());
        let json = serde_json::to_value(&reference).unwrap();
        assert!(json.get("version").is_none());
        assert!(json.get("uri").is_none());
        assert!(json.get("@type").is_none());
    }
}
