//! The link-completeness check of a document set: every `relationships[]`
//! target of a member resolves to another member. When asked, a `urn:mif:`
//! target that is no member is also looked for with [`mif_resolve`]: a concept
//! in the bundles that the member's bundle declares in `linked_bundles` (MIF
//! 1.6.0, section 5.3.1), and an entity in the member's own bundle.
//!
//! This is the deterministic half of the `doc-set-planner` skill's
//! validate step. It reads documents and writes nothing.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use mif_ontology::{End, ResolvedOntology};
use mif_problem::ToProblem;
use mif_resolve::{
    Allowed, BundleRecords, Finding, Identifier, OWN_BUNDLE, Ontologies, Outcome, PathTarget,
    Resolution, Vocabulary, follow_path, is_path, named_ontology, stated_entity_type,
};
use rmcp::schemars;

/// The most unresolved targets, unreadable files or duplicated ids a report
/// lists.
const LIST_LIMIT: usize = 50;

/// The most files a report lists for one duplicated id.
const DUPLICATE_FILES_LIMIT: usize = 10;

/// The most members or links a report lists when asked for them.
const GRAPH_LIMIT: usize = 400;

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
    /// Also list the `members` and the `links` between them, for drawing
    /// the set as a graph. Off by default: the check itself does not need
    /// them, and they make the answer long.
    #[serde(default)]
    pub(crate) links: bool,
    /// Also look for a `urn:mif:<uuid>` target or a path that is no member in
    /// the bundles that the member's bundle declares under `linked_bundles` in
    /// its `.mif/config.yaml` (MIF 1.6.0, section 5.3.1), and for a
    /// `urn:mif:entity:` target among the entities of the member's own bundle.
    /// A concept found there is listed in `resolved_elsewhere`, an entity is
    /// counted in `entity_links`, and neither makes the set incomplete. The
    /// type of each relationship and those at its ends are held to the ontology
    /// that the member names, if it is in the bundle's `.mif/ontologies`. The
    /// bundle of a member is the nearest folder above it with a
    /// `.mif/config.yaml`. A linked bundle outside the project folder
    /// is not read, and is named in `linked_bundle_notes`. Off by default:
    /// it reads folders outside the set.
    #[serde(default)]
    pub(crate) resolve_links: bool,
    /// The shape a JSON-LD document is read in. Ignored for markdown, whose
    /// shape is auto-detected. `"v1-canonical"` (default, the MIF v1.0
    /// authoring convention) or `"pre-projected"`.
    #[serde(default)]
    pub(crate) shape: Option<String>,
}

/// A relationship whose target is no member and is a concept of a linked
/// bundle.
#[derive(Debug, serde::Serialize)]
struct Elsewhere {
    /// The document that declares the relationship.
    file: String,
    /// The relationship type.
    #[serde(rename = "type")]
    relationship: String,
    /// The target as written.
    target: String,
    /// The name of the linked bundle that holds the concept.
    bundle: String,
    /// The concept's file.
    to: String,
}

/// A member of the set, listed when `links` is asked for.
#[derive(Debug, serde::Serialize)]
struct MemberEntry {
    /// The path as it was given.
    file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
}

/// A relationship whose target is a member, listed when `links` is asked
/// for.
#[derive(Debug, serde::Serialize)]
struct Link {
    /// The member that declares the relationship.
    from: String,
    /// The relationship type.
    #[serde(rename = "type")]
    relationship: String,
    /// The member the target resolves to.
    to: String,
}

/// A relationship whose target is no member of the set.
#[derive(Debug, serde::Serialize)]
struct Unresolved {
    /// The document that declares the relationship.
    file: String,
    /// The relationship type; empty when the entry has none.
    #[serde(rename = "type")]
    relationship: String,
    /// The target as written; empty when the entry has none.
    target: String,
}

/// A relationship that the ontology of the declaring document does not admit.
#[derive(Debug, serde::Serialize)]
struct Fault {
    /// The document that declares the relationship.
    file: String,
    /// The relationship type.
    #[serde(rename = "type")]
    relationship: String,
    /// The target as written.
    target: String,
    /// What is wrong.
    finding: String,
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
    /// Whether there are members, all were read, and every target resolves.
    complete: bool,
    /// Members read.
    documents: usize,
    /// The `.md` files in `dir` that are no members, because they do not
    /// open with frontmatter.
    #[serde(skip_serializing_if = "crate::batch::is_zero")]
    skipped: usize,
    /// Relationships declared across the members.
    relationships: usize,
    /// Targets that are no member, as many as fit in a bounded answer.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    unresolved: Vec<Unresolved>,
    /// Targets that are no member and name a concept of a linked bundle,
    /// when `resolve_links` was asked for, as many as fit in a bounded
    /// answer. They do not make the set incomplete.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    resolved_elsewhere: Vec<Elsewhere>,
    /// How many targets are no member and name an entity of the member's own
    /// bundle, when `resolve_links` was asked for.
    #[serde(skip_serializing_if = "crate::batch::is_zero")]
    entity_links: usize,
    /// How many targets have a form that MIF gives no rule to look up: a URN of
    /// another namespace, or a reserved one such as `urn:mif:agent:`. They are
    /// neither resolved nor missing.
    #[serde(skip_serializing_if = "crate::batch::is_zero")]
    not_looked_up: usize,
    /// Relationships that the ontology does not admit, when `resolve_links`
    /// was asked for, as many as fit in a bounded answer. They do not make the
    /// set incomplete.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    ontology_findings: Vec<Fault>,
    /// Linked bundles that were not read, or not read in full, and ontologies
    /// that were not used, when `resolve_links` was asked for; and that a
    /// configuration was not read which an unresolved path may depend on.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    linked_bundle_notes: Vec<String>,
    /// Ids more than one member has, each with the files that have it, as
    /// many of both as fit in a bounded answer.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    duplicate_ids: BTreeMap<String, Vec<String>>,
    /// Files that are not readable MIF documents, as many as fit in a
    /// bounded answer.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    unreadable: Vec<Unreadable>,
    /// Unresolved targets and unreadable files left out of their lists.
    #[serde(skip_serializing_if = "Option::is_none")]
    omitted: Option<usize>,
    /// Targets resolved elsewhere, ontology findings and notes left out of
    /// their lists.
    #[serde(skip_serializing_if = "Option::is_none")]
    elsewhere_omitted: Option<usize>,
    /// Duplicated ids left out of `duplicate_ids`, and files left out of
    /// the list of an id that is there.
    #[serde(skip_serializing_if = "Option::is_none")]
    duplicates_omitted: Option<usize>,
    /// How many files were left out of the list of each id that is there.
    #[serde(skip)]
    files_left_out: BTreeMap<String, usize>,
    /// Every member, up to a bounded number, when `links` was asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    members: Option<Vec<MemberEntry>>,
    /// Every relationship whose target is a member, up to a bounded
    /// number, when `links` was asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    links: Option<Vec<Link>>,
    /// Members and links left out of those two lists.
    #[serde(skip_serializing_if = "Option::is_none")]
    graph_omitted: Option<usize>,
}

#[derive(Debug)]
struct Member {
    /// The path as it was given, for the report.
    file: PathBuf,
    /// The other paths it was given by, for comparing: a file may be reached
    /// by a link as well as by its own name.
    others: Vec<PathBuf>,
    /// The path with links and `.` and `..` resolved, for comparing.
    resolved: PathBuf,
    id: Option<String>,
    title: Option<String>,
    /// The entity that it defines, by `entity.entity_id` (section 7.6).
    defines: Option<String>,
    entity_type: Option<String>,
    /// The ontology that it names.
    ontology: Option<String>,
    relationships: Vec<(String, String)>,
}

impl Member {
    /// The absolute paths it was given by, with links as they were written.
    fn names(&self) -> impl Iterator<Item = PathBuf> {
        std::iter::once(&self.file)
            .chain(&self.others)
            .filter_map(|name| Some(normalize(&std::path::absolute(name).ok()?)))
    }

    /// The folder of each of its names, with links to folders resolved.
    #[must_use]
    fn given_folders(&self) -> Vec<PathBuf> {
        let mut folders = Vec::new();
        for name in self.names() {
            let folder = name.parent().and_then(|folder| folder.canonicalize().ok());
            if let Some(folder) = folder.filter(|folder| !folders.contains(folder)) {
                folders.push(folder);
            }
        }
        folders
    }

    /// [`Self::given_folders`], and the one it is in.
    #[must_use]
    fn folders(&self) -> Vec<PathBuf> {
        let mut folders = self.given_folders();
        if let Some(folder) = self.resolved.parent().map(Path::to_path_buf)
            && !folders.contains(&folder)
        {
            folders.push(folder);
        }
        folders
    }

    #[must_use]
    fn has_path_target(&self) -> bool {
        let mut targets = self.relationships.iter();
        targets.any(|(_, target)| is_path(target))
    }
}

/// Checks that the set `params` names is link-complete. `None` when `stop`
/// ended the check, which is asked before each folder entry and document.
///
/// # Errors
///
/// Returns [`crate::McpError`] if `dir` cannot be walked. A member that
/// cannot be read is listed in the report instead.
pub(crate) fn check(
    params: &CheckDocumentSetParams,
    stop: &dyn Fn() -> bool,
) -> Result<Option<DocumentSetReport>, crate::McpError> {
    let project = crate::project::current().map(|project| project.folder.as_path());
    check_within(params, project, stop)
}

/// `id` in the one spelling to compare identifiers in. A text that is no
/// identifier of a concept or an entity is returned as it is.
#[must_use]
fn comparable(id: &str) -> String {
    let identifier = Identifier::parse(id).identifier.ok();
    let urn = identifier.and_then(|identifier| identifier.urn());
    urn.unwrap_or_else(|| id.to_owned())
}

/// The ids that more than one of `members` has, with the files.
#[must_use]
fn duplicates(members: &[Member]) -> BTreeMap<String, Vec<String>> {
    let mut ids: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for member in members {
        if let Some(id) = &member.id {
            ids.entry(comparable(id))
                .or_default()
                .push(member.file.display().to_string());
        }
    }
    ids.retain(|_, files| files.len() > 1);
    ids
}

/// The names each file was given by, by where the file is.
#[must_use]
fn distinct(files: impl Iterator<Item = PathBuf>) -> BTreeMap<PathBuf, Vec<PathBuf>> {
    // One file can be named twice under different spellings (`docs/a.md`,
    // `./docs/a.md`, an absolute path): it is one member.
    let mut by_resolved: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
    for file in files {
        let resolved = std::fs::canonicalize(&file).unwrap_or_else(|_| file.clone());
        let names = by_resolved.entry(resolved).or_default();
        if !names.contains(&file) {
            names.push(file);
        }
    }
    by_resolved
}

impl Unreadable {
    fn of(file: &Path, error: &crate::McpError) -> Self {
        let problem = error.to_problem();
        Self {
            file: file.display().to_string(),
            problem: problem.problem_type,
            detail: problem.detail.chars().take(300).collect(),
        }
    }
}

impl MemberEntry {
    fn of(member: &Member) -> Self {
        Self {
            file: member.file.display().to_string(),
            id: member.id.clone(),
            title: member.title.clone(),
        }
    }
}

