//! `resolve`, and the link report of `validate --resolve`.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use mif_core::BundlePlace;
use mif_resolve::{
    BundleRecords, Finding, Identifier, Located, OWN_BUNDLE, Ontologies, Outcome, Reason,
    Resolution, Vocabulary, folder_of, is_path, named_ontology, ontology_of, stated_entity_type,
};
use serde_json::Value;

use crate::CliError;

/// Where records and ontology definitions are looked for.
#[derive(Debug, Clone, Copy)]
pub struct Places<'a> {
    /// The root of the bundle, if it was given.
    pub bundle: Option<&'a Path>,
    /// The folder of ontology definitions, if it was given.
    pub ontologies: Option<&'a Path>,
}

impl<'a> Places<'a> {
    /// The places that were given.
    pub const fn new(bundle: Option<&'a Path>, ontologies: Option<&'a Path>) -> Self {
        Self { bundle, ontologies }
    }

    /// The definitions of the folder that was given, or else of the bundle at
    /// `root`, and why those of the bundle cannot be used. Those that were
    /// asked for must be usable, and so must all when one is `needed`.
    fn definitions(
        &self,
        root: &Path,
        needed: bool,
    ) -> Result<(Option<Ontologies>, Option<String>), CliError> {
        if let Some(folder) = self.ontologies {
            return Ok((Some(Ontologies::read(folder)?), None));
        }
        Ok(match Ontologies::of_bundle(root) {
            Ok(found) => (found, None),
            Err(error) if needed => return Err(error.into()),
            Err(error) => (
                None,
                Some(format!("the bundle's ontologies are not used: {error}")),
            ),
        })
    }
}

/// `root`, if it is a folder that can be read.
fn readable(root: &Path) -> Result<PathBuf, CliError> {
    let read = std::fs::read_dir(root).map(|_| root.to_path_buf());
    read.map_err(|source| CliError::Io {
        path: root.display().to_string(),
        source,
    })
}

/// Resolves the relationship targets of the document at `file`, whose JSON-LD is
/// `jsonld`: identifiers, and paths to files. Returns the lines of the report: each
/// linked bundle that was not read, each target that names no record, each fault that
/// the ontology shows, and a summary.
///
/// # Errors
///
/// Returns [`CliError`] if the bundle or the ontologies that were asked for
/// cannot be used.
pub fn report(file: &Path, jsonld: &Value, places: Places<'_>) -> Result<Vec<String>, CliError> {
    let name = file.display();
    // A document in no bundle has nothing to resolve against. Reading the
    // folder it happens to be in could read a whole home folder.
    let place = places.bundle.map(readable).transpose()?;
    let place = place.map_or_else(
        || mif_core::bundle_of_folder(&folder_of(file)),
        BundlePlace::Root,
    );
    let root = match place {
        BundlePlace::Root(root) => root,
        BundlePlace::InLinkedBundle {
            declared_by,
            name: linked,
        } => {
            return Ok(vec![format!(
                "{name}: warning: the document is in '{linked}', a linked bundle of the bundle \
                 at {}, and that folder has no .mif/config.yaml of its own, so its links are \
                 not resolved",
                declared_by.display()
            )]);
        },
        _ => {
            return Ok(vec![format!(
                "{name}: warning: the document is in no bundle (no folder above it has a \
                 .mif/config.yaml), so its links are not resolved; give the root of the bundle \
                 with --bundle"
            )]);
        },
    };
    let records = BundleRecords::read(&root)?;
    let (definitions, unusable) = places.definitions(&root, false)?;
    let (ontology, unknown) = ontology_of(definitions.as_ref(), named_ontology(jsonld));
    let all = definitions.map(|definitions| definitions.all());
    let all = all.unwrap_or_default();
    let mut vocabulary = Vocabulary::new(ontology.as_ref())
        .with_bundle_types(&root)
        .with_ontologies(&all);
    let undeclared = match mif_core::declared_relationship_types(&root) {
        Ok(declared) => {
            vocabulary = vocabulary.with_relationship_types(declared);
            None
        },
        Err(error) => Some(format!(
            "whether the type of a relationship is declared is not checked: {error}"
        )),
    };

    let mut warnings = records.warnings();
    warnings.extend(unusable.into_iter().chain(unknown).chain(undeclared));
    let mut links = Links::new(&records, folder_of(file));
    let entries = jsonld.get("relationships").and_then(Value::as_array);
    for entry in entries.into_iter().flatten() {
        let text = |key: &str| entry.get(key).and_then(Value::as_str);
        let Some(target) = text("target") else {
            continue;
        };
        let answer = links.follow(target);
        let relationship = text("type").unwrap_or_default();
        let from = stated_entity_type(jsonld);
        let findings = vocabulary.check_link(relationship, from, &answer);
        let findings = findings.iter();
        let findings = findings.map(|finding| format!("{relationship} -> {target}: {finding}"));
        links.warnings.extend(findings);
    }
    warnings.append(&mut links.warnings);
    // One that a link leads to is told there.
    let repeated = records.own().repeated_entities();
    let repeated = repeated.filter(|(id, _)| !links.named.contains(*id));
    warnings.extend(repeated.map(|(_, sentence)| sentence));
    let warnings = warnings.into_iter();
    let mut report: Vec<String> = warnings
        .map(|warning| format!("{name}: warning: {warning}"))
        .collect();
    let summary = links.summary(&root);
    report.extend(summary.into_iter().map(|line| format!("{name}: {line}")));
    Ok(report)
}

