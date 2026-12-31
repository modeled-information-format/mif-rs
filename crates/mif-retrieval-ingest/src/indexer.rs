//! Bringing an index up to date with a bundle (Requirement 2).
//!
//! Every run works out all that the index should hold, compares it document by
//! document with what it holds, and writes where they differ, in one
//! transaction. So it does not matter why they differ: an edit, a move, a
//! removal, another scope rule, or a new title of a related document.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::FileType;
use std::path::Path;

use globset::GlobSet;
use mif_ontology::{CalibrationConfig, OntologyDefinition};
use mif_retrieval_core::{
    DocId, DocMeta, Edge, EdgeOrigin, IndexMeta, Instant, Merge, MergeStatus, Passage, Scope,
    Target, TypeText, relationship_token, resolve_edges, resolve_target, without_repeats,
};
use mif_retrieval_models::Embedder;
use mif_retrieval_store::{Described, DocRows, EntityFile, Identifiers, Index, Meanings, Writer};
use serde::Serialize;

use crate::merges::{Similar, called, compare, proposals};
use crate::names::{defines, names, types};
use crate::ontologies::{definitions, link_phrases, unknown_names};
use crate::passages::with_headers;
use crate::{
    BuildReport, Context, EdgeTypes, Extractor, IndexedTypes, IngestError, PersonalDataCheck,
    Reader, Reading, UsedTypes, content_hash, related, sections, source_commit, split, usual_form,
};

/// How many passages are embedded at once, over as many documents as it takes.
const EMBED_AT_ONCE: usize = 256;

/// Indexes a bundle.
pub struct Indexer<'a> {
    /// Reads the documents.
    pub reader: Reader,
    /// Gives them their scope and metadata.
    pub extractor: Extractor,
    /// Embeds their passages.
    pub embedder: &'a dyn Embedder,
    /// Bundle paths to leave out.
    pub ignore: GlobSet,
    /// How alike two entities must be to propose that they are one.
    pub calibration: CalibrationConfig,
    /// How this run was asked for, which the index then holds, for whoever is to
    /// do the same again. Without it, the index holds nothing of the kind.
    pub made_by: Option<String>,
}

/// A document that is not in a folder, such as one of a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// Its path in the bundle it came from, which the targets of relationships
    /// name.
    pub path: String,
    /// Its text, with its frontmatter.
    pub markdown: String,
    /// When it was retired, which is when it stops holding at the latest.
    pub retired: Option<Instant>,
}

/// The documents of a release, or of another source that is not a folder.
#[derive(Debug, Clone, Copy)]
pub struct Batch<'a> {
    /// Its documents.
    pub documents: &'a [Document],
    /// The folder of a bundle whose configuration and ontologies say how
    /// relationship types are used, when there is one. None of its documents
    /// are read.
    ///
    /// The index is made by what this says, not by what it was made by before:
    /// without it, an index that was built with definitions loses the inverses,
    /// the weights, and the entity types that they gave it.
    pub definitions: Option<&'a Path>,
    /// The commit the documents were made from, when it is known.
    pub source_commit: Option<&'a str>,
}

/// What happened to a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// It was not in the index.
    Added,
    /// Something of it was written.
    Updated,
    /// Nothing of it was.
    Unchanged,
}

/// Where the documents of a run come from.
enum Origin<'a> {
    /// The files under a folder, which are all that the index is to hold.
    Folder(&'a Path, Vec<String>),
    /// Documents that were handed over. The index keeps all others.
    Handed(Batch<'a>),
}

/// What a run did.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Build {
    /// What happened to each document.
    #[serde(skip)]
    pub changes: BTreeMap<DocId, Change>,
    /// Whether what the index says of itself has changed, apart from when it
    /// was built.
    #[serde(skip)]
    pub index_changed: bool,
    /// Documents in the index now.
    pub documents: usize,
    /// Documents that were not in it before.
    pub added: usize,
    /// Documents that were, and of which something was written.
    pub updated: usize,
    /// Documents of which nothing was written.
    pub unchanged: usize,
    /// Documents that are no longer in it.
    pub removed: usize,
    /// When the index was built, which is its version.
    pub built_at: Option<Instant>,
    /// Passages that went through the embedding model.
    pub embedded: usize,
    /// Edges that lead to no document.
    pub dangling: Vec<Dangling>,
    /// Entities that may be one, for a maintainer to decide.
    pub merges: Vec<Merge>,
    /// Entities that are alike, but not enough to propose it.
    pub similar: Vec<Similar>,
    /// The names of those entities, by URN.
    pub names: BTreeMap<String, String>,
    /// What there is to know about the documents that were read.
    #[serde(flatten)]
    pub report: BuildReport,
}

