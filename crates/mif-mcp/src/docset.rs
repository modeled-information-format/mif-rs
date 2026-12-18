//! The link-completeness check of a document set: every `relationships[]`
//! target of a member resolves to another member.
//!
//! This is the deterministic half of the `doc-set-planner` skill's
//! validate step. It reads documents and writes nothing.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use mif_problem::ToProblem;
use rmcp::schemars;

/// The most unresolved targets or unreadable files a report lists.
const LIST_LIMIT: usize = 50;

/// Parameters for the `check_document_set` tool.
#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CheckDocumentSetParams {
    /// The member documents (markdown with frontmatter, or JSON-LD).
    #[serde(default)]
    pub(crate) files: Vec<PathBuf>,
    /// A directory whose MIF markdown documents are all members, in
    /// addition to `files`.
    pub(crate) dir: Option<PathBuf>,
}

/// A relationship whose target is no member of the set.
#[derive(Debug, serde::Serialize)]
struct Unresolved {
    /// The document that declares the relationship.
    file: String,
    /// The relationship type.
    #[serde(rename = "type")]
    relationship: String,
    /// The target as written.
    target: String,
}

/// A file that could not be read as a MIF document.
#[derive(Debug, serde::Serialize)]
struct Unreadable {
    file: String,
    problem: String,
    detail: String,
}

/// The answer of `check_document_set`.
#[derive(Debug, serde::Serialize)]
pub(crate) struct DocumentSetReport {
    /// Whether every member was read and every target resolves.
    complete: bool,
    /// Members read.
    documents: usize,
    /// Relationships declared across the members.
    relationships: usize,
    /// Targets that are no member, up to a bounded number.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    unresolved: Vec<Unresolved>,
    /// Ids more than one member has, each with the files that have it.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    duplicate_ids: BTreeMap<String, Vec<String>>,
    /// Files that are not readable MIF documents.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    unreadable: Vec<Unreadable>,
    /// Entries left out of the lists above.
    #[serde(skip_serializing_if = "Option::is_none")]
    omitted: Option<usize>,
}

struct Member {
    file: PathBuf,
    id: Option<String>,
    relationships: Vec<(String, String)>,
}

/// Checks that the set `params` names is link-complete.
///
/// # Errors
///
/// Returns [`crate::McpError`] if `dir` cannot be walked. A member that
/// cannot be read is listed in the report instead.
pub(crate) fn check(params: &CheckDocumentSetParams) -> Result<DocumentSetReport, crate::McpError> {
    let mut files = params.files.clone();
    if let Some(dir) = &params.dir {
        let mut found = Vec::new();
        crate::batch::walk_documents(dir, &mut found)?;
        files.extend(found);
    }
    files.sort();
    files.dedup();

    let mut members = Vec::new();
    let mut unreadable = Vec::new();
    for file in files {
        match read(&file) {
            Ok(member) => members.push(member),
            Err(error) => {
                let problem = error.to_problem();
                unreadable.push(Unreadable {
                    file: file.display().to_string(),
                    problem: problem.problem_type,
                    detail: problem.detail.chars().take(300).collect(),
                });
            },
        }
    }

    let mut ids: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for member in &members {
        if let Some(id) = &member.id {
            ids.entry(id.clone())
                .or_default()
                .push(member.file.display().to_string());
        }
    }

    let mut relationships = 0;
    let mut unresolved = Vec::new();
    for member in &members {
        for (relationship, target) in &member.relationships {
            relationships += 1;
            if !resolves(target, &members, &ids) {
                unresolved.push(Unresolved {
                    file: member.file.display().to_string(),
                    relationship: relationship.clone(),
                    target: target.clone(),
                });
            }
        }
    }
    ids.retain(|_, files| files.len() > 1);

    let complete = unresolved.is_empty() && unreadable.is_empty() && ids.is_empty();
    let omitted =
        unresolved.len().saturating_sub(LIST_LIMIT) + unreadable.len().saturating_sub(LIST_LIMIT);
    unresolved.truncate(LIST_LIMIT);
    unreadable.truncate(LIST_LIMIT);
    Ok(DocumentSetReport {
        complete,
        documents: members.len(),
        relationships,
        unresolved,
        duplicate_ids: ids,
        unreadable,
        omitted: (omitted > 0).then_some(omitted),
    })
}

