//! What the index keeps about a document, and about itself.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{DocId, Instant, Scope, Window, parse_duration};

/// A document's metadata: one row of `doc_meta`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocMeta {
    /// The document's identifier.
    pub id: DocId,
    /// The scope a principal must hold to see the document.
    pub acl_scope: Scope,
    /// Bundle-relative path.
    pub source: String,
    /// The title.
    pub title: Option<String>,
    /// The namespace.
    pub namespace: Option<String>,
    /// The concept type: semantic, episodic, or procedural.
    pub concept_type: Option<String>,
    /// The entity type, as the ontology names it.
    pub entity_type: Option<String>,
    /// The identifier of the ontology the document conforms to.
    pub ontology_id: Option<String>,
    /// The version of the ontology definition that was loaded; as declared
    /// when none was.
    pub ontology_version: Option<String>,
    /// The summary.
    pub summary: Option<String>,
    /// When the document was created.
    pub created: Option<Instant>,
    /// When the document was last modified.
    pub modified: Option<Instant>,
    /// When what the document says starts to hold.
    pub valid_from: Option<Instant>,
    /// When what the document says stops holding.
    pub valid_until: Option<Instant>,
    /// When the document was recorded.
    pub recorded_at: Option<Instant>,
    /// How long the document holds after it was recorded, as authored.
    pub ttl: Option<String>,
    /// When `ttl` runs out.
    pub lapses_at: Option<Instant>,
    /// The decay model.
    pub decay_model: Option<String>,
    /// The half-life of the decay, as authored.
    pub half_life: Option<String>,
    /// The strength the document had when last reinforced.
    pub decay_strength: Option<f64>,
    /// When the document was last reinforced.
    pub last_reinforced: Option<Instant>,
    /// When the document was last accessed, as authored.
    pub last_accessed: Option<Instant>,
    /// How often the document was accessed, as authored.
    pub access_count: Option<i64>,
    /// The reinforcement events, as authored.
    pub reinforcement_history: Option<Value>,
    /// The trust level.
    pub trust_level: Option<String>,
    /// The confidence, from 0 to 1.
    pub confidence: Option<f64>,
    /// The kind of source.
    pub source_type: Option<String>,
    /// The release the document was last loaded from.
    pub release: Option<String>,
    /// The digest of the document's source text.
    pub content_hash: String,
    /// The number of personal-data findings; 0 also when it was not looked
    /// for, which [`IndexMeta::pii_check`] tells.
    pub pii_findings: usize,
    /// When the document was indexed.
    pub indexed_at: Instant,
}

impl DocMeta {
    /// When the document holds.
    pub fn window(&self) -> Window {
        let bound = |until| Window { from: None, until };
        Window {
            from: self.valid_from,
            until: self.valid_until,
        }
        .intersect(&bound(self.lapses_at))
    }

    /// How much of its strength the document has at `at`, from 0 to 1, or none
    /// when it does not decay. One whose decay lacks a parameter does not.
    pub fn strength(&self, at: Instant) -> Option<f64> {
        let since = [
            self.last_reinforced,
            self.last_accessed,
            self.recorded_at,
            self.created,
        ];
        let since = since.into_iter().flatten().max()?;
        let age = (at.0 - since.0).as_seconds_f64().max(0.0);
        // In units of the authored duration, which must not be zero.
        let age_in = |duration: &Option<String>| {
            let unit = parse_duration(duration.as_deref()?)?.as_seconds_f64();
            (unit > 0.0).then_some(age / unit)
        };
        match self.decay_model.as_deref()? {
            "exponential" => Some((-age_in(&self.half_life)?).exp2()),
            "linear" => Some((1.0 - age_in(&self.ttl)?).max(0.0)),
            "step" => Some(if age_in(&self.ttl)? < 1.0 { 1.0 } else { 0.0 }),
            _ => None,
        }
    }
}

/// How fresh what a document says is at an instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Freshness {
    /// It does not hold yet.
    NotYetValid,
    /// It does not hold any more.
    Expired,
    /// It does not decay.
    Timeless,
    /// It has three quarters of its strength or more.
    Fresh,
    /// It has half of its strength or more.
    Ageing,
    /// It has less.
    Stale,
}

impl DocMeta {
    /// How fresh the document is at `at`.
    pub fn freshness(&self, at: Instant) -> Freshness {
        let window = self.window();
        if window.from.is_some_and(|from| from > at) {
            return Freshness::NotYetValid;
        }
        if !window.contains(at) {
            return Freshness::Expired;
        }
        match self.strength(at) {
            None => Freshness::Timeless,
            Some(strength) if strength >= 0.75 => Freshness::Fresh,
            Some(strength) if strength >= 0.5 => Freshness::Ageing,
            Some(_) => Freshness::Stale,
        }
    }
}

/// What to multiply by for how far a document is trusted, from its trust
/// level (design, "Validity, freshness, and trust").
#[must_use]
pub fn trust_factor(level: Option<&str>) -> f64 {
    match level {
        Some("verified") => 1.0,
        Some("user_stated") => 0.95,
        Some("high_confidence") => 0.9,
        Some("low_confidence") => 0.5,
        Some("uncertain") => 0.3,
        // `moderate_confidence`, and what says nothing.
        _ => 0.75,
    }
}

