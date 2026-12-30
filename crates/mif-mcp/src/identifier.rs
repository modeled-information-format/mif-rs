//! `resolve_identifier`: one identifier, the record that it leads to, and where
//! it was looked for.

use std::path::{Path, PathBuf};

use mif_resolve::{BundleRecords, Ontologies, Vocabulary, ontology_of};
use rmcp::schemars;
use serde_json::Value;

use crate::McpError;

/// Parameters for the `resolve_identifier` tool.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResolveIdentifierParams {
    /// The identifier: `urn:mif:<uuid>` for a concept, or
    /// `urn:mif:entity:<type>:<name>` for an entity.
    pub(crate) id: String,
    /// The root folder of the bundle to look in, and in the bundles that it
    /// links to. It needs no `.mif/config.yaml`. Defaults to the project
    /// folder, if that has one.
    pub(crate) bundle: Option<PathBuf>,
    /// The ontology to check the entity type against, from the
    /// `.mif/ontologies` of the bundle. Defaults to the one that the record
    /// names.
    pub(crate) ontology: Option<String>,
}

/// Answers the tool.
///
/// # Errors
///
/// Returns [`McpError`] if there is no bundle to look in, if it cannot be read,
/// or if the ontology that was asked for is not there.
pub(crate) fn resolve(params: &ResolveIdentifierParams) -> Result<Value, McpError> {
    let project = crate::project::current().map(|project| project.folder.as_path());
    resolve_within(params, project)
}

/// [`resolve`] for the project folder `project`, where linked bundles may be
/// read, or for no project.
fn resolve_within(
    params: &ResolveIdentifierParams,
    project: Option<&Path>,
) -> Result<Value, McpError> {
    let configured = |folder: &&Path| folder.join(mif_core::BUNDLE_CONFIG).is_file();
    let root = match &params.bundle {
        Some(bundle) => bundle.as_path(),
        // The project folder may be a whole workspace, or a home folder. It is
        // read through only if it says that it is a bundle.
        None => project.filter(configured).ok_or(McpError::NoBundle)?,
    };
    std::fs::read_dir(root).map_err(|source| McpError::Io {
        path: root.display().to_string(),
        source,
    })?;
    let declared = mif_core::linked_bundles(root)?;
    let records = BundleRecords::with_declared(root, declared, project, &|| false);
    let answer = records.resolve(&params.id);
    let mut warnings = records.warnings();
    let definitions = match Ontologies::of_bundle(root) {
        Err(error) if params.ontology.is_none() => {
            warnings.push(format!("the bundle's ontologies are not used: {error}"));
            None
        },
        read => read?,
    };
    let named = answer.found().and_then(|record| record.ontology.as_deref());
    let ontology = match params.ontology.as_deref() {
        Some(asked) => Some(definitions.unwrap_or_default().resolve(asked)?),
        None => ontology_of(definitions.as_ref(), named).unwrap_or_else(|why| {
            warnings.push(why);
            None
        }),
    };
    let vocabulary = Vocabulary::new(ontology.as_ref()).with_bundle_types(root);
    let mut value = answer.to_json(&vocabulary.check_identifier(&answer));
    value["bundle"] = records.root().display().to_string().into();
    if !warnings.is_empty() {
        value["warnings"] = warnings.into();
    }
    fit(&mut value);
    Ok(value)
}