/// An edge whose target is not in the index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Dangling {
    /// Bundle-relative path of the document that has the edge.
    pub path: String,
    /// The type of the edge.
    #[serde(rename = "type")]
    pub edge_type: String,
    /// The target as written.
    pub target: String,
}

/// A document that is to be in the index, before its edges are resolved.
struct Draft {
    meta: DocMeta,
    from: From,
}

impl Draft {
    /// What the index holds of a document, as it is.
    fn held(rows: DocRows) -> Self {
        Self {
            meta: rows.meta.clone(),
            from: From::Index(Box::new(rows)),
        }
    }
}

impl Draft {
    /// The entities that the document defines, with its identifier.
    fn defines(&self) -> Vec<(String, DocId)> {
        let urns = match &self.from {
            From::File(reading) => {
                let own = defines(&self.meta, &reading.document.projection);
                own.into_iter().collect::<Vec<_>>()
            },
            From::Index(rows) => {
                let own = rows.names.entities.iter().filter(|entity| entity.defined);
                own.map(|entity| entity.urn.clone()).collect()
            },
        };
        let with_id = urns.into_iter().map(|urn| (urn, self.meta.id.clone()));
        with_id.collect()
    }
}

enum From {
    /// Its file, as it was just read.
    File(Box<Reading>),
    /// What the index holds, because the file is not valid now.
    Index(Box<DocRows>),
}

/// The documents that are to be in the index, by what names them.
struct Known {
    ids: BTreeMap<DocId, (Scope, Option<String>)>,
    paths: BTreeMap<String, DocId>,
    /// What the identifiers of all of them lead to, and those of the entities
    /// that have a record.
    identifiers: Identifiers,
}

impl Known {
    fn of(drafts: &[Draft], files: Vec<EntityFile>, merges: &[Merge]) -> Self {
        let metas = || drafts.iter().map(|draft| &draft.meta);
        let described = metas().map(|meta| Described {
            id: &meta.id,
            path: &meta.source,
            title: meta.title.as_deref(),
            entity_type: meta.entity_type.as_deref(),
        });
        let defined = drafts.iter().flat_map(Draft::defines);
        let defined: Vec<(String, DocId)> = defined.collect();
        let accepted = merges.iter().filter(|m| m.status == MergeStatus::Accepted);
        let followed = accepted
            .map(|m| (m.merged.clone(), m.kept.clone()))
            .collect();
        Self {
            identifiers: Identifiers::new(described, &defined, files, &followed),
            ids: metas()
                .map(|m| (m.id.clone(), (m.acl_scope.clone(), m.title.clone())))
                .collect(),
            paths: metas().map(|m| (m.source.clone(), m.id.clone())).collect(),
        }
    }

    fn find(&self, target: &Target) -> Option<DocId> {
        match target {
            Target::Path(path) => self.paths.get(path).cloned(),
            Target::ConceptUrn(urn) => self.identifiers.document(urn),
            // The graph ties it to the document that defines the entity.
            Target::Entity(_) | Target::OtherUrn(_) | Target::External(_) | Target::Empty => None,
        }
    }

    /// Whether `edge` leads to no document, and to no entity that is described.
    fn leaves(&self, edge: &Edge) -> bool {
        let entity = match resolve_target(&edge.dst_raw, "") {
            Target::Entity(urn) => self.identifiers.has(&urn),
            _ => false,
        };
        edge.dst.is_none() && !entity
    }

    /// The inverse of the type of each edge of `rows` that leads to an entity which a
    /// document defines. The index does not store these inverses, and a question
    /// can use their words all the same.
    fn inverses_to_entities(&self, rows: &DocRows, types: &EdgeTypes) -> BTreeSet<String> {
        let ontology = rows.meta.ontology_id.as_deref();
        let to_entity = |edge: &&Edge| match resolve_target(&edge.dst_raw, "") {
            Target::Entity(urn) => self.identifiers.document(&urn).is_some(),
            _ => false,
        };
        let stated = rows
            .edges
            .iter()
            .filter(|edge| edge.origin == EdgeOrigin::Relationship && !edge.derived);
        let inverse = |edge: &Edge| types.inverse(&edge.edge_type, ontology).map(str::to_string);
        stated.filter(to_entity).filter_map(inverse).collect()
    }
}

