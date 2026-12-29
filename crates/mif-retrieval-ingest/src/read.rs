//! Reading one document: parse, validate, scan, and sanitize.

use std::collections::BTreeMap;

use mif_retrieval_core::{CoreError, ReadDocument, read_document, read_edges};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::personal::mask_personal_data;
use crate::{
    BuildReport, Cleaned, Finding, Flagged, IngestError, sanitize, scan_personal_data,
    strip_invisible,
};

/// What to do about personal data, which the creator of an index decides
/// (`pii.check`, Requirements 16.2 and 16.3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PersonalDataCheck {
    /// Do not look for it. It is indexed like any other text.
    #[default]
    Off,
    /// Index it, and list where it is in the build report.
    Report,
    /// List it, and leave the documents that hold it out of the index.
    Block,
}

/// Reads documents for the index.
#[derive(Debug, Clone, Copy, Default)]
pub struct Reader {
    /// What to do about personal data.
    pub personal_data: PersonalDataCheck,
}

impl PersonalDataCheck {
    /// The setting as it is written.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Report => "report",
            Self::Block => "block",
        }
    }
}

/// A document that was read and is to be indexed.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// The document, without hidden text.
    pub document: ReadDocument,
    /// The number of personal-data findings.
    pub personal_data: usize,
    /// The line of the file on which the content starts, from 1.
    pub first_line: usize,
}

impl Reader {
    /// Reads the Markdown document at bundle path `path`.
    ///
    /// Returns it with its hidden text removed from the body, the metadata,
    /// and the edges. Returns `None`, with the reason in `report`, for a
    /// document that is not to be indexed (Requirement 1.8). What was removed
    /// and, when asked, where personal data is go to `report` either way.
    pub fn read(&self, path: &str, markdown: &str, report: &mut BuildReport) -> Option<Reading> {
        match self.try_read(path, markdown, report) {
            Ok(reading) => Some(reading),
            Err(error) => {
                report.skip(path, &error);
                None
            },
        }
    }

    /// As [`Reader::read`], but returns why the document is not to be indexed
    /// and leaves it out of `report`.
    pub fn try_read(
        &self,
        path: &str,
        markdown: &str,
        report: &mut BuildReport,
    ) -> Result<Reading, IngestError> {
        let visible = strip_invisible(markdown);
        let mut result = read_valid(path, &visible);
        let findings = match self.personal_data {
            PersonalDataCheck::Off => Vec::new(),
            PersonalDataCheck::Report | PersonalDataCheck::Block => {
                find(&visible, result.as_ref().ok().map(|(document, _)| document))
            },
        };
        let count = findings.len();
        if count > 0 {
            report.personal_data.push(Flagged {
                path: path.to_string(),
                findings,
            });
        }
        if self.personal_data == PersonalDataCheck::Block && count > 0 && result.is_ok() {
            result = Err(IngestError::PersonalData {
                path: path.to_string(),
                count,
            });
        }
        let (document, in_comments) = result?;
        let removed_bytes = markdown.len() - visible.len() + in_comments;
        if removed_bytes > 0 {
            report.cleaned.push(Cleaned {
                path: path.to_string(),
                removed_bytes,
            });
        }
        let lines = |text: &str| text.matches('\n').count();
        // The body is the end of the file, and sanitizing keeps its lines; the
        // content is the body without blank ones around it.
        let blank = document.body.len() - document.body.trim_start().len();
        let first_line = 1
            + lines(&visible).saturating_sub(lines(&document.body))
            + lines(&document.body[..blank]);
        Ok(Reading {
            document,
            personal_data: count,
            first_line,
        })
    }
}

/// The personal data in the file as it is, hidden comments included, and in
/// what would be indexed, where a removed comment or a decoded string can bring
/// together what the file keeps apart.
fn find(file: &str, document: Option<&ReadDocument>) -> Vec<Finding> {
    let mut findings = scan_personal_data(file);
    if let Some(document) = document {
        // The body is the end of the file, and sanitizing keeps its lines.
        let lines = |text: &str| text.matches('\n').count();
        let before_body = lines(file).saturating_sub(lines(&document.body));
        let indexed = scan_document(document, before_body);
        add_missing(&mut findings, indexed, before_body);
    }
    findings
}

/// The personal data in a sanitized document, by the lines of its file.
fn scan_document(document: &ReadDocument, before_body: usize) -> Vec<Finding> {
    let body = scan_personal_data(&document.body)
        .into_iter()
        .map(|finding| Finding {
            line: finding.line + before_body,
            ..finding
        });
    let mut found = Vec::new();
    if let Value::Object(fields) = &document.projection {
        for (key, value) in fields {
            // These repeat the body and the summary.
            if key != "content" && (key != "description" || !is_mirrored(fields)) {
                scan_strings(value, &mut found);
            }
        }
    }
    found.extend(body);
    found
}