/// [`check`], with the folder that `resolve_links` may read bundles in:
/// the project folder, or no limit when there is none.
fn check_within(
    params: &CheckDocumentSetParams,
    limit: Option<&Path>,
    stop: &dyn Fn() -> bool,
) -> Result<Option<DocumentSetReport>, crate::McpError> {
    let shape = crate::parse_shape(params.shape.as_deref())?;
    let mut found = crate::batch::Found::default();
    if let Some(dir) = &params.dir {
        crate::batch::walk_documents(dir, &mut found, stop)?;
    }
    let files = params.files.iter().cloned().chain(found.documents);
    let by_resolved = distinct(files);

    let mut members = Vec::new();
    let mut unreadable = Vec::new();
    for (resolved, mut names) in by_resolved {
        if stop() {
            return Ok(None);
        }
        let file = names.remove(0);
        let unread = found.unread.remove(&file);
        let member = unread.map_or_else(|| read(&file, resolved, shape), Err);
        match member {
            Ok(member) => members.push(Member {
                others: names,
                ..member
            }),
            Err(error) => unreadable.push(Unreadable::of(&file, &error)),
        }
    }

    let mut ids = duplicates(&members);

    let Followed {
        relationships,
        mut unresolved,
        mut links,
        mut resolved_elsewhere,
        entity_links,
        not_looked_up,
        mut ontology_findings,
        bundles,
        mut unusable,
        note,
    } = follow(&members, params, limit, stop);
    // Whatever was cut short, in the walk or since, is no report.
    if stop() {
        return Ok(None);
    }
    // A configuration may be why much else is wrong, so it comes first: the
    // end of a long list is left out.
    unusable.append(&mut unreadable);
    let mut unreadable = unusable;
    let mut linked_bundle_notes: Vec<_> = note.into_iter().chain(bundles.notes()).collect();

    // A set with nothing in it was not checked, whatever the reason.
    let complete =
        !members.is_empty() && unresolved.is_empty() && unreadable.is_empty() && ids.is_empty();
    let omitted =
        unresolved.len().saturating_sub(LIST_LIMIT) + unreadable.len().saturating_sub(LIST_LIMIT);
    let elsewhere_omitted = resolved_elsewhere.len().saturating_sub(LIST_LIMIT)
        + linked_bundle_notes.len().saturating_sub(LIST_LIMIT)
        + ontology_findings.len().saturating_sub(LIST_LIMIT);
    unresolved.truncate(LIST_LIMIT);
    unreadable.truncate(LIST_LIMIT);
    resolved_elsewhere.truncate(LIST_LIMIT);
    linked_bundle_notes.truncate(LIST_LIMIT);
    ontology_findings.truncate(LIST_LIMIT);
    let (ids_left_out, files_left_out) = bound_duplicates(&mut ids);
    let duplicates_omitted = ids_left_out + files_left_out.values().sum::<usize>();
    let in_graph = members.len() + links.len();
    links.truncate(GRAPH_LIMIT);
    let listed: Vec<MemberEntry> = members
        .iter()
        .take(GRAPH_LIMIT)
        .map(MemberEntry::of)
        .collect();
    let mut report = DocumentSetReport {
        complete,
        documents: members.len(),
        skipped: mif_core::distinct_files(found.skipped).len(),
        relationships,
        unresolved,
        resolved_elsewhere,
        entity_links,
        not_looked_up,
        ontology_findings,
        linked_bundle_notes,
        duplicate_ids: ids,
        unreadable,
        omitted: (omitted > 0).then_some(omitted),
        elsewhere_omitted: (elsewhere_omitted > 0).then_some(elsewhere_omitted),
        duplicates_omitted: (duplicates_omitted > 0).then_some(duplicates_omitted),
        files_left_out,
        members: None,
        links: None,
        graph_omitted: None,
    };
    // The check's own lists come first: the members and links, which only
    // draw the picture, get what room is left.
    let room = if params.links { GRAPH_FIELDS } else { 0 };
    fit_lists(&mut report, crate::batch::REPORT_LIMIT - room);
    if params.links {
        report.members = Some(listed);
        report.links = Some(links);
        fit(&mut report, in_graph);
    }
    Ok(Some(report))
}

/// What following every relationship of every member found.
#[derive(Debug, Default)]
struct Followed {
    /// Relationships declared across the members.
    relationships: usize,
    unresolved: Vec<Unresolved>,
    /// Filled when `links` was asked for.
    links: Vec<Link>,
    /// Filled when `resolve_links` was asked for.
    resolved_elsewhere: Vec<Elsewhere>,
    entity_links: usize,
    not_looked_up: usize,
    ontology_findings: Vec<Fault>,
    bundles: Bundles,
    /// The bundle configurations that cannot be used.
    unusable: Vec<Unreadable>,
    /// Why a path may be unresolved although its document is there.
    note: Option<String>,
}

/// Follows each relationship of each member: to a member, to a record outside
/// the set when `resolve_links` was asked for, or nowhere.
#[must_use]
fn follow(
    members: &[Member],
    params: &CheckDocumentSetParams,
    limit: Option<&Path>,
    stop: &dyn Fn() -> bool,
) -> Followed {
    let mut found = Followed::default();
    found.bundles.limit = limit.map(Path::to_path_buf);
    let mut roots = Roots::new(members, params.dir.as_deref(), limit);
    let index = Index::new(members, &mut roots, params.resolve_links);
    found.unusable = std::mem::take(&mut roots.unusable);
    for member in members {
        if stop() {
            break;
        }
        // Without a relationship there is nothing to look for in its bundle.
        let resolving = params.resolve_links && !member.relationships.is_empty();
        let homes = if resolving {
            found.bundles.of(member, stop)
        } else {
            Vec::new()
        };
        let ontology = found.bundles.ontology(member, &homes);
        let all = found.bundles.all_ontologies(&homes);
        let mut vocabulary = Vocabulary::new(ontology.as_ref()).with_ontologies(&all);
        if let Some(home) = homes.first() {
            vocabulary = vocabulary.with_bundle_types(home);
            if let Some(declared) = found.bundles.relationship_types(home) {
                vocabulary = vocabulary.with_relationship_types(declared);
            }
        }
        let folders = member.folders();
        for (relationship, target) in &member.relationships {
            if stop() {
                break;
            }
            found.relationships += 1;
            let answer = found.bundles.answer(&homes, target, &folders);
            let to = index.resolves(target, member);
            let to = if homes.is_empty() {
                to
            } else {
                index.in_bundle(&answer, to, member)
            };
            if params.resolve_links {
                let faults = faults(&vocabulary, relationship, member, to, &answer);
                found
                    .ontology_findings
                    .extend(faults.iter().map(|fault| Fault {
                        file: member.file.display().to_string(),
                        relationship: relationship.clone(),
                        target: target.clone(),
                        finding: fault.to_string(),
                    }));
            }
            match to {
                Some(to) if params.links => found.links.push(Link {
                    from: member.file.display().to_string(),
                    relationship: relationship.clone(),
                    to: to.file.display().to_string(),
                }),
                Some(_) => {},
                None => found.outside(member, relationship, answer),
            }
        }
    }
    let mut lost = found.unresolved.iter();
    if roots.unread && lost.any(|link| is_path(&link.target)) {
        found.note = Some(
            "a .mif/config.yaml outside the project folder was not read, so a path may start at \
             the wrong folder: name the folder that holds the bundle with `--project`"
                .to_owned(),
        );
    }
    found
}

/// What is wrong with a relationship by `vocabulary`: `to` is the member that
/// it leads to, and `answer` what its target is outside the set. An entity's
/// identifier has a type, which is checked wherever the entity is defined.
fn faults(
    vocabulary: &Vocabulary<'_>,
    relationship: &str,
    from: &Member,
    to: Option<&Member>,
    answer: &Resolution,
) -> Vec<Finding> {
    let from = from.entity_type.as_deref();
    let Some(to) = to else {
        return vocabulary.check_link(relationship, from, answer);
    };
    // An entity that is claimed more than once is not judged.
    let is_one = !matches!(answer.outcome, Outcome::Ambiguous(_));
    let stated = to.entity_type.as_deref().filter(|_| is_one);
    let id = answer.identifier.as_ref();
    let mut findings = id.map_or_else(Vec::new, |id| vocabulary.check_type(id, stated));
    let to = End::new(stated.map(str::to_owned), to.ontology.clone());
    findings.extend(vocabulary.check_relationship(relationship, from, Some(&to)));
    findings
}

impl Followed {
    /// Notes a relationship of `member` whose target is no member, and is what
    /// `answer` says.
    fn outside(&mut self, member: &Member, relationship: &str, answer: Resolution) {
        let file = member.file.display().to_string();
        let relationship = relationship.to_owned();
        let target = answer.asked;
        let to_entity = matches!(answer.identifier, Some(Identifier::Entity { .. }));
        match answer.outcome {
            Outcome::NotDereferenceable(kind) if kind != mif_resolve::Kind::NotAUrn => {
                self.not_looked_up += 1;
            },
            // More than one record of an entity is still an entity that is there.
            Outcome::Found(_) | Outcome::Ambiguous(_) if to_entity => self.entity_links += 1,
            Outcome::Found(record) if record.source != OWN_BUNDLE => {
                let to = record.place.map(|place| place.display().to_string());
                self.resolved_elsewhere.push(Elsewhere {
                    file,
                    relationship,
                    target,
                    bundle: record.source,
                    to: to.unwrap_or_default(),
                });
            },
            // A concept of the member's own bundle that is no member of the
            // set is missing from the set, and stays unresolved.
            _ => self.unresolved.push(Unresolved {
                file,
                relationship,
                target,
            }),
        }
    }
}

/// Keeps at most [`LIST_LIMIT`] of the duplicated `ids` and at most
/// [`DUPLICATE_FILES_LIMIT`] files of each, and returns how many ids were
/// left out, and how many files of each id that is still there.
#[must_use]
fn bound_duplicates(ids: &mut BTreeMap<String, Vec<String>>) -> (usize, BTreeMap<String, usize>) {
    let mut left_out = 0;
    while ids.len() > LIST_LIMIT && ids.pop_last().is_some() {
        left_out += 1;
    }
    let mut files_left_out = BTreeMap::new();
    for (id, files) in ids {
        let more = files.len().saturating_sub(DUPLICATE_FILES_LIMIT);
        if more > 0 {
            files.truncate(DUPLICATE_FILES_LIMIT);
            files_left_out.insert(id.clone(), more);
        }
    }
    (left_out, files_left_out)
}

/// The room the members and links take when both lists are empty: their
/// names, and that of `graph_omitted` with its count.
const GRAPH_FIELDS: usize = 80;

/// How long `report` is as the tool answers it.
#[must_use]
fn length(report: &DocumentSetReport) -> usize {
    serde_json::to_string(report).map_or(0, |text| text.len())
}

/// Shortens the check's own lists (`unresolved`, `unreadable` and
/// `duplicate_ids`, after the two lists of `resolve_links`, which give way
/// first) until `report` is no longer than `limit`, and counts each entry left out in `omitted` or,
/// for a
/// duplicated id, `duplicates_omitted`. The count of entries bounds them
/// already; this bounds their length, since a path, a target or an id may
/// be as long as its author made it.
fn fit_lists(report: &mut DocumentSetReport, limit: usize) {
    while length(report) > limit {
        // What was found elsewhere is not a fault of the set, so it gives
        // way before the lists that say what is wrong.
        if report.resolved_elsewhere.pop().is_some()
            || report.ontology_findings.pop().is_some()
            || report.linked_bundle_notes.pop().is_some()
        {
            report.elsewhere_omitted = Some(report.elsewhere_omitted.unwrap_or(0) + 1);
            continue;
        }
        // The longest list gives up an entry, so no list is emptied while
        // another is still full.
        let sizes = [
            report.unresolved.len(),
            report.unreadable.len(),
            report.duplicate_ids.len(),
        ];
        let (dropped, count) = if sizes[0] >= sizes[1] && sizes[0] >= sizes[2] {
            (report.unresolved.pop().is_some(), &mut report.omitted)
        } else if sizes[1] >= sizes[2] {
            (report.unreadable.pop().is_some(), &mut report.omitted)
        } else {
            let dropped = report.duplicate_ids.pop_last();
            // An id that is no longer there counts once, whatever was left
            // out of its files before.
            let files = dropped
                .as_ref()
                .and_then(|(id, _)| report.files_left_out.remove(id))
                .unwrap_or(0);
            if let Some(count) = &mut report.duplicates_omitted {
                *count = count.saturating_sub(files);
            }
            (dropped.is_some(), &mut report.duplicates_omitted)
        };
        if !dropped {
            return;
        }
        *count = Some(count.unwrap_or(0) + 1);
    }
}