impl Indexer<'_> {
    /// Brings `index` up to date with the bundle at `root`.
    ///
    /// When this fails, the index is as it was.
    pub fn run(&self, root: &Path, index: &mut Index) -> Result<Build, IngestError> {
        let mut build = Build::default();
        let paths = self.walk(root, &mut build.report)?;
        if paths.is_empty() {
            return Err(IngestError::NoDocuments {
                root: usual_form(root).display().to_string(),
            });
        }
        let writer = index.writer()?;
        let origin = Origin::Folder(root, paths);
        self.update(&origin, &writer, &mut build, false)?;
        writer.commit()?;
        Ok(build)
    }

    /// Brings `index` up to date with `batch`, and removes nothing: what it
    /// holds beyond the batch stays.
    ///
    /// The index is as it was when this fails, and it fails when a document
    /// cannot be indexed.
    pub fn load(&self, batch: Batch<'_>, index: &mut Index) -> Result<Build, IngestError> {
        self.load_or_try(batch, index, false)
    }

    /// What [`Indexer::load`] would do. The index stays as it is, and no text
    /// goes through the embedding model.
    pub fn try_load(&self, batch: Batch<'_>, index: &mut Index) -> Result<Build, IngestError> {
        self.load_or_try(batch, index, true)
    }

    fn load_or_try(
        &self,
        batch: Batch<'_>,
        index: &mut Index,
        trial: bool,
    ) -> Result<Build, IngestError> {
        let mut build = Build::default();
        let writer = index.writer()?;
        self.update(&Origin::Handed(batch), &writer, &mut build, trial)?;
        if let Some(skipped) = build.report.skipped.first() {
            return Err(IngestError::NotLoaded {
                reason: skipped.problem.detail.clone(),
                count: build.report.skipped.len(),
            });
        }
        if !trial {
            writer.commit()?;
        }
        Ok(build)
    }

    /// Writes what differs between the index and what it is to hold.
    fn update(
        &self,
        origin: &Origin<'_>,
        writer: &Writer<'_>,
        build: &mut Build,
        trial: bool,
    ) -> Result<(), IngestError> {
        let before = writer.index_meta()?;
        let recorded = writer.documents()?;
        let drafts = self.drafts(origin, writer, &recorded, &mut build.report)?;
        let (files, other_files) = self.entity_files(origin, writer, &mut build.report, trial)?;
        let known = Known::of(&drafts, files, &writer.merges()?);
        let (bundle, commit) = match origin {
            Origin::Folder(root, _) => (Some(*root), source_commit(root)),
            Origin::Handed(batch) => (batch.definitions, batch.source_commit.map(str::to_string)),
        };
        let ontologies = bundle.map(definitions).transpose()?.unwrap_or_default();
        let types = match bundle {
            Some(bundle) => EdgeTypes::of_bundle(bundle, &ontologies)?,
            None => EdgeTypes::default(),
        };
        if let Some(bundle) = bundle.filter(|_| !ontologies.is_empty()) {
            let read = drafts.iter().filter_map(|draft| match &draft.from {
                From::File(reading) => Some(&reading.document),
                From::Index(_) => None,
            });
            let notices = unknown_names(bundle, &ontologies, read)?;
            build.report.notices.extend(notices);
        }

        let mut update = Update {
            writer,
            embedder: self.embedder,
            comparable: self.made_with_this_model(&before),
            moved: BTreeMap::new(),
            pending: Vec::new(),
            missing: 0,
            trial,
        };
        // First, since it unties edges that the documents after it tie again.
        for (path, id) in &recorded {
            if known.paths.get(path) == Some(id) {
                continue;
            }
            if known.ids.contains_key(id) {
                let rows = writer.rows(id)?.map(|rows| (id.clone(), rows));
                update.moved.extend(rows);
            } else {
                build.removed += 1;
            }
            writer.remove_doc(id)?;
        }
        // The relationship types that the index is to hold, which a trial
        // cannot ask the index for: it writes no document.
        let mut in_use: BTreeSet<String> = BTreeSet::new();
        let mut unstored: BTreeSet<String> = BTreeSet::new();
        let mut used = UsedTypes::default();
        for draft in drafts {
            let rows = self.finish(draft, &known, &types);
            let to_document = |edge: &&Edge| edge.origin != EdgeOrigin::EntityReference;
            let edges = rows.edges.iter().filter(to_document);
            let dangling = edges.filter(|edge| known.leaves(edge));
            build.dangling.extend(dangling.map(|edge| Dangling {
                path: rows.meta.source.clone(),
                edge_type: edge.edge_type.clone(),
                target: edge.dst_raw.clone(),
            }));
            let stated = rows
                .edges
                .iter()
                .filter(|e| e.origin == EdgeOrigin::Relationship);
            let mut names: BTreeSet<String> = stated.map(|edge| edge.edge_type.clone()).collect();
            in_use.extend(names.iter().cloned());
            let to_entities = known.inverses_to_entities(&rows, &types);
            names.extend(to_entities.iter().cloned());
            used.add(&names, rows.meta.ontology_id.as_deref());
            unstored.extend(to_entities);
            update.put(rows, build)?;
        }
        build.documents = known.ids.len();
        let meta = self.index_meta(commit, before.clone(), &known, types.indexed(&used));
        let unchanged = IndexMeta {
            built_at: before.built_at,
            ..meta.clone()
        };
        build.index_changed = unchanged != before || other_files;
        build.index_changed |= update.types_differ(&ontologies)?;
        let phrases = link_phrases(&ontologies);
        build.index_changed |= phrases != writer.link_phrases()?;
        if trial {
            in_use.append(&mut unstored);
            build.index_changed |= update.meanings_differ(&ontologies, &in_use)?;
            return Ok(());
        }
        build.built_at = meta.built_at;
        update.flush()?;
        update.entity_types(&ontologies)?;
        self.merges(writer, build)?;
        let held = writer.meanings()?;
        let meanings = update.meanings(&ontologies, &held, unstored)?;
        build.index_changed |= meanings != held;
        writer.put_index_meta(&meta)?;
        writer.put_link_phrases(&phrases)?;
        if let Some(made_by) = &self.made_by {
            writer.put_made_by(made_by)?;
        }
        Ok(writer.put_meanings(&meanings)?)
    }

    /// The records of entities that the index is to hold, which it then does
    /// unless this is a trial, and whether they are others than before. Only a
    /// folder has any: those of a batch stay as they are.
    fn entity_files(
        &self,
        origin: &Origin<'_>,
        writer: &Writer<'_>,
        report: &mut BuildReport,
        trial: bool,
    ) -> Result<(Vec<EntityFile>, bool), IngestError> {
        let held = writer.entity_files()?;
        let Origin::Folder(root, _) = origin else {
            return Ok((held, false));
        };
        let kept: &[EntityFile] = if self.trusts(writer)? { &held } else { &[] };
        let files = self.records(root, kept, report);
        let differ = files != held;
        if differ && !trial {
            writer.put_entity_files(&files)?;
        }
        Ok((files, differ))
    }

    /// Compares the entities, and proposes which two may be one.
    fn merges(&self, writer: &Writer<'_>, build: &mut Build) -> Result<(), IngestError> {
        let entities = writer.entities()?;
        let found = compare(
            &entities,
            &writer.aliases()?,
            &writer.references()?,
            &self.calibration,
        );
        let recorded = writer.merges()?;
        let merges = proposals(&found.proposals, recorded, self.extractor.indexed_at);
        writer.put_merges(&merges)?;
        build.similar = found.similar;
        build.merges = merges;
        let proposed = |merge: &Merge| merge.status == MergeStatus::Proposed;
        build.merges.retain(proposed);
        build.names = called(&entities);
        let merges = build.merges.iter().flat_map(|m| [&m.kept, &m.merged]);
        let similar = build.similar.iter().flat_map(|s| &s.entities);
        let listed: BTreeSet<&String> = merges.chain(similar).collect();
        build.names.retain(|urn, _| listed.contains(urn));
        Ok(())
    }

    fn made_with_this_model(&self, before: &IndexMeta) -> bool {
        let id = self.embedder.id();
        before.embedder.as_ref() == Some(&id.repository)
            && before.embedder_revision.as_ref() == Some(&id.revision)
            && before.dims == Some(self.embedder.dims())
    }

    fn index_meta(
        &self,
        source_commit: Option<String>,
        before: IndexMeta,
        known: &Known,
        types: IndexedTypes,
    ) -> IndexMeta {
        let records = known.identifiers.files().iter().map(|file| &file.acl_scope);
        let scopes = known.ids.values().map(|(scope, _)| scope);
        let scopes: BTreeSet<&Scope> = scopes.chain(records).collect();
        let only = (scopes.len() == 1).then(|| scopes.first().copied().cloned());
        let id = self.embedder.id();
        IndexMeta {
            embedder: Some(id.repository.clone()),
            embedder_revision: Some(id.revision.clone()),
            dims: Some(self.embedder.dims()),
            ontologies: self.extractor.ontologies.versions(),
            type_weights: types.weights,
            inverse_types: types.inverses,
            source_commit,
            release_version: self.extractor.release.clone(),
            scope: only.flatten(),
            pii_check: Some(self.reader.personal_data.as_str().to_string()),
            built_at: Some(self.extractor.indexed_at),
            ..before
        }
    }

    /// The bundle paths of the Markdown files under `root`, in order. Hidden
    /// files and folders are left out, and so are links.
    ///
    /// A folder that cannot be read fails the run: its documents would seem to
    /// have been removed.
    fn walk(&self, root: &Path, report: &mut BuildReport) -> Result<Vec<String>, IngestError> {
        let mut paths = Vec::new();
        let mut folders = vec![String::new()];
        while let Some(folder) = folders.pop() {
            let entries = entries(root, &folder).map_err(|source| IngestError::Io {
                path: usual_form(&root.join(&folder)).display().to_string(),
                source,
            })?;
            let wanted = entries.into_iter().filter(|(path, kind)| {
                let markdown = Path::new(path).extension().is_some_and(|e| e == "md");
                let readable = kind.is_dir() || kind.is_symlink() || (kind.is_file() && markdown);
                readable && !self.ignore.is_match(path)
            });
            for (path, kind) in wanted {
                match (kind.is_symlink(), kind.is_dir()) {
                    (true, _) => report.skip(&path, &IngestError::Link { path: path.clone() }),
                    (_, true) => folders.push(path),
                    _ => paths.push(path),
                }
            }
        }
        paths.sort_unstable();
        Ok(paths)
    }

    /// Whether what the index holds may stay when its file cannot be used. What
    /// was let in before the check for personal data was on may be what it keeps
    /// out.
    fn trusts(&self, writer: &Writer<'_>) -> Result<bool, IngestError> {
        let checked = writer.index_meta()?.pii_check;
        let blocked = PersonalDataCheck::Block;
        Ok(self.reader.personal_data != blocked || checked.as_deref() == Some(blocked.as_str()))
    }

    /// The documents that are to be in the index, each identifier once.
    fn drafts(
        &self,
        origin: &Origin<'_>,
        writer: &Writer<'_>,
        recorded: &[(String, DocId)],
        report: &mut BuildReport,
    ) -> Result<Vec<Draft>, IngestError> {
        let by_path: BTreeMap<&str, &DocId> =
            recorded.iter().map(|(p, id)| (p.as_str(), id)).collect();
        let trusted = self.trusts(writer)?;
        let mut drafts = Vec::new();
        let paths: Vec<&str> = match origin {
            Origin::Folder(_, paths) => paths.iter().map(String::as_str).collect(),
            Origin::Handed(batch) => batch.documents.iter().map(|d| d.path.as_str()).collect(),
        };
        for (place, path) in paths.into_iter().enumerate() {
            let read = match origin {
                Origin::Folder(root, _) => self.read(root, path, report),
                Origin::Handed(batch) => self.take(&batch.documents[place], writer, report),
            };
            match read {
                Ok(draft) => drafts.extend(draft),
                Err(error) => {
                    report.skip(path, &error);
                    let keep = trusted && !matches!(error, IngestError::PersonalData { .. });
                    let id = by_path.get(path).filter(|_| keep);
                    let rows = id.map(|id| writer.rows(id)).transpose()?.flatten();
                    drafts.extend(rows.and_then(|rows| self.keep(rows, report)));
                },
            }
        }
        if matches!(origin, Origin::Handed(_)) {
            let handed: BTreeMap<&DocId, &str> = drafts
                .iter()
                .map(|d| (&d.meta.id, d.meta.source.as_str()))
                .collect();
            let taken = handed.iter().find_map(|(id, path)| {
                let other = by_path
                    .get(path)
                    .filter(|other| !handed.contains_key(*other))?;
                Some(IngestError::PathTaken {
                    path: (*path).to_string(),
                    id: id.to_string(),
                    other: other.to_string(),
                })
            });
            if let Some(error) = taken {
                return Err(error);
            }
            // What the batch does not hold stays as it is, its scope too: the
            // rules of whoever loads a batch are for the batch.
            let in_batch: BTreeSet<DocId> = handed.into_keys().cloned().collect();
            for (_, id) in recorded {
                let rows = writer
                    .rows(id)?
                    .filter(|rows| !in_batch.contains(&rows.meta.id));
                drafts.extend(rows.map(Draft::held));
            }
        }
        // Earlier rows are kept only until a valid file has the identifier.
        let in_files: BTreeSet<DocId> = drafts
            .iter()
            .filter(|draft| matches!(draft.from, From::File(_)))
            .map(|draft| draft.meta.id.clone())
            .collect();
        drafts.retain(|draft| {
            matches!(draft.from, From::File(_)) || !in_files.contains(&draft.meta.id)
        });
        // Of documents with one identifier, the one that had it keeps it, so
        // that a copy cannot take the place of the original.
        let had: BTreeMap<&DocId, &str> = recorded.iter().map(|(p, id)| (id, p.as_str())).collect();
        let mut holders: BTreeMap<DocId, String> = BTreeMap::new();
        for DocMeta { id, source, .. } in drafts.iter().map(|draft| &draft.meta) {
            if !holders.contains_key(id) || had.get(id) == Some(&source.as_str()) {
                holders.insert(id.clone(), source.clone());
            }
        }
        drafts.retain(|Draft { meta, .. }| {
            let holder = holders.get(&meta.id).filter(|path| **path != meta.source);
            if let Some(other) = holder {
                let error = IngestError::DuplicateId {
                    path: meta.source.clone(),
                    id: meta.id.to_string(),
                    other: other.clone(),
                };
                report.skip(&meta.source, &error);
            }
            holder.is_none()
        });
        Ok(drafts)
    }

    /// The document in the file at `path`; `None` when the rules give it no scope.
    fn read(
        &self,
        root: &Path,
        path: &str,
        report: &mut BuildReport,
    ) -> Result<Option<Draft>, IngestError> {
        let text = std::fs::read_to_string(root.join(path)).map_err(|source| IngestError::Io {
            path: path.to_string(),
            source,
        })?;
        self.draft(path, &text, report)
    }

    /// The document `handed`, which holds at the latest until it was retired:
    /// at first, if it was more than once.
    fn take(
        &self,
        handed: &Document,
        writer: &Writer<'_>,
        report: &mut BuildReport,
    ) -> Result<Option<Draft>, IngestError> {
        let mut draft = self.draft(&handed.path, &handed.markdown, report)?;
        if let Some((draft, retired)) = draft.as_mut().zip(handed.retired) {
            let held = writer.rows(&draft.meta.id)?;
            let ended = held.and_then(|rows| rows.meta.valid_until);
            let ends = [draft.meta.valid_until, ended, Some(retired)];
            draft.meta.valid_until = ends.into_iter().flatten().min();
        }
        Ok(draft)
    }

    fn draft(
        &self,
        path: &str,
        text: &str,
        report: &mut BuildReport,
    ) -> Result<Option<Draft>, IngestError> {
        let reading = self.reader.try_read(path, text, report)?;
        // The hash is of the text as it is read: without a byte order mark and
        // with `\n` line endings. A checkout that differs only in those is the
        // same document, and must not be embedded again.
        let hash = content_hash(&mif_frontmatter::normalize_text(text));
        let meta = self.extractor.extract(&reading, hash, report);
        Ok(meta.map(|meta| Draft {
            meta,
            from: From::File(Box::new(reading)),
        }))
    }

    /// What the index holds of a document whose file is not valid now, with
    /// the scope that the rules give it now.
    fn keep(&self, rows: DocRows, report: &mut BuildReport) -> Option<Draft> {
        let mut meta = rows.meta.clone();
        let scopes = &self.extractor.scopes;
        let scope = scopes.assign(&meta.source, meta.namespace.as_deref());
        let scope = scope
            .map_err(|error| report.skip(&meta.source, &error))
            .ok()?;
        meta.acl_scope = scope.clone();
        Some(Draft {
            meta,
            ..Draft::held(rows)
        })
    }

    /// The rows of a document, without vectors.
    fn finish(&self, draft: Draft, known: &Known, types: &EdgeTypes) -> DocRows {
        let Draft { meta, from } = draft;
        let edges = match &from {
            From::File(reading) => {
                let authored = reading.document.edges.clone();
                resolve_edges(&meta.id, authored, |target| known.find(target))
            },
            From::Index(rows) => {
                let mut edges = rows.edges.clone();
                edges.retain(|edge| !edge.derived);
                for edge in &mut edges {
                    edge.dst = known.find(&resolve_target(&edge.dst_raw, &meta.source));
                }
                without_repeats(edges)
            },
        };
        let context = Context {
            title: meta.title.clone(),
            entity_type: meta.entity_type.clone(),
            namespace: meta.namespace.clone(),
            related: related(&edges, &meta.acl_scope, |id| {
                let (scope, title) = known.ids.get(id)?;
                Some((scope, title.as_deref()?))
            }),
        };
        let count = |text: &str| self.embedder.count_tokens(text);
        let (sections, passages, names) = match from {
            From::File(reading) => (
                sections(&reading),
                split(&reading, &context, &count),
                names(&meta, &reading.document.projection),
            ),
            From::Index(rows) => {
                let passages = with_headers(rows.passages, &context, &count);
                let mut known = rows.names;
                // An index of version 1 had no names. What the document
                // defines and mentions is known once its text is read again.
                if known.aliases.is_empty() {
                    known.aliases = names(&meta, &serde_json::Value::Null).aliases;
                }
                (rows.sections, passages, known)
            },
        };
        DocRows {
            edges: types.with_inverses(edges, meta.ontology_id.as_deref()),
            meta,
            sections,
            passages,
            vectors: Vec::new(),
            names,
            entity_vectors: Vec::new(),
        }
    }
}

