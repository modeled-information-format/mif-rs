//! What the identifiers in an index lead to, for one principal.

use std::collections::{BTreeMap, BTreeSet};

use mif_resolve::{
    Identifier, Located, Outcome, Record, Resolution, Resolver, Role, Source, SourceError,
};
use mif_retrieval_core::{DocId, Edge, EdgeOrigin, Principal, Scope, Target, resolve_target};
use rusqlite::{Row, named_params, params};

use crate::meta::{parsed, scopes};
use crate::{GraphDoc, Index, StoreError, Writer};

/// The first schema version that holds the records of entities.
const RECORDS_SINCE: i64 = 3;
/// The first that says which documents define an entity.
const DEFINED_SINCE: i64 = 2;

/// The record of an entity that a bundle keeps in `.mif/entities/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityFile {
    /// Bundle-relative path.
    pub path: String,
    /// The entity's identifier.
    pub urn: String,
    /// Its type, as written.
    pub entity_type: String,
    /// Its name, if it has one.
    pub name: Option<String>,
    /// Its other names.
    pub aliases: Vec<String>,
    /// The file, without hidden text.
    pub text: String,
    /// The scope that may see it.
    pub acl_scope: Scope,
}

impl EntityFile {
    fn read(row: &Row<'_>) -> Result<Self, StoreError> {
        let aliases: String = row.get("aliases")?;
        let aliases = serde_json::from_str(&aliases)
            .map_err(|_| StoreError::Damaged("aliases are no list".to_string()))?;
        Ok(Self {
            path: row.get("path")?,
            urn: row.get("urn")?,
            entity_type: row.get("entity_type")?,
            name: row.get("name")?,
            aliases,
            text: row.get("text")?,
            acl_scope: parsed(row, "acl_scope")?,
        })
    }

    /// The name, or else the last part of the identifier.
    #[must_use]
    pub fn called(&self) -> &str {
        let last = self.urn.rsplit(':').next().unwrap_or_default();
        self.name.as_deref().unwrap_or(last)
    }
}

/// A document that an identifier can lead to.
#[derive(Debug, Clone, Copy)]
pub struct Described<'d> {
    /// Its identifier.
    pub id: &'d DocId,
    /// Bundle-relative path.
    pub path: &'d str,
    /// Its title.
    pub title: Option<&'d str>,
    /// Its entity type.
    pub entity_type: Option<&'d str>,
}

impl<'d> From<&'d GraphDoc> for Described<'d> {
    fn from(doc: &'d GraphDoc) -> Self {
        Self {
            id: &doc.id,
            path: &doc.source,
            title: doc.title.as_deref(),
            entity_type: doc.entity_type.as_deref(),
        }
    }
}

/// The documents and the entity records that a principal may see, by
/// identifier. As a [`Source`], it knows nothing of any other.
#[derive(Debug, Default)]
pub struct Identifiers {
    held: BTreeMap<Identifier, Vec<Located>>,
    files: Vec<EntityFile>,
    merged: BTreeMap<Identifier, Identifier>,
}

impl Source for Identifiers {
    fn name(&self) -> &'static str {
        "index"
    }

    fn find(&self, id: &Identifier) -> Result<Vec<Located>, SourceError> {
        Ok(self.held.get(id).cloned().unwrap_or_default())
    }

    fn merged_into(&self, id: &Identifier) -> Result<Option<Identifier>, SourceError> {
        Ok(self.merged.get(id).cloned())
    }
}