/// Shortens the members and links of `report` until it is no longer than
/// the longest answer a tool gives, and records how many of the `in_graph`
/// members and links were left out. The check's own lists were shortened
/// by [`fit_lists`] before the members and links were added.
fn fit(report: &mut DocumentSetReport, in_graph: usize) {
    loop {
        let listed =
            report.members.as_ref().map_or(0, Vec::len) + report.links.as_ref().map_or(0, Vec::len);
        let left_out = in_graph.saturating_sub(listed);
        report.graph_omitted = (left_out > 0).then_some(left_out);
        if length(report) <= crate::batch::REPORT_LIMIT || listed == 0 {
            return;
        }
        if let Some(links) = report.links.as_mut() {
            links.truncate(links.len() * 3 / 4);
        }
        if let Some(members) = report.members.as_mut() {
            members.truncate(members.len() * 3 / 4);
        }
    }
}

/// The bundles of the members, each read once, for `resolve_links`.
#[derive(Debug, Default)]
struct Bundles {
    /// By bundle root. `None` for a bundle whose configuration cannot be
    /// used.
    read: BTreeMap<PathBuf, Option<BundleRecords>>,
    /// The ontology definitions that each of those bundles keeps.
    ontologies: BTreeMap<PathBuf, Option<Ontologies>>,
    /// The same, each with the chain that it extends.
    resolved: BTreeMap<PathBuf, Arc<BTreeMap<String, ResolvedOntology>>>,
    /// Why an ontology was not used.
    unused: BTreeSet<String>,
    /// The members whose bundle is not read because its folder is outside
    /// the project folder, for the note. The folder itself is not named:
    /// that would tell what lies outside the project folder.
    outside: std::collections::BTreeSet<PathBuf>,
    /// The notes about members that lie in a linked bundle inside another
    /// bundle.
    nested: Vec<String>,
    /// The folder bundles may be read in, when there is a limit.
    limit: Option<PathBuf>,
}

impl Bundles {
    /// The roots of the bundles that `member` is in, each of them read. A
    /// member reached by a link is in the bundle of the link as well.
    fn of(&mut self, member: &Member, stop: &dyn Fn() -> bool) -> Vec<PathBuf> {
        let mut roots = Vec::new();
        for folder in member.folders() {
            let root = self.bundle_root(member, &folder);
            if let Some(root) = root.filter(|root| !roots.contains(root)) {
                self.read(&root, stop);
                roots.push(root);
            }
        }
        roots
    }

    /// What `target`, in a document that is in `folders`, comes to in the bundles
    /// at `roots`: the first answer that has a record, or else that of the last.
    #[must_use]
    fn answer(&self, roots: &[PathBuf], target: &str, folders: &[PathBuf]) -> Resolution {
        let may_read = |place: &Path| may_read_in(self.limit.as_deref(), place);
        let read = roots
            .iter()
            .filter_map(|root| self.read.get(root)?.as_ref());
        let mut answers = read.flat_map(|records| {
            let folders = folders.iter();
            folders.map(|folder| records.resolve_link(target, folder, &may_read))
        });
        let mut last = None;
        let found = answers.find_map(|answer| {
            if answer.identifier.is_none() || answer.outcome != Outcome::Unresolved {
                return Some(answer);
            }
            last = Some(answer);
            None
        });
        if let Some(found) = found {
            return found;
        }
        last.unwrap_or_else(|| mif_resolve::Resolver::new().resolve(target))
    }

    /// The ontology that `member` names, from the first of its bundles at
    /// `roots`.
    fn ontology(&mut self, member: &Member, roots: &[PathBuf]) -> Option<ResolvedOntology> {
        let (id, root) = member.ontology.as_deref().zip(roots.first())?;
        if !self.ontologies.contains_key(root) {
            let read = Ontologies::of_bundle(root).unwrap_or_else(|error| {
                let note = format!("the bundle's ontologies are not used: {error}");
                self.unused.insert(format!("{}: {note}", root.display()));
                None
            });
            self.ontologies.insert(root.clone(), read);
        }
        let definitions = self.ontologies.get(root)?.as_ref()?;
        let (resolved, said) = definitions.resolve_or_say(id);
        let said = said.map(|why| format!("{}: {why}", root.display()));
        self.unused.extend(said);
        resolved
    }

    /// Every ontology of the first bundle at `roots`, once [`Self::ontology`] has
    /// read them: a target can name another one than the member does.
    fn all_ontologies(&mut self, roots: &[PathBuf]) -> Arc<BTreeMap<String, ResolvedOntology>> {
        let read = roots.first().and_then(|root| {
            let definitions = self.ontologies.get(root)?.as_ref()?;
            let all = self.resolved.entry(root.clone());
            Some(Arc::clone(
                all.or_insert_with(|| Arc::new(definitions.all())),
            ))
        });
        read.unwrap_or_default()
    }

    /// The relationship types that the bundle at `root` declares, or a note if
    /// they cannot be read.
    fn relationship_types(&mut self, root: &Path) -> Option<mif_core::DeclaredTypes> {
        match mif_core::declared_relationship_types(root) {
            Ok(declared) => Some(declared),
            // [`Roots`] lists a configuration that cannot be used at all.
            Err(_) if mif_core::linked_bundles(root).is_err() => None,
            Err(error) => {
                self.unused.insert(format!(
                    "{}: whether the type of a relationship is declared is not checked: {error}",
                    root.display()
                ));
                None
            },
        }
    }

    /// The root of the bundle that `folder`, one of those of `member`, is
    /// in, if its links can be read. What stands in the way is noted.
    fn bundle_root(&mut self, member: &Member, folder: &Path) -> Option<PathBuf> {
        // The limit comes first: the nearest configuration above a member
        // may be far above the project folder (a home folder), and nothing
        // of it is read, not even which bundles it declares.
        let nearest = mif_core::config_root_of_folder(folder)?;
        if !may_read_in(self.limit.as_deref(), &nearest) {
            self.outside.insert(member.resolved.clone());
            return None;
        }
        match mif_core::bundle_of_folder(folder) {
            mif_core::BundlePlace::Root(root) => Some(root),
            mif_core::BundlePlace::InLinkedBundle { declared_by, name } => {
                // The member's own bundle has no configuration to read. Say
                // so once, or the caller cannot tell why nothing was found.
                let note = format!(
                    "{}: the documents in its linked bundle '{name}' are in a folder with no \
                     .mif/config.yaml of its own; their links are not resolved",
                    declared_by.display()
                );
                if !self.nested.contains(&note) {
                    self.nested.push(note);
                }
                None
            },
            // A member in no bundle declares no linked bundle.
            _ => None,
        }
    }

    /// Reads the bundle at `root`, on first use.
    fn read(&mut self, root: &Path, stop: &dyn Fn() -> bool) {
        if self.read.contains_key(root) {
            return;
        }
        // [`Roots`] has read the configuration before, and lists it if it
        // cannot be used.
        let declared = mif_core::linked_bundles(root).ok();
        // A configuration is not written by whoever calls the tool, so a
        // linked bundle outside the project folder is not read. Once `stop`
        // says so, the rest of the reading is dropped with the report.
        let limit = self.limit.as_deref();
        let records =
            declared.map(|declared| BundleRecords::with_declared(root, declared, limit, stop));
        self.read.insert(root.to_path_buf(), records);
    }

    /// One line for each linked bundle that was not read, or not read in
    /// full, with the bundle that declares it, and one for a bundle whose
    /// own files could not all be read.
    #[must_use]
    fn notes(&self) -> Vec<String> {
        let mut notes = Vec::new();
        let no_project = self
            .limit
            .as_ref()
            .is_some_and(|limit| limit.parent().is_none());
        if !self.outside.is_empty() && no_project {
            notes.push(
                "no bundle is read while the project folder is the root of the file system: \
                 start the server with `--project <folder>`"
                    .to_owned(),
            );
        } else if !self.outside.is_empty() {
            notes.push(format!(
                "a bundle whose folder is outside the project folder is not read, nor are its \
                 linked bundles; documents of the set in such a bundle: {}",
                self.outside.len()
            ));
        }
        notes.extend(self.nested.iter().cloned());
        for (root, links) in &self.read {
            let Some(links) = links else { continue };
            let root = root.display();
            let repeated = links.own().repeated_entities();
            let repeated = repeated.map(|(_, sentence)| sentence);
            let warnings = links.warnings().into_iter().chain(repeated);
            notes.extend(warnings.map(|warning| format!("{root}: {warning}")));
        }
        notes.extend(self.unused.iter().cloned());
        notes
    }
}

fn read(
    file: &Path,
    resolved: PathBuf,
    shape: mif_frontmatter::FrontmatterShape,
) -> Result<Member, crate::McpError> {
    let contents = std::fs::read_to_string(file).map_err(|source| crate::McpError::Io {
        path: file.display().to_string(),
        source,
    })?;
    let jsonld = crate::project_to_jsonld(file, &contents, shape)?;
    let text = |value: &serde_json::Value, key: &str| {
        value
            .get(key)
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    };
    // An entry with no usable type or target is kept, with that part empty:
    // an empty target is no member, so the set is not called complete.
    let part = |entry: &serde_json::Value, key: &str| text(entry, key).unwrap_or_default();
    let relationships = match jsonld.get("relationships") {
        None | Some(serde_json::Value::Null) => Vec::new(),
        Some(serde_json::Value::Array(entries)) => entries
            .iter()
            .map(|entry| (part(entry, "type"), part(entry, "target")))
            .collect(),
        Some(other) => vec![(part(other, "type"), part(other, "target"))],
    };
    Ok(Member {
        file: file.to_path_buf(),
        others: Vec::new(),
        resolved,
        id: text(&jsonld, "@id"),
        title: text(&jsonld, "title"),
        defines: jsonld
            .pointer("/entity/entity_id")
            .and_then(serde_json::Value::as_str)
            .and_then(|id| Identifier::of_described(id, stated_entity_type(&jsonld))?.urn()),
        entity_type: stated_entity_type(&jsonld).map(str::to_owned),
        ontology: named_ontology(&jsonld).map(str::to_owned),
        relationships,
    })
}

/// What a path leads to.
#[derive(Debug, Clone, Copy)]
enum Place<'a> {
    Member(&'a Member),
    /// A file or folder that is there and is no member.
    Other,
    Nothing,
}

impl<'a> Place<'a> {
    const fn member(self) -> Option<&'a Member> {
        match self {
            Self::Member(member) => Some(member),
            Self::Other | Self::Nothing => None,
        }
    }
}

/// The members by the names a relationship can give them.
#[derive(Debug)]
struct Index<'a> {
    by_id: HashMap<String, Vec<&'a Member>>,
    /// By where each member is, with links resolved.
    by_path: HashMap<PathBuf, &'a Member>,
    /// The roots of each member's bundle-relative paths, by where it is.
    /// Folders in one list are equals; the lists are tried in order.
    roots: HashMap<PathBuf, Vec<Vec<PathBuf>>>,
    /// See [`Roots::reach`], by each folder that a path can start at.
    reach: HashMap<PathBuf, Vec<PathBuf>>,
}