/// Adds the findings of every name and string inside `value`, at line 1.
fn scan_strings(value: &Value, found: &mut Vec<Finding>) {
    let mut scan = |text: &str| {
        let findings = scan_personal_data(text).into_iter();
        found.extend(findings.map(|finding| Finding { line: 1, ..finding }));
    };
    match value {
        Value::String(text) => scan(text),
        Value::Array(items) => items.iter().for_each(|item| scan_strings(item, found)),
        Value::Object(fields) => {
            fields.keys().for_each(|key| scan(key));
            fields.values().for_each(|item| scan_strings(item, found));
        },
        Value::Null | Value::Bool(_) | Value::Number(_) => {},
    }
}

/// Adds to `known` what `more` has beyond it. A finding of the frontmatter's
/// strings (line 1) is known when the frontmatter shows as many of its kind.
fn add_missing(known: &mut Vec<Finding>, more: Vec<Finding>, before_body: usize) {
    let place = |finding: &Finding| {
        let line = if finding.line <= before_body {
            1
        } else {
            finding.line
        };
        (line, finding.kind)
    };
    let mut unmatched: BTreeMap<_, usize> = BTreeMap::new();
    for finding in known.iter() {
        *unmatched.entry(place(finding)).or_default() += 1;
    }
    for finding in more {
        match unmatched.get_mut(&place(&finding)) {
            Some(count) if *count > 0 => *count -= 1,
            _ => known.push(finding),
        }
    }
    known.sort_unstable();
}

/// Whether the projection's `description` only repeats the `summary`.
fn is_mirrored(fields: &Map<String, Value>) -> bool {
    fields.get("description") == fields.get("summary")
}

/// The document at `path`, valid and without comments, and how many bytes of
/// comments were removed.
fn read_valid(path: &str, markdown: &str) -> Result<(ReadDocument, usize), IngestError> {
    let invalid = |reason: String| IngestError::Invalid {
        path: path.to_string(),
        reason: mask(&reason),
    };
    let mut document = read_document(path, markdown).map_err(|error| match error {
        CoreError::InvalidDocument { path, reason } => CoreError::InvalidDocument {
            path,
            reason: mask(&reason),
        },
        other => other,
    })?;
    // A MIF document does not say which level it means to meet, so it is held
    // to Level 1, which every document must meet.
    mif_schema::validate_document(&document.projection).map_err(|e| invalid(e.to_string()))?;
    if document.id.is_none() {
        return Err(invalid("its identifier is not a UUID".to_string()));
    }

    let body = sanitize(&document.body);
    let mut removed = document.body.len() - body.len();
    document.body = body;
    if let Value::Object(fields) = &mut document.projection {
        // The projection repeats the body as `content` and the summary as
        // `description`.
        removed += sanitize_names(fields);
        let mirrored = is_mirrored(fields);
        for (key, value) in fields.iter_mut() {
            if key == "content" {
                *value = Value::from(document.body.trim());
                continue;
            }
            let here = sanitize_strings(value);
            if !(mirrored && key == "description") {
                removed += here;
            }
        }
    }
    document.title = document
        .projection
        .get("title")
        .and_then(Value::as_str)
        .map(str::to_string);
    document.edges = read_edges(path, &document.projection, &document.body);
    Ok((document, removed))
}

/// Sanitizes every string inside `value`, and returns how many bytes went.
fn sanitize_strings(value: &mut Value) -> usize {
    match value {
        Value::String(text) => {
            let clean = sanitize(text);
            let removed = text.len() - clean.len();
            *text = clean;
            removed
        },
        Value::Array(items) => items.iter_mut().map(sanitize_strings).sum(),
        Value::Object(fields) => {
            sanitize_names(fields) + fields.values_mut().map(sanitize_strings).sum::<usize>()
        },
        Value::Null | Value::Bool(_) | Value::Number(_) => 0,
    }
}

/// Sanitizes the names of `fields`, and returns how many bytes went. A field
/// whose cleaned name another field has is dropped, since only a hidden part
/// told them apart.
fn sanitize_names(fields: &mut Map<String, Value>) -> usize {
    let mut removed = 0;
    let dirty: Vec<(String, String)> = fields
        .keys()
        .map(|name| (name.clone(), sanitize(name)))
        .filter(|(name, clean)| name != clean)
        .collect();
    for (name, clean) in dirty {
        removed += name.len() - clean.len();
        if let Some(value) = fields.shift_remove(&name) {
            fields.entry(clean).or_insert(value);
        }
    }
    removed
}

/// A message without hidden text or personal data: the validator and the
/// parser quote the values they refuse.
fn mask(message: &str) -> String {
    mask_personal_data(&sanitize(message))
}