/// The links of one document, as they are followed.
#[derive(Debug)]
struct Links<'a> {
    records: &'a BundleRecords,
    /// The folder of the document.
    folder: PathBuf,
    warnings: Vec<String>,
    /// Links to concepts: in the bundle, in linked bundles, and unresolved.
    concepts: [usize; 3],
    /// Links to entities: resolved, and unresolved.
    entities: [usize; 2],
    /// Links by path: to a document, and to nothing that is there.
    paths: [usize; 2],
    /// The identifiers that links lead to.
    named: BTreeSet<Identifier>,
}

impl<'a> Links<'a> {
    const fn new(records: &'a BundleRecords, folder: PathBuf) -> Self {
        Self {
            records,
            folder,
            warnings: Vec::new(),
            concepts: [0; 3],
            entities: [0; 2],
            paths: [0; 2],
            named: BTreeSet::new(),
        }
    }

    /// Resolves `target`, counts it, and notes what is wrong with it.
    fn follow(&mut self, target: &str) -> Resolution {
        // Whoever runs the command may read what they can name.
        let answer = self.records.resolve_link(target, &self.folder, &|_| true);
        self.named.extend(answer.identifier.clone());
        if is_path(target) {
            match answer.outcome {
                Outcome::Found(_) => self.paths[0] += 1,
                Outcome::Unresolved => {
                    self.paths[1] += 1;
                    self.warnings.push(format!(
                        "unresolved link -> {target} leads to no file in this bundle or its \
                         linked bundles"
                    ));
                },
                _ => {},
            }
            return answer;
        }
        let malformed = Outcome::Malformed(Reason::IncompleteEntity);
        let to_entity = matches!(answer.identifier, Some(Identifier::Entity { .. }))
            || answer.outcome == malformed;
        let place = match &answer.outcome {
            // A path, another URN, or a reserved `urn:mif:` sub-namespace:
            // the specification gives no rule to look it up by identifier.
            Outcome::NotDereferenceable(_) => return answer,
            Outcome::Found(found) => usize::from(found.source != OWN_BUNDLE),
            Outcome::Ambiguous(_) => 0,
            Outcome::Unresolved | Outcome::Malformed(_) => 2,
        };
        if to_entity {
            self.entities[usize::from(place == 2)] += 1;
        } else {
            self.concepts[place] += 1;
        }
        self.warnings.extend(self.fault(target, &answer, to_entity));
        let notes = answer.notes.iter();
        self.warnings
            .extend(notes.map(|note| format!("{target}: {note}")));
        answer
    }