fn read(file: &Path) -> Result<Member, crate::McpError> {
    let contents = std::fs::read_to_string(file).map_err(|source| crate::McpError::Io {
        path: file.display().to_string(),
        source,
    })?;
    let jsonld = crate::project_to_jsonld(
        file,
        &contents,
        mif_frontmatter::FrontmatterShape::V1Canonical,
    )?;
    let text = |value: &serde_json::Value, key: &str| {
        value
            .get(key)
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    };
    let relationships = jsonld
        .get("relationships")
        .and_then(serde_json::Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .filter_map(|entry| Some((text(entry, "type")?, text(entry, "target")?)))
                .collect()
        })
        .unwrap_or_default();
    Ok(Member {
        file: file.to_path_buf(),
        id: text(&jsonld, "@id"),
        relationships,
    })
}

/// Whether `target` is a member: a `urn:mif:` id one of them has, or a
/// bundle-relative path one of their files ends with.
fn resolves(target: &str, members: &[Member], ids: &BTreeMap<String, Vec<String>>) -> bool {
    if target.starts_with("urn:") {
        return ids.contains_key(target);
    }
    let wanted: Vec<Component<'_>> = Path::new(target)
        .components()
        .filter(|part| matches!(part, Component::Normal(_)))
        .collect();
    if wanted.is_empty() {
        return false;
    }
    members.iter().any(|member| {
        let have: Vec<Component<'_>> = member.file.components().collect();
        have.ends_with(&wanted)
    })
}

#[cfg(test)]
mod tests {
    use super::{CheckDocumentSetParams, check};

    fn document(id: &str, relationships: &str) -> String {
        format!(
            "---\nid: {id}\ntype: semantic\ncreated: 2026-01-01T00:00:00Z\n{relationships}---\n\n\
             # A Title\n\nBody text.\n"
        )
    }

    const A: &str = "4b6f1c9e-2d3a-4e5f-8a7b-9c0d1e2f3a4b";
    const B: &str = "5c7a2d0f-3e4b-4f6a-9b8c-0d1e2f3a4b5c";

    fn report(dir: &std::path::Path) -> serde_json::Value {
        let report = check(&CheckDocumentSetParams {
            files: Vec::new(),
            dir: Some(dir.to_path_buf()),
        })
        .unwrap();
        serde_json::to_value(report).unwrap()
    }

    #[test]
    fn a_set_whose_targets_are_all_members_is_complete() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("spec")).unwrap();
        let by_path = "relationships:\n  - type: derived-from\n    target: /spec/b.md\n";
        std::fs::write(dir.path().join("a.md"), document(A, by_path)).unwrap();
        let by_id = format!("relationships:\n  - type: relates-to\n    target: urn:mif:{A}\n");
        std::fs::write(dir.path().join("spec").join("b.md"), document(B, &by_id)).unwrap();

        let report = report(dir.path());
        assert_eq!(report["complete"], true, "{report}");
        assert_eq!(report["documents"], 2);
        assert_eq!(report["relationships"], 2);
    }

    #[test]
    fn a_target_that_is_no_member_is_listed_with_the_document_that_declares_it() {
        let dir = tempfile::tempdir().unwrap();
        let dangling = "relationships:\n  - type: derived-from\n    target: /spec/missing.md\n";
        std::fs::write(dir.path().join("a.md"), document(A, dangling)).unwrap();

        let report = report(dir.path());
        assert_eq!(report["complete"], false, "{report}");
        let unresolved = &report["unresolved"][0];
        assert_eq!(unresolved["target"], "/spec/missing.md");
        assert_eq!(unresolved["type"], "derived-from");
        assert!(unresolved["file"].as_str().unwrap().ends_with("a.md"));
    }

    #[test]
    fn two_members_with_one_id_make_the_set_incomplete() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.md"), document(A, "")).unwrap();
        std::fs::write(dir.path().join("b.md"), document(A, "")).unwrap();

        let report = report(dir.path());
        assert_eq!(report["complete"], false, "{report}");
        let files = report["duplicate_ids"][format!("urn:mif:{A}")]
            .as_array()
            .unwrap();
        assert_eq!(files.len(), 2);
    }

    #[test]
    fn a_member_that_is_not_a_mif_document_is_listed_as_unreadable() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("gone.md");
        let report = check(&CheckDocumentSetParams {
            files: vec![file],
            dir: None,
        })
        .unwrap();
        let report = serde_json::to_value(report).unwrap();
        assert_eq!(report["complete"], false);
        assert_eq!(report["unreadable"].as_array().unwrap().len(), 1);
    }
}