impl<'a> Index<'a> {
    #[must_use]
    fn new(members: &'a [Member], roots: &mut Roots, resolve_links: bool) -> Self {
        let mut by_id = HashMap::new();
        let mut by_path = HashMap::new();
        // The first member of an id stands for it, as it is listed first.
        for member in members {
            if let Some(id) = &member.id {
                let holders: &mut Vec<_> = by_id.entry(comparable(id)).or_default();
                holders.push(member);
            }
            by_path.insert(member.resolved.clone(), member);
        }
        // A member that defines an entity is one of its records (section 7.6).
        for member in members {
            if let Some(urn) = &member.defines {
                by_id.entry(urn.clone()).or_default().push(member);
            }
        }
        let mut starts = HashMap::new();
        let mut reach = HashMap::new();
        let members = members.iter();
        // A configuration that nothing here depends on is not read.
        for member in members.filter(|member| resolve_links || member.has_path_target()) {
            let of_member = roots.of(member);
            let folders = of_member.iter().flatten().cloned();
            for folder in folders.chain(member.folders()) {
                let folders = roots.reach(&folder);
                reach.extend(folders.map(|folders| (folder, folders)));
            }
            starts.insert(member.resolved.clone(), of_member);
        }
        Self {
            by_id,
            by_path,
            roots: starts,
            reach,
        }
    }

    /// The member `target`, declared by `from`, names, if it names one.
    ///
    /// A `urn:` target is a member's id. A path follows the rule of
    /// [`mif_resolve::follow_path`]: with a `/` in front it starts at a root
    /// ([`Roots`]), and any other at the folder of the declaring document, which
    /// has one for each of its names if it was reached by a link. The first file
    /// met is the one that is named, member or not. The declaring document itself
    /// is never the answer: a relationship is to another.
    #[must_use]
    fn resolves(&self, target: &str, from: &Member) -> Option<&'a Member> {
        if Identifier::parse(target).identifier != Ok(Identifier::NotAUrn) {
            let holders = self.by_id.get(&comparable(target))?;
            let mut others = holders.iter().copied();
            return others.find(|member| member.resolved != from.resolved);
        }
        if !is_path(target) {
            return None;
        }
        if !target.starts_with('/') {
            let place = self.among(&from.folders(), target, from);
            return place.member();
        }
        for roots in self.roots.get(&from.resolved)? {
            let place = self.among(roots, target, from);
            if !matches!(place, Place::Nothing) {
                return place.member();
            }
        }
        None
    }

    /// The member that a link of `from` leads to when its bundle was read and says
    /// `answer`: a record that the bundle found, if one is a member. `first` is
    /// the first member with the identifier, and holds where the bundle knows none.
    /// An entity is looked for in the bundle itself alone, so one that it does not
    /// hold is no member (sections 5.3.1 and 7.4).
    #[must_use]
    fn in_bundle(
        &self,
        answer: &Resolution,
        first: Option<&'a Member>,
        from: &Member,
    ) -> Option<&'a Member> {
        let to_entity = matches!(answer.identifier, Some(Identifier::Entity { .. }));
        let record = match &answer.outcome {
            Outcome::Unresolved if to_entity => return None,
            Outcome::Found(record) if answer.identifier.is_some() => record,
            _ => return first,
        };
        // That bundle can hold the identifier more than once.
        let same = answer
            .also_in
            .iter()
            .filter(|one| one.source == record.source);
        let places = std::iter::once(record).chain(same);
        let places = places.filter_map(|one| one.place.as_deref()?.canonicalize().ok());
        let mut others = places.filter(|place| *place != from.resolved).peekable();
        if others.peek().is_none() {
            return first;
        }
        others.find_map(|place| self.by_path.get(&place).copied())
    }

    /// Whether the path `target`, followed from `start`, may lead to `place`. As in
    /// [`BundleRecords::follow_path`], it stays in the bundle and in those that this
    /// one links to. Without a configuration, only one with a `/` in front does.
    #[must_use]
    fn stays_in(&self, target: &str, start: &Path, place: &Path) -> Allowed {
        let stays = self.reach.get(start).map_or_else(
            || !target.starts_with('/') || place.starts_with(start),
            |folders| folders.iter().any(|folder| place.starts_with(folder)),
        );
        if stays {
            Allowed::Yes
        } else {
            Allowed::NotInBundle
        }
    }

    /// What the path `target` leads to from `starts`, which are equals: a member
    /// from any of them comes before a file that is no member. The declaring
    /// document does not count: a document is no target of its own.
    #[must_use]
    fn among(&self, starts: &[PathBuf], target: &str, from: &Member) -> Place<'a> {
        let mut found = Place::Nothing;
        for start in starts {
            // What is no member is not told apart from what is not there, so a
            // file outside the project folder needs no word.
            let allowed = |place: &Path| self.stays_in(target, start, place);
            let roots = std::slice::from_ref(start);
            let PathTarget::Found(file) = follow_path(target, start, roots, &allowed) else {
                continue;
            };
            match self.by_path.get(&file) {
                Some(member) if member.resolved == from.resolved => {},
                Some(member) => return Place::Member(member),
                None => found = Place::Other,
            }
        }
        found
    }
}

/// Finds the roots that the bundle-relative paths of a member may start at.
///
/// The root of a bundle is the folder with its configuration. A bundle may
/// have none; then the set is taken to lie in one bundle, whose root is the
/// folder that holds the whole set or one above it, the nearest first. It is
/// never one inside the set: `guide/index.md` is not `/index.md`.
#[derive(Debug)]
struct Roots {
    /// The folder that holds the whole set, and each one above it but the
    /// root of the file system: a path from there is one of this computer.
    around: Vec<PathBuf>,
    /// The folders the members are in.
    folders: BTreeSet<PathBuf>,
    /// See [`Self::linked`]. `None` until a member is asked about.
    linked: Option<Vec<PathBuf>>,
    /// The folder a configuration may be read in, when there is a limit.
    limit: Option<PathBuf>,
    /// The configurations that cannot be used, for the `unreadable` list.
    unusable: Vec<Unreadable>,
    /// Whether a configuration was not read because of the limit.
    unread: bool,
}

impl Roots {
    #[must_use]
    fn new(members: &[Member], dir: Option<&Path>, limit: Option<&Path>) -> Self {
        let mut folders = members
            .iter()
            .flat_map(Member::given_folders)
            .chain(dir.and_then(|dir| dir.canonicalize().ok()));
        let first = folders.next().unwrap_or_default();
        let holds_all = folders.fold(first, |common, folder| {
            let shared = common.components().zip(folder.components());
            shared
                .take_while(|(one, other)| one == other)
                .map(|(one, _)| one)
                .collect()
        });
        Self {
            around: holds_all
                .ancestors()
                .filter(|folder| folder.parent().is_some())
                .map(Path::to_path_buf)
                .collect(),
            folders: members.iter().flat_map(Member::folders).collect(),
            linked: None,
            limit: limit.map(Path::to_path_buf),
            unusable: Vec::new(),
            unread: false,
        }
    }

    /// The roots of `member`'s paths. Folders in one list are equals; the
    /// lists are tried in order.
    fn of(&mut self, member: &Member) -> Vec<Vec<PathBuf>> {
        let given = member.given_folders();
        let mut roots = Vec::new();
        let mut in_none = false;
        for folder in member.folders() {
            match self.root_of(&folder) {
                Some(root) if roots.contains(&root) => {},
                Some(root) => roots.push(root),
                None => in_none |= given.contains(&folder),
            }
        }
        // A name of the member in no bundle has the roots of the set.
        if roots.is_empty() || in_none {
            let mut around = self.around.iter().cloned();
            roots.extend(around.next());
            let further = around.map(|root| vec![root]);
            return std::iter::once(roots).chain(further).collect();
        }
        vec![roots]
    }

    /// The root of the bundle `folder` is in: the nearest folder above it with
    /// a configuration, or that a configuration declares as a linked bundle,
    /// which has a root of its own also when it has no configuration.
    fn root_of(&mut self, folder: &Path) -> Option<PathBuf> {
        let configured = mif_core::config_root_of_folder(folder);
        let linked = self.linked().iter();
        linked
            .filter(|linked| folder.starts_with(linked))
            .cloned()
            .chain(configured)
            .max_by_key(|root| root.components().count())
    }

    /// The folders that a path in a document in `folder` can lead to: its bundle and
    /// those that this one links to. `None` if no configuration that can be used says
    /// which these are.
    #[must_use]
    fn reach(&mut self, folder: &Path) -> Option<Vec<PathBuf>> {
        let root = self.root_of(folder)?;
        if !may_read_in(self.limit.as_deref(), &root) {
            return None;
        }
        let declared = mif_core::linked_bundles(&root).ok()?;
        // Not a location that no tool reads, such as a folder that holds the bundle.
        let bundles = mif_core::BundleFolders::new(&root, declared, self.limit.as_deref());
        let linked = bundles.linked().iter();
        let mut folders: Vec<PathBuf> = linked.filter_map(|one| one.folder.clone().ok()).collect();
        folders.push(root);
        Some(folders)
    }

    /// The folders of the linked bundles that the bundles of the set declare.
    fn linked(&mut self) -> &[PathBuf] {
        if self.linked.is_none() {
            let folders = self.folders.iter();
            let bundles: BTreeSet<PathBuf> = folders
                .filter_map(|folder| mif_core::config_root_of_folder(folder))
                .collect();
            let linked = bundles.iter().flat_map(|root| self.linked_in(root));
            self.linked = Some(linked.collect());
        }
        self.linked.as_deref().unwrap_or_default()
    }

    fn linked_in(&mut self, root: &Path) -> Vec<PathBuf> {
        // As for `Bundles`: nothing of a configuration outside is read.
        if !may_read_in(self.limit.as_deref(), root) {
            self.unread = true;
            return Vec::new();
        }
        match mif_core::linked_bundles(root) {
            Ok(declared) => declared
                .iter()
                .filter_map(|bundle| root.join(&bundle.location).canonicalize().ok())
                .filter(|folder| folder != root)
                .collect(),
            Err(error) => {
                let problem = error.to_problem();
                self.unusable.push(Unreadable {
                    file: root.join(mif_core::BUNDLE_CONFIG).display().to_string(),
                    problem: problem.problem_type,
                    detail: problem.detail.chars().take(300).collect(),
                });
                Vec::new()
            },
        }
    }
}

/// Whether a bundle configuration in `folder` may be read, given the
/// `limit`. The root of the file system is no limit at all, since
/// everything is inside it, so with that nothing may.
#[must_use]
fn may_read_in(limit: Option<&Path>, folder: &Path) -> bool {
    limit.is_none_or(|limit| limit.parent().is_some() && folder.starts_with(limit))
}