impl Identifiers {
    /// What the identifiers of `docs` and `files` lead to. Each of `defined` is
    /// an entity and the document that defines it, in its `entity.entity_id`.
    #[must_use]
    pub fn new<'d>(
        docs: impl IntoIterator<Item = Described<'d>>,
        defined: &[(String, DocId)],
        files: Vec<EntityFile>,
        merged: &BTreeMap<String, String>,
    ) -> Self {
        let entity = Identifier::of_entity_id;
        // A document that defines an entity and has no identifier for it stands
        // for the entity in the merges. It is a document all the same, and its
        // own identifier leads to it.
        let merged = merged.iter().filter_map(|(from, into)| {
            let into = Identifier::parse(into).identifier.ok()?;
            Some((entity(from)?, into))
        });
        let mut this = Self {
            merged: merged.collect(),
            ..Self::default()
        };
        let mut documents: BTreeMap<&DocId, Located> = BTreeMap::new();
        for doc in docs {
            let Ok(id) = Identifier::parse(doc.id.as_str()).identifier else {
                continue;
            };
            let located = Located {
                source: this.name().to_string(),
                record: Record::Concept,
                id: id.clone(),
                place: Some(doc.path.into()),
                name: doc.title.map(str::to_string),
                entity_type: doc.entity_type.map(str::to_string),
                ontology: None,
                rank: 0,
            };
            documents.insert(doc.id, located.clone());
            this.add(id, located);
        }
        for (urn, doc) in defined {
            if let Some((entity, located)) = entity(urn).zip(documents.get(doc)) {
                let record = Record::ConceptOfEntity;
                let located = located.clone();
                this.add(entity, Located { record, ..located });
            }
        }
        for file in &files {
            if let Ok(entity) = Identifier::parse(&file.urn).identifier {
                let located = Located {
                    source: this.name().to_string(),
                    record: Record::Entity,
                    id: entity.clone(),
                    place: Some(file.path.clone().into()),
                    name: file.name.clone(),
                    entity_type: Some(file.entity_type.clone()),
                    ontology: None,
                    rank: 0,
                };
                this.add(entity, located);
            }
        }
        this.files = files;
        this
    }

    fn add(&mut self, id: Identifier, located: Located) {
        self.held.entry(id).or_default().push(located);
    }

    /// What `asked` comes to.
    #[must_use]
    pub fn resolve(&self, asked: &str) -> Resolution {
        Resolver::new().with(Role::Own, self).resolve(asked)
    }

    /// What `asked` comes to, or, when nothing describes it and an accepted
    /// merge says what it is now, what that comes to.
    fn followed(&self, asked: &str) -> Resolution {
        let answer = self.resolve(asked);
        let kept = answer.replaced_by.last().and_then(Identifier::urn);
        let kept = kept.filter(|_| answer.outcome == Outcome::Unresolved);
        kept.map_or(answer, |kept| self.resolve(&kept))
    }

    /// The document that the identifier `asked` leads to: the concept itself, or
    /// the one that defines the entity.
    #[must_use]
    pub fn document(&self, asked: &str) -> Option<DocId> {
        let answer = self.followed(asked);
        let found = answer.found().filter(|at| at.record != Record::Entity)?;
        DocId::parse(&found.id.urn()?).ok()
    }

    /// The record of the entity that `asked` leads to, when the one place that
    /// describes the entity is a record, and what replaced the entity.
    #[must_use]
    pub fn entity(&self, asked: &str) -> Option<(&EntityFile, Option<String>)> {
        let answer = self.followed(asked);
        let found = answer.found().filter(|at| at.record == Record::Entity)?;
        let place = found.place.as_deref()?.to_str()?;
        let file = self.files.iter().find(|file| file.path == place)?;
        let replaced = answer.replaced_by.last().and_then(Identifier::urn);
        Some((file, replaced))
    }

    /// The paths of all that describes `asked`, when nothing says which one is
    /// meant.
    #[must_use]
    pub fn several(&self, asked: &str) -> Vec<String> {
        let Outcome::Ambiguous(all) = self.followed(asked).outcome else {
            return Vec::new();
        };
        let places = all.into_iter().filter_map(|at| at.place);
        places.map(|place| place.display().to_string()).collect()
    }

    /// The records of entities.
    #[must_use]
    pub fn files(&self) -> &[EntityFile] {
        &self.files
    }

    /// Whether a document or a record describes `asked`, or several do.
    #[must_use]
    pub fn has(&self, asked: &str) -> bool {
        let outcome = self.followed(asked).outcome;
        matches!(outcome, Outcome::Found(_) | Outcome::Ambiguous(_))
    }

    /// Ties the relationships among `edges` that lead to an entity to the
    /// document that defines it. What a document only mentions in its
    /// `entities[]` is no link to a document.
    ///
    /// The index has done the same for the targets that name a document, so
    /// this adds what follows from it there: a document that says what replaced
    /// it is replaced, and a link in the body that repeats a relationship is
    /// left out.
    pub(crate) fn tie(&self, edges: &mut Vec<Edge>) {
        let mut tied = BTreeSet::new();
        let mut replaced = Vec::new();
        for edge in &mut *edges {
            let open = edge.dst.is_none() && edge.origin != EdgeOrigin::EntityReference;
            let Some(Target::Entity(urn)) = open.then(|| resolve_target(&edge.dst_raw, "")) else {
                continue;
            };
            let Some(dst) = self.document(&urn) else {
                continue;
            };
            edge.dst = Some(dst.clone());
            if edge.origin == EdgeOrigin::Relationship {
                tied.insert((edge.origin_doc.clone(), dst.clone()));
            }
            if edge.edge_type == "superseded-by" && dst != edge.src {
                replaced.push(Edge {
                    src: dst,
                    dst: Some(edge.src.clone()),
                    dst_raw: edge.src.to_string(),
                    edge_type: "supersedes".to_string(),
                    derived: true,
                    ..edge.clone()
                });
            }
        }
        if tied.is_empty() {
            edges.extend(replaced);
            return;
        }
        edges.retain(|edge| {
            let link = edge.origin == EdgeOrigin::BodyLink;
            let end = edge.dst.as_ref().filter(|_| link);
            end.is_none_or(|end| !tied.contains(&(edge.origin_doc.clone(), end.clone())))
        });
        edges.extend(replaced);
    }
}