/// The bundle paths in `folder`, without hidden ones.
fn entries(root: &Path, folder: &str) -> std::io::Result<Vec<(String, FileType)>> {
    let mut entries = Vec::new();
    for entry in std::fs::read_dir(root.join(folder))? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = if folder.is_empty() {
            name
        } else {
            format!("{folder}/{name}")
        };
        entries.push((path, entry.file_type()?));
    }
    Ok(entries)
}

/// The writing half of a run.
struct Update<'a> {
    writer: &'a Writer<'a>,
    embedder: &'a dyn Embedder,
    /// Whether the vectors in the index are of this embedder.
    comparable: bool,
    /// What the index held of documents that are now at another path.
    moved: BTreeMap<DocId, DocRows>,
    /// Rows to write, with the vectors that are known of their passages and
    /// then of their entities.
    pending: Vec<(DocRows, Vec<Option<Vec<f32>>>)>,
    /// How many of those are not.
    missing: usize,
    /// Whether nothing is to be embedded or written of a document.
    trial: bool,
}

impl Update<'_> {
    /// Writes `rows` unless the index holds the same.
    fn put(&mut self, mut rows: DocRows, build: &mut Build) -> Result<(), IngestError> {
        let moved = self.moved.remove(&rows.meta.id);
        let in_place = moved.is_none();
        let old = match moved {
            Some(old) => Some(old),
            None => self.writer.rows(&rows.meta.id)?,
        };
        // A document that a new release did not change stays as the release
        // that last did left it.
        let release = rows.meta.release.clone();
        let earlier = old.as_ref().and_then(|old| old.meta.release.clone());
        if release.is_some() && earlier.is_some() {
            rows.meta.release = earlier;
        }
        let id = rows.meta.id.clone();
        if let Some(old) = &old {
            if in_place && self.comparable && old.same(&rows) {
                build.unchanged += 1;
                build.changes.insert(id, Change::Unchanged);
                return Ok(());
            }
            build.updated += 1;
            build.changes.insert(id, Change::Updated);
        } else {
            build.added += 1;
            build.changes.insert(id, Change::Added);
        }
        rows.meta.release = release;
        // A text that is the same has the same vector.
        let mut vectors: HashMap<String, Vec<f32>> = HashMap::new();
        if let Some(old) = old.filter(|_| self.comparable) {
            let texts = old.passages.iter().map(Passage::text);
            vectors.extend(texts.zip(old.vectors));
            let texts = old.names.entities.into_iter().map(|entity| entity.text);
            vectors.extend(texts.zip(old.entity_vectors));
        }
        let known: Vec<_> = texts(&rows)
            .map(|text| vectors.get(&text).cloned())
            .collect();
        let missing = |known: &[Option<Vec<f32>>]| known.iter().filter(|v| v.is_none()).count();
        self.missing += missing(&known);
        build.embedded += missing(&known[..rows.passages.len()]);
        self.pending.push((rows, known));
        if self.missing >= EMBED_AT_ONCE && !self.trial {
            self.flush()?;
        }
        Ok(())
    }

    /// Embeds what is missing and writes everything pending.
    fn flush(&mut self) -> Result<(), IngestError> {
        let texts: Vec<String> = self
            .pending
            .iter()
            .flat_map(|(rows, known)| texts(rows).zip(known))
            .filter(|(_, vector)| vector.is_none())
            .map(|(text, _)| text)
            .collect();
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        let mut new = self.embedder.embed_passages(&texts)?.into_iter();
        for (mut rows, known) in self.pending.drain(..) {
            // One too few is refused when the rows are written.
            let mut vectors = known
                .into_iter()
                .filter_map(|vector| vector.or_else(|| new.next()));
            rows.vectors = vectors.by_ref().take(rows.passages.len()).collect();
            rows.entity_vectors = vectors.collect();
            self.writer.put_rows(&rows)?;
        }
        self.missing = 0;
        Ok(())
    }

    /// The vectors of what each relationship type in use means: of the words of
    /// its name, and of those with its description in `ontologies`. `types` are in
    /// use beside those of the stored relationships. Those that
    /// `before` has are not made again.
    fn meanings(
        &self,
        ontologies: &HashMap<String, OntologyDefinition>,
        before: &Meanings,
        mut types: BTreeSet<String>,
    ) -> Result<Meanings, IngestError> {
        let described = described(ontologies);
        types.extend(self.writer.edge_types()?);
        let texts = |name: &str| meaning_texts(&described, name);
        let all: BTreeSet<String> = types.iter().flat_map(|name| texts(name)).collect();
        let mut vectors: BTreeMap<&str, &Vec<f32>> = BTreeMap::new();
        if self.comparable {
            let before = before.values().flatten();
            vectors.extend(before.map(|(text, vector)| (text.as_str(), vector)));
        }
        let missing = all.iter().map(String::as_str);
        let missing: Vec<&str> = missing.filter(|text| !vectors.contains_key(text)).collect();
        let made = self.embedder.embed_passages(&missing)?;
        vectors.extend(missing.into_iter().zip(&made));
        let of = |text: String| {
            let vector = (*vectors.get(text.as_str())?).clone();
            Some((text, vector))
        };
        let each = types.into_iter().map(|name| {
            let vectors = texts(&name).into_iter().filter_map(of).collect();
            (name, vectors)
        });
        Ok(each.collect())
    }

    /// Whether a load would write other meanings than the index holds for
    /// the relationship types `in_use`. Nothing is embedded for it: the texts
    /// say it.
    fn meanings_differ(
        &self,
        ontologies: &HashMap<String, OntologyDefinition>,
        in_use: &BTreeSet<String>,
    ) -> Result<bool, IngestError> {
        if !self.comparable {
            return Ok(true);
        }
        let described = described(ontologies);
        let wanted = in_use.iter().map(|name| {
            let texts: BTreeSet<String> = meaning_texts(&described, name).into_iter().collect();
            (name, texts)
        });
        let held = self.writer.meanings()?;
        let held = held
            .iter()
            .map(|(name, texts)| (name, texts.keys().cloned().collect()));
        Ok(!wanted.eq(held))
    }

    /// Whether the entity types of `ontologies`, or the names they go by, are
    /// other than the index holds.
    fn types_differ(
        &self,
        ontologies: &HashMap<String, OntologyDefinition>,
    ) -> Result<bool, IngestError> {
        let (types, mut aliases) = types(ontologies);
        let held = self.writer.entity_types()?;
        let held: Vec<TypeText> = held.into_iter().map(|(text, _)| text).collect();
        let mut names = self.writer.type_aliases()?;
        aliases.sort();
        names.sort();
        Ok(!self.comparable || types != held || aliases != names)
    }

    /// Writes the entity types of `ontologies`, if they are not the same.
    fn entity_types(
        &self,
        ontologies: &HashMap<String, OntologyDefinition>,
    ) -> Result<(), IngestError> {
        let (types, aliases) = types(ontologies);
        let mut old = self.writer.entity_types()?;
        old.retain(|_| self.comparable);
        let missing: Vec<&TypeText> = types
            .iter()
            .filter(|t| old.iter().all(|(old, _)| old != *t))
            .collect();
        let texts: Vec<&str> = missing.iter().map(|t| t.text.as_str()).collect();
        let vectors = self.embedder.embed_passages(&texts)?;
        let mut all: Vec<_> = missing.into_iter().cloned().zip(vectors).collect();
        old.retain(|(old, _)| types.contains(old));
        all.extend(old);
        all.sort_by(|(a, _), (b, _)| a.cmp(b));
        Ok(self.writer.put_entity_types(&all, &aliases)?)
    }
}

