//! `ontology check`: whether records fit the ontologies that they name.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use mif_ontology::{OntologyCheck, OntologyError};
use mif_resolve::{CheckReport, RecordSetCheck};
use serde_json::Value;

use crate::{CliError, Ignore, complain, is_markdown_document, jsonld_of, say, to_json_text, walk};

/// A document or folder that could not be read or is no valid MIF document.
#[derive(Debug)]
struct Unchecked {
    file: String,
    message: String,
}

/// What `ontology check` prints with `--format json`: the report, and what could
/// not be checked.
fn json_text(report: &CheckReport, unchecked: &[Unchecked]) -> Result<String, CliError> {
    let mut output =
        serde_json::to_value(report).map_err(|source| CliError::JsonSerialize { source })?;
    let unchecked = unchecked.iter();
    output["unchecked"] = unchecked
        .map(|Unchecked { file, message }| serde_json::json!({"file": file, "message": message}))
        .collect();
    to_json_text(&output)
}

/// The JSON-LD form of the document in `file`, for the target of a
/// relationship: `None` for a file that is no MIF document. A mistake in the
/// frontmatter is an error, so that the report can name it.
fn read_target(file: &Path) -> std::io::Result<Option<Value>> {
    match std::fs::read_to_string(file) {
        Ok(text) => match jsonld_of(file, &text) {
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

/// The check against the ontologies in `ontologies_dir`.
///
/// # Errors
///
/// Returns [`CliError::Ontology`] if an ontology cannot be used.
fn check_against(ontologies_dir: &Path, strict: bool) -> Result<RecordSetCheck<'static>, CliError> {
    let check = OntologyCheck::load(ontologies_dir)?;
    Ok(RecordSetCheck::new(check, strict, read_target))
}

/// The check for an `ingest`, if a folder is named for it. That folder has to
/// have an ontology to check against.
///
/// # Errors
///
/// Returns [`CliError::Ontology`] if an ontology cannot be used, or there is
/// none.
pub fn for_ingest(
    ontologies_dir: Option<&Path>,
    strict: bool,
) -> Result<Option<RecordSetCheck<'static>>, CliError> {
    let Some(folder) = ontologies_dir else {
        return Ok(None);
    };
    let set = check_against(folder, strict)?;
    if let Some(none) = set.without_ontologies() {
        mif_resolve::refuse_errors(&[none])?;
    }
    Ok(Some(set))
}

/// The document in `file`, if it is a valid one.
fn read_record(file: &Path) -> Result<Value, CliError> {
    let text = std::fs::read_to_string(file).map_err(|source| CliError::Io {
        path: file.display().to_string(),
        source,
    })?;
    let jsonld = jsonld_of(file, &text)?;
    mif_schema::validate_document(&jsonld)?;
    Ok(jsonld)
}

/// What is to be checked.
#[derive(Debug, Default)]
struct Found {
    files: Vec<PathBuf>,
    /// The arguments, and every path at which a document was found.
    given: Vec<PathBuf>,
    unchecked: Vec<Unchecked>,
    /// How many `.md` files have no frontmatter.
    passed_over: usize,
}

/// Finds the documents that `paths` name. The order of `paths` changes
/// nothing: folders come first, by name.
fn find(paths: &[PathBuf]) -> Result<Found, CliError> {
    let ignore = Ignore::new(&[])?;
    let (mut folders, mut named): (Vec<_>, Vec<_>) =
        paths.iter().cloned().partition(|path| path.is_dir());
    folders.sort();
    named.sort();
    let mut found = Found::default();
    let mut unread = Vec::new();
    let mut others = Vec::new();
    for folder in &folders {
        let mut files = Vec::new();
        if let Err(error) = walk(folder, folder, &ignore, &mut files, &mut unread) {
            unread.push((folder.clone(), error));
        }
        files.retain(|file| {
            file.extension().is_some_and(|ext| ext == "md") && !mif_core::is_reserved_file(file)
        });
        let (documents, rest): (Vec<_>, Vec<_>) = files
            .into_iter()
            .partition(|file| is_markdown_document(file));
        others.extend(rest);
        found.files.extend(documents);
    }
    found.files.extend(named);
    // One file named twice, or reached by a link too, is one record.
    found.given = [folders, found.files.clone()].concat();
    found.files = mif_core::distinct_files(found.files);
    found.passed_over = mif_core::distinct_files(others).len();
    // A folder with two spellings is one folder.
    let mut seen = BTreeSet::new();
    unread.retain(|(folder, _)| {
        seen.insert(std::fs::canonicalize(folder).unwrap_or_else(|_| folder.clone()))
    });
    let unread = unread.into_iter().map(|(folder, error)| Unchecked {
        file: folder.display().to_string(),
        message: error.to_string(),
    });
    found.unchecked.extend(unread);
    Ok(found)
}

/// Checks the records that `paths` name against the ontologies in
/// `ontologies_dir`, prints what it found, and returns the last line.
///
/// # Errors
///
/// Returns [`CliError::Ontology`] if an ontology cannot be used or if the check
/// found an error, and [`CliError::NotChecked`] if a document or folder could
/// not be checked, also because of the configuration of its bundle.
pub fn check(
    paths: &[PathBuf],
    ontologies_dir: &Path,
    strict: bool,
    json: bool,
) -> Result<String, CliError> {
    let mut set = check_against(ontologies_dir, strict)?;
    let Found {
        files,
        given,
        mut unchecked,
        passed_over,
    } = find(paths)?;
    set.give(&given);
    let total = files.len();
    for file in &files {
        let checked =
            read_record(file).and_then(|record| Ok(set.record(file, &record).map(drop)?));
        if let Err(error) = checked {
            unchecked.push(Unchecked {
                file: file.display().to_string(),
                message: error.to_string(),
            });
        }
    }
    unchecked.sort_by(|one, other| one.file.cmp(&other.file));
    unchecked.dedup_by(|one, other| one.file == other.file);

    let mut report = set.finish();
    if passed_over > 0 {
        let note = format!("{passed_over} `.md` without frontmatter passed over");
        report.notes.push(note);
    }
    // A set in which no document can be read is not one without records.
    if !unchecked.is_empty() && report.records == 0 {
        let empty = mif_ontology::ProblemCode::NoRecords;
        report.problems.retain(|problem| problem.code != empty);
        report.errors = report.problems.len();
    }
    let last = if json {
        json_text(&report, &unchecked)?
    } else {
        print_text(&report, &unchecked)?;
        summary(&report)
    };
    if unchecked.is_empty() && report.errors == 0 {
        return Ok(last);
    }
    say(&last)?;
    if !unchecked.is_empty() {
        return Err(CliError::NotChecked {
            failed: unchecked.len(),
            total,
            errors: report.errors,
        });
    }
    Err(CliError::Ontology(OntologyError::CheckFailed {
        errors: report.errors,
        problems: Vec::new(),
    }))
}

/// Prints each problem as a line on stdout, and each note on stderr.
fn print_text(report: &CheckReport, unchecked: &[Unchecked]) -> Result<(), CliError> {
    for note in &report.notes {
        complain(format_args!("note: {note}"));
    }
    for Unchecked { file, message } in unchecked {
        say(&format!("{file}: error: {message}"))?;
    }
    for problem in &report.problems {
        say(&problem.to_string())?;
    }
    Ok(())
}

/// The last line of the text output.
fn summary(report: &CheckReport) -> String {
    let count = |count: usize, one: &str| match count {
        1 => format!("1 {one}"),
        _ => format!("{count} {one}s"),
    };
    let without = match report.without_ontology {
        0 => String::new(),
        count => format!(" ({count} without an ontology)"),
    };
    format!(
        "checked {}{without}: {}, {}",
        count(report.records, "record"),
        count(report.errors, "error"),
        count(report.warnings, "warning")
    )
}
