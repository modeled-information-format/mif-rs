//! From a read document to the metadata the index keeps of it.

use std::path::Path;
use std::process::Command;

use mif_retrieval_core::{DocMeta, Instant, lapse, parse_duration};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::{BuildReport, Notice, NoticeKind, Ontologies, Reading, ScopeRules, usual_form};

/// What the documents of one build have in common.
#[derive(Debug, Clone)]
pub struct Extractor {
    /// The rules that give each document its scope.
    pub scopes: ScopeRules,
    /// The ontology definitions that were loaded.
    pub ontologies: Ontologies,
    /// The release the documents are loaded from, if they are.
    pub release: Option<String>,
    /// When the documents are indexed.
    pub indexed_at: Instant,
}

impl Extractor {
    /// The metadata of a document whose source text has the digest
    /// `content_hash` (see [`content_hash`]).
    ///
    /// Returns `None`, with the reason in `report`, when no scope rule covers
    /// the document or two contradict each other for it (Requirement 1.10). A value that cannot be used goes to
    /// `report` too, and the document is kept without it.
    pub fn extract(
        &self,
        reading: &Reading,
        content_hash: String,
        report: &mut BuildReport,
    ) -> Option<DocMeta> {
        let path = &reading.document.path;
        let fields = Fields(&reading.document.projection);
        let id = reading.document.id.clone()?;
        let namespace = fields.text("/namespace");
        let scope = self.scopes.assign(path, namespace.as_deref());
        let scope = scope.map_err(|error| report.skip(path, &error)).ok()?;

        let mut notices = Vec::from_iter(self.scopes.notice(path, namespace.as_deref()));
        let mut instant = |pointer: &str| {
            let value = fields.present(pointer)?;
            let read = value.as_str().and_then(|text| Instant::parse(text).ok());
            if read.is_none() {
                notices.push(unusable(pointer));
            }
            read
        };
        let created = instant("/created");
        let modified = instant("/modified");
        let valid_from = instant("/temporal/validFrom");
        let valid_until = instant("/temporal/validUntil");
        let recorded_at = instant("/temporal/recordedAt");
        let last_accessed = instant("/temporal/lastAccessed");
        let last_reinforced = instant("/temporal/decay/lastReinforced");
        for pointer in ["/temporal/ttl", "/temporal/decay/halfLife"] {
            let value = fields.present(pointer);
            let read = |value: &Value| value.as_str().and_then(parse_duration);
            if value.is_some_and(|value| read(value).is_none()) {
                notices.push(unusable(pointer));
            }
        }
        let ontology_id = fields.text("/ontology/id");
        let declared = fields.text("/ontology/version");
        let (ontology_version, notice) = ontology_id.as_deref().map_or((None, None), |id| {
            self.ontologies.resolve(id, declared.as_deref())
        });
        notices.extend(notice);
        report
            .notices
            .extend(notices.into_iter().map(|kind| Notice {
                path: path.clone(),
                kind,
            }));

        Some(DocMeta {
            id,
            acl_scope: scope.clone(),
            source: path.clone(),
            title: reading.document.title.clone(),
            namespace,
            // `memoryType` is the older name.
            concept_type: fields
                .text("/conceptType")
                .or_else(|| fields.text("/memoryType")),
            entity_type: fields.text("/entity/entity_type"),
            ontology_id,
            ontology_version,
            summary: fields.text("/summary"),
            created,
            modified,
            valid_from,
            valid_until,
            recorded_at,
            ttl: fields.text("/temporal/ttl"),
            lapses_at: lapse(fields.0),
            decay_model: fields.text("/temporal/decay/model"),
            half_life: fields.text("/temporal/decay/halfLife"),
            decay_strength: fields
                .number("/temporal/decay/currentStrength")
                .or_else(|| fields.number("/temporal/decay/strength")),
            last_reinforced,
            last_accessed,
            access_count: fields
                .0
                .pointer("/temporal/accessCount")
                .and_then(Value::as_i64),
            reinforcement_history: fields
                .0
                .pointer("/temporal/reinforcementHistory")
                .filter(|history| history.is_array())
                .cloned(),
            trust_level: fields.text("/provenance/trustLevel"),
            confidence: fields.number("/provenance/confidence"),
            source_type: fields.text("/provenance/sourceType"),
            release: self.release.clone(),
            content_hash,
            pii_findings: reading.personal_data,
            indexed_at: self.indexed_at,
        })
    }
}

/// A document's projection, read by JSON Pointer.
#[derive(Clone, Copy)]
struct Fields<'a>(&'a Value);

impl<'a> Fields<'a> {
    /// The value, unless it is missing or null.
    fn present(self, pointer: &str) -> Option<&'a Value> {
        self.0.pointer(pointer).filter(|value| !value.is_null())
    }

    fn text(self, pointer: &str) -> Option<String> {
        let text = self.0.pointer(pointer)?.as_str()?;
        (!text.is_empty()).then(|| text.to_string())
    }

    fn number(self, pointer: &str) -> Option<f64> {
        self.0.pointer(pointer)?.as_f64()
    }
}

fn unusable(pointer: &str) -> NoticeKind {
    NoticeKind::UnusableValue {
        field: pointer.trim_start_matches('/').replace('/', "."),
    }
}

/// The digest that tells whether a document's source text has changed.
pub fn content_hash(markdown: &str) -> String {
    let digit = |nibble: u8| char::from_digit(u32::from(nibble), 16);
    Sha256::digest(markdown.as_bytes())
        .iter()
        .flat_map(|byte| [byte >> 4, byte & 15])
        .filter_map(digit)
        .collect()
}

/// The commit of the corpus at `root`, when it is a Git checkout.
pub fn source_commit(root: &Path) -> Option<String> {
    let mut git = Command::new("git");
    // Set when a Git hook runs the indexer, and would name another repository.
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
        git.env_remove(name);
    }
    let out = git
        .arg("-C")
        .arg(usual_form(root))
        .args(["rev-parse", "--verify", "--quiet", "HEAD"])
        .output()
        .ok()?;
    let commit = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (out.status.success() && !commit.is_empty()).then_some(commit)
}