/// What the ontologies say each relationship type is, by its name in kebab
/// case.
fn described(ontologies: &HashMap<String, OntologyDefinition>) -> BTreeMap<String, &str> {
    let mut described: BTreeMap<String, &str> = BTreeMap::new();
    let definitions: BTreeMap<_, _> = ontologies.iter().collect();
    for (name, said) in definitions.values().flat_map(|d| &d.relationships) {
        if let Some(text) = said.get("description").and_then(|text| text.as_str()) {
            described.entry(relationship_token(name)).or_insert(text);
        }
    }
    described
}

/// The texts that say what the relationship type `name` means: the words of
/// its name, and those with its description.
fn meaning_texts(described: &BTreeMap<String, &str>, name: &str) -> Vec<String> {
    // An ontology may leave the prefix out that a document writes.
    let short = name.rsplit(':').next().unwrap_or(name);
    let said = described.get(name).or_else(|| described.get(short));
    let words = short.replace('-', " ");
    let full = said.map(|said| format!("{words}: {said}"));
    std::iter::once(words).chain(full).collect()
}

/// The texts of a document that have a vector: passages, and then entities.
fn texts(rows: &DocRows) -> impl Iterator<Item = String> {
    let passages = rows.passages.iter().map(Passage::text);
    passages.chain(rows.names.entities.iter().map(|entity| entity.text.clone()))
}