    /// What is wrong with the answer to `target`, if anything.
    fn fault(&self, target: &str, answer: &Resolution, to_entity: bool) -> Option<String> {
        let none = if self.records.declared() == 0 {
            "this bundle, which declares no linked bundles"
        } else {
            "this bundle or its linked bundles"
        };
        match &answer.outcome {
            Outcome::Found(found) => also_held(target, found, &answer.also_in),
            Outcome::Ambiguous(records) => Some(format!(
                "{target} names more than one record: {}",
                records.iter().map(place_of).collect::<Vec<_>>().join(", ")
            )),
            Outcome::Malformed(Reason::NeitherUuidNorReserved) => Some(format!(
                "unresolved link -> {target} is not a concept identifier (urn:mif:<uuid>) and \
                 names no concept"
            )),
            Outcome::Malformed(reason) => Some(format!("unresolved link -> {target}: {reason}")),
            Outcome::Unresolved if to_entity => Some(format!(
                "unresolved link -> {target} names no entity in this bundle"
            )),
            Outcome::Unresolved => Some(format!(
                "unresolved link -> {target} names no concept in {none}"
            )),
            Outcome::NotDereferenceable(_) => None,
        }
    }

    /// The counts, in words: a line for concepts, and one for entities if there
    /// is a link to one.
    fn summary(&self, root: &Path) -> Vec<String> {
        let [own, linked, unresolved] = self.concepts;
        let mut lines = vec![format!(
            "links to a concept by identifier: {own} in this bundle ({}), {linked} in linked \
             bundles, {unresolved} unresolved",
            root.display()
        )];
        let [found, missing] = self.entities;
        if found + missing > 0 {
            lines.push(format!(
                "links to an entity by identifier: {found} in this bundle, {missing} unresolved"
            ));
        }
        let [found, missing] = self.paths;
        if found + missing > 0 {
            lines.push(format!(
                "links to a document by path: {found} found, {missing} unresolved"
            ));
        }
        lines
    }
}

/// Who else has the identifier `target`, which leads to `found`. A record of the
/// bundle itself comes before one of a linked bundle, and that needs no word.
fn also_held(target: &str, found: &Located, also_in: &[Located]) -> Option<String> {
    let (same, others): (Vec<&Located>, Vec<&Located>) = also_in
        .iter()
        .partition(|other| other.source == found.source);
    let twice = (!same.is_empty()).then(|| {
        let files = same.into_iter().map(place_of).collect::<Vec<_>>();
        format!(
            "{target} is the id of more than one file: {} is taken, and not {}",
            place_of(found),
            files.join(", ")
        )
    });
    let linked = (!others.is_empty() && found.source != OWN_BUNDLE).then(|| {
        let others = others.iter().map(|other| other.source.as_str());
        let others = others.collect::<Vec<_>>().join("', '");
        let bundle = &found.source;
        format!("{target} resolves to linked bundle '{bundle}', and is also held by '{others}'")
    });
    let told: Vec<String> = twice.into_iter().chain(linked).collect();
    (!told.is_empty()).then(|| told.join("; "))
}

fn place_of(record: &Located) -> String {
    let place = record.place.as_ref();
    place.map_or_else(
        || record.source.clone(),
        |place| place.display().to_string(),
    )
}

/// What `resolve` is asked.
#[derive(Debug, clap::Args)]
pub struct ResolveArguments {
    /// The identifier: `urn:mif:<uuid>` for a concept, or
    /// `urn:mif:entity:<type>:<name>` for an entity.
    pub id: String,
    /// The root of the bundle to look in, and in the bundles that it links
    /// to. It needs no `.mif/config.yaml`. Defaults to the current folder
    /// or the nearest one above it that has one.
    #[arg(long, value_name = "DIR")]
    pub bundle: Option<PathBuf>,
    /// The ontology to check the entity type against. Defaults to the one
    /// that the record names.
    #[arg(long, value_name = "ID")]
    pub ontology: Option<String>,
    /// The folder of ontology definition YAML files. Defaults to
    /// `.mif/ontologies` in the bundle, if it is there.
    #[arg(long, value_name = "DIR")]
    pub ontologies_dir: Option<PathBuf>,
}