/// Leaves records out of an answer that is longer than a tool may give, and
/// warnings only when that is not enough. Says how many of each.
fn fit(answer: &mut Value) {
    for (list, count) in [
        ("also_in", "also_in_omitted"),
        ("records", "records_omitted"),
        ("warnings", "warnings_omitted"),
    ] {
        let mut omitted = 0_usize;
        while answer.to_string().len() > crate::batch::REPORT_LIMIT {
            let items = answer.get_mut(list).and_then(Value::as_array_mut);
            if items.and_then(Vec::pop).is_none() {
                break;
            }
            omitted += 1;
            answer[count] = omitted.into();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use serde_json::Value;

    use super::{ResolveIdentifierParams, resolve_within};
    use crate::McpError;

    fn write(root: &Path, path: &str, text: &str) {
        let file = root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    fn harbor() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let ada = "id: ada\ntype: Person\nname: Ada\n";
        write(dir.path(), ".mif/entities/person/ada.yaml", ada);
        let sea = "ontology:\n  id: sea\n  version: 1.0.0\nentity_types:\n  - name: ship\n    \
                   base: semantic\n";
        write(dir.path(), ".mif/ontologies/sea.yaml", sea);
        dir
    }

    fn ask(
        id: &str,
        bundle: Option<&Path>,
        project: Option<&Path>,
        ontology: Option<&str>,
    ) -> Result<Value, McpError> {
        let params = ResolveIdentifierParams {
            id: id.to_owned(),
            bundle: bundle.map(Path::to_path_buf),
            ontology: ontology.map(str::to_owned),
        };
        resolve_within(&params, project)
    }

    const ADA: &str = "urn:mif:entity:person:ada";

    #[test]
    fn an_identifier_is_answered_with_its_record_and_the_trail() {
        let dir = harbor();
        let answer = ask(ADA, Some(dir.path()), None, None).unwrap();
        assert_eq!(answer["outcome"], "found");
        assert_eq!(answer["record"]["name"], "Ada");
        assert_eq!(answer["trail"][0]["source"], "own bundle");
        // Nothing found is an answer, and so is a form without a lookup rule.
        let none = ask("urn:mif:entity:person:bo", Some(dir.path()), None, None).unwrap();
        assert_eq!(none["outcome"], "unresolved");
        let agent = ask("urn:mif:agent:writer", Some(dir.path()), None, None).unwrap();
        assert_eq!(agent["outcome"], "not-dereferenceable");
    }

    #[test]
    fn the_project_folder_is_looked_in_only_if_it_is_a_bundle() {
        let dir = harbor();
        let none = ask(ADA, None, Some(dir.path()), None);
        assert!(matches!(none, Err(McpError::NoBundle)));
        write(dir.path(), ".mif/config.yaml", "");
        let answer = ask(ADA, None, Some(dir.path()), None).unwrap();
        assert_eq!(answer["outcome"], "found");
        let gone = ask(ADA, Some(&dir.path().join("gone")), None, None);
        assert!(matches!(gone, Err(McpError::Io { .. })));
    }

    #[test]
    fn an_ontology_that_is_asked_for_has_to_be_there() {
        let dir = harbor();
        let id = "urn:mif:entity:tide:north";
        let answer = ask(id, Some(dir.path()), None, Some("sea")).unwrap();
        let finding = answer["findings"][0].as_str().unwrap();
        assert!(finding.contains("does not declare the entity type 'tide'"));
        let gone = ask(id, Some(dir.path()), None, Some("sky"));
        assert!(matches!(gone, Err(McpError::Ontology(_))));
    }

    #[test]
    fn a_linked_bundle_outside_the_project_is_not_read() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("harbor");
        let config = "linked_bundles:\n  - name: sea\n    location: ../sea\n";
        write(&project, ".mif/config.yaml", config);
        let id = "5c7a2d0f-3e4b-4f6a-9b8c-0d1e2f3a4b5c";
        write(dir.path(), "sea/a.md", &format!("---\nid: {id}\n---\n"));
        let urn = format!("urn:mif:{id}");
        let project = project.canonicalize().unwrap();
        let answer = ask(&urn, None, Some(&project), None).unwrap();
        assert_eq!(answer["outcome"], "unresolved");
        assert_eq!(answer["warnings"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn a_record_that_cannot_be_used_is_told_beside_the_answer() {
        let dir = harbor();
        write(dir.path(), ".mif/entities/person/bo.yaml", "name: Bo\n");
        let answer = ask("urn:mif:entity:person:bo", Some(dir.path()), None, None).unwrap();
        assert_eq!(answer["outcome"], "unresolved");
        let warning = answer["warnings"][0].as_str().unwrap();
        assert!(warning.contains("bo.yaml is not used"), "{warning}");
    }

    #[test]
    fn an_answer_with_many_other_files_stays_within_the_bound() {
        let dir = harbor();
        let id = "5c7a2d0f-3e4b-4f6a-9b8c-0d1e2f3a4b5c";
        for n in 0..400 {
            write(
                dir.path(),
                &format!("{n:0>60}.md"),
                &format!("---\nid: {id}\n---\n"),
            );
        }
        write(dir.path(), ".mif/entities/person/bo.yaml", "name: Bo\n");
        let answer = ask(&format!("urn:mif:{id}"), Some(dir.path()), None, None).unwrap();
        assert!(answer.to_string().len() <= crate::batch::REPORT_LIMIT);
        assert_eq!(answer["outcome"], "found");
        assert_eq!(answer["warnings"].as_array().unwrap().len(), 1);
        let listed = answer["also_in"].as_array().unwrap().len();
        let omitted = answer["also_in_omitted"].as_u64().unwrap();
        assert_eq!(u64::try_from(listed).unwrap() + omitted, 399);
    }

    #[test]
    fn an_answer_with_many_records_stays_within_the_bound() {
        let dir = harbor();
        for n in 0..400 {
            let folder = format!(".mif/entities/{n:0>60}/ada.yaml");
            write(dir.path(), &folder, "id: ada\ntype: Person\n");
        }
        let answer = ask(ADA, Some(dir.path()), None, None).unwrap();
        assert!(answer.to_string().len() <= crate::batch::REPORT_LIMIT);
        let listed = answer["records"].as_array().unwrap().len();
        let omitted = answer["records_omitted"].as_u64().unwrap();
        assert_eq!(u64::try_from(listed).unwrap() + omitted, 401);
    }
}
