//! The check of documents against the ontologies that they name, as an option
//! of the tools that validate and ingest.

use std::path::{Path, PathBuf};

use mif_ontology::{OntologyCheck, OntologyError, Severity};
use mif_resolve::{RecordSetCheck, refuse_errors};
use serde_json::Value;

use crate::McpError;
use crate::batch::{is_markdown_document, places};

/// The JSON-LD form of the document in `file`, for the target of a
/// relationship: `None` for a file that is no MIF document. A mistake in the
/// frontmatter is an error, so that the answer can name it.
fn read_target(file: &Path) -> std::io::Result<Option<Value>> {
    match std::fs::read_to_string(file) {
        Ok(text) => match crate::jsonld_of(file, &text) {
            Ok(jsonld) => Ok(Some(jsonld)),
            Err(error) if is_markdown_document(file) => {
                Err(std::io::Error::other(error.to_string()))
            },
            Err(_) => Ok(None),
        },
        // Not UTF-8 text: no MIF document, and not a file that was refused.
        Err(error) if error.kind() == std::io::ErrorKind::InvalidData => Ok(None),
        Err(error) => Err(error),
    }
}

/// The most notes to give on what limited a check, and the most characters of
/// one: a chain can have a note for each of its entity types.
const NOTES: usize = 10;
const NOTE_LENGTH: usize = 300;

/// The most errors, and the most warnings, to give for one document.
const PROBLEMS: usize = 50;

/// Where to find what an answer leaves out.
const ALL: &str = "`mif-cli ontology check` gives all of them";

#[must_use]
fn shortened(text: &str) -> String {
    text.chars().take(NOTE_LENGTH).collect()
}

/// `error` with at most [`PROBLEMS`] problems, each at most [`NOTE_LENGTH`] long.
#[must_use]
fn of_readable_size(error: OntologyError) -> OntologyError {
    let OntologyError::CheckFailed {
        errors,
        mut problems,
    } = error
    else {
        return error;
    };
    let omitted = problems.len().saturating_sub(PROBLEMS);
    problems.truncate(PROBLEMS);
    for problem in &mut problems {
        *problem = shortened(problem);
    }
    if omitted > 0 {
        problems.push(format!("{omitted} more problems are not listed; {ALL}"));
    }
    OntologyError::CheckFailed { errors, problems }
}

/// Whether the folder that `file` is in is `dir` or in it. For a symbolic link,
/// that is the folder of the link.
#[must_use]
fn is_in_folder(file: &Path, dir: &Path) -> bool {
    let above = file.parent().filter(|above| !above.as_os_str().is_empty());
    let above = above.unwrap_or_else(|| Path::new(".")).canonicalize();
    above.is_ok_and(|above| dir.canonicalize().is_ok_and(|dir| above.starts_with(dir)))
}

/// Refuses `strict` in a call that names no ontologies: it would do nothing.
///
/// # Errors
///
/// Returns [`McpError::Arguments`] for such a call.
pub(crate) fn refuse_strict_alone(
    ontologies_dir: Option<&Path>,
    strict: Option<bool>,
) -> Result<(), McpError> {
    if strict == Some(true) && ontologies_dir.is_none() {
        let reason = "`strict` needs `ontologies_dir`";
        return Err(McpError::Arguments(reason.to_owned()));
    }
    Ok(())
}

/// Refuses a `dir` that a check of `file` cannot use: one without ontologies to
/// check against, or a folder that does not hold the document. A mistake in it
/// would hide what a link leads to.
///
/// # Errors
///
/// Returns [`McpError::Arguments`] for such a call.
fn refuse_wrong_dir(
    ontologies_dir: Option<&Path>,
    dir: Option<&Path>,
    file: &Path,
) -> Result<(), McpError> {
    let Some(dir) = dir else {
        return Ok(());
    };
    let refuse = |reason: &str| Err(McpError::Arguments(reason.to_owned()));
    if ontologies_dir.is_none() {
        return refuse("`dir` needs `ontologies_dir`");
    }
    // A file that is not there has a problem of its own.
    if dir.is_dir() && (!file.exists() || is_in_folder(file, dir)) {
        return Ok(());
    }
    refuse("`dir` is not a folder that holds `file`")
}