/// The answer of `resolve`: its text, and whether one record was found.
#[derive(Debug)]
pub struct Answer {
    /// What to print.
    pub text: String,
    /// Whether the identifier leads to one record.
    pub found: bool,
}

/// Resolves an identifier in the bundle that was given, or else in the one that
/// the current folder is in.
///
/// # Errors
///
/// Returns [`CliError`] if there is no bundle, or if the bundle or the
/// ontologies that were asked for cannot be used.
pub fn resolve(asked: &ResolveArguments, json: bool) -> Result<Answer, CliError> {
    let places = Places {
        bundle: asked.bundle.as_deref(),
        ontologies: asked.ontologies_dir.as_deref(),
    };
    let root = match places.bundle {
        Some(root) => readable(root)?,
        None => std::env::current_dir()
            .ok()
            .and_then(|folder| mif_core::config_root_of_folder(&folder))
            .ok_or(CliError::NoBundle)?,
    };
    let records = BundleRecords::read(&root)?;
    let answer = records.resolve(&asked.id);
    let (definitions, unusable) = places.definitions(&root, asked.ontology.is_some())?;
    let named = answer.found().and_then(|record| record.ontology.as_deref());
    let (resolved, unknown) = match (&definitions, asked.ontology.as_deref()) {
        // An ontology that was asked for has to be there.
        (Some(definitions), Some(id)) => (Some(definitions.resolve(id)?), None),
        (None, Some(id)) => (Some(Ontologies::default().resolve(id)?), None),
        (definitions, None) => ontology_of(definitions.as_ref(), named),
    };
    let vocabulary = Vocabulary::new(resolved.as_ref()).with_bundle_types(&root);
    let findings = vocabulary.check_identifier(&answer);
    let warnings = records.warnings().into_iter();
    let warnings: Vec<String> = warnings.chain(unusable).chain(unknown).collect();
    let text = if json {
        let mut value = answer.to_json(&findings);
        value["bundle"] = records.root().display().to_string().into();
        if !warnings.is_empty() {
            value["warnings"] = warnings.into();
        }
        crate::to_json_text(&value)?
    } else {
        pretty(&answer, &findings, &warnings)
    };
    Ok(Answer {
        text,
        found: answer.found().is_some(),
    })
}

fn pretty(answer: &Resolution, findings: &[Finding], warnings: &[String]) -> String {
    let mut text = format!("{}: {}", answer.asked, answer.outcome.as_str());
    let mut line = |label: &str, value: &str| {
        // Writing to a `String` cannot fail.
        let _ = write!(text, "\n{label}: {value}");
    };
    if let Some(reason) = answer.outcome.reason() {
        line("reason", &reason);
    }
    let found = match &answer.outcome {
        Outcome::Found(record) => std::slice::from_ref(record),
        Outcome::Ambiguous(records) => records.as_slice(),
        Outcome::Unresolved | Outcome::NotDereferenceable(_) | Outcome::Malformed(_) => &[],
    };
    for record in found {
        line(record.record.as_str(), &place_of(record));
        let stated = [
            ("id", record.id.urn()),
            ("name", record.name.clone()),
            ("entity type", record.entity_type.clone()),
            ("ontology", record.ontology.clone()),
        ];
        for (label, value) in stated {
            if let Some(value) = value {
                line(&format!("  {label}"), &value);
            }
        }
    }
    for other in &answer.also_in {
        line(
            "also in",
            &format!("{} ({})", other.source, place_of(other)),
        );
    }
    for other in answer.replaced_by.iter().filter_map(Identifier::urn) {
        line("replaced by", &other);
    }
    for note in &answer.notes {
        line("note", &note.to_string());
    }
    for finding in findings {
        line("finding", &finding.to_string());
    }
    for warning in warnings {
        line("warning", warning);
    }
    for step in &answer.trail {
        line("looked in", &format!("{}: {}", step.source, step.told));
    }
    text
}