/// `path` with `.` dropped and each `..` taking back the part before it,
/// without reading the file system.
#[must_use]
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {},
            Component::ParentDir => {
                out.pop();
            },
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::CheckDocumentSetParams;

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
            shape: None,
            files: Vec::new(),
            dir: Some(dir.to_path_buf()),
            links: false,
            resolve_links: false,
        })
        .unwrap();
        serde_json::to_value(report).unwrap()
    }

    fn check(params: &CheckDocumentSetParams) -> Result<super::DocumentSetReport, crate::McpError> {
        super::check(params, &|| false).map(|report| report.expect("nothing stops it"))
    }

    #[test]
    fn a_check_that_is_stopped_gives_no_report() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.md"), document(A, "")).unwrap();
        let params = CheckDocumentSetParams {
            shape: None,
            files: Vec::new(),
            dir: Some(dir.path().to_path_buf()),
            links: false,
            resolve_links: false,
        };
        // Stopped at each point in turn, until it is not asked again.
        for allowed in 0..20 {
            let asked = std::cell::Cell::new(0);
            let stop = || asked.replace(asked.get() + 1) >= allowed;
            let report = super::check(&params, &stop).unwrap();
            assert_eq!(report.is_none(), asked.get() > allowed);
        }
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
    fn a_set_saved_with_crlf_line_endings_is_read_as_its_lf_twin() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("spec")).unwrap();
        let by_path = "relationships:\n  - type: derived-from\n    target: /spec/b.md\n";
        let a = document(A, by_path).replace('\n', "\r\n");
        std::fs::write(dir.path().join("a.md"), a).unwrap();
        let by_id = format!("relationships:\n  - type: relates-to\n    target: urn:mif:{A}\n");
        let b = document(B, &by_id).replace('\n', "\r\n");
        std::fs::write(dir.path().join("spec").join("b.md"), b).unwrap();

        let report = report(dir.path());
        assert_eq!(report["complete"], true, "{report}");
        assert_eq!(report["documents"], 2);
        assert_eq!(report["relationships"], 2);
    }

    #[test]
    fn a_relationship_with_no_type_or_no_target_is_not_passed_over() {
        let dir = tempfile::tempdir().unwrap();
        for (entries, count) in [
            ("  - target: /spec/missing.md\n", 1),
            ("  - type: relates-to\n", 1),
            ("  - /spec/missing.md\n", 1),
            ("  target: /spec/missing.md\n", 1),
            ("  - target: /spec/missing.md\n  - type: relates-to\n", 2),
        ] {
            let text = document(A, &format!("relationships:\n{entries}"));
            std::fs::write(dir.path().join("a.md"), text).unwrap();
            let report = report(dir.path());
            assert_eq!(report["complete"], false, "{entries}: {report}");
            assert_eq!(report["relationships"], count, "{entries}: {report}");
        }
    }

    #[test]
    fn a_target_that_is_a_file_outside_the_set_is_not_another_member_of_that_name() {
        let dir = tempfile::tempdir().unwrap();
        for folder in ["docs", "other"] {
            std::fs::create_dir(dir.path().join(folder)).unwrap();
        }
        let linked = "relationships:\n  - type: relates-to\n    target: b.md\n";
        let a = dir.path().join("docs").join("a.md");
        let other = dir.path().join("other").join("b.md");
        std::fs::write(&a, document(A, linked)).unwrap();
        std::fs::write(&other, document(B, "")).unwrap();
        let params = CheckDocumentSetParams {
            shape: None,
            files: vec![a, other],
            dir: None,
            links: false,
            resolve_links: false,
        };
        // Neither while the file is missing, nor once it is there.
        assert!(!check(&params).unwrap().complete);
        std::fs::write(dir.path().join("docs").join("b.md"), document(B, "")).unwrap();
        assert!(!check(&params).unwrap().complete);
    }

    #[test]
    fn an_id_dropped_from_a_long_answer_counts_once() {
        let mut ids: std::collections::BTreeMap<String, Vec<String>> = (0..20)
            .map(|n| (format!("{n:02}"), vec!["x".repeat(400); 30]))
            .collect();
        let (left_out, files_left_out) = super::bound_duplicates(&mut ids);
        assert_eq!(left_out, 0);
        let mut report = check(&CheckDocumentSetParams {
            shape: None,
            files: Vec::new(),
            dir: None,
            links: false,
            resolve_links: false,
        })
        .unwrap();
        report.duplicates_omitted = Some(files_left_out.values().sum());
        report.duplicate_ids = ids;
        report.files_left_out = files_left_out;
        super::fit_lists(&mut report, crate::batch::REPORT_LIMIT);

        let there = report.duplicate_ids.len();
        assert!(there > 0 && there < 20, "{there}");
        assert_eq!(report.duplicates_omitted, Some((20 - there) + there * 20));
    }

    #[test]
    fn an_id_is_the_same_in_upper_and_lower_case() {
        let dir = tempfile::tempdir().unwrap();
        let upper = A.to_ascii_uppercase();
        let linked = format!("relationships:\n  - type: relates-to\n    target: urn:mif:{A}\n");
        std::fs::write(dir.path().join("a.md"), document(&upper, "")).unwrap();
        std::fs::write(dir.path().join("b.md"), document(B, &linked)).unwrap();
        let whole = report(dir.path());
        assert_eq!(whole["complete"], true, "{whole}");

        std::fs::write(dir.path().join("copy.md"), document(A, "")).unwrap();
        let shared = report(dir.path());
        assert_eq!(shared["complete"], false, "{shared}");
        assert_eq!(
            shared["duplicate_ids"][format!("urn:mif:{A}")]
                .as_array()
                .unwrap()
                .len(),
            2,
            "{shared}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_target_that_is_a_symbolic_link_to_a_member_is_that_member() {
        let dir = tempfile::tempdir().unwrap();
        for folder in ["docs", "shared"] {
            std::fs::create_dir(dir.path().join(folder)).unwrap();
        }
        let docs = dir.path().join("docs");
        let shared = dir.path().join("shared").join("c.md");
        std::fs::write(&shared, document(B, "")).unwrap();
        std::os::unix::fs::symlink(&shared, docs.join("b.md")).unwrap();
        for target in ["b.md", "/docs/b.md"] {
            let linked = format!("relationships:\n  - type: relates-to\n    target: {target}\n");
            std::fs::write(docs.join("a.md"), document(A, &linked)).unwrap();
            let report = report(&docs);
            assert_eq!(report["complete"], true, "{target}: {report}");
        }
    }

    #[test]
    fn members_and_links_are_listed_only_when_asked_for() {
        let dir = tempfile::tempdir().unwrap();
        let linked = format!("relationships:\n  - type: relates-to\n    target: urn:mif:{B}\n");
        std::fs::write(dir.path().join("a.md"), document(A, &linked)).unwrap();
        std::fs::write(dir.path().join("b.md"), document(B, "")).unwrap();

        let plain = report(dir.path());
        assert!(plain.get("members").is_none(), "{plain}");
        assert!(plain.get("links").is_none(), "{plain}");

        let asked = check(&CheckDocumentSetParams {
            shape: None,
            files: Vec::new(),
            dir: Some(dir.path().to_path_buf()),
            links: true,
            resolve_links: false,
        })
        .unwrap();
        let full = serde_json::to_value(asked).unwrap();
        assert_eq!(full["complete"], true, "{full}");
        assert_eq!(full["members"].as_array().unwrap().len(), 2, "{full}");
        let links = full["links"].as_array().unwrap();
        assert_eq!(links.len(), 1, "{full}");
        assert!(
            links[0]["from"].as_str().unwrap().ends_with("a.md"),
            "{full}"
        );
        assert_eq!(links[0]["type"], "relates-to");
        assert!(links[0]["to"].as_str().unwrap().ends_with("b.md"), "{full}");
        assert!(full.get("graph_omitted").is_none(), "{full}");
    }

    #[test]
    fn a_large_set_listed_with_its_links_stays_within_the_answer_bound() {
        let dir = tempfile::tempdir().unwrap();
        let name = |n: usize| format!("a-member-with-a-fairly-long-file-name-{n:04}.md");
        for n in 0..300 {
            let next = name((n + 1) % 300);
            let linked = format!(
                "title: Member {n}\nrelationships:\n  - type: relates-to\n    target: {next}\n"
            );
            let id = format!("00000000-0000-4000-8000-{n:012}");
            std::fs::write(dir.path().join(name(n)), document(&id, &linked)).unwrap();
        }
        let asked = check(&CheckDocumentSetParams {
            shape: None,
            files: Vec::new(),
            dir: Some(dir.path().to_path_buf()),
            links: true,
            resolve_links: false,
        })
        .unwrap();
        let text = serde_json::to_string(&asked).unwrap();
        assert!(
            text.len() <= crate::batch::REPORT_LIMIT,
            "{} characters",
            text.len()
        );
        let full: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(full["complete"], true);
        assert_eq!(full["documents"], 300);
        let members = full["members"].as_array().unwrap();
        let links = full["links"].as_array().unwrap();
        assert!(
            !members.is_empty() && members.len() < 300,
            "{}",
            members.len()
        );
        assert_eq!(members[0]["title"], "Member 0");
        let listed = u64::try_from(members.len() + links.len()).unwrap();
        assert_eq!(full["graph_omitted"].as_u64().unwrap(), 600 - listed);
    }

    /// A set made to be as long as it can: every member shares one of a
    /// few very long ids, declares targets that are no member under very
    /// long names, and sits beside files that cannot be read.
    fn pathological(dir: &std::path::Path) {
        let long = "x".repeat(180);
        for n in 0..120 {
            let lost = format!(
                "relationships:\n  - type: derived-from\n    target: /missing/{long}-{n}.md\n  \
                 - type: relates-to\n    target: /missing/{long}-{n}-again.md\n"
            );
            // Sixty ids, each on two members.
            let id = format!("00000000-0000-4000-8000-{:012}", n % 60);
            std::fs::write(
                dir.join(format!("member-{long}-{n:03}.md")),
                document(&id, &lost),
            )
            .unwrap();
            std::fs::write(
                dir.join(format!("unreadable-{long}-{n:03}.md")),
                "---\nid: [\n---\n",
            )
            .unwrap();
        }
    }

    #[test]
    fn a_pathological_set_stays_within_the_answer_bound_and_says_what_was_left_out() {
        let dir = tempfile::tempdir().unwrap();
        pathological(dir.path());
        for links in [false, true] {
            let asked = check(&CheckDocumentSetParams {
                shape: None,
                files: Vec::new(),
                dir: Some(dir.path().to_path_buf()),
                links,
                resolve_links: false,
            })
            .unwrap();
            let text = serde_json::to_string(&asked).unwrap();
            assert!(
                text.len() <= crate::batch::REPORT_LIMIT,
                "links {links}: {} characters",
                text.len()
            );
            let report: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert_eq!(report["complete"], false);
            assert_eq!(report["documents"], 120);
            assert_eq!(report["relationships"], 240);
            let count = |key: &str| report[key].as_array().map_or(0, Vec::len);
            let ids = report["duplicate_ids"].as_object().unwrap();
            // Every entry is either listed or counted: 240 lost targets,
            // 120 unreadable files, 60 duplicated ids.
            let listed = count("unresolved") + count("unreadable") + ids.len();
            assert!(listed > 0, "{text}");
            let left_out = |key: &str| usize::try_from(report[key].as_u64().unwrap_or(0)).unwrap();
            let omitted = left_out("omitted") + left_out("duplicates_omitted");
            assert!(omitted > 0, "{text}");
            assert_eq!(listed + omitted, 240 + 120 + 60, "links {links}");
        }
    }

    #[test]
    fn an_id_on_many_members_lists_a_bounded_number_of_them() {
        let dir = tempfile::tempdir().unwrap();
        for n in 0..25 {
            std::fs::write(dir.path().join(format!("{n:02}.md")), document(A, "")).unwrap();
        }
        let report = report(dir.path());
        assert_eq!(report["complete"], false, "{report}");
        let files = report["duplicate_ids"][format!("urn:mif:{A}")]
            .as_array()
            .unwrap();
        assert_eq!(files.len(), super::DUPLICATE_FILES_LIMIT);
        assert_eq!(report["duplicates_omitted"], 15);
        assert!(report.get("omitted").is_none(), "{report}");
    }

    #[test]
    fn one_entry_longer_than_an_answer_is_left_out_and_counted() {
        let dir = tempfile::tempdir().unwrap();
        let target = "y".repeat(crate::batch::REPORT_LIMIT + 1);
        let lost = format!("relationships:\n  - type: derived-from\n    target: /{target}.md\n");
        std::fs::write(dir.path().join("a.md"), document(A, &lost)).unwrap();

        let asked = check(&CheckDocumentSetParams {
            shape: None,
            files: Vec::new(),
            dir: Some(dir.path().to_path_buf()),
            links: false,
            resolve_links: false,
        })
        .unwrap();
        let text = serde_json::to_string(&asked).unwrap();
        assert!(text.len() <= crate::batch::REPORT_LIMIT);
        let report: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(report["complete"], false, "{text}");
        assert!(report.get("unresolved").is_none(), "{text}");
        assert_eq!(report["omitted"], 1);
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
            shape: None,
            files: vec![file],
            dir: None,
            links: false,
            resolve_links: false,
        })
        .unwrap();
        let report = serde_json::to_value(report).unwrap();
        assert_eq!(report["complete"], false);
        assert_eq!(report["unreadable"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn a_file_named_twice_under_two_spellings_is_one_member() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("docs")).unwrap();
        let file = dir.path().join("docs").join("a.md");
        std::fs::write(&file, document(A, "")).unwrap();

        let report = check(&CheckDocumentSetParams {
            shape: None,
            files: vec![file],
            dir: Some(dir.path().join("docs").join("..").join("docs")),
            links: false,
            resolve_links: false,
        })
        .unwrap();
        let report = serde_json::to_value(report).unwrap();
        assert_eq!(report["documents"], 1, "{report}");
        assert_eq!(report["complete"], true, "{report}");
    }

    #[test]
    fn a_document_does_not_satisfy_its_own_target_by_sharing_a_file_name() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("guide")).unwrap();
        // Means a root index that was never written.
        let root_index = "relationships:\n  - type: derived-from\n    target: /index.md\n";
        std::fs::write(
            dir.path().join("guide").join("index.md"),
            document(A, root_index),
        )
        .unwrap();

        let report = report(dir.path());
        assert_eq!(report["complete"], false, "{report}");
        assert_eq!(report["unresolved"][0]["target"], "/index.md");
    }

    #[cfg(unix)]
    #[test]
    fn a_member_given_by_two_names_is_found_by_either() {
        let dir = tempfile::tempdir().unwrap();
        let [first, second] = ["first", "second"].map(|name| dir.path().join(name));
        std::fs::create_dir(&first).unwrap();
        std::fs::create_dir_all(second.join("spec")).unwrap();
        let by_path = "relationships:\n  - type: derived-from\n    target: /spec/alias.md\n";
        std::fs::write(second.join("a.md"), document(A, by_path)).unwrap();
        std::fs::write(first.join("b.md"), document(B, "")).unwrap();
        // The set lies in two folders, so the bundle has to say its root.
        std::fs::create_dir(second.join(".mif")).unwrap();
        std::fs::write(second.join(mif_core::BUNDLE_CONFIG), "").unwrap();
        let alias = second.join("spec").join("alias.md");
        std::os::unix::fs::symlink(first.join("b.md"), &alias).unwrap();

        for files in [
            vec![second.join("a.md"), first.join("b.md"), alias.clone()],
            vec![second.join("a.md"), alias, first.join("b.md")],
        ] {
            let report = check(&CheckDocumentSetParams {
                shape: None,
                files,
                dir: None,
                links: false,
                resolve_links: false,
            })
            .unwrap();
            let report = serde_json::to_value(report).unwrap();
            assert_eq!(report["documents"], 2, "{report}");
            assert_eq!(report["complete"], true, "{report}");
        }
    }

    #[test]
    fn a_root_relative_target_is_not_an_archived_copy_of_the_same_name() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("archive").join("spec")).unwrap();
        std::fs::create_dir(root.join("spec")).unwrap();
        let by_path = "relationships:\n  - type: derived-from\n    target: /spec/b.md\n";
        std::fs::write(root.join("a.md"), document(A, by_path)).unwrap();
        std::fs::write(root.join("archive/spec/b.md"), document(B, "")).unwrap();
        // The copy alone does not stand for the document that is gone.
        assert_eq!(report(root)["complete"], false);

        let other = "6d8b3e1a-4f5c-4a7b-8c9d-1e2f3a4b5c6d";
        std::fs::write(root.join("spec/b.md"), document(other, "")).unwrap();
        let report = check(&CheckDocumentSetParams {
            files: Vec::new(),
            dir: Some(root.to_path_buf()),
            links: true,
            resolve_links: false,
            shape: None,
        })
        .unwrap();
        let report = serde_json::to_value(report).unwrap();
        assert_eq!(report["complete"], true, "{report}");
        let to = report["links"][0]["to"].as_str().unwrap();
        assert_eq!(std::path::Path::new(to), root.join("spec/b.md"));
    }

    #[test]
    fn a_bundle_relative_target_starts_at_the_root_and_not_nearer() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("docs").join("guide")).unwrap();
        let docs = root.join("docs");
        let up =
            |target: &str| format!("relationships:\n  - type: relates-to\n    target: {target}\n");
        let write = |file: &str, id: &str, links: &str| {
            std::fs::write(docs.join(file), document(id, links)).unwrap();
        };
        write("guide/a.md", A, &up("/index.md"));
        write("guide/index.md", B, "");
        // The index of the guide is not that of the bundle.
        assert_eq!(report(&docs)["complete"], false);
        // One of that name beside the declaring document is not it either.
        std::fs::write(docs.join("guide/index.md"), "# No document\n").unwrap();
        write("index.md", B, "");
        let found = report(&docs);
        assert_eq!(found["complete"], true, "{found}");

        // The set is a part of a bundle that starts above it.
        write("guide/a.md", A, &up("/docs/index.md"));
        assert_eq!(report(&docs)["complete"], true);
        // Its configuration says where the bundle starts.
        std::fs::create_dir(docs.join(".mif")).unwrap();
        std::fs::write(docs.join(mif_core::BUNDLE_CONFIG), "").unwrap();
        assert_eq!(report(&docs)["complete"], false);
        write("guide/a.md", A, &up("/index.md"));
        assert_eq!(report(&docs)["complete"], true);
        // Without a `/` in front, a path starts at the document's folder.
        std::fs::remove_file(docs.join("guide/index.md")).unwrap();
        for target in ["index.md", "./index.md"] {
            write("guide/a.md", A, &up(target));
            assert_eq!(report(&docs)["complete"], false, "{target}");
        }
    }

    #[test]
    fn a_linked_bundle_inside_another_has_its_own_root() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("lore").join("semantic")).unwrap();
        std::fs::create_dir(root.join(".mif")).unwrap();
        let config = "linked_bundles:\n  - name: lore\n    location: lore\n";
        std::fs::write(root.join(mif_core::BUNDLE_CONFIG), config).unwrap();
        let by_path = "relationships:\n  - type: relates-to\n    target: /semantic/b.md\n";
        let lore = root.join("lore").join("semantic");
        std::fs::write(lore.join("a.md"), document(A, by_path)).unwrap();
        std::fs::write(lore.join("b.md"), document(B, "")).unwrap();
        let report = report(root);
        assert_eq!(report["complete"], true, "{report}");
    }

    fn to(target: &str) -> String {
        format!("relationships:\n  - type: relates-to\n    target: {target}\n")
    }

    #[test]
    fn a_set_with_nothing_in_it_is_not_complete_and_says_what_was_skipped() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.md"), "No document.\n").unwrap();
        let empty = report(dir.path());
        assert_eq!(empty["complete"], false, "{empty}");
        assert_eq!(empty["skipped"], 1, "{empty}");
    }

    #[test]
    fn a_path_in_another_case_is_not_the_member() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("spec")).unwrap();
        std::fs::write(dir.path().join("spec/b.md"), document(B, "")).unwrap();
        for (target, complete) in [
            ("/spec/b.md", true),
            ("/Spec/b.md", false),
            ("spec/B.md", false),
        ] {
            std::fs::write(dir.path().join("a.md"), document(A, &to(target))).unwrap();
            assert_eq!(report(dir.path())["complete"], complete, "{target}");
        }
    }

    #[test]
    fn a_path_out_of_a_configured_bundle_leads_to_no_member() {
        let dir = tempfile::tempdir().unwrap();
        let (story, universe) = (dir.path().join("story"), dir.path().join("universe"));
        std::fs::create_dir_all(story.join(".mif")).unwrap();
        std::fs::create_dir(&universe).unwrap();
        let link = document(A, &to("../universe/b.md"));
        std::fs::write(story.join("a.md"), link).unwrap();
        std::fs::write(universe.join("b.md"), document(B, "")).unwrap();
        // Without a configuration, the set is one bundle.
        assert_eq!(report(dir.path())["complete"], true);
        let linked = "linked_bundles:\n  - name: universe\n    location: ../universe\n";
        // A folder that holds the bundle is no linked bundle.
        let above = "linked_bundles:\n  - name: above\n    location: ..\n";
        for (config, complete) in [("", false), (linked, true), (above, false)] {
            std::fs::write(story.join(mif_core::BUNDLE_CONFIG), config).unwrap();
            assert_eq!(report(dir.path())["complete"], complete, "{config}");
        }
    }

    #[test]
    fn a_path_from_the_root_of_the_disk_is_of_this_computer_alone() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        std::fs::write(root.join("b.md"), document(B, "")).unwrap();
        let full = root.join("b.md").display().to_string();
        for (target, complete) in [("/b.md", true), (full.as_str(), false)] {
            std::fs::write(root.join("a.md"), document(A, &to(target))).unwrap();
            assert_eq!(report(&root)["complete"], complete, "{target}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_no_bundle_to_a_document_in_one_has_the_roots_of_both() {
        let dir = tempfile::tempdir().unwrap();
        let (docs, shared) = (dir.path().join("docs"), dir.path().join("shared"));
        std::fs::create_dir(&docs).unwrap();
        std::fs::create_dir_all(shared.join(".mif")).unwrap();
        std::fs::write(shared.join(mif_core::BUNDLE_CONFIG), "").unwrap();
        std::fs::write(shared.join("a.md"), document(A, &to("/b.md"))).unwrap();
        std::fs::write(shared.join("b.md"), document(B, "")).unwrap();
        std::os::unix::fs::symlink(shared.join("a.md"), docs.join("a.md")).unwrap();
        assert_eq!(report(&docs)["complete"], false);
        std::fs::write(docs.join("b.md"), document(B, "")).unwrap();
        assert_eq!(report(&docs)["complete"], true);
    }

    #[test]
    fn a_linked_bundle_beside_the_one_that_declares_it_has_its_own_root() {
        let dir = tempfile::tempdir().unwrap();
        let (story, universe) = (dir.path().join("story"), dir.path().join("universe"));
        std::fs::create_dir_all(story.join(".mif")).unwrap();
        std::fs::create_dir(&universe).unwrap();
        std::fs::write(story.join("c.md"), document(C, "")).unwrap();
        std::fs::write(universe.join("a.md"), document(A, &to("/b.md"))).unwrap();
        std::fs::write(universe.join("b.md"), document(B, "")).unwrap();
        for (config, complete) in [
            ("", false),
            (
                "linked_bundles:\n  - name: universe\n    location: ../universe\n",
                true,
            ),
        ] {
            std::fs::write(story.join(mif_core::BUNDLE_CONFIG), config).unwrap();
            assert_eq!(report(dir.path())["complete"], complete, "{config}");
        }
    }

    #[test]
    fn a_link_to_an_id_that_two_members_have_is_resolved() {
        let dir = tempfile::tempdir().unwrap();
        let link = document(A, &to(&format!("urn:mif:{A}")));
        std::fs::write(dir.path().join("a.md"), link).unwrap();
        std::fs::write(dir.path().join("b.md"), document(A, "")).unwrap();
        let twice = report(dir.path());
        assert!(twice["unresolved"].is_null(), "{twice}");
        assert_eq!(twice["complete"], false, "{twice}");
    }

    #[test]
    fn a_configuration_outside_the_project_is_named_when_a_path_is_lost() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let inner = root.join("inner");
        std::fs::create_dir(&inner).unwrap();
        std::fs::create_dir(root.join(".mif")).unwrap();
        std::fs::write(root.join(mif_core::BUNDLE_CONFIG), "").unwrap();
        std::fs::write(inner.join("b.md"), document(B, "")).unwrap();
        // An identifier is no path, in any letter case.
        let missing = format!("URN:MIF:{C}");
        for (target, notes) in [("/b.md", 1), ("/inner/b.md", 0), (&missing, 0)] {
            std::fs::write(inner.join("a.md"), document(A, &to(target))).unwrap();
            let params = CheckDocumentSetParams {
                shape: None,
                files: Vec::new(),
                dir: Some(inner.clone()),
                links: false,
                resolve_links: false,
            };
            let found = super::check_within(&params, Some(&inner), &|| false);
            assert_eq!(found.unwrap().unwrap().linked_bundle_notes.len(), notes);
        }
    }

    #[test]
    fn a_document_is_no_target_of_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let guide = dir.path().join("guide");
        std::fs::create_dir(&guide).unwrap();
        for target in [
            format!("urn:mif:{A}"),
            "index.md".into(),
            "/guide/index.md".into(),
        ] {
            std::fs::write(guide.join("index.md"), document(A, &to(&target))).unwrap();
            let alone = report(dir.path());
            assert_eq!(alone["complete"], false, "{target}: {alone}");
        }
        // The one of that name at the root is meant.
        std::fs::write(guide.join("index.md"), document(A, &to("/index.md"))).unwrap();
        std::fs::write(dir.path().join("index.md"), document(B, "")).unwrap();
        assert_eq!(report(dir.path())["complete"], true);
    }

    #[test]
    fn a_path_starts_at_the_innermost_linked_bundle() {
        let dir = tempfile::tempdir().unwrap();
        let deep = dir.path().join("lore").join("deep");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::create_dir(dir.path().join(".mif")).unwrap();
        let config = dir.path().join(mif_core::BUNDLE_CONFIG);
        let declared = "linked_bundles:\n  - name: lore\n    location: lore\n  - name: deep\n    \
                        location: lore/deep\n";
        std::fs::write(&config, declared).unwrap();
        std::fs::write(deep.join("a.md"), document(A, &to("/b.md"))).unwrap();
        std::fs::write(deep.join("b.md"), document(B, "")).unwrap();
        let nested = report(dir.path());
        assert_eq!(nested["complete"], true, "{nested}");

        // A configuration that a path depends on, and that cannot be used.
        std::fs::write(&config, "linked_bundles: [").unwrap();
        let broken = report(dir.path());
        assert_eq!(
            broken["unreadable"].as_array().unwrap().len(),
            1,
            "{broken}"
        );
        std::fs::write(deep.join("a.md"), document(A, &to(&format!("urn:mif:{B}")))).unwrap();
        assert_eq!(report(dir.path())["complete"], true);
    }

    #[cfg(unix)]
    #[test]
    fn a_path_starts_at_the_root_of_each_bundle_a_document_is_in() {
        let dir = tempfile::tempdir().unwrap();
        let [x, y] = ["x", "y"].map(|name| dir.path().join(name));
        for bundle in [&x, &y] {
            std::fs::create_dir_all(bundle.join(".mif")).unwrap();
            std::fs::create_dir(bundle.join("spec")).unwrap();
            std::fs::write(bundle.join(mif_core::BUNDLE_CONFIG), "").unwrap();
        }
        std::fs::write(y.join("a.md"), document(A, &to("/spec/b.md"))).unwrap();
        std::fs::write(y.join("spec/b.md"), document(B, "")).unwrap();
        std::os::unix::fs::symlink(y.join("a.md"), x.join("a.md")).unwrap();
        // One that is no member does not hide the member in the other.
        std::fs::write(x.join("spec/b.md"), "# No document\n").unwrap();
        for files in [
            vec![x.join("a.md"), y.join("spec/b.md")],
            vec![y.join("spec/b.md"), y.join("a.md"), x.join("a.md")],
        ] {
            let both = check(&CheckDocumentSetParams {
                shape: None,
                files,
                dir: None,
                links: false,
                resolve_links: false,
            });
            assert!(both.unwrap().complete);
        }
    }

    #[test]
    fn no_bundle_is_read_when_the_limit_is_the_root_of_the_file_system() {
        let root = std::path::Path::new("/");
        assert!(!super::may_read_in(Some(root), std::path::Path::new("/a")));
        assert!(super::may_read_in(None, std::path::Path::new("/a")));
    }

    #[cfg(unix)]
    #[test]
    fn a_target_is_looked_for_beside_the_link_that_leads_to_the_document() {
        let dir = tempfile::tempdir().unwrap();
        let docs = dir.path().join("docs");
        for folder in ["shared", "docs/guide", "docs/api"] {
            std::fs::create_dir_all(dir.path().join(folder)).unwrap();
        }
        let by_path = "relationships:\n  - type: relates-to\n    target: ../api/overview.md\n";
        let real = dir.path().join("shared").join("a.md");
        std::fs::write(&real, document(A, by_path)).unwrap();
        std::os::unix::fs::symlink(&real, docs.join("guide").join("a.md")).unwrap();
        std::fs::write(docs.join("api").join("overview.md"), document(B, "")).unwrap();
        let report = report(&docs);
        assert_eq!(report["complete"], true, "{report}");
    }

    #[test]
    fn the_empty_lists_of_a_full_answer_have_room() {
        let dir = tempfile::tempdir().unwrap();
        // Targets one character longer each time come to every length.
        for extra in 0..60 {
            let target = "x".repeat(2_000 + extra);
            let entries: Vec<String> = (0..40)
                .map(|n| format!("  - type: relates-to\n    target: /{n}/{target}.md\n"))
                .collect();
            let entries = entries.concat();
            let text = document(A, &format!("relationships:\n{entries}"));
            std::fs::write(dir.path().join("a.md"), text).unwrap();
            let report = check(&CheckDocumentSetParams {
                shape: None,
                files: Vec::new(),
                dir: Some(dir.path().to_path_buf()),
                links: true,
                resolve_links: false,
            })
            .unwrap();
            let length = serde_json::to_string(&report).unwrap().len();
            assert!(length <= crate::batch::REPORT_LIMIT, "{extra}: {length}");
        }
    }

    #[test]
    fn a_target_with_parent_steps_is_resolved_from_the_declaring_folder() {
        let dir = tempfile::tempdir().unwrap();
        for folder in ["guide", "api", "x/api"] {
            std::fs::create_dir_all(dir.path().join(folder)).unwrap();
        }
        let up = "relationships:\n  - type: derived-from\n    target: ../api/overview.md\n";
        std::fs::write(dir.path().join("guide").join("a.md"), document(A, up)).unwrap();
        // Only a look-alike deeper in the tree exists: not the target.
        let other = dir.path().join("x").join("api").join("overview.md");
        std::fs::write(&other, document(B, "")).unwrap();
        assert_eq!(report(dir.path())["complete"], false);

        std::fs::rename(&other, dir.path().join("api").join("overview.md")).unwrap();
        let report = report(dir.path());
        assert_eq!(report["complete"], true, "{report}");
    }

    const C: &str = "6d8b3e1a-4f5c-4a7b-8c9d-1e2f3a4b5c6d";
    const D: &str = "7e9c4f2b-5a6d-4b8c-9d0e-2f3a4b5c6d7e";

    /// A story bundle whose one document links to a concept of the linked
    /// bundle `universe` (C), to a concept of its own bundle that is no
    /// member of the set (B), and to a concept nobody holds (D).
    fn story() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let story = dir.path().join("story");
        std::fs::create_dir_all(story.join(".mif")).unwrap();
        std::fs::create_dir_all(story.join("set")).unwrap();
        std::fs::create_dir_all(dir.path().join("universe")).unwrap();
        std::fs::write(
            story.join(".mif").join("config.yaml"),
            "linked_bundles:\n  - name: universe\n    location: ../universe\n  - name: gone\n    \
             location: ../gone\n",
        )
        .unwrap();
        let targets = format!(
            "relationships:\n  - type: relates-to\n    target: urn:mif:{C}\n  - type: \
             relates-to\n    target: urn:mif:{B}\n  - type: relates-to\n    target: \
             urn:mif:{D}\n"
        );
        std::fs::write(story.join("set").join("a.md"), document(A, &targets)).unwrap();
        std::fs::write(story.join("b.md"), document(B, "")).unwrap();
        std::fs::write(dir.path().join("universe").join("c.md"), document(C, "")).unwrap();
        dir
    }

    fn resolved(dir: &std::path::Path, resolve_links: bool) -> serde_json::Value {
        let report = check(&CheckDocumentSetParams {
            shape: None,
            files: Vec::new(),
            dir: Some(dir.to_path_buf()),
            links: false,
            resolve_links,
        })
        .unwrap();
        serde_json::to_value(report).unwrap()
    }

    #[cfg(unix)]
    #[test]
    fn a_member_reached_by_a_link_has_the_linked_bundles_of_the_links_folder() {
        let dir = story();
        let set = dir.path().join("story").join("set");
        let shared = dir.path().join("shared");
        std::fs::create_dir(&shared).unwrap();
        std::fs::rename(set.join("a.md"), shared.join("a.md")).unwrap();
        std::os::unix::fs::symlink(shared.join("a.md"), set.join("a.md")).unwrap();
        let report = resolved(&set, true);
        let elsewhere = &report["resolved_elsewhere"][0];
        assert_eq!(elsewhere["bundle"], "universe", "{report}");
    }

    #[test]
    fn a_target_in_a_linked_bundle_is_listed_as_resolved_elsewhere_when_asked() {
        let dir = story();
        let set = dir.path().join("story").join("set");

        // Not asked: all three targets are unresolved, as before.
        let plain = resolved(&set, false);
        assert_eq!(plain["unresolved"].as_array().unwrap().len(), 3, "{plain}");
        assert!(plain.get("resolved_elsewhere").is_none(), "{plain}");
        assert!(plain.get("linked_bundle_notes").is_none(), "{plain}");

        let report = resolved(&set, true);
        let elsewhere = report["resolved_elsewhere"].as_array().unwrap();
        assert_eq!(elsewhere.len(), 1, "{report}");
        assert_eq!(elsewhere[0]["target"], format!("urn:mif:{C}"));
        assert_eq!(elsewhere[0]["bundle"], "universe");
        assert!(elsewhere[0]["to"].as_str().unwrap().ends_with("c.md"));
        // A concept of the member's own bundle that is no member is missing
        // from the set, and a concept nobody holds is unresolved.
        let unresolved: Vec<&str> = report["unresolved"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["target"].as_str().unwrap())
            .collect();
        assert_eq!(unresolved, [format!("urn:mif:{B}"), format!("urn:mif:{D}")]);
        assert_eq!(report["complete"], false);
        // The declared bundle that is not there is named.
        let notes = report["linked_bundle_notes"].as_array().unwrap();
        assert_eq!(notes.len(), 1, "{report}");
        assert!(
            notes[0].as_str().unwrap().contains("linked bundle 'gone'"),
            "{report}"
        );
    }

    fn links_to(targets: &[&str]) -> String {
        let links = targets
            .iter()
            .map(|target| format!("  - type: uses\n    target: {target}\n"));
        format!("relationships:\n{}", links.collect::<Vec<_>>().concat())
    }

    #[test]
    fn a_form_without_a_lookup_rule_is_counted_and_not_unresolved() {
        let dir = tempfile::tempdir().unwrap();
        let targets = ["urn:mif:agent:writer", "urn:mif:bundle:sea", "urn:isbn:1"];
        std::fs::write(dir.path().join("a.md"), document(A, &links_to(&targets))).unwrap();
        let report = report(dir.path());
        assert_eq!(report["complete"], true, "{report}");
        assert_eq!(report["not_looked_up"], 3);
        // One that is malformed leads nowhere, and is told.
        let malformed = links_to(&["urn:mif:my-note"]);
        std::fs::write(dir.path().join("a.md"), document(A, &malformed)).unwrap();
        let report = self::report(dir.path());
        assert_eq!(report["unresolved"][0]["target"], "urn:mif:my-note");
    }

    #[test]
    fn a_link_to_an_entity_of_the_members_bundle_is_resolved() {
        let dir = story();
        let story = dir.path().join("story");
        let set = story.join("set");
        let (ada, bo) = ("urn:mif:entity:person:ada", "urn:mif:entity:person:bo");
        let text = document(A, &links_to(&[ada, bo]));
        std::fs::write(set.join("a.md"), text).unwrap();
        std::fs::create_dir(story.join(".mif/entities")).unwrap();
        std::fs::write(
            story.join(".mif/entities/ada.yaml"),
            "id: ada\ntype: person\n",
        )
        .unwrap();

        let plain = resolved(&set, false);
        assert_eq!(plain["unresolved"].as_array().unwrap().len(), 2, "{plain}");
        let report = resolved(&set, true);
        assert_eq!(report["entity_links"], 1, "{report}");
        let unresolved = report["unresolved"].as_array().unwrap();
        assert_eq!(unresolved.len(), 1, "{report}");
        assert_eq!(unresolved[0]["target"], bo);
    }

    #[test]
    fn a_link_to_an_entity_that_a_member_defines_is_a_link_inside_the_set() {
        let dir = tempfile::tempdir().unwrap();
        let ada = "urn:mif:entity:person:ada";
        std::fs::write(dir.path().join("a.md"), document(A, &links_to(&[ada]))).unwrap();
        assert_eq!(report(dir.path())["complete"], false);
        let entity = format!("entity:\n  name: Ada\n  entity_type: person\n  entity_id: {ada}\n");
        std::fs::write(dir.path().join("b.md"), document(B, &entity)).unwrap();
        assert_eq!(report(dir.path())["complete"], true);
    }

    #[test]
    fn a_short_entity_id_of_a_member_names_the_entity_with_its_type() {
        let dir = tempfile::tempdir().unwrap();
        for (id, kind, complete) in [
            ("tag:001", "ferry", true),
            ("tag:001", "berth", false),
            ("https://harbor.example/1", "ferry", false),
        ] {
            let link = links_to(&[&format!("urn:mif:entity:ferry:{id}")]);
            std::fs::write(dir.path().join("a.md"), document(A, &link)).unwrap();
            let entity = format!("entity:\n  name: X\n  entity_type: {kind}\n  entity_id: {id}\n");
            std::fs::write(dir.path().join("b.md"), document(B, &entity)).unwrap();
            assert_eq!(report(dir.path())["complete"], complete, "{id} {kind}");
        }
    }

    #[test]
    fn a_member_does_not_stand_for_a_concept_that_its_entity_id_names() {
        let dir = tempfile::tempdir().unwrap();
        let missing = format!("urn:mif:{C}");
        std::fs::write(dir.path().join("a.md"), document(A, &links_to(&[&missing]))).unwrap();
        let entity = format!("entity:\n  name: X\n  entity_type: person\n  entity_id: {missing}\n");
        std::fs::write(dir.path().join("b.md"), document(B, &entity)).unwrap();
        let report = report(dir.path());
        assert_eq!(report["complete"], false, "{report}");
        assert_eq!(report["unresolved"][0]["target"], missing);
    }

    #[test]
    fn the_type_of_an_entity_is_checked_when_a_member_defines_it_too() {
        let dir = story();
        let story = dir.path().join("story");
        let set = story.join("set");
        std::fs::create_dir(story.join(".mif/ontologies")).unwrap();
        let sea = "ontology:\n  id: sea\n  version: 1.0.0\nentity_types:\n  - name: ship\n    \
                   base: semantic\n";
        std::fs::write(story.join(".mif/ontologies/sea.yaml"), sea).unwrap();
        let north = "urn:mif:entity:tide:north";
        let links = format!("ontology:\n  id: sea\n{}", links_to(&[north]));
        std::fs::write(set.join("a.md"), document(A, &links)).unwrap();
        let entity = format!("entity:\n  name: North\n  entity_type: ship\n  entity_id: {north}\n");
        // Beside the set at first, and then in it.
        for file in [story.join("b.md"), set.join("b.md")] {
            std::fs::write(&file, document(B, &entity)).unwrap();
            let report = resolved(&set, true);
            std::fs::remove_file(&file).unwrap();
            let findings = report["ontology_findings"].as_array().unwrap();
            assert_eq!(findings.len(), 2, "{report}");
        }
    }

    #[test]
    fn a_link_is_judged_by_the_record_of_its_own_bundle() {
        let dir = tempfile::tempdir().unwrap();
        let (one, two) = (dir.path().join("one"), dir.path().join("two"));
        let sea = "ontology:\n  id: sea\n  version: 1.0.0\nentity_types:\n  - name: ship\n    \
                   base: semantic\n  - name: port\n    base: semantic\nrelationships:\n  \
                   sails-to:\n    from: [ship]\n    to: [port]\n";
        for bundle in [&one, &two] {
            std::fs::create_dir_all(bundle.join(".mif/ontologies")).unwrap();
            std::fs::write(bundle.join(mif_core::BUNDLE_CONFIG), "").unwrap();
            std::fs::write(bundle.join(".mif/ontologies/sea.yaml"), sea).unwrap();
        }
        let member = |kind: &str, more: &str| {
            format!("ontology:\n  id: sea\nentity:\n  name: X\n  entity_type: {kind}\n{more}")
        };
        // Both bundles hold B, and only the port of the second one fits.
        std::fs::write(one.join("b.md"), document(B, &member("ship", ""))).unwrap();
        std::fs::write(two.join("b.md"), document(B, &member("port", ""))).unwrap();
        let sails = format!("relationships:\n  - type: sails-to\n    target: urn:mif:{B}\n");
        std::fs::write(two.join("a.md"), document(A, &member("ship", &sails))).unwrap();
        let report = resolved(dir.path(), true);
        assert!(report.get("ontology_findings").is_none(), "{report}");

        // The bundle's own record holds also when it is not in the set.
        let files = vec![one.join("b.md"), two.join("a.md")];
        let params = CheckDocumentSetParams {
            shape: None,
            files,
            dir: None,
            links: false,
            resolve_links: true,
        };
        let report = serde_json::to_value(check(&params).unwrap()).unwrap();
        assert!(report.get("ontology_findings").is_none(), "{report}");
        assert_eq!(report["complete"], false, "{report}");

        // An entity is looked for in the bundle itself alone (section 7.4).
        let quay = "  entity_id: urn:mif:entity:port:quay\n";
        std::fs::write(one.join("b.md"), document(B, &member("port", quay))).unwrap();
        std::fs::write(two.join("b.md"), document(C, "")).unwrap();
        let link = links_to(&["urn:mif:entity:port:quay"]);
        std::fs::write(two.join("a.md"), document(A, &link)).unwrap();
        let report = resolved(dir.path(), true);
        assert_eq!(report["complete"], false, "{report}");
        assert_eq!(
            report["unresolved"][0]["file"],
            two.join("a.md").display().to_string()
        );
    }

    #[test]
    fn what_the_ontology_of_a_member_does_not_allow_is_told_and_is_not_unresolved() {
        let dir = story();
        let story = dir.path().join("story");
        let set = story.join("set");
        std::fs::create_dir(story.join(".mif/ontologies")).unwrap();
        let sea = "ontology:\n  id: sea\n  version: 1.0.0\nentity_types:\n  - name: ship\n    \
                   base: semantic\n  - name: port\n    base: semantic\nrelationships:\n  \
                   sails-to:\n    from: [ship]\n    to: [port]\n";
        std::fs::write(story.join(".mif/ontologies/sea.yaml"), sea).unwrap();
        let member = |kind: &str, more: &str| {
            format!("ontology:\n  id: sea\nentity:\n  name: X\n  entity_type: {kind}\n{more}")
        };
        let to_b = format!("relationships:\n  - type: sails-to\n    target: urn:mif:{B}\n");
        std::fs::write(set.join("b.md"), document(B, &member("ship", ""))).unwrap();
        std::fs::write(set.join("a.md"), document(A, &member("ship", &to_b))).unwrap();
        let report = resolved(&set, true);
        assert_eq!(report["complete"], true, "{report}");
        let findings = report["ontology_findings"].as_array().unwrap();
        assert_eq!(findings.len(), 1, "{report}");
        // The end that the ontology allows is no finding.
        std::fs::write(set.join("b.md"), document(B, &member("port", ""))).unwrap();
        let report = resolved(&set, true);
        assert!(report.get("ontology_findings").is_none(), "{report}");
    }

    #[test]
    fn a_set_whose_other_targets_are_all_in_a_linked_bundle_is_complete() {
        let dir = story();
        let set = dir.path().join("story").join("set");
        let only = format!("relationships:\n  - type: relates-to\n    target: urn:mif:{C}\n");
        std::fs::write(set.join("a.md"), document(A, &only)).unwrap();
        assert_eq!(resolved(&set, false)["complete"], false);
        let report = resolved(&set, true);
        assert_eq!(report["complete"], true, "{report}");
        assert_eq!(report["resolved_elsewhere"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn a_bundle_configuration_that_cannot_be_used_is_listed_once() {
        let dir = story();
        let story = dir.path().join("story");
        std::fs::write(
            story.join(".mif").join("config.yaml"),
            "linked_bundles: nope\n",
        )
        .unwrap();
        let report = resolved(&story.join("set"), true);
        let unreadable = report["unreadable"].as_array().unwrap();
        assert_eq!(unreadable.len(), 1, "{report}");
        assert!(
            unreadable[0]["file"]
                .as_str()
                .unwrap()
                .ends_with("config.yaml")
        );
        assert!(
            unreadable[0]["problem"]
                .as_str()
                .unwrap()
                .contains("bundle-config-invalid"),
            "{report}"
        );
        assert_eq!(report["unresolved"].as_array().unwrap().len(), 3);
        assert_eq!(report["complete"], false);
    }

    #[test]
    fn a_member_of_a_nested_linked_bundle_is_explained_once() {
        let dir = story();
        let story = dir.path().join("story");
        std::fs::write(
            story.join(".mif").join("config.yaml"),
            "linked_bundles:\n  - name: set\n    location: ./set\n",
        )
        .unwrap();
        let report = resolved(&story.join("set"), true);
        let notes = report["linked_bundle_notes"].as_array().unwrap();
        assert_eq!(notes.len(), 1, "{report}");
        assert!(
            notes[0].as_str().unwrap().contains("linked bundle 'set'"),
            "{report}"
        );
        assert_eq!(report["unresolved"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn a_configuration_above_the_limit_is_not_read() {
        let dir = story();
        let story = dir.path().join("story");
        let set = std::fs::canonicalize(story.join("set")).unwrap();
        // The configuration above the limit declares the set itself as a
        // linked bundle, and is not valid YAML further down: reading it
        // would give a note that names `inner`, or an unreadable entry.
        std::fs::write(
            story.join(".mif").join("config.yaml"),
            "linked_bundles:\n  - name: inner\n    location: ./set\n  - [",
        )
        .unwrap();
        let params = CheckDocumentSetParams {
            shape: None,
            files: Vec::new(),
            dir: Some(set.clone()),
            links: false,
            resolve_links: true,
        };
        let report =
            serde_json::to_value(super::check_within(&params, Some(&set), &|| false).unwrap())
                .unwrap();
        assert!(report.get("unreadable").is_none(), "{report}");
        let notes = report["linked_bundle_notes"].as_array().unwrap();
        assert_eq!(notes.len(), 1, "{report}");
        let note = notes[0].as_str().unwrap();
        assert!(
            note.ends_with("documents of the set in such a bundle: 1"),
            "{note}"
        );
        assert!(!note.contains(&story.display().to_string()), "{note}");
        assert!(!note.contains("inner"), "{note}");
        assert_eq!(report["unresolved"].as_array().unwrap().len(), 3);

        // With the limit at the folder that holds the bundles, it is read.
        std::fs::write(
            story.join(".mif").join("config.yaml"),
            "linked_bundles:\n  - name: universe\n    location: ../universe\n",
        )
        .unwrap();
        let around = std::fs::canonicalize(dir.path()).unwrap();
        let report =
            serde_json::to_value(super::check_within(&params, Some(&around), &|| false).unwrap())
                .unwrap();
        assert_eq!(
            report["resolved_elsewhere"].as_array().unwrap().len(),
            1,
            "{report}"
        );
    }
}