/// The check that one call asks for, or none.
#[derive(Debug, Default)]
pub(crate) struct Fit(Option<RecordSetCheck<'static>>);

impl Fit {
    /// The check of `files` against the ontologies in `ontologies_dir`. It
    /// checks nothing if the call names no folder. Bundles and link targets
    /// outside the project folder are not read, except for the documents in
    /// `dir`, the folder that the call names.
    ///
    /// # Errors
    ///
    /// Returns [`McpError`] if `strict` is asked for without a folder, if the
    /// ontologies in the folder cannot be used, or if there are none of them or
    /// no `files`.
    pub(crate) fn new(
        ontologies_dir: Option<&Path>,
        strict: Option<bool>,
        files: &[PathBuf],
        dir: Option<&Path>,
    ) -> Result<Self, McpError> {
        let project = crate::project::current().map(|project| project.folder.as_path());
        Self::within(ontologies_dir, strict, files, dir, project)
    }

    fn within(
        ontologies_dir: Option<&Path>,
        strict: Option<bool>,
        files: &[PathBuf],
        dir: Option<&Path>,
        limit: Option<&Path>,
    ) -> Result<Self, McpError> {
        refuse_strict_alone(ontologies_dir, strict)?;
        let Some(folder) = ontologies_dir else {
            return Ok(Self(None));
        };
        let strict = strict.unwrap_or(false);
        let check = OntologyCheck::load(folder)?;
        let mut set = RecordSetCheck::new(check, strict, read_target);
        if let Some(limit) = limit {
            set = set.within(limit);
        }
        if let Some(none) = set.without_ontologies() {
            refuse_errors(&[none])?;
        }
        if files.is_empty() {
            refuse_errors(&set.finish().problems)?;
            return Ok(Self(None));
        }
        set.give(files);
        if let Some(dir) = dir {
            set.give(&[dir.to_path_buf()]);
        }
        Ok(Self(Some(set)))
    }

    /// The check of the document in `file` alone. With `dir`, it knows the
    /// documents that a batch over `dir` knows, so both give one answer.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Self::new`], and [`McpError::Arguments`] for a
    /// `dir` that [`refuse_wrong_dir`] refuses.
    pub(crate) fn of_one(
        ontologies_dir: Option<&Path>,
        strict: Option<bool>,
        file: &Path,
        dir: Option<&Path>,
    ) -> Result<Self, McpError> {
        refuse_wrong_dir(ontologies_dir, dir, file)?;
        let mut files = dir.map_or_else(|| Ok(Vec::new()), places)?;
        files.push(file.to_path_buf());
        Self::new(ontologies_dir, strict, &files, dir)
    }

    /// Checks one document as [`Self::check`] does, for an answer about that
    /// document alone: its warnings, at most [`PROBLEMS`] of them, and then
    /// what [`Self::notes`] gives.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Self::check`].
    pub(crate) fn check_one(
        mut self,
        file: &Path,
        record: &Value,
    ) -> Result<(Vec<String>, Vec<String>), McpError> {
        let mut warnings = self.check(file, record)?;
        let omitted = warnings.len().saturating_sub(PROBLEMS);
        warnings.truncate(PROBLEMS);
        for warning in &mut warnings {
            *warning = shortened(warning);
        }
        let mut notes = self.notes();
        if omitted > 0 {
            notes.push(format!("{omitted} more warnings are not listed; {ALL}"));
        }
        Ok((warnings, notes))
    }

    /// Checks `record`, the document in `file`, and returns its warnings.
    ///
    /// # Errors
    ///
    /// Returns [`McpError::Ontology`] if the check finds an error, or if it
    /// cannot be done.
    pub(crate) fn check(&mut self, file: &Path, record: &Value) -> Result<Vec<String>, McpError> {
        let Some(set) = &mut self.0 else {
            return Ok(Vec::new());
        };
        let findings = set.record(file, record)?;
        refuse_errors(&findings).map_err(of_readable_size)?;
        let warnings = findings
            .iter()
            .filter(|found| found.severity == Severity::Warning);
        Ok(warnings.map(ToString::to_string).collect())
    }

    /// How many documents name no ontology, and what limited the check: at most
    /// [`NOTES`] of those.
    pub(crate) fn notes(self) -> Vec<String> {
        let Some(set) = self.0 else {
            return Vec::new();
        };
        let report = set.finish();
        let mut notes = Vec::new();
        if report.without_ontology > 0 {
            notes.push(format!(
                "{} of {} document(s) name no ontology, so there was nothing to check them \
                 against",
                report.without_ontology, report.records
            ));
        }
        // An entity that is claimed more than once is a problem of no document. If no
        // document could be checked, each has its own error, and the set is not empty.
        let empty = mif_ontology::ProblemCode::NoRecords;
        let of_the_set = report.problems.iter().filter(|one| one.file.is_none());
        let of_the_set = of_the_set.filter(|one| one.code != empty);
        let of_the_set = of_the_set.map(ToString::to_string);
        let limits: Vec<String> = of_the_set.chain(report.notes).collect();
        notes.extend(limits.iter().take(NOTES).map(|note| shortened(note)));
        if limits.len() > NOTES {
            notes.push(format!(
                "{} more notes are not listed; {ALL}",
                limits.len() - NOTES
            ));
        }
        notes
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use rmcp::handler::server::wrapper::Parameters;
    use serde_json::{Value, json};
    use tempfile::TempDir;

    use super::Fit;
    use crate::batch::{IngestCorpusParams, ValidateCorpusParams};
    use crate::{IngestParams, Mif, ValidateParams};

    const HARBOR: &str = "
ontology: {id: harbor, version: 1.0.0}
entity_types:
  - {name: berth, base: semantic, schema: {properties: {depth: {type: number}}}}
";

    fn write(folder: &Path, file: &str, contents: &str) -> PathBuf {
        let file = folder.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, contents).unwrap();
        file
    }

    fn harbor() -> TempDir {
        let folder = tempfile::tempdir().unwrap();
        write(folder.path(), "ontologies/harbor.yaml", HARBOR);
        folder
    }

    fn quay(folder: &TempDir, name: &str, number: u8, attributes: &str) -> PathBuf {
        let text = format!(
            "---\nid: 00000000-0000-4000-8000-{number:012}\ntype: semantic\ncreated: \
             2026-01-01T00:00:00Z\nontology: {{id: harbor}}\nentity: {{name: North Quay, \
             entity_type: berth, {attributes}}}\n---\n\nAn invented quay.\n"
        );
        write(folder.path(), &format!("records/{name}"), &text)
    }

    fn validate(file: &Path, ontologies_dir: Option<PathBuf>, strict: Option<bool>) -> String {
        Mif.validate_mif_document(Parameters(ValidateParams {
            file: file.to_path_buf(),
            level: None,
            ontologies_dir,
            strict,
            dir: None,
            shape: None,
        }))
    }

    fn validate_all(folder: &Path, ontologies: &Path, strict: bool) -> Value {
        let report = Mif.validate_mif_corpus(Parameters(ValidateCorpusParams {
            dir: folder.to_path_buf(),
            level: None,
            ontologies_dir: Some(ontologies.to_path_buf()),
            strict: Some(strict),
            max_failures: None,
        }));
        serde_json::from_str(&report).unwrap()
    }

    #[test]
    fn a_document_is_checked_only_when_the_call_names_ontologies() {
        let folder = harbor();
        let ontologies = Some(folder.path().join("ontologies"));
        let deep = quay(&folder, "a.md", 1, "depth: deep");
        assert_eq!(
            validate(&deep, None, None),
            format!("{}: valid", deep.display())
        );
        let refused: Value =
            serde_json::from_str(&validate(&deep, ontologies.clone(), None)).unwrap();
        assert!(
            refused["type"]
                .as_str()
                .unwrap()
                .ends_with("/ontology-check-failed/v1")
        );
        assert!(
            refused["detail"]
                .as_str()
                .unwrap()
                .contains("wrong-value at entity.depth")
        );

        let red = quay(&folder, "b.md", 2, "colour: red");
        let warned = validate(&red, ontologies.clone(), None);
        let mut lines = warned.lines();
        assert_eq!(lines.next().unwrap(), format!("{}: valid", red.display()));
        assert!(
            lines
                .next()
                .unwrap()
                .contains(": warning: undeclared-attribute at entity.colour")
        );
        assert!(validate(&red, ontologies, Some(true)).contains("ontology-check-failed"));
    }

    #[test]
    fn a_document_that_names_no_ontology_is_valid_and_the_answer_says_so() {
        let folder = harbor();
        let text = "---\nid: 00000000-0000-4000-8000-000000000001\ntype: semantic\ncreated: \
                    2026-01-01T00:00:00Z\n---\n\nText.\n";
        let plain = write(folder.path(), "plain.md", text);
        let answer = validate(&plain, Some(folder.path().join("ontologies")), None);
        assert!(answer.ends_with(
            "note: 1 of 1 document(s) name no ontology, so there was nothing to check them against"
        ));
    }

    #[test]
    fn strict_without_ontologies_and_a_folder_without_any_are_refused() {
        let folder = harbor();
        let file = quay(&folder, "a.md", 1, "depth: 9");
        let answer = validate(&file, None, Some(true));
        assert!(answer.contains("mif-mcp-invalid-arguments"), "{answer}");
        assert!(
            answer.contains("`strict` needs `ontologies_dir`"),
            "{answer}"
        );
        let empty = tempfile::tempdir().unwrap();
        let answer = validate(&file, Some(empty.path().to_path_buf()), None);
        assert!(answer.contains("no-ontologies at ontologies"), "{answer}");
    }

    #[test]
    fn a_batch_lists_the_documents_with_errors_and_those_with_warnings() {
        let folder = harbor();
        quay(&folder, "a.md", 1, "depth: deep");
        quay(&folder, "b.md", 2, "colour: red");
        quay(&folder, "c.md", 3, "depth: 9");
        let ontologies = folder.path().join("ontologies");
        let report = validate_all(&folder.path().join("records"), &ontologies, false);
        assert_eq!(
            (&report["succeeded"], &report["failed"]),
            (&json!(2), &json!(1))
        );
        assert!(
            report["failures"][0]["file"]
                .as_str()
                .unwrap()
                .ends_with("a.md")
        );
        assert!(
            report["warned"][0]["file"]
                .as_str()
                .unwrap()
                .ends_with("b.md")
        );
        let note = report["note"].as_str().unwrap();
        assert!(note.contains("1 document(s) have warnings"), "{note}");
    }

    /// A folder in no bundle, in which `a.md` links to a record that its
    /// relationship does not allow.
    fn linked() -> (TempDir, PathBuf) {
        let folder = harbor();
        let harbor = HARBOR.to_owned() + "relationships: {moors-at: {to: [ferry]}}\n";
        write(folder.path(), "ontologies/harbor.yaml", &harbor);
        let link = "}\nrelationships: [{type: moors-at, target: \
                    'urn:mif:00000000-0000-4000-8000-000000000002'}]\nx-a: {b: 1";
        let file = quay(&folder, "a.md", 1, link);
        quay(&folder, "b.md", 2, "depth: 9");
        (folder, file)
    }

    #[test]
    fn a_document_checked_again_with_the_folder_of_the_batch_gets_the_same_answer() {
        let (folder, file) = linked();
        let ontologies = folder.path().join("ontologies");
        let records = folder.path().join("records");
        assert_eq!(
            validate_all(&records, &ontologies, false)["failed"],
            json!(1)
        );
        let again = |dir: Option<PathBuf>| {
            Mif.validate_mif_document(Parameters(ValidateParams {
                file: file.clone(),
                level: None,
                ontologies_dir: Some(ontologies.clone()),
                strict: None,
                dir,
                shape: None,
            }))
        };
        let answer = again(Some(records.clone()));
        assert!(answer.contains("forbidden-target"), "{answer}");
        // Alone, it is not known what the link leads to, and the answer says so.
        assert!(again(None).contains("missing-target"));

        let answer = Mif.ingest_mif_document(Parameters(IngestParams {
            file,
            db_path: Some(folder.path().join("vectors.db")),
            ontologies_dir: Some(ontologies),
            strict: None,
            dir: Some(records),
            shape: None,
        }));
        assert!(answer.contains("forbidden-target"), "{answer}");
    }

    #[test]
    fn a_dir_that_does_not_hold_the_document_or_has_no_ontologies_is_refused() {
        let (folder, file) = linked();
        let ontologies = folder.path().join("ontologies");
        let ask = |ontologies_dir: Option<&Path>, dir: &Path| {
            let ontologies_dir = ontologies_dir.map(Path::to_path_buf);
            let store = folder.path().join("vectors.db");
            [
                Mif.validate_mif_document(Parameters(ValidateParams {
                    file: file.clone(),
                    level: None,
                    ontologies_dir: ontologies_dir.clone(),
                    strict: None,
                    dir: Some(dir.to_path_buf()),
                    shape: None,
                })),
                Mif.ingest_mif_document(Parameters(IngestParams {
                    file: file.clone(),
                    db_path: Some(store),
                    ontologies_dir,
                    strict: None,
                    dir: Some(dir.to_path_buf()),
                    shape: None,
                })),
            ]
        };
        let records = folder.path().join("records");
        let wrong = [
            ask(Some(&ontologies), &folder.path().join("recrods")),
            ask(Some(&ontologies), &ontologies),
            ask(Some(&ontologies), &file),
            ask(None, &records),
        ];
        #[cfg(unix)]
        {
            let link = folder.path().join("records/link.md");
            std::os::unix::fs::symlink(folder.path().join("ontologies/harbor.yaml"), &link)
                .unwrap();
            let ontologies = Some(ontologies.as_path());
            assert!(super::refuse_wrong_dir(ontologies, Some(&records), &link).is_ok());
            assert!(super::refuse_wrong_dir(ontologies, ontologies, &link).is_err());
        }
        for answer in wrong.iter().flatten() {
            assert!(answer.contains("mif-mcp-invalid-arguments"), "{answer}");
        }
    }

    #[test]
    fn a_document_with_many_warnings_gets_a_short_answer() {
        use std::fmt::Write as _;

        let folder = harbor();
        let mut attributes = "depth: 9".to_owned();
        for number in 0..500 {
            let _ = write!(attributes, ", colour-{number}: red");
        }
        let file = quay(&folder, "a.md", 1, &attributes);
        let answer = validate(&file, Some(folder.path().join("ontologies")), None);
        assert_eq!(answer.matches(": warning: ").count(), 50);
        assert!(answer.contains("450 more warnings are not listed"));
    }

    #[test]
    fn a_document_with_many_errors_gets_a_short_answer() {
        use std::fmt::Write as _;

        let folder = harbor();
        let mut attributes = "depth: 9".to_owned();
        for number in 0..500 {
            let _ = write!(attributes, ", colour-{number}: red");
        }
        let file = quay(&folder, "a.md", 1, &attributes);
        let answer = validate(&file, Some(folder.path().join("ontologies")), Some(true));
        assert_eq!(answer.matches("undeclared-attribute at").count(), 50);
        assert!(answer.contains("found 500 errors"), "{answer}");
        assert!(answer.contains("450 more problems are not listed"));
    }

    #[cfg(unix)]
    #[test]
    fn a_batch_and_one_document_with_its_dir_find_a_document_that_is_a_link() {
        let (folder, file) = linked();
        let ontologies = folder.path().join("ontologies");
        let records = folder.path().join("records");
        let elsewhere = folder.path().join("elsewhere.md");
        std::fs::rename(records.join("b.md"), &elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, records.join("b.md")).unwrap();
        let report = validate_all(&records, &ontologies, false);
        assert_eq!(report["failed"], json!(1), "{report}");
        let answer = Mif.validate_mif_document(Parameters(ValidateParams {
            file,
            level: None,
            ontologies_dir: Some(ontologies),
            strict: None,
            dir: Some(records),
            shape: None,
        }));
        assert!(answer.contains("forbidden-target"), "{answer}");
    }

    #[test]
    fn many_notes_do_not_take_the_place_of_the_failures() {
        use std::fmt::Write as _;

        let folder = harbor();
        let mut ontology = HARBOR.to_owned();
        for number in 0..300 {
            let _ = writeln!(
                ontology,
                "  - {{name: kind-{number}, base: semantic, schema: {{minProperties: 1}}}}"
            );
        }
        write(folder.path(), "ontologies/harbor.yaml", &ontology);
        quay(&folder, "a.md", 1, "depth: deep");
        let report = validate_all(
            &folder.path().join("records"),
            &folder.path().join("ontologies"),
            false,
        );
        assert_eq!(report["failures"].as_array().unwrap().len(), 1);
        let note = report["note"].as_str().unwrap();
        assert!(note.contains("290 more notes are not listed"), "{note}");
        assert!(note.len() < 5_000);
    }

    #[test]
    fn a_batch_refuses_strict_alone_before_it_looks_at_the_folder() {
        let report = Mif.validate_mif_corpus(Parameters(ValidateCorpusParams {
            dir: PathBuf::from("no-such-folder"),
            level: None,
            ontologies_dir: None,
            strict: Some(true),
            max_failures: None,
        }));
        assert!(report.contains("mif-mcp-invalid-arguments"), "{report}");
    }

    #[test]
    fn a_batch_agrees_with_every_shared_case() {
        let cases =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ontology-check/cases");
        for case in std::fs::read_dir(cases).unwrap() {
            let case = case.unwrap().path();
            let expected = std::fs::read_to_string(case.join("expected.yaml")).unwrap();
            let expected: Value = serde_norway::from_str(&expected).unwrap();
            let problems = expected["problems"].as_array().unwrap();
            let is_error = |problem: &Value| {
                problem
                    .get("strict")
                    .unwrap_or_else(|| &problem["severity"])
                    == "error"
            };
            let report = validate_all(&case.join("records"), &case.join("ontologies"), true);
            // A set without records or ontologies is refused as a whole.
            let refused = report.get("type").is_some() || report["failed"] != 0;
            assert_eq!(
                refused,
                problems.iter().any(is_error),
                "{}: {report}",
                case.display()
            );
        }
    }

    #[test]
    fn an_entity_that_two_documents_claim_is_named_in_the_answer() {
        let folder = harbor();
        let file = quay(&folder, "a.md", 1, "depth: 9, entity_id: north");
        quay(&folder, "b.md", 2, "depth: 9, entity_id: north");
        let ontologies = folder.path().join("ontologies");
        let records = folder.path().join("records");
        let line = "repeated-entity at urn:mif:entity:berth:north";
        let report = validate_all(&records, &ontologies, true);
        assert_eq!(report["failed"], json!(0), "{report}");
        assert!(report["note"].as_str().unwrap().contains(line), "{report}");
        let answer = Mif.validate_mif_document(Parameters(ValidateParams {
            file,
            level: None,
            ontologies_dir: Some(ontologies),
            strict: None,
            dir: Some(records),
            shape: None,
        }));
        assert!(answer.contains(line), "{answer}");
    }

    #[test]
    fn a_document_that_does_not_fit_is_not_ingested_and_needs_no_model() {
        let folder = harbor();
        let file = quay(&folder, "a.md", 1, "depth: deep");
        let store = folder.path().join("vectors.db");
        let ontologies = folder.path().join("ontologies");
        let answer = Mif.ingest_mif_document(Parameters(IngestParams {
            file,
            db_path: Some(store.clone()),
            ontologies_dir: Some(ontologies.clone()),
            strict: None,
            dir: None,
            shape: None,
        }));
        assert!(answer.contains("ontology-check-failed"), "{answer}");
        let report = Mif.ingest_mif_corpus(Parameters(IngestCorpusParams {
            dir: folder.path().join("records"),
            db_path: Some(store.clone()),
            changed_only: false,
            ontologies_dir: Some(ontologies),
            strict: None,
            max_failures: None,
        }));
        let report: Value = serde_json::from_str(&report).unwrap();
        assert_eq!(
            (&report["total"], &report["failed"]),
            (&json!(1), &json!(1))
        );
        assert!(!store.exists());
    }

    #[test]
    fn nothing_outside_the_project_folder_is_read_for_the_check() {
        let folder = harbor();
        write(folder.path(), ".mif/config.yaml", "relationship_types: 5");
        let file = quay(&folder, "a.md", 1, "depth: 9");
        let ontologies = folder.path().join("ontologies");
        let project = std::fs::canonicalize(file.parent().unwrap()).unwrap();
        let files = std::slice::from_ref(&file);
        let record = crate::validate_mif_document_inner(
            &file,
            None,
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap();
        let mut limited =
            Fit::within(Some(&ontologies), None, files, None, Some(&project)).unwrap();
        assert!(limited.check(&file, &record).unwrap().is_empty());
        assert_eq!(limited.notes().len(), 1);
        let mut open = Fit::within(Some(&ontologies), None, files, None, None).unwrap();
        assert!(open.check(&file, &record).is_err());
    }
}