/// What an index says about how it was built (Requirement 1.7).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct IndexMeta {
    /// The embedding model.
    pub embedder: Option<String>,
    /// The revision of the embedding model.
    pub embedder_revision: Option<String>,
    /// The length of a vector.
    pub dims: Option<usize>,
    /// The reranking model.
    pub reranker: Option<String>,
    /// The revision of the reranking model.
    pub reranker_revision: Option<String>,
    /// The version of each ontology definition that was loaded, by identifier.
    pub ontologies: BTreeMap<String, String>,
    /// The weight of each relationship type that documents use, where it is below 1 and
    /// they agree on it. The bundle declares it, or the ontology that a document names.
    #[serde(default)]
    pub type_weights: BTreeMap<String, f64>,
    /// The inverse of each relationship type that documents use, where it has one and
    /// they agree on it. A relationship that
    /// leads to an entity is tied to a document only when the index is read, so
    /// its inverse is not among the stored ones.
    #[serde(default)]
    pub inverse_types: BTreeMap<String, String>,
    /// The commit of the corpus, when it is a Git checkout.
    pub source_commit: Option<String>,
    /// The release version, when the corpus is a release.
    pub release_version: Option<String>,
    /// The scope of an index that holds only one.
    pub scope: Option<Scope>,
    /// The `pii.check` setting.
    pub pii_check: Option<String>,
    /// When the build finished.
    pub built_at: Option<Instant>,
}

/// A section of a document as it is written: one row of `sections`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Section {
    /// The heading; none for text before the first one.
    pub heading: Option<String>,
    /// The Markdown, heading line included.
    pub text: String,
    /// The first line in the document's file, from 1.
    pub start_line: usize,
    /// The last line.
    pub end_line: usize,
}

/// A unit of text to search: one row of `passages`, without its vector.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Passage {
    /// The position of its section in the document; none for the summary.
    pub section: Option<usize>,
    /// The heading of its section.
    pub heading: Option<String>,
    /// What the document and section are about.
    pub header: String,
    /// The passage's own text.
    pub body: String,
}

impl Passage {
    /// The text that is embedded and reranked: the header, then the body.
    pub fn text(&self) -> String {
        if self.header.is_empty() {
            return self.body.clone();
        }
        format!("{}\n{}", self.header, self.body)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// The strength on 2026-03-02 of a document recorded 60 days before.
    fn strength(temporal: &[(&str, &str)]) -> Option<f64> {
        let mut doc = serde_json::json!({
            "id": "urn:mif:00000000-0000-4000-8000-000000000001",
            "acl_scope": "local/_local",
            "source": "a.md",
            "created": "2020-01-01T00:00:00Z",
            "recorded_at": "2026-01-01T00:00:00Z",
            "content_hash": "h",
            "pii_findings": 0,
            "indexed_at": "2026-01-01T00:00:00Z",
        });
        for (key, value) in temporal {
            doc[key] = (*value).into();
        }
        let doc: DocMeta = serde_json::from_value(doc).unwrap();
        doc.strength(Instant::parse("2026-03-02").unwrap())
    }

    #[test]
    fn each_decay_model_has_its_strength() {
        for (model, unit, value, expected) in [
            ("exponential", "half_life", "P30D", Some(0.25)),
            ("linear", "ttl", "P80D", Some(0.25)),
            ("linear", "ttl", "P50D", Some(0.0)),
            ("step", "ttl", "P61D", Some(1.0)),
            ("step", "ttl", "P60D", Some(0.0)),
            // These do not decay: they lack what their model needs.
            ("exponential", "ttl", "P30D", None),
            ("exponential", "half_life", "P0D", None),
            ("linear", "ttl", "soon", None),
            ("none", "half_life", "P30D", None),
        ] {
            let found = strength(&[("decay_model", model), (unit, value)]);
            assert_eq!(found, expected, "{model} {value}");
        }
        assert_eq!(strength(&[("half_life", "P30D")]), None);
    }

    #[test]
    fn decay_starts_again_when_reinforced_or_accessed_and_not_before() {
        for (key, date, expected) in [
            ("last_reinforced", "2026-01-31T00:00:00Z", 0.5),
            ("last_accessed", "2026-03-02T00:00:00Z", 1.0),
            ("last_accessed", "2030-01-01T00:00:00Z", 1.0),
            ("last_accessed", "2025-01-01T00:00:00Z", 0.25),
        ] {
            let decay = [("decay_model", "exponential"), ("half_life", "P30D")];
            let found = strength(&[decay[0], decay[1], (key, date)]);
            assert_eq!(found, Some(expected), "{key} {date}");
        }
    }

    /// The plugin's golden curves (`tests/golden/decay.json` at the commit in
    /// `eval/plugin.lock`), copied to `tests/data/decay.json`. Their half-life
    /// is also the time that the linear and step models run for.
    #[test]
    fn the_curves_are_the_plugins() {
        let golden: Value = serde_json::from_str(include_str!("../tests/data/decay.json")).unwrap();
        let curves = golden["curves"].as_array().unwrap();
        assert_eq!(curves.len(), 84);
        let at = Instant::parse("2026-03-02").unwrap();
        for curve in curves {
            let seconds = curve["days"].as_f64().unwrap() * 86_400.0;
            let age = Duration::from_secs_f64(seconds);
            let recorded = Instant(at.0 - age).to_string();
            let span = format!("P{}D", curve["halfLifeDays"]);
            let temporal = [
                ("decay_model", curve["model"].as_str().unwrap()),
                ("half_life", &span),
                ("ttl", &span),
                ("recorded_at", &recorded),
            ];
            let found = strength(&temporal).unwrap_or(1.0);
            let expected = curve["strength"].as_f64().unwrap();
            assert!((found - expected).abs() < 1e-10, "{found} for {curve}");
        }
    }
}