impl Index {
    /// What the identifiers in the index lead to, for `who`, who may see `docs`.
    ///
    /// An index of an earlier version has no records of entities, and they are
    /// missing here until its next build.
    pub(crate) fn identifiers(
        &self,
        docs: &[GraphDoc],
        who: &Principal,
    ) -> Result<Identifiers, StoreError> {
        let defined = self.defined(who)?;
        let files = self.entity_files(who)?;
        let merged = if files.is_empty() && defined.is_empty() {
            BTreeMap::new()
        } else {
            self.merges_seen(who)?
        };
        let docs = docs.iter().map(Described::from);
        Ok(Identifiers::new(docs, &defined, files, &merged))
    }

    /// The entities that the documents `who` may see define under an identifier
    /// of their own, each with the document.
    pub(crate) fn defined(&self, who: &Principal) -> Result<Vec<(String, DocId)>, StoreError> {
        if self.schema_version() < DEFINED_SINCE {
            return Ok(Vec::new());
        }
        self.seen(
            "SELECT e.urn, e.source_doc FROM entities e JOIN seen d ON d.id = e.source_doc \
             WHERE e.defined = 1 AND e.urn <> e.source_doc ORDER BY e.urn, e.source_doc",
            who,
            |row| Ok((row.get("urn")?, parsed(row, "source_doc")?)),
        )
    }

    /// The records of entities that `who` may see, by path.
    pub fn entity_files(&self, who: &Principal) -> Result<Vec<EntityFile>, StoreError> {
        if self.schema_version() < RECORDS_SINCE {
            return Ok(Vec::new());
        }
        let mut query = self.conn.prepare_cached(
            "SELECT * FROM entity_records \
             WHERE acl_scope IN (SELECT value FROM json_each(:scopes)) ORDER BY path",
        )?;
        let mut rows = query.query(named_params! { ":scopes": scopes(who) })?;
        let mut files = Vec::new();
        while let Some(row) = rows.next()? {
            files.push(EntityFile::read(row)?);
        }
        Ok(files)
    }
}

impl Writer<'_> {
    /// Every record of an entity, by path.
    pub fn entity_files(&self) -> Result<Vec<EntityFile>, StoreError> {
        self.every(
            "SELECT * FROM entity_records ORDER BY path",
            EntityFile::read,
        )
    }

    /// Writes `files` in place of the records of entities that the index held.
    pub fn put_entity_files(&self, files: &[EntityFile]) -> Result<(), StoreError> {
        self.tx.execute("DELETE FROM entity_records", [])?;
        let mut insert = self.tx.prepare_cached(
            "INSERT INTO entity_records (path, urn, entity_type, name, aliases, text, acl_scope) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?;
        for file in files {
            insert.execute(params![
                file.path,
                file.urn,
                file.entity_type,
                file.name,
                serde_json::json!(file.aliases).to_string(),
                file.text,
                file.acl_scope.to_string(),
            ])?;
        }
        Ok(())
    }
}
