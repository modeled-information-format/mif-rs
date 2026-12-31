//! `SQLite`-backed vector store for document embeddings in the MIF (Modeled
//! Information Format) ecosystem.
//!
//! [`VectorStore`] wraps a single `SQLite` connection. Its tables are
//! `embeddings`, one row per document (id, dim, vector, `content_hash`,
//! `updated_at`, source, namespace, title, and types); `passages`, the
//! vectors of the passages a document was split into (see "Documents and
//! Passages"); `passage_text`, those passages' text and its full-text
//! index; and `sections`, each document's body sections as written. Vectors
//! are stored as a raw little-endian `f32` blob — see "Vector Blob Layout"
//! below for the exact on-disk format. This crate does not compute
//! embeddings or timestamps; both are supplied by the caller, keeping the
//! store itself deterministic and easy to test.
//!
//! A single [`VectorStore`] is always rooted at one database file. Querying
//! *across* several roots at once (e.g. a project-local store layered with
//! a shared central one) is not a method on [`VectorStore`] itself — it is
//! the free functions [`multi_root_query`], [`multi_root_search`],
//! [`multi_root_top_k_similar`], [`multi_root_get`],
//! [`multi_root_sections`] and [`multi_root_stats`], which each open the
//! given roots independently and merge the results. See their doc comments for the merge and failure
//! semantics.
//!
//! # Documents and Passages
//!
//! A document's `embeddings` row holds one vector that stands for the whole
//! document; [`VectorStore::top_k_similar`] ranks those, which is what
//! document-to-document similarity wants. [`VectorStore::upsert_document`]
//! also stores a vector per passage, and [`VectorStore::search`] ranks each
//! document by its best-matching passage and reports that passage's
//! heading. A document stored without passages (by [`VectorStore::upsert`],
//! or by a release before passages existed) is ranked by its document
//! vector, so a store holding both kinds stays searchable.
//!
//! # Schema Versions
//!
//! `PRAGMA user_version` records the schema: 0 is the single-table layout
//! of releases up to 0.11.0, and 1 adds the `passages` table and the
//! `source` and `namespace` columns. [`VectorStore::open`] upgrades an
//! older database in place, in one transaction, without rewriting any row.
//! A database that cannot be written (a read-only file or mount) is left on
//! version 0 and opened anyway: every read works on its document vectors,
//! and it holds no passages. [`VectorStore::open_existing`], which only
//! reads, upgrades nothing and reads an older database in the same way.
//!
//! Version 2 adds each passage's text (in `passage_text`, an FTS5 table a
//! passage row points into), its span and section, the `sections` table,
//! and a document's title and types. It is what [`VectorStore::query`]'s
//! [`SearchMode::Hybrid`] and [`VectorStore::sections`] read. A version-1
//! database is upgraded the same way, and a read-only one is opened as it
//! is and ranked by its vectors. Two triggers keep an upgraded database
//! consistent when a release that predates version 2 writes to it:
//! deleting a passage row deletes its text, and deleting a document row
//! deletes its sections.
//!
//! A release that predates passages can still read and write an upgraded
//! database; it sees only the `embeddings` table. When it stores a changed
//! document, the passages left from the old content no longer carry the
//! document row's content hash, and [`VectorStore::search`] ignores them.
//!
//! # Vector Blob Layout
//!
//! The `vector` column holds `dim * 4` bytes: each `f32` component encoded
//! as 4 bytes, little-endian, in component order, with no header or
//! padding. This is a private, on-disk format read and written only by this
//! crate — it is not a public interchange format.

use std::collections::HashSet;
use std::hash::BuildHasher;
use std::path::{Path, PathBuf};

use mif_problem::{
    Applicability, CodeAction, ProblemDetails, ProblemMeta, SuggestedFix, ToProblem,
};
use rusqlite::{
    Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior, params,
};

pub use crate::hybrid::{
    SearchMode, SearchQuery, StoredSection, multi_root_query, multi_root_sections,
};

mod hybrid;

/// Errors from opening or operating on a [`VectorStore`].
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum StoreError {
    /// The parent directory of the requested database path does not exist.
    /// This crate never creates it — that is the caller's responsibility.
    #[error("parent directory {path} of the database path does not exist")]
    MissingParentDir {
        /// The missing parent directory.
        path: String,
    },
    /// There is no vector store at the path a caller asked to read: no file,
    /// or a database that holds no `embeddings` table, such as one that
    /// belongs to another program.
    #[error("there is no vector store at {path}")]
    StoreNotFound {
        /// The path that holds no vector store.
        path: String,
    },
    /// Failed to open the `SQLite` database or initialize its schema.
    #[error("failed to open database at {path}: {source}")]
    Open {
        /// The path that failed to open.
        path: String,
        /// The underlying `SQLite` error.
        #[source]
        source: rusqlite::Error,
    },
    /// A `SQLite` query failed.
    #[error("sqlite query failed: {source}")]
    Query {
        /// The underlying `SQLite` error.
        #[source]
        source: rusqlite::Error,
    },
    /// The vector to store has more components than can be represented in
    /// the `dim` column.
    #[error("vector has {len} dimensions, which cannot be represented in the embeddings table")]
    DimensionTooLarge {
        /// The offending vector's length.
        len: usize,
    },
    /// The `dim` value read back from the database does not fit in a
    /// [`usize`]. This can only happen if the database was modified outside
    /// this crate.
    #[error("dim column value {value} read from the database is corrupt")]
    CorruptDimension {
        /// The corrupt value read from the `dim` column.
        value: i64,
    },
    /// The `vector` blob's decoded component count does not match the row's
    /// own `dim` column. This can only happen if the database was modified
    /// outside this crate (external tampering, a crash mid-write, disk
    /// bit-rot) — the same threat model as [`Self::CorruptDimension`], but
    /// the corruption lives in the `vector` blob rather than the `dim`
    /// column.
    #[error(
        "vector blob for '{id}' decoded to {actual_len} components, but the dim column says {expected_dim}"
    )]
    VectorBlobMismatch {
        /// The row's id.
        id: String,
        /// The dim column's expected component count.
        expected_dim: usize,
        /// The actual number of complete `f32` components decoded from the
        /// blob.
        actual_len: usize,
    },
    /// A multi-root operation, such as [`multi_root_query`], failed while querying one
    /// specific, already-opened root. Wraps the underlying [`StoreError`]
    /// with the root path that produced it, so a [`Self::Query`] failure
    /// (which carries no path of its own) is still diagnosable in a
    /// multi-root context, matching the diagnosability [`Self::Open`],
    /// [`Self::MissingParentDir`] and [`Self::StoreNotFound`] already have on
    /// their own — those variants are returned unwrapped from a multi-root call, since they
    /// already name the failing root's path directly.
    #[error("multi-root operation failed at root {root}: {source}")]
    RootFailure {
        /// The root that produced the failure, in the order the caller's
        /// `roots` slice was given.
        root: String,
        /// The underlying failure.
        #[source]
        source: Box<Self>,
    },
}

impl StoreError {
    #[must_use]
    const fn meta(&self) -> ProblemMeta {
        match self {
            Self::MissingParentDir { .. } => ProblemMeta {
                slug: "missing-parent-dir",
                version: "v1",
                title: "Database path's parent directory does not exist",
                status: 400,
                exit_code: 2,
            },
            Self::StoreNotFound { .. } => ProblemMeta {
                slug: "store-not-found",
                version: "v1",
                title: "There is no vector store at the path",
                status: 404,
                exit_code: 2,
            },
            Self::Open { .. } => ProblemMeta {
                slug: "open-database-failure",
                version: "v1",
                title: "Failed to open the database or initialize its schema",
                status: 500,
                exit_code: 1,
            },
            Self::Query { .. } => ProblemMeta {
                slug: "sqlite-query-failure",
                version: "v1",
                title: "A SQLite query failed",
                status: 500,
                exit_code: 1,
            },
            Self::DimensionTooLarge { .. } => ProblemMeta {
                slug: "dimension-too-large",
                version: "v1",
                title: "Vector has too many dimensions to store",
                status: 400,
                exit_code: 2,
            },
            Self::CorruptDimension { .. } => ProblemMeta {
                slug: "corrupt-dimension",
                version: "v1",
                title: "Stored dim column value is corrupt",
                status: 500,
                exit_code: 1,
            },
            Self::VectorBlobMismatch { .. } => ProblemMeta {
                slug: "vector-blob-mismatch",
                version: "v1",
                title: "Stored vector blob does not match its dim column",
                status: 500,
                exit_code: 1,
            },
            Self::RootFailure { .. } => ProblemMeta {
                slug: "multi-root-operation-failure",
                version: "v1",
                title: "A multi-root operation failed at one root",
                status: 500,
                exit_code: 1,
            },
        }
    }
}

impl StoreError {
    /// What to do about it: the fix, and the action that makes it.
    #[must_use]
    fn advice(&self) -> (SuggestedFix, CodeAction) {
        match self {
            Self::MissingParentDir { .. } => (
                SuggestedFix::new(
                    "Check the path for a typo. If it is right, create the folder, then retry.",
                    Applicability::MaybeIncorrect,
                ),
                CodeAction::new(
                    "Correct the path, or create the folder",
                    "quickfix",
                    Applicability::MaybeIncorrect,
                ),
            ),
            Self::StoreNotFound { .. } => (
                SuggestedFix::new(
                    "Check the database path for a typo. An ingest creates a store where there \
                     is no file yet.",
                    Applicability::MaybeIncorrect,
                ),
                CodeAction::new(
                    "Correct the database path",
                    "quickfix",
                    Applicability::MaybeIncorrect,
                ),
            ),
            Self::DimensionTooLarge { .. } => (
                SuggestedFix::new(
                    "Supply a shorter embedding vector.",
                    Applicability::Unspecified,
                ),
                CodeAction::new(
                    "Reduce the vector's dimensionality",
                    "quickfix",
                    Applicability::Unspecified,
                ),
            ),
            Self::Open { source, .. } | Self::Query { source } => sqlite_advice(source),
            Self::CorruptDimension { .. } | Self::VectorBlobMismatch { .. } => (
                SuggestedFix::new(
                    "This indicates a corrupt or inaccessible database file. Verify the file's \
                     permissions and integrity, or delete it and ingest the documents again.",
                    Applicability::Unspecified,
                ),
                CodeAction::new(
                    "Inspect or recreate the database file",
                    "quickfix",
                    Applicability::Unspecified,
                ),
            ),
            // The message names the root.
            Self::RootFailure { source, .. } => source.advice(),
        }
    }
}

impl ToProblem for StoreError {
    fn to_problem(&self) -> ProblemDetails {
        let (fix, action) = self.advice();
        self.meta()
            .into_details(env!("CARGO_PKG_NAME"), self.to_string())
            .with_suggested_fix(fix)
            .with_code_action(action)
    }
}

/// What to do about a `SQLite` failure. Only for a file that is damaged or no
/// database is it to delete it: a store that is in use, or on a full disk, is
/// whole.
#[must_use]
fn sqlite_advice(error: &rusqlite::Error) -> (SuggestedFix, CodeAction) {
    use rusqlite::ErrorCode;

    let (fix, action) = match error.sqlite_error_code() {
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => (
            "Another process is using the database. Retry when it has finished.",
            "Retry later",
        ),
        Some(ErrorCode::ReadOnly | ErrorCode::PermissionDenied | ErrorCode::CannotOpen) => (
            "Check that the path is a file, and that you may read and write it and the folder \
             it is in.",
            "Check the permissions of the database file",
        ),
        Some(ErrorCode::DiskFull) => (
            "Free some space on the disk that holds the database, then retry.",
            "Free disk space",
        ),
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => (
            "The file is damaged, or no database. Check the path. If it is the store, restore \
             the file, or delete it and ingest the documents again.",
            "Restore or recreate the database file",
        ),
        _ => (
            "Check the database file's permissions and the disk it is on, then retry.",
            "Inspect the database file",
        ),
    };
    (
        SuggestedFix::new(fix, Applicability::Unspecified),
        CodeAction::new(action, "quickfix", Applicability::Unspecified),
    )
}

const SCHEMA_SQL: &str = "CREATE TABLE IF NOT EXISTS embeddings (
    id TEXT PRIMARY KEY,
    dim INTEGER NOT NULL,
    vector BLOB NOT NULL,
    content_hash TEXT NOT NULL,
    updated_at TEXT NOT NULL
)";

/// Finds a concept in any spelling of its id (see [`spellings`]) without a look
/// at every document.
const INDEX_SQL: &str = "CREATE INDEX IF NOT EXISTS embeddings_lower_id ON embeddings (lower(id))";

/// The schema version this crate reads and writes (see "Schema Versions"
/// in the module documentation).
const SCHEMA_VERSION: i64 = 2;

/// Upgrades a version-0 database to version 1.
const MIGRATE_V1_SQL: &str = "ALTER TABLE embeddings ADD COLUMN source TEXT;
ALTER TABLE embeddings ADD COLUMN namespace TEXT;
CREATE TABLE IF NOT EXISTS passages (
    doc_id TEXT NOT NULL,
    ord INTEGER NOT NULL,
    heading TEXT,
    dim INTEGER NOT NULL,
    vector BLOB NOT NULL,
    content_hash TEXT NOT NULL,
    PRIMARY KEY (doc_id, ord)
);";

/// Upgrades a version-1 database to version 2.
///
/// `meta_hash` is the content hash a document's title and types were
/// written for. A release that predates them rewrites `content_hash` and
/// leaves them behind; they no longer match and are ignored.
///
/// `passage_text` holds each passage's own text and its full-text index;
/// a passage row points at its text by `text_rowid`. The triggers keep the
/// text and the sections in step when a release that predates them deletes
/// a passage or a document.
const MIGRATE_V2_SQL: &str = "ALTER TABLE embeddings ADD COLUMN title TEXT;
ALTER TABLE embeddings ADD COLUMN entity_type TEXT;
ALTER TABLE embeddings ADD COLUMN concept_type TEXT;
ALTER TABLE embeddings ADD COLUMN meta_hash TEXT;
ALTER TABLE passages ADD COLUMN section INTEGER;
ALTER TABLE passages ADD COLUMN text_rowid INTEGER;
ALTER TABLE passages ADD COLUMN start_char INTEGER;
ALTER TABLE passages ADD COLUMN end_char INTEGER;
ALTER TABLE passages ADD COLUMN start_line INTEGER;
ALTER TABLE passages ADD COLUMN end_line INTEGER;
CREATE TABLE IF NOT EXISTS sections (
    doc_id TEXT NOT NULL,
    ord INTEGER NOT NULL,
    heading TEXT,
    text TEXT NOT NULL,
    start_char INTEGER NOT NULL,
    end_char INTEGER NOT NULL,
    start_line INTEGER NOT NULL,
    end_line INTEGER NOT NULL,
    content_hash TEXT NOT NULL,
    PRIMARY KEY (doc_id, ord)
);
CREATE VIRTUAL TABLE IF NOT EXISTS passage_text USING fts5(text, tokenize = 'unicode61');
CREATE TRIGGER IF NOT EXISTS passages_text_ad AFTER DELETE ON passages
WHEN old.text_rowid IS NOT NULL
BEGIN
    DELETE FROM passage_text WHERE rowid = old.text_rowid;
END;
CREATE TRIGGER IF NOT EXISTS embeddings_sections_ad AFTER DELETE ON embeddings
BEGIN
    DELETE FROM sections WHERE doc_id = old.id;
END;";

/// Every vector [`VectorStore::search`] scores: each current passage of
/// each document that passes the filter, or the document's own vector when
/// it has none.
///
/// A passage is current when it carries the content hash of its document
/// row. A release that predates passages rewrites the document row and
/// leaves the passages behind; those no longer match and are ignored. A
/// `NULL` filter parameter matches every row; a row whose `source` is
/// `NULL` matches no prefix. The namespace is for the caller to compare, since it can
/// have two spellings. Rows come in passage order, so
/// the earliest of several equally scored passages is the one reported.
const SEARCH_SQL: &str =
    "SELECT e.id, p.heading, COALESCE(p.dim, e.dim), COALESCE(p.vector, e.vector),
       p.ord, p.text_rowid,
       CASE WHEN e.meta_hash = e.content_hash THEN e.entity_type END,
       CASE WHEN e.meta_hash = e.content_hash THEN e.concept_type END,
       e.namespace
FROM embeddings e
LEFT JOIN passages p ON p.doc_id = e.id AND p.content_hash = e.content_hash
WHERE (?1 IS NULL OR substr(e.id, 1, length(?1)) = ?1)
  AND (?2 IS NULL OR substr(e.source, 1, length(?2)) = ?2)
ORDER BY e.id, p.ord";

/// [`SEARCH_SQL`] for a database still on schema version 1 (see
/// [`VectorStore::open`]): passages without text, and no document has a
/// type.
const SEARCH_V1_SQL: &str =
    "SELECT e.id, p.heading, COALESCE(p.dim, e.dim), COALESCE(p.vector, e.vector),
       p.ord, NULL, NULL, NULL, e.namespace
FROM embeddings e
LEFT JOIN passages p ON p.doc_id = e.id AND p.content_hash = e.content_hash
WHERE (?1 IS NULL OR substr(e.id, 1, length(?1)) = ?1)
  AND (?2 IS NULL OR substr(e.source, 1, length(?2)) = ?2)
ORDER BY e.id, p.ord";

/// [`SEARCH_SQL`] for a database still on schema version 0 (see
/// [`VectorStore::open`]): document vectors only, and no document has a
/// source or namespace to match.
const SEARCH_V0_SQL: &str = "SELECT id, NULL, dim, vector, NULL, NULL, NULL, NULL, NULL
FROM embeddings
WHERE (?1 IS NULL OR substr(id, 1, length(?1)) = ?1)
  AND ?2 IS NULL
ORDER BY id";

/// Where a passage or a section sits in its document's body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PassageSpan {
    /// The offset of the first character, counted in Unicode scalar values
    /// from the start of the body. The first character is 0.
    pub start_char: usize,
    /// The offset just past the last character.
    pub end_char: usize,
    /// The line the text starts on. The body's first line is 1.
    pub start_line: usize,
    /// The line the text ends on.
    pub end_line: usize,
}

/// One passage vector of a document, for [`VectorStore::upsert_document`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PassageVector<'a> {
    /// The heading of the section the passage came from, if it has one.
    pub heading: Option<&'a str>,
    /// The passage's embedding vector.
    pub vector: &'a [f32],
    /// The passage's own text, returned with a match and indexed for
    /// [`SearchMode::Hybrid`]. A passage stored without it is ranked by its
    /// vector alone.
    pub text: Option<&'a str>,
    /// Where that text sits in the document's body.
    pub span: Option<PassageSpan>,
    /// The index, in [`DocumentVectors::sections`], of the section the
    /// passage came from.
    pub section: Option<usize>,
}

/// One body section of a document as it is written, for
/// [`VectorStore::upsert_document`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionText<'a> {
    /// The section's heading, if it has one.
    pub heading: Option<&'a str>,
    /// The section's markdown.
    pub text: &'a str,
    /// Where the section sits in the document's body.
    pub span: PassageSpan,
}

/// Everything [`VectorStore::upsert_document`] stores for one document.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DocumentVectors<'a> {
    /// The document's id.
    pub id: &'a str,
    /// The vector that stands for the whole document, ranked by
    /// [`VectorStore::top_k_similar`].
    pub vector: &'a [f32],
    /// The document's passages, in order. May be empty, in which case
    /// [`VectorStore::search`] ranks the document by `vector`.
    pub passages: &'a [PassageVector<'a>],
    /// Hash of the content the vectors were computed from.
    pub content_hash: &'a str,
    /// RFC3339 UTC timestamp of this write.
    pub updated_at: &'a str,
    /// Where the document was read from (a path), for
    /// [`SearchFilter::source_prefix`].
    pub source: Option<&'a str>,
    /// The document's MIF namespace, for
    /// [`SearchFilter::namespace_prefix`].
    pub namespace: Option<&'a str>,
    /// The document's title, returned with a match.
    pub title: Option<&'a str>,
    /// The document's ontology entity type, for
    /// [`SearchFilter::entity_types`].
    pub entity_type: Option<&'a str>,
    /// The document's concept type, for [`SearchFilter::concept_types`].
    pub concept_type: Option<&'a str>,
    /// The document's body sections as written, in order, for
    /// [`VectorStore::sections`].
    pub sections: &'a [SectionText<'a>],
}

/// Limits [`VectorStore::search`] to some of the stored documents.
///
/// Every field set must match; the default matches every document. A
/// document stored without a `source` or `namespace` matches no prefix on
/// that field.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchFilter {
    /// Only documents whose id starts with this.
    pub id_prefix: Option<String>,
    /// Only documents whose source starts with this.
    pub source_prefix: Option<String>,
    /// Only documents whose namespace starts with this. A base type that is written
    /// out, such as `semantic`, is the same with and without an underscore in front.
    pub namespace_prefix: Option<String>,
    /// Only documents whose entity type is one of these. Empty means any.
    /// A document stored without an entity type matches none.
    pub entity_types: Vec<String>,
    /// No document whose entity type is one of these.
    pub exclude_entity_types: Vec<String>,
    /// Only documents whose concept type is one of these. Empty means any.
    /// A document stored without a concept type matches none.
    pub concept_types: Vec<String>,
    /// No document whose concept type is one of these.
    pub exclude_concept_types: Vec<String>,
}

/// One ranked document from [`VectorStore::search`] or
/// [`VectorStore::query`].
#[derive(Debug, Clone, PartialEq)]
pub struct SearchMatch {
    /// The matching document's id.
    pub id: String,
    /// What the results are ordered by. Under [`SearchMode::Semantic`] this
    /// is `cosine`. Under [`SearchMode::Hybrid`] it is the reciprocal rank
    /// fusion of the document's cosine rank and its lexical rank, which is
    /// never above `2.0 / 61.0`.
    pub score: f32,
    /// Cosine similarity of the query to the document's best-matching
    /// passage, in `-1.0..=1.0`.
    pub cosine: f32,
    /// The `SQLite` FTS5 `bm25` value of the document's best lexical match
    /// (more negative is more relevant). `None` when no passage of the
    /// document holds a query term, and under [`SearchMode::Semantic`].
    pub bm25: Option<f32>,
    /// The heading of the passage reported for the document. `None` when
    /// that is the summary passage, text before the first heading, or a
    /// document stored without passages.
    pub heading: Option<String>,
    /// That passage's own text. `None` for a passage stored without text.
    pub text: Option<String>,
    /// Where that text sits in the document's body. `None` for the summary
    /// passage and for a passage stored without a span.
    pub span: Option<PassageSpan>,
    /// Where the document was read from, as recorded at ingest.
    pub source: Option<String>,
    /// The document's title.
    pub title: Option<String>,
    /// The document's ontology entity type.
    pub entity_type: Option<String>,
    /// The document's concept type.
    pub concept_type: Option<String>,
}

/// One ranked document from [`multi_root_search`] or [`multi_root_query`],
/// with the store root it came from. See [`RootedMatch`] for why the root
/// matters.
#[derive(Debug, Clone, PartialEq)]
pub struct RootedSearchMatch {
    /// The matching document.
    pub document: SearchMatch,
    /// The store root ([`VectorStore::open`] path) this match came from.
    pub root: PathBuf,
}

/// How much of a [`VectorStore`] is stored as passages, from
/// [`VectorStore::passage_stats`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PassageStats {
    /// Number of current passage vectors: those computed from the content
    /// their document row now holds.
    pub passage_count: u64,
    /// Documents with no current passages, which [`VectorStore::search`] ranks by
    /// their document vector alone. A non-zero count after an upgrade means
    /// those documents have not been ingested again yet.
    pub documents_without_passages: u64,
    /// Documents with no current passage stored with its text. They match
    /// no query term under [`SearchMode::Hybrid`] and are ranked by their
    /// vectors alone until they are ingested again.
    pub documents_without_text: u64,
}

/// A single embedding row read back from a [`VectorStore`].
#[derive(Debug, Clone, PartialEq)]
pub struct StoredVector {
    /// Number of `f32` components in `vector`.
    pub dim: usize,
    /// The embedding vector.
    pub vector: Vec<f32>,
    /// Hash of the content the vector was computed from, supplied by the
    /// caller at upsert time.
    pub content_hash: String,
    /// RFC3339 UTC timestamp of the last write, supplied by the caller at
    /// upsert time.
    pub updated_at: String,
}

/// Where a stored document was ingested from and what it is called, from
/// [`VectorStore::origin`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DocumentOrigin {
    /// The path the document was ingested from. `None` for a document
    /// stored before sources were kept.
    pub source: Option<String>,
    /// The document's title. `None` for a document stored before titles
    /// were kept, or whose title was written for other content.
    pub title: Option<String>,
}

/// The hash and the time a document was stored with, if it has a row.
type Version = Option<(Option<String>, Option<String>)>;

/// A stored document as [`VectorStore::listing`] found it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ListedDocument {
    /// The document's id, as it is stored.
    pub id: String,
    /// The hash and the time it was stored with. `None` if only passages are
    /// stored for it.
    version: Version,
}

/// One ranked result from [`VectorStore::top_k_similar`].
#[derive(Debug, Clone, PartialEq)]
pub struct SimilarityMatch {
    /// The matching row's id.
    pub id: String,
    /// Cosine similarity to the query vector, in `-1.0..=1.0` (close to
    /// `1.0` for near-duplicates of a normalized embedding space).
    pub score: f32,
}

/// One ranked result from [`multi_root_top_k_similar`], additionally
/// carrying which store root produced it.
///
/// Unlike [`SimilarityMatch`], the root is load-bearing here: two distinct
/// [`VectorStore`] roots can independently contain a row with the same `id`
/// (e.g. a document ingested into both a project-local store and a central
/// one), so a caller that only has an `id` cannot tell which physical row
/// a match refers to without it. This also matters for correctness, not
/// just display: excluding a `find-similar` anchor by `id` must be applied
/// to the full multi-root merged result set (every root's copy of that
/// `id`, if more than one root has it), not just the single root the
/// anchor happened to be looked up in — losing the root would make it easy
/// to filter only the home root's copy and leak a duplicate through from
/// another root.
#[derive(Debug, Clone, PartialEq)]
pub struct RootedMatch {
    /// The matching row's id.
    pub id: String,
    /// Cosine similarity to the query vector, in `-1.0..=1.0`.
    pub score: f32,
    /// The store root ([`VectorStore::open`] path) this match came from.
    pub root: PathBuf,
}

/// Summary statistics over a [`VectorStore`]'s contents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CorpusStats {
    /// Total number of embeddings stored.
    pub count: u64,
    /// The dimensionality of a stored embedding, if the store is non-empty.
    /// Different rows may carry different dimensionalities (e.g. after an
    /// embedding-model change); this reports one representative value, not
    /// a guarantee that every row shares it.
    pub dim: Option<usize>,
}

/// Summary statistics over multiple [`VectorStore`] roots, from
/// [`multi_root_stats`].
///
/// Deliberately does not collapse `dim` across roots into one value the way
/// [`CorpusStats::dim`] does within a single store: two roots are far more
/// likely than two rows in one store to have been populated by different
/// embedding models (e.g. a project-local store and a central store
/// maintained by an entirely separate tool), so picking one representative
/// `dim` across roots would silently hide that. `per_root` preserves each
/// root's own [`CorpusStats`] (including its own representative `dim`)
/// verbatim; only the row count is meaningfully summed workspace-wide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiRootStats {
    /// Each queried root's path, paired with its own [`CorpusStats`], in
    /// the same order the roots were given.
    pub per_root: Vec<(PathBuf, CorpusStats)>,
    /// The sum of every root's [`CorpusStats::count`].
    pub total_count: u64,
}

/// A `SQLite`-backed store of document embedding vectors.
#[derive(Debug)]
pub struct VectorStore {
    conn: Connection,
    /// Whether the database has the `passages` table. `false` for a
    /// version-0 database that was not upgraded: it is read-only, or was
    /// opened with [`Self::open_existing`].
    has_passages: bool,
    /// Whether the database has passage text, sections, and document
    /// types. `false` for an older database that was not upgraded: it is
    /// read-only, or was opened with [`Self::open_existing`].
    has_text: bool,
}

impl VectorStore {
    /// Opens the `SQLite` database at `path`, creating its tables if they do
    /// not already exist and upgrading an older database's schema in place
    /// (see "Schema Versions" in the module documentation). An older
    /// database that is read-only is opened without the upgrade. The database file itself is
    /// created by
    /// `SQLite` if absent; the parent directory of `path` is not — a missing
    /// parent directory is reported as an error rather than silently
    /// created.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::MissingParentDir`] if `path` has a parent
    /// directory that does not exist, [`StoreError::StoreNotFound`] if the
    /// database at `path` belongs to another program, or
    /// [`StoreError::Open`] if `SQLite` fails to open the database or
    /// initialize its schema.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        check_parent(path)?;
        let open_error = |source| StoreError::Open {
            path: path.display().to_string(),
            source,
        };
        let mut conn = Connection::open(plain(path)).map_err(open_error)?;
        // In this order: a store that another process creates in between is
        // seen as one.
        if has_tables(&conn).map_err(open_error)? && !is_store(&conn).map_err(open_error)? {
            return Err(StoreError::StoreNotFound {
                path: path.display().to_string(),
            });
        }
        conn.execute(SCHEMA_SQL, []).map_err(open_error)?;
        let version = match migrate(&mut conn) {
            Ok(()) => SCHEMA_VERSION,
            // A database this process may only read stays on its old
            // schema; reads fall back to what that schema holds.
            Err(error) if is_read_only(&error) => schema_version(&conn).map_err(open_error)?,
            Err(error) => return Err(open_error(error)),
        };
        // It only saves time, so a store that cannot be given it does without.
        let _ = conn.execute(INDEX_SQL, []);
        Ok(Self::at_version(conn, version))
    }

    /// Opens the vector store at `path` to read from it. Unlike
    /// [`Self::open`], this creates nothing and changes nothing: a store on
    /// an older schema is read as it is, as [`Self::open`] reads one it may
    /// not write to.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::StoreNotFound`] if there is no file at `path`,
    /// or a database that is not a vector store;
    /// [`StoreError::MissingParentDir`] if `path` has a parent directory
    /// that does not exist; or [`StoreError::Open`] if `SQLite` fails to
    /// open the database.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use mif_store::{StoreError, VectorStore};
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let dir = tempfile::tempdir()?;
    /// let path = dir.path().join("vectors.db");
    /// assert!(matches!(
    ///     VectorStore::open_existing(&path),
    ///     Err(StoreError::StoreNotFound { .. })
    /// ));
    /// assert!(!path.exists());
    ///
    /// VectorStore::open(&path)?.upsert("a-doc", &[1.0, 0.0], "h", "t")?;
    /// assert_eq!(VectorStore::open_existing(&path)?.count()?, 1);
    /// # Ok(())
    /// # }
    /// ```
    pub fn open_existing(path: &Path) -> Result<Self, StoreError> {
        check_parent(path)?;
        let not_found = || StoreError::StoreNotFound {
            path: path.display().to_string(),
        };
        // One that may not be looked at is left for `SQLite` to refuse.
        if matches!(path.try_exists(), Ok(false)) {
            return Err(not_found());
        }
        let open_error = |source| StoreError::Open {
            path: path.display().to_string(),
            source,
        };
        // Not opened read-only: `SQLite` has to write to recover a database
        // whose last writer was stopped halfway.
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = Connection::open_with_flags(plain(path), flags).map_err(open_error)?;
        if !is_store(&conn).map_err(open_error)? {
            return Err(not_found());
        }
        let version = schema_version(&conn).map_err(open_error)?;
        Ok(Self::at_version(conn, version))
    }

    /// Opens the vector store at `path` to change what it holds, as
    /// [`Self::open`] does, but only if there is one: removing a document
    /// from a store that is not there must not create it.
    ///
    /// # Errors
    ///
    /// Returns what [`Self::open_existing`] and [`Self::open`] do.
    pub fn open_existing_to_write(path: &Path) -> Result<Self, StoreError> {
        drop(Self::open_existing(path)?);
        Self::open(path)
    }

    /// Refuses this store, which was opened at `path`, if it may only be
    /// read. [`Self::open`] opens such a store all the same, so a caller that
    /// has much work to do before it writes asks first.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::Open`] if the store may only be read.
    pub fn require_writable(&self, path: &Path) -> Result<(), StoreError> {
        let open_error = |source| StoreError::Open {
            path: path.display().to_string(),
            source,
        };
        if self.conn.is_readonly("main").map_err(open_error)? {
            let code = rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_READONLY);
            let detail = Some("the database may only be read".to_owned());
            return Err(open_error(rusqlite::Error::SqliteFailure(code, detail)));
        }
        // A file that may be written can lie in a folder that may not, where
        // `SQLite` cannot keep its journal. A write that is taken back shows it.
        let tried = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)
            .and_then(|tx| {
                let version = schema_version(&tx)?;
                tx.pragma_update(None, "user_version", version)?;
                tx.rollback()
            });
        match tried {
            // Another process is writing, so it can be written.
            Err(error) if error.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy) => {
                Ok(())
            },
            tried => tried.map_err(open_error),
        }
    }

    /// Starts a transaction that writes. It takes the write lock at once, and
    /// so waits for another process that is writing: `SQLite` does not wait
    /// when a transaction that has read first goes on to write.
    ///
    /// A store on an older schema was opened to be read, and is refused.
    fn write(&self) -> Result<Transaction<'_>, StoreError> {
        if !self.has_text {
            let code = rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_READONLY);
            let detail = Some("the store has an old schema and was opened to be read".to_owned());
            return Err(query_error(rusqlite::Error::SqliteFailure(code, detail)));
        }
        Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate).map_err(query_error)
    }

    /// The spelling `id` is stored under: `id` itself, or, for a concept URN
    /// that is not, the same URN with its hex digits in another case. `id`
    /// when neither is stored.
    pub(crate) fn stored_id(&self, id: &str) -> Result<String, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT EXISTS (SELECT 1 FROM embeddings WHERE id = ?1)")
            .map_err(query_error)?;
        let mut is_stored = |id: &str| stmt.query_row([id], |row| row.get(0)).map_err(query_error);
        if is_stored(id)? {
            return Ok(id.to_owned());
        }
        for spelling in spellings(&self.conn, id)? {
            if is_stored(&spelling)? {
                return Ok(spelling);
            }
        }
        Ok(id.to_owned())
    }

    /// A store over a database whose schema is at `version`.
    #[must_use]
    const fn at_version(conn: Connection, version: i64) -> Self {
        Self {
            conn,
            has_passages: version >= 1,
            has_text: version >= 2,
        }
    }

    /// Inserts a new embedding, or replaces the existing one for `id`.
    ///
    /// Any passages stored for `id` are removed, since they were computed
    /// from the content this call replaces; [`Self::search`] then ranks the
    /// document by `vector`. Use [`Self::upsert_document`] to store passages.
    ///
    /// `vector` is stored as a raw little-endian `f32` blob (see the module
    /// documentation). `updated_at` is stored verbatim and should be an
    /// RFC3339 UTC timestamp supplied by the caller.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::DimensionTooLarge`] if `vector` is too long to
    /// represent in the `dim` column, or [`StoreError::Query`] if the
    /// underlying `SQLite` statement fails.
    pub fn upsert(
        &self,
        id: &str,
        vector: &[f32],
        content_hash: &str,
        updated_at: &str,
    ) -> Result<(), StoreError> {
        let dim = i64::try_from(vector.len())
            .map_err(|_| StoreError::DimensionTooLarge { len: vector.len() })?;
        let blob = encode_vector(vector);

        let tx = self.write()?;
        delete_other_spellings(&tx, id)?;
        tx.execute(
            "INSERT INTO embeddings (id, dim, vector, content_hash, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
                dim = excluded.dim,
                vector = excluded.vector,
                content_hash = excluded.content_hash,
                updated_at = excluded.updated_at",
            params![id, dim, blob, content_hash, updated_at],
        )
        .map_err(query_error)?;
        tx.execute("DELETE FROM passages WHERE doc_id = ?1", [id])
            .map_err(query_error)?;
        tx.execute("DELETE FROM sections WHERE doc_id = ?1", [id])
            .map_err(query_error)?;
        // These belonged to the document this replaces.
        tx.execute(
            "UPDATE embeddings
             SET source = NULL, namespace = NULL, title = NULL, entity_type = NULL,
                 concept_type = NULL, meta_hash = NULL
             WHERE id = ?1",
            [id],
        )
        .map_err(query_error)?;
        tx.commit().map_err(query_error)
    }

    /// Stores a document's vector and its passages, replacing whatever was
    /// stored for the same id. The write is one transaction: a reader sees
    /// the document's old vectors or its new ones, never a mix.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::DimensionTooLarge`] if a vector, or the number
    /// of passages, is too large to record, or [`StoreError::Query`] if an
    /// underlying `SQLite` statement fails.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use mif_store::{DocumentVectors, PassageVector, SearchFilter, VectorStore};
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let dir = tempfile::tempdir()?;
    /// let store = VectorStore::open(&dir.path().join("vectors.db"))?;
    /// store.upsert_document(&DocumentVectors {
    ///     id: "urn:mif:doc",
    ///     vector: &[1.0, 0.0],
    ///     passages: &[
    ///         PassageVector { heading: None, vector: &[1.0, 0.0], ..Default::default() },
    ///         PassageVector { heading: Some("Scope"), vector: &[0.0, 1.0], ..Default::default() },
    ///     ],
    ///     content_hash: "h",
    ///     updated_at: "2026-01-01T00:00:00Z",
    ///     source: Some("records/doc.md"),
    ///     namespace: None,
    ///     ..Default::default()
    /// })?;
    ///
    /// let hits = store.search(&[0.1, 0.9], 10, &SearchFilter::default())?;
    /// assert_eq!(hits[0].id, "urn:mif:doc");
    /// assert_eq!(hits[0].heading.as_deref(), Some("Scope"));
    /// # Ok(())
    /// # }
    /// ```
    pub fn upsert_document(&self, document: &DocumentVectors<'_>) -> Result<(), StoreError> {
        let tx = self.write()?;
        delete_other_spellings(&tx, document.id)?;
        tx.execute(
            "INSERT INTO embeddings (id, dim, vector, content_hash, updated_at, source, namespace)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET
                dim = excluded.dim,
                vector = excluded.vector,
                content_hash = excluded.content_hash,
                updated_at = excluded.updated_at,
                source = excluded.source,
                namespace = excluded.namespace",
            params![
                document.id,
                dim_of(document.vector)?,
                encode_vector(document.vector),
                document.content_hash,
                document.updated_at,
                document.source,
                document.namespace,
            ],
        )
        .map_err(query_error)?;
        tx.execute("DELETE FROM passages WHERE doc_id = ?1", [document.id])
            .map_err(query_error)?;
        // `write` refuses a store that has no place for the text.
        write_text(&tx, document)?;
        {
            let mut insert = tx
                .prepare(
                    "INSERT INTO passages (doc_id, ord, heading, dim, vector, content_hash)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                )
                .map_err(query_error)?;
            for (ord, passage) in document.passages.iter().enumerate() {
                insert
                    .execute(params![
                        document.id,
                        index_of(ord)?,
                        passage.heading,
                        dim_of(passage.vector)?,
                        encode_vector(passage.vector),
                        document.content_hash,
                    ])
                    .map_err(query_error)?;
            }
        }
        for (ord, passage) in document.passages.iter().enumerate() {
            write_passage_text(&tx, document.id, ord, passage)?;
        }
        tx.commit().map_err(query_error)
    }

    /// Removes a document's vector and passages. Returns whether anything
    /// was stored for `id`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::Query`] if an underlying `SQLite` statement
    /// fails.
    pub fn remove(&self, id: &str) -> Result<bool, StoreError> {
        let tx = self.write()?;
        let mut removed = false;
        for spelling in spellings(&tx, id)? {
            removed |= delete_document(&tx, &spelling)?;
        }
        tx.commit().map_err(query_error)?;
        Ok(removed)
    }

    /// Everything the store holds, for [`VectorStore::remove_listed`], in
    /// ascending order of the ids.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::Query`] if the underlying `SQLite` statement
    /// fails.
    pub fn listing(&self) -> Result<Vec<ListedDocument>, StoreError> {
        self.ids()?
            .into_iter()
            .map(|id| {
                let version = version_of(&self.conn, &id)?;
                Ok(ListedDocument { id, version })
            })
            .collect()
    }

    /// Removes each document of `listed`, with its passages, in one
    /// transaction, unless it was stored again since it was listed. Returns
    /// the removed ids.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::Query`] if an underlying `SQLite` statement
    /// fails. Nothing is removed then.
    pub fn remove_listed(&self, listed: &[ListedDocument]) -> Result<Vec<String>, StoreError> {
        let tx = self.write()?;
        let mut removed = Vec::new();
        for ListedDocument { id, version } in listed {
            if version_of(&tx, id)? == *version && delete_document(&tx, id)? {
                removed.push(id.clone());
            }
        }
        tx.commit().map_err(query_error)?;
        Ok(removed)
    }

    /// Removes every document whose id is not in `keep`, with its passages,
    /// in one transaction. Returns the removed ids in ascending order.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::Query`] if an underlying `SQLite` statement
    /// fails.
    pub fn prune<S: BuildHasher>(
        &self,
        keep: &HashSet<String, S>,
    ) -> Result<Vec<String>, StoreError> {
        let tx = self.write()?;
        let stale = {
            let mut stmt = tx
                .prepare("SELECT id FROM embeddings UNION SELECT doc_id FROM passages ORDER BY 1")
                .map_err(query_error)?;
            let ids = stmt
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(query_error)?
                .collect::<Result<Vec<String>, _>>()
                .map_err(query_error)?;
            let keep: HashSet<String> = keep.iter().map(|id| mif_core::comparable_id(id)).collect();
            ids.into_iter()
                .filter(|id| !keep.contains(&mif_core::comparable_id(id)))
                .collect::<Vec<_>>()
        };
        for id in &stale {
            delete_document(&tx, id)?;
        }
        tx.commit().map_err(query_error)?;
        Ok(stale)
    }

    /// Every id the store holds anything for, in ascending order.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::Query`] if the underlying `SQLite` statement
    /// fails.
    pub fn ids(&self) -> Result<Vec<String>, StoreError> {
        let sql = if self.has_passages {
            "SELECT id FROM embeddings UNION SELECT doc_id FROM passages ORDER BY 1"
        } else {
            "SELECT id FROM embeddings ORDER BY 1"
        };
        let mut stmt = self.conn.prepare(sql).map_err(query_error)?;
        stmt.query_map([], |row| row.get::<_, String>(0))
            .map_err(query_error)?
            .collect::<Result<Vec<String>, _>>()
            .map_err(query_error)
    }

    /// Whether the store already holds `id` exactly as an ingest of content
    /// hashing to `content_hash`, read from `source`, would leave it: the
    /// document row carries that hash and that source and has current
    /// passages stored with their text. An ingest can skip such a document.
    /// A document that has only moved is not current, since its stored
    /// source is the old path. In a database that could not be upgraded
    /// (it is read-only), passages need no text to count: nothing can be
    /// written there, so there is nothing for an ingest to add.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::Query`] if the underlying `SQLite` statement
    /// fails.
    pub fn is_current(
        &self,
        id: &str,
        content_hash: &str,
        source: Option<&str>,
    ) -> Result<bool, StoreError> {
        if !self.has_passages {
            return Ok(false);
        }
        // A database that was not upgraded is not written to, so it
        // can never hold passage text: there, what the release that wrote
        // it left is as current as a document gets, and an ingest that
        // skips unchanged documents has nothing to attempt.
        let with_text = if self.has_text {
            "AND p.text_rowid IS NOT NULL"
        } else {
            ""
        };
        let current: bool = self
            .conn
            .query_row(
                &format!(
                    "SELECT EXISTS (
                         SELECT 1 FROM embeddings e
                         JOIN passages p ON p.doc_id = e.id AND p.content_hash = e.content_hash
                         WHERE e.id = ?1 AND e.content_hash = ?2 AND e.source IS ?3 {with_text}
                     )"
                ),
                params![id, content_hash, source],
                |row| row.get(0),
            )
            .map_err(query_error)?;
        // An earlier release could store one concept under two spellings. The
        // next ingest leaves one, so there is something for it to do.
        if !current || !self.has_text || !mif_core::is_concept_urn(id) {
            return Ok(current);
        }
        let rows: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM embeddings WHERE substr(id, 1, 8) = 'urn:mif:' AND lower(id) = ?1",
                [mif_core::comparable_id(id)],
                |row| row.get(0),
            )
            .map_err(query_error)?;
        Ok(rows == 1)
    }

    /// How much of the store is stored as passages.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::Query`] if the underlying `SQLite` statement
    /// fails.
    pub fn passage_stats(&self) -> Result<PassageStats, StoreError> {
        if !self.has_passages {
            let count = self.count()?;
            return Ok(PassageStats {
                passage_count: 0,
                documents_without_passages: count,
                documents_without_text: count,
            });
        }
        let with_text = if self.has_text {
            "COUNT(DISTINCT CASE WHEN p.text_rowid IS NOT NULL THEN p.doc_id END)"
        } else {
            "0"
        };
        let sql = format!(
            "SELECT COUNT(p.doc_id), COUNT(DISTINCT e.id), COUNT(DISTINCT p.doc_id), {with_text}
             FROM embeddings e
             LEFT JOIN passages p ON p.doc_id = e.id AND p.content_hash = e.content_hash"
        );
        let (passages, documents, with_passages, with_text): (i64, i64, i64, i64) = self
            .conn
            .query_row(&sql, [], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .map_err(query_error)?;
        // Each is a COUNT, and neither subset outnumbers the documents, so
        // these narrowings are always exact.
        #[allow(clippy::cast_sign_loss)]
        let stats = PassageStats {
            passage_count: passages as u64,
            documents_without_passages: (documents - with_passages) as u64,
            documents_without_text: (documents - with_text) as u64,
        };
        Ok(stats)
    }

    /// Ranks stored documents against `query`, each by the cosine
    /// similarity of its best-matching passage, returning the top `limit`
    /// in descending score order (ties in ascending id order).
    ///
    /// A document stored without passages is scored on its document vector.
    /// Only documents passing `filter` are scored, and a vector whose score
    /// is not a finite number (it holds a `NaN`) is skipped. Like
    /// [`Self::top_k_similar`], this is brute-force, skips vectors whose
    /// dimensionality differs from the query's, and aborts on a vector
    /// whose stored length does not match its `dim` column.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::CorruptDimension`] if a row's `dim` column does
    /// not fit a [`usize`], [`StoreError::VectorBlobMismatch`] if a row's
    /// decoded vector length does not match its `dim` column, or
    /// [`StoreError::Query`] if the underlying `SQLite` statement fails.
    pub fn search(
        &self,
        query: &[f32],
        limit: usize,
        filter: &SearchFilter,
    ) -> Result<Vec<SearchMatch>, StoreError> {
        self.query(&SearchQuery {
            vector: query,
            text: "",
            mode: SearchMode::Semantic,
            limit,
            filter,
        })
    }

    /// Looks up the embedding stored for `id`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::CorruptDimension`] if the stored `dim` value
    /// does not fit in a [`usize`], [`StoreError::VectorBlobMismatch`] if the
    /// decoded `vector` blob's component count does not match `dim`, or
    /// [`StoreError::Query`] if the underlying `SQLite` statement fails.
    pub fn get(&self, id: &str) -> Result<Option<StoredVector>, StoreError> {
        let id = self.stored_id(id)?;
        let id = id.as_str();
        let mut stmt = self
            .conn
            .prepare("SELECT dim, vector, content_hash, updated_at FROM embeddings WHERE id = ?1")
            .map_err(|source| StoreError::Query { source })?;

        let row = stmt
            .query_row([id], |row| {
                let dim_raw: i64 = row.get(0)?;
                let blob: Vec<u8> = row.get(1)?;
                let content_hash: String = row.get(2)?;
                let updated_at: String = row.get(3)?;
                Ok((dim_raw, blob, content_hash, updated_at))
            })
            .optional()
            .map_err(|source| StoreError::Query { source })?;

        row.map(|(dim_raw, blob, content_hash, updated_at)| {
            let dim = usize::try_from(dim_raw)
                .map_err(|_| StoreError::CorruptDimension { value: dim_raw })?;
            let vector = decode_vector(&blob);
            if vector.len() != dim {
                return Err(StoreError::VectorBlobMismatch {
                    id: id.to_string(),
                    expected_dim: dim,
                    actual_len: vector.len(),
                });
            }
            Ok(StoredVector {
                dim,
                vector,
                content_hash,
                updated_at,
            })
        })
        .transpose()
    }

    /// Where the document `id` was ingested from and what it is called, or
    /// `None` if no such document is stored. A ranking such as
    /// [`Self::top_k_similar`] gives ids alone; this names them.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::Query`] if the underlying `SQLite` statement
    /// fails.
    pub fn origin(&self, id: &str) -> Result<Option<DocumentOrigin>, StoreError> {
        let id = self.stored_id(id)?;
        // A title is kept with the hash of the content it was read from; a
        // release that predates titles rewrites the content and leaves the
        // title behind, so one that no longer matches is not reported.
        let sql = if self.has_text {
            "SELECT source, CASE WHEN meta_hash = content_hash THEN title END
             FROM embeddings WHERE id = ?1"
        } else if self.has_passages {
            "SELECT source, NULL FROM embeddings WHERE id = ?1"
        } else {
            "SELECT NULL, NULL FROM embeddings WHERE id = ?1"
        };
        self.conn
            .query_row(sql, [&id], |row| {
                Ok(DocumentOrigin {
                    source: row.get(0)?,
                    title: row.get(1)?,
                })
            })
            .optional()
            .map_err(query_error)
    }

    /// The other file that an ingest of `file` as `id` replaces the stored
    /// copy of. `None` when `id` is not stored, was stored from `file`, or was
    /// stored from a file that is gone or no longer holds that id: then the
    /// document has moved. `path` is the store's own, and `id_in` reads the
    /// id of the document in a file.
    ///
    /// A source is recorded relative to a folder (see [`document_source`]), so
    /// in a store that several projects share, a file of another project is
    /// not found, and the answer is `None`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::Query`] if the underlying `SQLite` statement
    /// fails.
    pub fn replaces(
        &self,
        path: &Path,
        id: &str,
        file: &Path,
        id_in: impl Fn(&Path) -> Option<String>,
    ) -> Result<Option<PathBuf>, StoreError> {
        let own = document_source(path, file);
        let file = file.canonicalize().ok();
        let wanted = mif_core::comparable_id(id);
        // An ingest replaces what is stored under every spelling of the id.
        for spelling in spellings(&self.conn, id)? {
            let source = self.origin(&spelling)?.and_then(|origin| origin.source);
            let Some(source) = source.filter(|source| *source != own) else {
                continue;
            };
            let other = source_bases(path)
                .map(|base| base.join(&source))
                .find(|other| {
                    other.canonicalize().ok() != file
                        && id_in(other).is_some_and(|id| mif_core::comparable_id(&id) == wanted)
                });
            if other.is_some() {
                return Ok(other);
            }
        }
        Ok(None)
    }

    /// Returns the total number of embeddings in the store.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::Query`] if the underlying `SQLite` statement
    /// fails.
    pub fn count(&self) -> Result<u64, StoreError> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM embeddings", [], |row| row.get(0))
            .map_err(|source| StoreError::Query { source })?;

        // COUNT(*) is never negative, so this narrowing is always exact.
        #[allow(clippy::cast_sign_loss)]
        let count = count as u64;
        Ok(count)
    }

    /// Summary statistics over the store's contents.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::Query`] if the underlying `SQLite` statement
    /// fails, or [`StoreError::CorruptDimension`] if the sampled row's `dim`
    /// column does not fit a [`usize`].
    pub fn stats(&self) -> Result<CorpusStats, StoreError> {
        let count = self.count()?;
        let dim_raw: Option<i64> = self
            .conn
            .query_row("SELECT dim FROM embeddings LIMIT 1", [], |row| row.get(0))
            .optional()
            .map_err(|source| StoreError::Query { source })?;
        let dim = dim_raw
            .map(|value| usize::try_from(value).map_err(|_| StoreError::CorruptDimension { value }))
            .transpose()?;
        Ok(CorpusStats { count, dim })
    }

    /// Ranks every stored embedding against `query` by cosine similarity,
    /// returning the top `limit` matches in descending score order.
    ///
    /// Brute-force: decodes and scores every row in the store. At the
    /// corpus sizes this crate targets (a few thousand rows), this is
    /// simpler and fast enough that no approximate-nearest-neighbor index
    /// is warranted. Rows whose `dim` differs from `query.len()` are
    /// skipped (an incomparable embedding space, e.g. after a model
    /// change — not data corruption), as are rows whose score is not a
    /// finite number (a vector holding a `NaN`); rows whose decoded vector length
    /// does not match their own `dim` column are data corruption and abort
    /// the query with [`StoreError::VectorBlobMismatch`], matching
    /// [`Self::get`]'s behavior, rather than silently skipping them.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::CorruptDimension`] if a row's `dim` column does
    /// not fit a [`usize`], [`StoreError::VectorBlobMismatch`] if a row's
    /// decoded vector length does not match its `dim` column, or
    /// [`StoreError::Query`] if the underlying `SQLite` statement fails.
    pub fn top_k_similar(
        &self,
        query: &[f32],
        limit: usize,
    ) -> Result<Vec<SimilarityMatch>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, dim, vector FROM embeddings")
            .map_err(|source| StoreError::Query { source })?;

        let rows = stmt
            .query_map([], |row| {
                let id: String = row.get(0)?;
                let dim_raw: i64 = row.get(1)?;
                let blob: Vec<u8> = row.get(2)?;
                Ok((id, dim_raw, blob))
            })
            .map_err(|source| StoreError::Query { source })?;

        let query_norm = norm(query);
        let mut matches = Vec::new();
        for row in rows {
            let (id, dim_raw, blob) = row.map_err(|source| StoreError::Query { source })?;
            let dim = usize::try_from(dim_raw)
                .map_err(|_| StoreError::CorruptDimension { value: dim_raw })?;
            let vector = decode_vector(&blob);
            if vector.len() != dim {
                return Err(StoreError::VectorBlobMismatch {
                    id,
                    expected_dim: dim,
                    actual_len: vector.len(),
                });
            }
            if dim != query.len() {
                continue;
            }
            let score = cosine_similarity(query, &vector, query_norm);
            if !score.is_finite() {
                continue;
            }
            matches.push(SimilarityMatch { id, score });
        }

        matches.sort_by(|a, b| b.score.total_cmp(&a.score));
        matches.truncate(limit);
        Ok(matches)
    }
}

/// Ranks every stored embedding across multiple [`VectorStore`] roots
/// against `query` by cosine similarity, returning the top `limit` matches
/// in descending score order.
///
/// Each root is opened via [`VectorStore::open_existing`] and queried independently
/// with [`VectorStore::top_k_similar`] (itself asked for the same `limit`,
/// which is always enough: any row in the true top `limit` across every
/// root must also be in its own root's top `limit`, so truncating per root
/// before merging never drops a genuine match), then every root's matches
/// are merged, re-sorted by score, and truncated to `limit` again.
///
/// **Failure policy: fails closed.** The first root that fails to open or
/// query aborts the whole call with that root's [`StoreError`] — the same
/// behavior a single-root caller gets from [`VectorStore::open_existing`] or
/// [`VectorStore::top_k_similar`] directly, just applied per root instead of
/// once. The one exception is a not-yet-used root (its parent directory
/// exists, and nothing was ingested there yet): it counts as empty, and is
/// not created. [`StoreError::MissingParentDir`] is not skipped: it only
/// fires when the parent directory itself
/// is missing, which signals a genuine misconfiguration (e.g. a central
/// root's expected directory was never created at all) that a caller is
/// better served seeing than having silently ignored.
///
/// # Errors
///
/// Returns the first failure encountered opening or querying any root, in
/// the order `roots` was given: an open failure ([`StoreError::Open`]/[`StoreError::StoreNotFound`]/
/// [`StoreError::MissingParentDir`]) is returned as-is; a query failure is
/// wrapped in [`StoreError::RootFailure`] naming the root, since the
/// wrapped variant (e.g. [`StoreError::Query`]) carries no path of its own.
///
/// # Examples
///
/// ```rust
/// use mif_store::{VectorStore, multi_root_top_k_similar};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let dir_a = tempfile::tempdir()?;
/// let dir_b = tempfile::tempdir()?;
/// let root_a = dir_a.path().join("vectors.db");
/// let root_b = dir_b.path().join("vectors.db");
///
/// VectorStore::open(&root_a)?.upsert("a-doc", &[1.0, 0.0], "h", "t")?;
/// VectorStore::open(&root_b)?.upsert("b-doc", &[0.0, 1.0], "h", "t")?;
///
/// let matches = multi_root_top_k_similar(&[root_a.clone(), root_b.clone()], &[1.0, 0.0], 10)?;
/// assert_eq!(matches[0].id, "a-doc");
/// assert_eq!(matches[0].root, root_a);
/// # Ok(())
/// # }
/// ```
pub fn multi_root_top_k_similar(
    roots: &[PathBuf],
    query: &[f32],
    limit: usize,
) -> Result<Vec<RootedMatch>, StoreError> {
    let mut matches = Vec::new();
    for root in roots {
        let Some(store) = open_root(root)? else {
            continue;
        };
        matches.extend(
            wrap_root_error(root, store.top_k_similar(query, limit))?
                .into_iter()
                .map(|m| RootedMatch {
                    id: m.id,
                    score: m.score,
                    root: root.clone(),
                }),
        );
    }
    matches.sort_by(|a, b| b.score.total_cmp(&a.score));
    matches.truncate(limit);
    Ok(matches)
}

/// Runs [`VectorStore::search`] over multiple [`VectorStore`] roots,
/// returning the top `limit` documents across all of them in descending
/// score order.
///
/// Each root is asked for its own top `limit`, which is always enough: a
/// root returns one row per document, so any document in the true top
/// `limit` across every root is also in its own root's top `limit`. A
/// document stored in two roots appears once per root, each with its root.
/// Follows the same fail-closed policy as [`multi_root_top_k_similar`].
///
/// # Errors
///
/// Returns the first failure encountered opening or querying any root, as
/// [`multi_root_top_k_similar`] does.
///
/// # Examples
///
/// ```rust
/// use mif_store::{SearchFilter, VectorStore, multi_root_search};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let dir_a = tempfile::tempdir()?;
/// let dir_b = tempfile::tempdir()?;
/// let root_a = dir_a.path().join("vectors.db");
/// let root_b = dir_b.path().join("vectors.db");
///
/// VectorStore::open(&root_a)?.upsert("a-doc", &[1.0, 0.0], "h", "t")?;
/// VectorStore::open(&root_b)?.upsert("b-doc", &[0.0, 1.0], "h", "t")?;
///
/// let roots = [root_a, root_b.clone()];
/// let matches = multi_root_search(&roots, &[0.0, 1.0], 10, &SearchFilter::default())?;
/// assert_eq!(matches[0].document.id, "b-doc");
/// assert_eq!(matches[0].root, root_b);
/// # Ok(())
/// # }
/// ```
pub fn multi_root_search(
    roots: &[PathBuf],
    query: &[f32],
    limit: usize,
    filter: &SearchFilter,
) -> Result<Vec<RootedSearchMatch>, StoreError> {
    multi_root_query(
        roots,
        &SearchQuery {
            vector: query,
            text: "",
            mode: SearchMode::Semantic,
            limit,
            filter,
        },
    )
}

/// Looks up the embedding stored for `id` across multiple [`VectorStore`]
/// roots, returning the first root (in `roots` order) that has it, paired
/// with which root it came from.
///
/// Follows the same fail-closed policy as [`multi_root_top_k_similar`]: a
/// root that fails to open or query aborts the call, and a not-yet-used
/// root (missing database file but present parent directory) counts as
/// empty rather than erroring, and is not created.
///
/// # Errors
///
/// Returns the first failure encountered opening or querying any root, in
/// the order `roots` was given: an open failure ([`StoreError::Open`]/[`StoreError::StoreNotFound`]/
/// [`StoreError::MissingParentDir`]) is returned as-is; a query failure is
/// wrapped in [`StoreError::RootFailure`] naming the root, since the
/// wrapped variant (e.g. [`StoreError::Query`]) carries no path of its own.
///
/// # Examples
///
/// ```rust
/// use mif_store::{VectorStore, multi_root_get};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let dir_a = tempfile::tempdir()?;
/// let dir_b = tempfile::tempdir()?;
/// let root_a = dir_a.path().join("vectors.db");
/// let root_b = dir_b.path().join("vectors.db");
///
/// VectorStore::open(&root_b)?.upsert("only-in-b", &[1.0, 0.0], "h", "t")?;
///
/// let found = multi_root_get(&[root_a, root_b.clone()], "only-in-b")?;
/// let (root, stored) = found.expect("row exists in root_b");
/// assert_eq!(root, root_b);
/// assert_eq!(stored.vector, vec![1.0, 0.0]);
/// # Ok(())
/// # }
/// ```
pub fn multi_root_get(
    roots: &[PathBuf],
    id: &str,
) -> Result<Option<(PathBuf, StoredVector)>, StoreError> {
    for root in roots {
        let Some(store) = open_root(root)? else {
            continue;
        };
        if let Some(stored) = wrap_root_error(root, store.get(id))? {
            return Ok(Some((root.clone(), stored)));
        }
    }
    Ok(None)
}

/// Summary statistics over multiple [`VectorStore`] roots.
///
/// Follows the same fail-closed policy as [`multi_root_top_k_similar`].
///
/// # Errors
///
/// Returns the first failure encountered opening or querying any root, in
/// the order `roots` was given: an open failure ([`StoreError::Open`]/[`StoreError::StoreNotFound`]/
/// [`StoreError::MissingParentDir`]) is returned as-is; a query failure is
/// wrapped in [`StoreError::RootFailure`] naming the root, since the
/// wrapped variant (e.g. [`StoreError::Query`]) carries no path of its own.
///
/// # Examples
///
/// ```rust
/// use mif_store::{VectorStore, multi_root_stats};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let dir_a = tempfile::tempdir()?;
/// let dir_b = tempfile::tempdir()?;
/// let root_a = dir_a.path().join("vectors.db");
/// let root_b = dir_b.path().join("vectors.db");
///
/// VectorStore::open(&root_a)?.upsert("a-doc", &[1.0, 0.0], "h", "t")?;
/// VectorStore::open(&root_b)?.upsert("b-doc", &[1.0, 0.0, 0.0], "h", "t")?;
///
/// let stats = multi_root_stats(&[root_a, root_b])?;
/// assert_eq!(stats.total_count, 2);
/// assert_eq!(stats.per_root.len(), 2);
/// # Ok(())
/// # }
/// ```
pub fn multi_root_stats(roots: &[PathBuf]) -> Result<MultiRootStats, StoreError> {
    let mut per_root = Vec::with_capacity(roots.len());
    let mut total_count: u64 = 0;
    for root in roots {
        let stats = match open_root(root)? {
            Some(store) => wrap_root_error(root, store.stats())?,
            None => CorpusStats {
                count: 0,
                dim: None,
            },
        };
        total_count = total_count.saturating_add(stats.count);
        per_root.push((root.clone(), stats));
    }
    Ok(MultiRootStats {
        per_root,
        total_count,
    })
}

/// Opens one root of a multi-root read: `None` when there is no file, or one
/// with nothing in it, which counts as empty. A file that is something else,
/// or that may not be looked at, is an error.
fn open_root(root: &Path) -> Result<Option<VectorStore>, StoreError> {
    match VectorStore::open_existing(root) {
        Ok(store) => Ok(Some(store)),
        Err(StoreError::StoreNotFound { .. }) if holds_nothing(root) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Whether each of `roots` can be read by a multi-root operation, for a
/// caller that has much work to do before that. One that is not there counts
/// as empty.
///
/// # Errors
///
/// Returns the first failure to open one, as [`multi_root_query`] does.
///
/// # Examples
///
/// ```rust
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let dir = tempfile::tempdir()?;
/// mif_store::check_roots(&[dir.path().join("none.db")])?;
/// let mistyped = dir.path().join("typo").join("shared.db");
/// assert!(mif_store::check_roots(&[mistyped]).is_err());
/// # Ok(())
/// # }
/// ```
pub fn check_roots(roots: &[PathBuf]) -> Result<(), StoreError> {
    roots.iter().try_for_each(|root| open_root(root).map(drop))
}

/// Whether there is no file at `path`, or an empty one.
#[must_use]
fn holds_nothing(path: &Path) -> bool {
    std::fs::metadata(path).map_or_else(
        |error| error.kind() == std::io::ErrorKind::NotFound,
        |file| file.len() == 0,
    )
}

/// Refuses an empty database path, and one whose parent directory does not
/// exist.
fn check_parent(path: &Path) -> Result<(), StoreError> {
    // `SQLite` opens a database of its own for it, and drops that at the end.
    if path.as_os_str().is_empty() {
        let code = rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN);
        let detail = Some("the path of the store is empty".to_owned());
        return Err(StoreError::Open {
            path: String::new(),
            source: rusqlite::Error::SqliteFailure(code, detail),
        });
    }
    match path.parent() {
        Some(parent)
            if !parent.as_os_str().is_empty() && matches!(parent.try_exists(), Ok(false)) =>
        {
            Err(StoreError::MissingParentDir {
                path: parent.display().to_string(),
            })
        },
        _ => Ok(()),
    }
}

/// Wraps a [`VectorStore`] query's error (e.g. [`StoreError::Query`], which
/// carries no path of its own) in [`StoreError::RootFailure`] naming `root`,
/// so a multi-root query failure is as diagnosable as a single-root one.
/// The errors of `VectorStore::open_existing` ([`StoreError::Open`],
/// [`StoreError::MissingParentDir`] and [`StoreError::StoreNotFound`])
/// already carry their path and are left
/// unwrapped — this only covers the class of error that doesn't.
fn wrap_root_error<T>(root: &Path, result: Result<T, StoreError>) -> Result<T, StoreError> {
    result.map_err(|source| StoreError::RootFailure {
        root: root.display().to_string(),
        source: Box::new(source),
    })
}

/// The source to record for a document read from `file` and stored in the
/// database at `db_path`, for [`DocumentVectors::source`].
///
/// The path is relative, with `/` separators, to the first of these the
/// file is beneath: the directory that holds the database's own directory
/// (for `vault/.mif/vectors.db`, that is `vault`), then the current
/// directory. A file beneath neither keeps its absolute path. The same
/// document therefore gets the same source whichever directory the process
/// that ingests it runs in, as long as the store sits inside the tree it
/// indexes, and [`SearchFilter::source_prefix`] can be written relative to
/// that tree.
///
/// # Examples
///
/// ```rust
/// use mif_store::document_source;
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let vault = tempfile::tempdir()?;
/// std::fs::create_dir_all(vault.path().join(".mif"))?;
/// std::fs::create_dir_all(vault.path().join("records"))?;
/// let file = vault.path().join("records").join("a.md");
/// std::fs::write(&file, "text")?;
///
/// let db_path = vault.path().join(".mif").join("vectors.db");
/// assert_eq!(document_source(&db_path, &file), "records/a.md");
/// # Ok(())
/// # }
/// ```
#[must_use]
pub fn document_source(db_path: &Path, file: &Path) -> String {
    let absolute = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    let relative = source_bases(db_path)
        .find_map(|base| absolute.strip_prefix(base).ok().map(Path::to_path_buf));
    let source = relative.unwrap_or(absolute).display().to_string();
    if cfg!(windows) {
        source.replace('\\', "/")
    } else {
        source
    }
}

/// The folders a source may be relative to, in the order they are tried (see
/// [`document_source`]).
pub fn source_bases(db_path: &Path) -> impl Iterator<Item = PathBuf> {
    // The folder above `..` is not the one its path says.
    let folder = db_path.parent().map(|folder| {
        if folder.ends_with("..") {
            folder
                .canonicalize()
                .unwrap_or_else(|_| folder.to_path_buf())
        } else {
            folder.to_path_buf()
        }
    });
    let store_base = folder.as_deref().and_then(Path::parent).map(|base| {
        if base.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            base.to_path_buf()
        }
    });
    store_base
        .into_iter()
        .chain(std::env::current_dir().ok())
        .filter_map(|base| std::fs::canonicalize(base).ok())
}

/// `path` as `SQLite` takes for the name of a file. One that starts with
/// `file:` it would read as an address, and open a file of another name.
/// `:memory:` it would keep in memory, and lose.
#[must_use]
fn plain(path: &Path) -> PathBuf {
    let name = path.as_os_str().as_encoded_bytes();
    if name.starts_with(b"file:") || name.starts_with(b":") {
        Path::new(".").join(path)
    } else {
        path.to_path_buf()
    }
}

/// Puts the project's `own` store first, as an empty one if it is not among
/// the stores that were read. For the statistics of several stores, which
/// have to say that nothing is stored for the project.
pub fn own_store_first(per_root: &mut Vec<(PathBuf, CorpusStats)>, own: &Path) {
    let is_own =
        |path: &PathBuf| mif_core::distinct_files(vec![own.to_path_buf(), path.clone()]).len() == 1;
    let at = per_root.iter().position(|(path, _)| is_own(path));
    let empty = CorpusStats {
        count: 0,
        dim: None,
    };
    let entry = at.map_or_else(|| (own.to_path_buf(), empty), |at| per_root.remove(at));
    per_root.insert(0, entry);
}

/// The hash and the time that the document `id` was stored with.
fn version_of(conn: &Connection, id: &str) -> Result<Version, StoreError> {
    conn.query_row(
        "SELECT content_hash, updated_at FROM embeddings WHERE id = ?1",
        [id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
    .map_err(query_error)
}

/// Whether the database holds a vector store: an `embeddings` table with the
/// columns every release has given it. Other programs have a table of that
/// name too.
fn is_store(conn: &Connection) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT COUNT(*) = 4 FROM pragma_table_info('embeddings')
         WHERE name IN ('id', 'dim', 'vector', 'content_hash')",
        [],
        |row| row.get(0),
    )
}

/// Whether the database holds any table.
fn has_tables(conn: &Connection) -> rusqlite::Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table')";
    conn.query_row(sql, [], |row| row.get(0))
}

/// Brings a database's schema up to [`SCHEMA_VERSION`].
fn migrate(conn: &mut Connection) -> rusqlite::Result<()> {
    if schema_version(conn)? >= SCHEMA_VERSION {
        return Ok(());
    }
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    // Another process may have upgraded the database between the check
    // above and this transaction taking the write lock.
    let version = schema_version(&tx)?;
    if version < 1 {
        tx.execute_batch(MIGRATE_V1_SQL)?;
    }
    if version < 2 {
        tx.execute_batch(MIGRATE_V2_SQL)?;
    }
    if version < SCHEMA_VERSION {
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    }
    tx.commit()
}

/// Whether a `SQLite` failure means the database cannot be written.
#[must_use]
fn is_read_only(error: &rusqlite::Error) -> bool {
    matches!(
        error,
        rusqlite::Error::SqliteFailure(failure, _)
            if failure.code == rusqlite::ErrorCode::ReadOnly
    )
}

/// The schema version recorded in the database.
fn schema_version(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("PRAGMA user_version", [], |row| row.get(0))
}

/// Wraps a `SQLite` failure as [`StoreError::Query`].
#[must_use]
const fn query_error(source: rusqlite::Error) -> StoreError {
    StoreError::Query { source }
}

/// The spellings `id` may be stored under, itself first: those of
/// [`mif_core::id_spellings`], and any other mix of cases that is stored.
fn spellings(conn: &Connection, id: &str) -> Result<Vec<String>, StoreError> {
    let mut spellings = mif_core::id_spellings(id);
    if mif_core::is_concept_urn(id) {
        let mut stmt = conn
            .prepare(
                "SELECT id FROM embeddings WHERE substr(id, 1, 8) = 'urn:mif:' AND lower(id) = ?1",
            )
            .map_err(query_error)?;
        let stored = stmt
            .query_map([mif_core::comparable_id(id)], |row| row.get(0))
            .map_err(query_error)?;
        for spelling in stored {
            let spelling: String = spelling.map_err(query_error)?;
            if !spellings.contains(&spelling) {
                spellings.push(spelling);
            }
        }
    }
    Ok(spellings)
}

/// Deletes what is stored under another spelling of `id`, which names the
/// same concept, so that a store holds one document per concept.
fn delete_other_spellings(conn: &Connection, id: &str) -> Result<(), StoreError> {
    for spelling in spellings(conn, id)?.iter().skip(1) {
        delete_document(conn, spelling)?;
    }
    Ok(())
}

/// Deletes a document's row and passages, reporting whether either existed.
fn delete_document(conn: &Connection, id: &str) -> Result<bool, StoreError> {
    let passages = conn
        .execute("DELETE FROM passages WHERE doc_id = ?1", [id])
        .map_err(query_error)?;
    let documents = conn
        .execute("DELETE FROM embeddings WHERE id = ?1", [id])
        .map_err(query_error)?;
    Ok(passages + documents > 0)
}

/// Stores a document's title, types, and sections, replacing its old
/// sections.
fn write_text(conn: &Connection, document: &DocumentVectors<'_>) -> Result<(), StoreError> {
    conn.execute(
        "UPDATE embeddings
         SET title = ?2, entity_type = ?3, concept_type = ?4, meta_hash = ?5
         WHERE id = ?1",
        params![
            document.id,
            document.title,
            document.entity_type,
            document.concept_type,
            document.content_hash,
        ],
    )
    .map_err(query_error)?;
    conn.execute("DELETE FROM sections WHERE doc_id = ?1", [document.id])
        .map_err(query_error)?;
    let mut insert = conn
        .prepare(
            "INSERT INTO sections
                (doc_id, ord, heading, text, start_char, end_char, start_line, end_line,
                 content_hash)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )
        .map_err(query_error)?;
    for (ord, section) in document.sections.iter().enumerate() {
        insert
            .execute(params![
                document.id,
                index_of(ord)?,
                section.heading,
                section.text,
                index_of(section.span.start_char)?,
                index_of(section.span.end_char)?,
                index_of(section.span.start_line)?,
                index_of(section.span.end_line)?,
                document.content_hash,
            ])
            .map_err(query_error)?;
    }
    Ok(())
}

/// Stores the text, span, and section of the passage just inserted as
/// `ord` of `id`.
fn write_passage_text(
    conn: &Connection,
    id: &str,
    ord: usize,
    passage: &PassageVector<'_>,
) -> Result<(), StoreError> {
    let text_rowid = match passage.text {
        Some(text) => {
            conn.execute("INSERT INTO passage_text (text) VALUES (?1)", [text])
                .map_err(query_error)?;
            Some(conn.last_insert_rowid())
        },
        None => None,
    };
    let span = passage.span;
    let part = |value: Option<usize>| value.map(index_of).transpose();
    conn.execute(
        "UPDATE passages
         SET text_rowid = ?3, section = ?4, start_char = ?5, end_char = ?6, start_line = ?7,
             end_line = ?8
         WHERE doc_id = ?1 AND ord = ?2",
        params![
            id,
            index_of(ord)?,
            text_rowid,
            part(passage.section)?,
            part(span.map(|span| span.start_char))?,
            part(span.map(|span| span.end_char))?,
            part(span.map(|span| span.start_line))?,
            part(span.map(|span| span.end_line))?,
        ],
    )
    .map_err(query_error)?;
    Ok(())
}

/// A position or an offset as an integer column stores it.
fn index_of(value: usize) -> Result<i64, StoreError> {
    i64::try_from(value).map_err(|_| StoreError::DimensionTooLarge { len: value })
}

/// A vector's length as the `dim` column stores it.
fn dim_of(vector: &[f32]) -> Result<i64, StoreError> {
    i64::try_from(vector.len()).map_err(|_| StoreError::DimensionTooLarge { len: vector.len() })
}

/// Decodes a stored vector, checking it against its `dim` column.
fn checked_vector(id: &str, dim_raw: i64, blob: &[u8]) -> Result<Vec<f32>, StoreError> {
    let dim =
        usize::try_from(dim_raw).map_err(|_| StoreError::CorruptDimension { value: dim_raw })?;
    let vector = decode_vector(blob);
    if vector.len() != dim {
        return Err(StoreError::VectorBlobMismatch {
            id: id.to_string(),
            expected_dim: dim,
            actual_len: vector.len(),
        });
    }
    Ok(vector)
}

/// The Euclidean norm of `vector`.
#[must_use]
fn norm(vector: &[f32]) -> f32 {
    vector
        .iter()
        .map(|component| component * component)
        .sum::<f32>()
        .sqrt()
}

/// Cosine similarity between `a` and `b`, given `a`'s precomputed norm.
/// Returns `0.0` if either vector is the zero vector (cosine similarity is
/// undefined there; treating it as "no similarity" is safer than dividing
/// by zero).
#[must_use]
fn cosine_similarity(a: &[f32], b: &[f32], a_norm: f32) -> f32 {
    let b_norm = norm(b);
    if a_norm == 0.0 || b_norm == 0.0 {
        return 0.0;
    }
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    dot / (a_norm * b_norm)
}

/// Encodes `vector` as a little-endian `f32` blob (see the module
/// documentation for the exact layout).
#[must_use]
fn encode_vector(vector: &[f32]) -> Vec<u8> {
    vector
        .iter()
        .flat_map(|component| component.to_le_bytes())
        .collect()
}

/// Decodes a little-endian `f32` blob produced by [`encode_vector`].
///
/// Any trailing bytes that do not form a complete 4-byte component are
/// dropped, since this crate never writes such a blob itself.
#[must_use]
fn decode_vector(bytes: &[u8]) -> Vec<f32> {
    let (chunks, _remainder) = bytes.as_chunks::<4>();
    chunks
        .iter()
        .map(|chunk| f32::from_le_bytes(*chunk))
        .collect()
}

#[cfg(test)]
mod tests {
    use mif_problem::ToProblem;

    use super::*;

    fn open_temp_store() -> (tempfile::TempDir, VectorStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = VectorStore::open(&dir.path().join("vectors.db")).unwrap();
        (dir, store)
    }

    #[test]
    fn open_creates_the_schema_on_a_fresh_path() {
        let (_dir, store) = open_temp_store();
        assert_eq!(store.count().unwrap(), 0);
    }

    #[test]
    fn upsert_then_get_round_trips_a_vector_exactly() {
        let (_dir, store) = open_temp_store();
        let vector = vec![1.0_f32, -2.5, f32::MIN_POSITIVE, 0.1, 12_345.679];

        store
            .upsert("doc-1", &vector, "hash-1", "2026-07-02T00:00:00Z")
            .unwrap();

        let stored = store.get("doc-1").unwrap().unwrap();
        assert_eq!(stored.dim, vector.len());
        assert_eq!(stored.vector, vector);
        assert_eq!(stored.content_hash, "hash-1");
        assert_eq!(stored.updated_at, "2026-07-02T00:00:00Z");
    }

    #[test]
    fn upsert_twice_with_the_same_id_updates_rather_than_duplicates() {
        let (_dir, store) = open_temp_store();

        store
            .upsert("doc-1", &[1.0, 2.0], "hash-1", "2026-07-02T00:00:00Z")
            .unwrap();
        store
            .upsert("doc-1", &[3.0, 4.0, 5.0], "hash-2", "2026-07-02T00:01:00Z")
            .unwrap();

        assert_eq!(store.count().unwrap(), 1);
        let stored = store.get("doc-1").unwrap().unwrap();
        assert_eq!(stored.vector, vec![3.0, 4.0, 5.0]);
        assert_eq!(stored.content_hash, "hash-2");
        assert_eq!(stored.updated_at, "2026-07-02T00:01:00Z");
    }

    #[test]
    fn get_on_a_missing_id_returns_none() {
        let (_dir, store) = open_temp_store();
        assert_eq!(store.get("missing").unwrap(), None);
    }

    #[test]
    fn count_on_an_empty_store_returns_zero() {
        let (_dir, store) = open_temp_store();
        assert_eq!(store.count().unwrap(), 0);
    }

    #[test]
    fn get_reports_vector_blob_mismatch_instead_of_a_silently_truncated_vector() {
        let (_dir, store) = open_temp_store();

        // Simulate external corruption `upsert` itself can never produce:
        // the `dim` column claims 4 components (16 bytes), but the blob is
        // 13 bytes — not a multiple of 4, and short of the claimed length.
        // `decode_vector`'s `as_chunks::<4>()` silently drops the trailing
        // partial component, decoding only 3 floats; `get()` must reject
        // this rather than return a silently wrong-length vector.
        let mut malformed_blob = encode_vector(&[1.0_f32, 2.0, 3.0]);
        malformed_blob.push(0xFF);
        store
            .conn
            .execute(
                "INSERT INTO embeddings (id, dim, vector, content_hash, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    "corrupt-1",
                    4_i64,
                    malformed_blob,
                    "hash-1",
                    "2026-07-02T00:00:00Z"
                ],
            )
            .unwrap();

        let error = store.get("corrupt-1").unwrap_err();
        assert!(matches!(
            error,
            StoreError::VectorBlobMismatch { ref id, expected_dim: 4, actual_len: 3 }
                if id == "corrupt-1"
        ));
    }

    #[test]
    fn top_k_similar_ranks_the_closest_vector_first() {
        let (_dir, store) = open_temp_store();
        store.upsert("same", &[1.0, 0.0], "h", "t").unwrap();
        store.upsert("orthogonal", &[0.0, 1.0], "h", "t").unwrap();
        store.upsert("opposite", &[-1.0, 0.0], "h", "t").unwrap();

        let matches = store.top_k_similar(&[1.0, 0.0], 10).unwrap();
        let ids: Vec<&str> = matches.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["same", "orthogonal", "opposite"]);
        assert!((matches[0].score - 1.0).abs() < 1e-6);
        assert!((matches[1].score - 0.0).abs() < 1e-6);
        assert!((matches[2].score - (-1.0)).abs() < 1e-6);
    }

    #[test]
    fn top_k_similar_respects_the_limit() {
        let (_dir, store) = open_temp_store();
        for i in 0_u8..5 {
            store
                .upsert(&format!("doc-{i}"), &[1.0, f32::from(i)], "h", "t")
                .unwrap();
        }
        let matches = store.top_k_similar(&[1.0, 0.0], 2).unwrap();
        assert_eq!(matches.len(), 2);
    }

    #[test]
    fn top_k_similar_skips_rows_with_a_different_dimensionality() {
        let (_dir, store) = open_temp_store();
        store.upsert("two-dim", &[1.0, 0.0], "h", "t").unwrap();
        store
            .upsert("three-dim", &[1.0, 0.0, 0.0], "h", "t")
            .unwrap();

        let matches = store.top_k_similar(&[1.0, 0.0], 10).unwrap();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].id, "two-dim");
    }

    #[test]
    fn stats_reports_count_and_a_representative_dim() {
        let (_dir, store) = open_temp_store();
        assert_eq!(
            store.stats().unwrap(),
            CorpusStats {
                count: 0,
                dim: None
            }
        );

        store.upsert("doc-1", &[1.0, 2.0, 3.0], "h", "t").unwrap();
        store.upsert("doc-2", &[4.0, 5.0, 6.0], "h", "t").unwrap();
        let stats = store.stats().unwrap();
        assert_eq!(stats.count, 2);
        assert_eq!(stats.dim, Some(3));
    }

    #[test]
    fn missing_parent_dir_and_dimension_too_large_map_to_distinct_problem_types() {
        let missing = StoreError::MissingParentDir {
            path: "/nonexistent".to_string(),
        }
        .to_problem();
        assert_eq!(
            missing.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/missing-parent-dir/v1"
        );
        assert_eq!(missing.status, 400);
        assert_eq!(
            missing.suggested_fix.as_ref().unwrap().applicability,
            mif_problem::Applicability::MaybeIncorrect
        );

        let too_large = StoreError::DimensionTooLarge { len: usize::MAX }.to_problem();
        assert_eq!(
            too_large.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/dimension-too-large/v1"
        );
        assert_ne!(missing.problem_type, too_large.problem_type);
    }

    #[test]
    fn open_returns_missing_parent_dir_when_the_parent_directory_does_not_exist() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("no-such-subdir").join("vectors.db");

        let error = VectorStore::open(&path).unwrap_err();
        assert!(matches!(
            error,
            StoreError::MissingParentDir { ref path } if path.ends_with("no-such-subdir")
        ));
    }

    #[test]
    fn reading_a_store_that_is_not_there_creates_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("typo.db");
        for opened in [
            VectorStore::open_existing(&path),
            VectorStore::open_existing_to_write(&path),
        ] {
            let error = opened.unwrap_err();
            assert!(matches!(error, StoreError::StoreNotFound { .. }));
            assert_eq!(error.to_problem().status, 404);
        }

        let roots = [path.clone()];
        assert_eq!(multi_root_stats(&roots).unwrap().total_count, 0);
        assert!(multi_root_get(&roots, "a").unwrap().is_none());
        assert!(
            multi_root_top_k_similar(&roots, &[1.0], 5)
                .unwrap()
                .is_empty()
        );
        let found = multi_root_search(&roots, &[1.0], 5, &SearchFilter::default()).unwrap();
        assert!(found.is_empty());
        assert!(multi_root_sections(&roots, "a", None).unwrap().is_none());
        assert!(!path.exists());
        // Neither does an empty file hold anything.
        std::fs::write(&path, "").unwrap();
        assert_eq!(multi_root_stats(&roots).unwrap().total_count, 0);
    }

    #[test]
    fn another_programs_database_is_no_store_and_is_left_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("other.db");
        for table in ["notes (text TEXT)", "embeddings (id INTEGER, seq INTEGER)"] {
            Connection::open(&path)
                .unwrap()
                .execute(&format!("CREATE TABLE {table}"), [])
                .unwrap();
            let before = std::fs::read(&path).unwrap();
            for opened in [
                VectorStore::open_existing_to_write(&path),
                VectorStore::open(&path),
            ] {
                let error = opened.unwrap_err();
                assert!(matches!(error, StoreError::StoreNotFound { .. }));
            }
            // Among several stores too, it is a mistake and not an empty one.
            assert!(multi_root_stats(std::slice::from_ref(&path)).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), before);
        }
    }

    #[test]
    fn a_file_that_takes_the_id_of_another_is_told_apart_from_one_that_moved() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join(".mif")).unwrap();
        let path = dir.path().join(".mif").join("vectors.db");
        let store = VectorStore::open(&path).unwrap();
        let id = "urn:mif:1b4e28ba-2fa1-41d2-883f-0016d3cca427";
        let id_in = |file: &Path| {
            let text = std::fs::read_to_string(file).ok()?;
            Some(text.replace("URN:MIF", "urn:mif"))
        };
        let (first, second) = (dir.path().join("a.md"), dir.path().join("b.md"));
        for file in [&first, &second] {
            std::fs::write(file, id.to_uppercase()).unwrap();
        }
        assert_eq!(store.replaces(&path, id, &first, id_in).unwrap(), None);
        let vector = [1.0_f32, 0.0];
        let passages = [passage(None, &vector)];
        store
            .upsert_document(&DocumentVectors {
                source: Some(&document_source(&path, &first)),
                ..document(id, &vector, &passages)
            })
            .unwrap();
        assert_eq!(store.replaces(&path, id, &first, id_in).unwrap(), None);
        let other = store.replaces(&path, id, &second, id_in).unwrap().unwrap();
        assert!(other.ends_with("a.md"), "{}", other.display());
        // The first has another id now, and then is gone: the second is it.
        // It names the old id still, as in a link to it.
        std::fs::write(&first, format!("other, see {id}")).unwrap();
        assert_eq!(store.replaces(&path, id, &second, id_in).unwrap(), None);
        std::fs::remove_file(&first).unwrap();
        assert_eq!(store.replaces(&path, id, &second, id_in).unwrap(), None);
    }

    #[test]
    fn reading_an_older_store_does_not_upgrade_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vectors.db");
        let conn = Connection::open(&path).unwrap();
        conn.execute(SCHEMA_SQL, []).unwrap();
        conn.execute(
            "INSERT INTO embeddings VALUES ('old', 2, ?1, 'h', 't')",
            [encode_vector(&[1.0, 0.0])],
        )
        .unwrap();
        drop(conn);

        let store = VectorStore::open_existing(&path).unwrap();
        assert_eq!(store.top_k_similar(&[1.0, 0.0], 5).unwrap()[0].id, "old");
        assert_eq!(schema_version(&store.conn).unwrap(), 0);
        let refused = store.upsert("new", &[1.0, 0.0], "h", "t").unwrap_err();
        assert!(refused.to_string().contains("old schema"), "{refused}");
        drop(store);

        let store = VectorStore::open_existing_to_write(&path).unwrap();
        assert!(store.remove("old").unwrap());
        assert_eq!(schema_version(&store.conn).unwrap(), SCHEMA_VERSION);
    }

    #[test]
    fn open_reports_an_open_failure_when_the_path_is_an_existing_directory() {
        let dir = tempfile::tempdir().unwrap();
        // dir.path() itself exists and is a directory (its own parent exists,
        // so this reaches Connection::open rather than the MissingParentDir
        // check); SQLite cannot open a directory as a database file.
        let error = VectorStore::open(dir.path()).unwrap_err();
        assert!(matches!(error, StoreError::Open { .. }));
    }

    #[test]
    fn open_reports_an_open_failure_when_schema_initialization_fails_on_a_corrupt_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("corrupt.db");
        // A non-empty file that is not a valid SQLite database. `Connection::open`
        // succeeds (SQLite defers header validation), so this exercises the
        // schema-initialization error path rather than the open path.
        std::fs::write(
            &path,
            b"not a valid sqlite database file, just garbage bytes",
        )
        .unwrap();

        let error = VectorStore::open(&path).unwrap_err();
        assert!(matches!(error, StoreError::Open { .. }));
    }

    #[test]
    fn top_k_similar_reports_vector_blob_mismatch_instead_of_silently_skipping_corrupt_rows() {
        let (_dir, store) = open_temp_store();

        let mut malformed_blob = encode_vector(&[1.0_f32, 2.0, 3.0]);
        malformed_blob.push(0xFF);
        store
            .conn
            .execute(
                "INSERT INTO embeddings (id, dim, vector, content_hash, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    "corrupt-1",
                    4_i64,
                    malformed_blob,
                    "hash-1",
                    "2026-07-02T00:00:00Z"
                ],
            )
            .unwrap();

        let error = store.top_k_similar(&[1.0, 2.0, 3.0, 4.0], 10).unwrap_err();
        assert!(matches!(
            error,
            StoreError::VectorBlobMismatch { ref id, expected_dim: 4, actual_len: 3 }
                if id == "corrupt-1"
        ));
    }

    #[test]
    fn top_k_similar_scores_a_zero_vector_row_as_zero_similarity() {
        let (_dir, store) = open_temp_store();
        store.upsert("zero", &[0.0, 0.0], "h", "t").unwrap();
        store.upsert("nonzero", &[1.0, 0.0], "h", "t").unwrap();

        let matches = store.top_k_similar(&[1.0, 0.0], 10).unwrap();
        let zero_match = matches.iter().find(|m| m.id == "zero").unwrap();
        assert!((zero_match.score - 0.0).abs() < 1e-6);
    }

    #[test]
    fn open_query_corrupt_dimension_and_vector_blob_mismatch_have_advice_of_no_certainty() {
        let bogus_error = || {
            let conn = rusqlite::Connection::open_in_memory().unwrap();
            conn.execute("SELECT * FROM no_such_table_at_all", [])
                .unwrap_err()
        };

        let open_problem = StoreError::Open {
            path: "/does/not/matter.db".to_string(),
            source: bogus_error(),
        }
        .to_problem();
        let query_problem = StoreError::Query {
            source: bogus_error(),
        }
        .to_problem();
        let corrupt_problem = StoreError::CorruptDimension { value: -1 }.to_problem();
        let mismatch_problem = StoreError::VectorBlobMismatch {
            id: "doc-1".to_string(),
            expected_dim: 4,
            actual_len: 3,
        }
        .to_problem();

        assert_eq!(
            open_problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/open-database-failure/v1"
        );
        assert_eq!(open_problem.status, 500);
        assert_eq!(
            query_problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/sqlite-query-failure/v1"
        );
        assert_eq!(query_problem.status, 500);
        assert_eq!(
            corrupt_problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/corrupt-dimension/v1"
        );
        assert_eq!(
            mismatch_problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/vector-blob-mismatch/v1"
        );

        for problem in [
            &open_problem,
            &query_problem,
            &corrupt_problem,
            &mismatch_problem,
        ] {
            assert_eq!(
                problem.suggested_fix.as_ref().unwrap().applicability,
                mif_problem::Applicability::Unspecified
            );
        }
    }

    fn open_temp_root() -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vectors.db");
        VectorStore::open(&path).unwrap();
        (dir, path)
    }

    #[test]
    fn multi_root_top_k_similar_merges_and_ranks_across_roots() {
        let (_dir_a, root_a) = open_temp_root();
        let (_dir_b, root_b) = open_temp_root();
        VectorStore::open(&root_a)
            .unwrap()
            .upsert("same", &[1.0, 0.0], "h", "t")
            .unwrap();
        VectorStore::open(&root_b)
            .unwrap()
            .upsert("orthogonal", &[0.0, 1.0], "h", "t")
            .unwrap();
        VectorStore::open(&root_b)
            .unwrap()
            .upsert("opposite", &[-1.0, 0.0], "h", "t")
            .unwrap();

        let matches =
            multi_root_top_k_similar(&[root_a.clone(), root_b.clone()], &[1.0, 0.0], 10).unwrap();
        let ids: Vec<&str> = matches.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["same", "orthogonal", "opposite"]);
        assert_eq!(matches[0].root, root_a);
        assert_eq!(matches[1].root, root_b);
        assert_eq!(matches[2].root, root_b);
    }

    #[test]
    fn multi_root_top_k_similar_respects_the_limit_across_roots() {
        let (_dir_a, root_a) = open_temp_root();
        let (_dir_b, root_b) = open_temp_root();
        for i in 0_u8..3 {
            VectorStore::open(&root_a)
                .unwrap()
                .upsert(&format!("a-{i}"), &[1.0, f32::from(i)], "h", "t")
                .unwrap();
            VectorStore::open(&root_b)
                .unwrap()
                .upsert(&format!("b-{i}"), &[1.0, f32::from(i) + 0.5], "h", "t")
                .unwrap();
        }

        let matches = multi_root_top_k_similar(&[root_a, root_b], &[1.0, 0.0], 2).unwrap();
        assert_eq!(matches.len(), 2);
    }

    #[test]
    fn multi_root_top_k_similar_keeps_colliding_ids_from_different_roots_distinct() {
        // Two roots can each independently contain a row with the same id
        // (e.g. the same document copied into both a project-local and a
        // central store). Both must survive the merge, distinguishable only
        // by `root`.
        let (_dir_a, root_a) = open_temp_root();
        let (_dir_b, root_b) = open_temp_root();
        VectorStore::open(&root_a)
            .unwrap()
            .upsert("shared-id", &[1.0, 0.0], "h", "t")
            .unwrap();
        VectorStore::open(&root_b)
            .unwrap()
            .upsert("shared-id", &[1.0, 0.0], "h", "t")
            .unwrap();

        let matches =
            multi_root_top_k_similar(&[root_a.clone(), root_b.clone()], &[1.0, 0.0], 10).unwrap();
        assert_eq!(matches.len(), 2);
        assert!(matches.iter().all(|m| m.id == "shared-id"));
        let roots: std::collections::HashSet<_> = matches.iter().map(|m| m.root.clone()).collect();
        assert_eq!(roots, std::collections::HashSet::from([root_a, root_b]));
    }

    #[test]
    fn multi_root_top_k_similar_treats_a_not_yet_created_root_as_empty() {
        // The second root's parent directory exists (a fresh tempdir), but
        // its database file has never been created. A read creates none, so
        // this must succeed with only root_a's rows, not error.
        let (_dir_a, root_a) = open_temp_root();
        VectorStore::open(&root_a)
            .unwrap()
            .upsert("only-doc", &[1.0, 0.0], "h", "t")
            .unwrap();
        let not_yet_created_dir = tempfile::tempdir().unwrap();
        let not_yet_created_root = not_yet_created_dir.path().join("vectors.db");

        let matches =
            multi_root_top_k_similar(&[root_a, not_yet_created_root], &[1.0, 0.0], 10).unwrap();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].id, "only-doc");
    }

    #[test]
    fn multi_root_top_k_similar_fails_closed_when_a_root_cannot_be_opened() {
        let (_dir_a, root_a) = open_temp_root();
        let missing_parent_dir = tempfile::tempdir().unwrap();
        let bad_root = missing_parent_dir.path().join("no-such-subdir/vectors.db");

        let error = multi_root_top_k_similar(&[root_a, bad_root], &[1.0, 0.0], 10).unwrap_err();
        assert!(matches!(error, StoreError::MissingParentDir { .. }));
    }

    #[test]
    fn wrap_root_error_attaches_the_root_to_a_query_class_failure_that_has_no_path_of_its_own() {
        // Unlike StoreError::Open/MissingParentDir, StoreError::Query carries
        // no path field at all -- this is exactly the gap multi_root_* fixes
        // by wrapping a query failure in RootFailure before returning it, so
        // a caller querying several roots can still tell which one broke.
        let bogus_source = {
            let conn = rusqlite::Connection::open_in_memory().unwrap();
            conn.execute("SELECT * FROM no_such_table_at_all", [])
                .unwrap_err()
        };
        let root = std::path::Path::new("/some/second/root/vectors.db");

        let wrapped = wrap_root_error(
            root,
            Err::<(), _>(StoreError::Query {
                source: bogus_source,
            }),
        )
        .unwrap_err();

        let StoreError::RootFailure {
            root: got_root,
            source,
        } = wrapped
        else {
            unreachable!("wrap_root_error always wraps in StoreError::RootFailure");
        };
        assert_eq!(got_root, root.display().to_string());
        assert!(matches!(*source, StoreError::Query { .. }));
    }

    #[test]
    fn wrap_root_error_passes_success_through_unchanged() {
        let root = std::path::Path::new("/irrelevant.db");
        assert_eq!(wrap_root_error(root, Ok::<_, StoreError>(42)).unwrap(), 42);
    }

    #[test]
    fn multi_root_get_finds_the_row_in_whichever_root_has_it() {
        let (_dir_a, root_a) = open_temp_root();
        let (_dir_b, root_b) = open_temp_root();
        VectorStore::open(&root_b)
            .unwrap()
            .upsert("only-in-b", &[1.0, 0.0, 0.0], "h", "t")
            .unwrap();

        let found = multi_root_get(&[root_a, root_b.clone()], "only-in-b")
            .unwrap()
            .unwrap();
        assert_eq!(found.0, root_b);
        assert_eq!(found.1.vector, vec![1.0, 0.0, 0.0]);
    }

    #[test]
    fn multi_root_get_returns_none_when_absent_from_every_root() {
        let (_dir_a, root_a) = open_temp_root();
        let (_dir_b, root_b) = open_temp_root();

        assert_eq!(multi_root_get(&[root_a, root_b], "missing").unwrap(), None);
    }

    #[test]
    fn multi_root_get_returns_the_first_matching_root_in_order_on_a_collision() {
        let (_dir_a, root_a) = open_temp_root();
        let (_dir_b, root_b) = open_temp_root();
        VectorStore::open(&root_a)
            .unwrap()
            .upsert("shared-id", &[9.0], "h", "first")
            .unwrap();
        VectorStore::open(&root_b)
            .unwrap()
            .upsert("shared-id", &[9.0], "h", "second")
            .unwrap();

        let found = multi_root_get(&[root_a.clone(), root_b], "shared-id")
            .unwrap()
            .unwrap();
        assert_eq!(found.0, root_a);
        assert_eq!(found.1.updated_at, "first");
    }

    #[test]
    fn multi_root_stats_sums_counts_and_preserves_per_root_breakdown() {
        let (_dir_a, root_a) = open_temp_root();
        let (_dir_b, root_b) = open_temp_root();
        VectorStore::open(&root_a)
            .unwrap()
            .upsert("a-1", &[1.0, 0.0], "h", "t")
            .unwrap();
        VectorStore::open(&root_b)
            .unwrap()
            .upsert("b-1", &[1.0, 0.0, 0.0], "h", "t")
            .unwrap();
        VectorStore::open(&root_b)
            .unwrap()
            .upsert("b-2", &[1.0, 0.0, 0.0], "h", "t")
            .unwrap();

        let stats = multi_root_stats(&[root_a.clone(), root_b.clone()]).unwrap();
        assert_eq!(stats.total_count, 3);
        assert_eq!(
            stats.per_root,
            vec![
                (
                    root_a,
                    CorpusStats {
                        count: 1,
                        dim: Some(2)
                    }
                ),
                (
                    root_b,
                    CorpusStats {
                        count: 2,
                        dim: Some(3)
                    }
                ),
            ]
        );
    }

    #[test]
    fn multi_root_stats_treats_a_not_yet_created_root_as_zero_count() {
        let (_dir_a, root_a) = open_temp_root();
        let not_yet_created_dir = tempfile::tempdir().unwrap();
        let not_yet_created_root = not_yet_created_dir.path().join("vectors.db");

        let stats = multi_root_stats(&[root_a, not_yet_created_root]).unwrap();
        assert_eq!(stats.total_count, 0);
        assert_eq!(
            stats.per_root[1].1,
            CorpusStats {
                count: 0,
                dim: None
            }
        );
    }

    fn document<'a>(
        id: &'a str,
        vector: &'a [f32],
        passages: &'a [PassageVector<'a>],
    ) -> DocumentVectors<'a> {
        DocumentVectors {
            id,
            vector,
            passages,
            content_hash: "h",
            updated_at: "t",
            source: None,
            namespace: None,
            ..Default::default()
        }
    }

    fn passage<'a>(heading: Option<&'a str>, vector: &'a [f32]) -> PassageVector<'a> {
        PassageVector {
            heading,
            vector,
            ..Default::default()
        }
    }

    fn passage_rows(store: &VectorStore, id: &str) -> Vec<(i64, Option<String>)> {
        let mut stmt = store
            .conn
            .prepare("SELECT ord, heading FROM passages WHERE doc_id = ?1 ORDER BY ord")
            .unwrap();
        stmt.query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    /// A database as release 0.11.0 wrote it: the one table, no version.
    fn write_v0_database(path: &std::path::Path) {
        let conn = Connection::open(path).unwrap();
        conn.execute(SCHEMA_SQL, []).unwrap();
        conn.execute(
            "INSERT INTO embeddings (id, dim, vector, content_hash, updated_at)
             VALUES ('old-doc', 2, ?1, 'old-hash', 'old-time')",
            [encode_vector(&[1.0, 0.0])],
        )
        .unwrap();
    }

    #[test]
    fn open_upgrades_a_version_0_database_and_keeps_its_rows() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vectors.db");
        write_v0_database(&path);

        let store = VectorStore::open(&path).unwrap();

        assert_eq!(schema_version(&store.conn).unwrap(), SCHEMA_VERSION);
        let stored = store.get("old-doc").unwrap().unwrap();
        assert_eq!(stored.vector, vec![1.0, 0.0]);
        assert_eq!(stored.content_hash, "old-hash");
        assert_eq!(
            store.passage_stats().unwrap(),
            PassageStats {
                passage_count: 0,
                documents_without_passages: 1,
                documents_without_text: 1,
            }
        );
        // The document is still found, ranked on its document vector.
        let hits = store
            .search(&[1.0, 0.0], 10, &SearchFilter::default())
            .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, "old-doc");
        assert_eq!(hits[0].heading, None);
        assert!((hits[0].score - 1.0).abs() < 1e-6);
    }

    #[test]
    fn open_is_idempotent_on_an_upgraded_database() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vectors.db");
        write_v0_database(&path);

        VectorStore::open(&path)
            .unwrap()
            .upsert_document(&document(
                "new-doc",
                &[0.0, 1.0],
                &[passage(Some("Scope"), &[0.0, 1.0])],
            ))
            .unwrap();
        let store = VectorStore::open(&path).unwrap();

        assert_eq!(store.count().unwrap(), 2);
        assert_eq!(store.passage_stats().unwrap().passage_count, 1);
    }

    #[test]
    fn an_upgraded_database_still_serves_the_version_0_statements() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vectors.db");
        write_v0_database(&path);
        drop(VectorStore::open(&path).unwrap());

        // What release 0.11.0 runs against the same file.
        let conn = Connection::open(&path).unwrap();
        conn.execute(SCHEMA_SQL, []).unwrap();
        conn.execute(
            "INSERT INTO embeddings (id, dim, vector, content_hash, updated_at)
             VALUES ('written-by-old', 2, ?1, 'h', 't')
             ON CONFLICT(id) DO UPDATE SET vector = excluded.vector",
            [encode_vector(&[0.0, 1.0])],
        )
        .unwrap();
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM (SELECT id, dim, vector FROM embeddings)",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 2);
    }

    #[test]
    fn upsert_document_replaces_every_passage_of_the_document() {
        let (_dir, store) = open_temp_store();
        store
            .upsert_document(&document(
                "doc",
                &[1.0, 0.0],
                &[
                    passage(None, &[1.0, 0.0]),
                    passage(Some("A"), &[0.0, 1.0]),
                    passage(Some("B"), &[0.5, 0.5]),
                ],
            ))
            .unwrap();
        store
            .upsert_document(&document(
                "other",
                &[1.0, 0.0],
                &[passage(Some("Kept"), &[1.0, 0.0])],
            ))
            .unwrap();

        store
            .upsert_document(&DocumentVectors {
                content_hash: "h2",
                source: Some("records/doc.md"),
                namespace: Some("records"),
                ..document("doc", &[0.0, 1.0], &[passage(Some("Only"), &[0.0, 1.0])])
            })
            .unwrap();

        assert_eq!(
            passage_rows(&store, "doc"),
            vec![(0, Some("Only".to_string()))]
        );
        assert_eq!(
            passage_rows(&store, "other"),
            vec![(0, Some("Kept".to_string()))]
        );
        let stored = store.get("doc").unwrap().unwrap();
        assert_eq!(stored.vector, vec![0.0, 1.0]);
        assert_eq!(stored.content_hash, "h2");
        assert_eq!(store.count().unwrap(), 2);
    }

    #[test]
    fn upsert_removes_the_passages_of_the_document_it_replaces() {
        let (_dir, store) = open_temp_store();
        store
            .upsert_document(&document(
                "doc",
                &[1.0, 0.0],
                &[passage(Some("Stale"), &[0.0, 1.0])],
            ))
            .unwrap();

        store.upsert("doc", &[1.0, 0.0], "h2", "t2").unwrap();

        assert!(passage_rows(&store, "doc").is_empty());
        let hits = store
            .search(&[0.0, 1.0], 10, &SearchFilter::default())
            .unwrap();
        assert_eq!(hits[0].heading, None);
        assert!(hits[0].score.abs() < 1e-6);
    }

    #[test]
    fn search_ranks_each_document_once_by_its_best_passage() {
        let (_dir, store) = open_temp_store();
        // "deep" is found only through a late passage; its document vector
        // points away from the query.
        store
            .upsert_document(&document(
                "deep",
                &[1.0, 0.0],
                &[
                    passage(None, &[1.0, 0.0]),
                    passage(Some("Boilerplate"), &[0.9, 0.1]),
                    passage(Some("Definition"), &[0.0, 1.0]),
                ],
            ))
            .unwrap();
        store
            .upsert_document(&document(
                "near",
                &[0.6, 0.8],
                &[passage(None, &[0.6, 0.8])],
            ))
            .unwrap();
        store.upsert("legacy", &[0.8, 0.6], "h", "t").unwrap();

        let hits = store
            .search(&[0.0, 1.0], 10, &SearchFilter::default())
            .unwrap();

        let ranked: Vec<_> = hits
            .iter()
            .map(|hit| (hit.id.as_str(), hit.heading.as_deref()))
            .collect();
        assert_eq!(
            ranked,
            vec![
                ("deep", Some("Definition")),
                ("near", None),
                ("legacy", None)
            ]
        );
        assert!((hits[0].score - 1.0).abs() < 1e-6);
        // Document-to-document ranking is untouched: it uses document vectors.
        let by_document = store.top_k_similar(&[0.0, 1.0], 10).unwrap();
        assert_eq!(by_document[0].id, "near");
        assert_eq!(by_document.len(), 3);
    }

    #[test]
    fn search_respects_the_limit_and_breaks_ties_by_id() {
        let (_dir, store) = open_temp_store();
        for id in ["c", "a", "b"] {
            store
                .upsert_document(&document(id, &[1.0, 0.0], &[passage(None, &[1.0, 0.0])]))
                .unwrap();
        }

        let hits = store
            .search(&[1.0, 0.0], 2, &SearchFilter::default())
            .unwrap();

        let ids: Vec<_> = hits.iter().map(|hit| hit.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "b"]);
    }

    #[test]
    fn search_skips_vectors_of_another_dimensionality_and_reports_corrupt_ones() {
        let (_dir, store) = open_temp_store();
        store
            .upsert_document(&document(
                "mixed",
                &[1.0, 0.0, 0.0],
                &[
                    passage(None, &[1.0, 0.0, 0.0]),
                    passage(Some("Two"), &[0.0, 1.0]),
                ],
            ))
            .unwrap();
        store
            .upsert_document(&document(
                "three-only",
                &[1.0, 0.0, 0.0],
                &[passage(None, &[1.0, 0.0, 0.0])],
            ))
            .unwrap();

        let hits = store
            .search(&[0.0, 1.0], 10, &SearchFilter::default())
            .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, "mixed");
        assert_eq!(hits[0].heading.as_deref(), Some("Two"));

        store
            .conn
            .execute(
                "UPDATE passages SET dim = 5 WHERE doc_id = 'mixed' AND ord = 1",
                [],
            )
            .unwrap();
        let error = store
            .search(&[0.0, 1.0], 10, &SearchFilter::default())
            .unwrap_err();
        assert!(matches!(error, StoreError::VectorBlobMismatch { .. }));
    }

    #[test]
    fn origin_names_a_stored_document_and_nothing_else() {
        let (_dir, store) = open_temp_store();
        let vector = [1.0_f32, 0.0];
        let passages = [passage(None, &vector)];
        store
            .upsert_document(&DocumentVectors {
                source: Some("docs/adr/0001.md"),
                title: Some("Use SQLite"),
                ..document("urn:mif:named", &vector, &passages)
            })
            .unwrap();
        store.upsert("urn:mif:legacy", &vector, "h", "t").unwrap();

        let named = store.origin("urn:mif:named").unwrap().unwrap();
        assert_eq!(named.source.as_deref(), Some("docs/adr/0001.md"));
        assert_eq!(named.title.as_deref(), Some("Use SQLite"));
        // Stored with a vector alone: it is there, with nothing to name it.
        assert_eq!(
            store.origin("urn:mif:legacy").unwrap(),
            Some(DocumentOrigin::default())
        );
        assert_eq!(store.origin("urn:mif:absent").unwrap(), None);
    }

    #[test]
    fn a_namespace_prefix_finds_both_spellings_of_a_base_type() {
        let (_dir, store) = open_temp_store();
        let vector = [1.0_f32, 0.0];
        let passages = [passage(None, &vector)];
        for (id, namespace) in [
            ("urn:mif:new", "semantic/plans"),
            ("urn:mif:old", "_semantic/plans"),
            ("urn:mif:other", "semantic/notes"),
            ("urn:mif:word", "seminar/notes"),
        ] {
            let namespace = Some(namespace);
            let document = DocumentVectors {
                namespace,
                ..document(id, &vector, &passages)
            };
            store.upsert_document(&document).unwrap();
        }
        for prefix in ["semantic/pl", "_semantic/pl", "semantic/plans"] {
            let filter = SearchFilter {
                namespace_prefix: Some(prefix.to_string()),
                ..SearchFilter::default()
            };
            let found = store.search(&vector, 10, &filter).unwrap();
            let ids: Vec<&str> = found.iter().map(|hit| hit.id.as_str()).collect();
            assert_eq!(ids, ["urn:mif:new", "urn:mif:old"], "{prefix}");
        }
        // Without the whole base type, a prefix is only the start of a text.
        let count = |prefix: &str| {
            let filter = SearchFilter {
                namespace_prefix: Some(prefix.to_string()),
                ..SearchFilter::default()
            };
            store.search(&vector, 10, &filter).unwrap().len()
        };
        assert_eq!(["sem", "_sem", "semantic"].map(count), [3, 1, 3]);
        assert_eq!(["", "seminar", "_seminar"].map(count), [4, 1, 0]);
    }

    #[test]
    fn search_filters_by_id_source_and_namespace_prefix() {
        let (_dir, store) = open_temp_store();
        let vector = [1.0_f32, 0.0];
        let passages = [passage(None, &vector)];
        for (id, source, namespace) in [
            (
                "urn:mif:cap",
                Some("07-Capability-Model/C04.md"),
                Some("capabilities/level-2"),
            ),
            (
                "urn:mif:con",
                Some("08-Constraint-Records/CON-1.md"),
                Some("constraints"),
            ),
            ("urn:mif:note", Some("Notes/Meeting.md"), None),
        ] {
            store
                .upsert_document(&DocumentVectors {
                    source,
                    namespace,
                    ..document(id, &vector, &passages)
                })
                .unwrap();
        }
        store.upsert("urn:mif:legacy", &vector, "h", "t").unwrap();
        let ids = |filter: SearchFilter| -> Vec<String> {
            store
                .search(&vector, 10, &filter)
                .unwrap()
                .into_iter()
                .map(|hit| hit.id)
                .collect()
        };

        assert_eq!(ids(SearchFilter::default()).len(), 4);
        assert_eq!(
            ids(SearchFilter {
                source_prefix: Some("07-Capability-Model/".to_string()),
                ..SearchFilter::default()
            }),
            vec!["urn:mif:cap"]
        );
        assert_eq!(
            ids(SearchFilter {
                namespace_prefix: Some("c".to_string()),
                ..SearchFilter::default()
            }),
            vec!["urn:mif:cap", "urn:mif:con"]
        );
        assert_eq!(
            ids(SearchFilter {
                id_prefix: Some("urn:mif:n".to_string()),
                ..SearchFilter::default()
            }),
            vec!["urn:mif:note"]
        );
        assert!(
            ids(SearchFilter {
                id_prefix: Some("urn:mif:c".to_string()),
                source_prefix: Some("Notes/".to_string()),
                ..SearchFilter::default()
            })
            .is_empty()
        );
        // A prefix with LIKE wildcards in it is matched literally.
        assert!(
            ids(SearchFilter {
                source_prefix: Some("%".to_string()),
                ..SearchFilter::default()
            })
            .is_empty()
        );
    }

    #[test]
    fn remove_deletes_the_document_and_its_passages() {
        let (_dir, store) = open_temp_store();
        store
            .upsert_document(&document("doc", &[1.0, 0.0], &[passage(None, &[1.0, 0.0])]))
            .unwrap();
        store.upsert("other", &[1.0, 0.0], "h", "t").unwrap();

        assert!(store.remove("doc").unwrap());
        assert!(!store.remove("doc").unwrap());

        assert!(store.get("doc").unwrap().is_none());
        assert!(passage_rows(&store, "doc").is_empty());
        assert_eq!(store.count().unwrap(), 1);
    }

    #[test]
    fn prune_removes_everything_not_kept_and_reports_it_in_order() {
        let (_dir, store) = open_temp_store();
        for id in ["keep", "stale-b", "stale-a"] {
            store
                .upsert_document(&document(id, &[1.0, 0.0], &[passage(None, &[1.0, 0.0])]))
                .unwrap();
        }
        // Passages left behind without a document row are pruned too.
        store
            .conn
            .execute(
                "INSERT INTO passages (doc_id, ord, heading, dim, vector, content_hash)
                 VALUES ('orphan', 0, NULL, 2, ?1, 'h')",
                [encode_vector(&[1.0, 0.0])],
            )
            .unwrap();
        let keep: HashSet<String> = ["keep".to_string(), "never-stored".to_string()].into();

        let removed = store.prune(&keep).unwrap();

        assert_eq!(removed, vec!["orphan", "stale-a", "stale-b"]);
        assert_eq!(store.count().unwrap(), 1);
        assert_eq!(store.passage_stats().unwrap().passage_count, 1);
        assert!(store.prune(&keep).unwrap().is_empty());
    }

    #[test]
    fn passage_stats_counts_passages_and_documents_without_any() {
        let (_dir, store) = open_temp_store();
        store
            .upsert_document(&document(
                "with",
                &[1.0, 0.0],
                &[passage(None, &[1.0, 0.0]), passage(Some("A"), &[0.0, 1.0])],
            ))
            .unwrap();
        store
            .upsert_document(&document("empty", &[1.0, 0.0], &[]))
            .unwrap();
        store.upsert("legacy", &[1.0, 0.0], "h", "t").unwrap();

        assert_eq!(
            store.passage_stats().unwrap(),
            PassageStats {
                passage_count: 2,
                documents_without_passages: 2,
                documents_without_text: 3,
            }
        );
    }

    #[test]
    fn multi_root_search_merges_roots_and_keeps_colliding_ids_distinct() {
        let (_dir_a, root_a) = open_temp_root();
        let (_dir_b, root_b) = open_temp_root();
        VectorStore::open(&root_a)
            .unwrap()
            .upsert_document(&document(
                "shared",
                &[1.0, 0.0],
                &[passage(Some("From A"), &[0.0, 1.0])],
            ))
            .unwrap();
        let store_b = VectorStore::open(&root_b).unwrap();
        store_b
            .upsert_document(&document(
                "shared",
                &[1.0, 0.0],
                &[passage(Some("From B"), &[0.6, 0.8])],
            ))
            .unwrap();
        store_b.upsert("b-only", &[1.0, 0.0], "h", "t").unwrap();
        drop(store_b);
        let roots = [root_a.clone(), root_b.clone()];

        let hits = multi_root_search(&roots, &[0.0, 1.0], 10, &SearchFilter::default()).unwrap();

        let ranked: Vec<_> = hits
            .iter()
            .map(|hit| {
                (
                    hit.document.id.as_str(),
                    hit.document.heading.as_deref(),
                    hit.root.clone(),
                )
            })
            .collect();
        assert_eq!(
            ranked,
            vec![
                ("shared", Some("From A"), root_a),
                ("shared", Some("From B"), root_b.clone()),
                ("b-only", None, root_b),
            ]
        );
        let limited = multi_root_search(&roots, &[0.0, 1.0], 1, &SearchFilter::default()).unwrap();
        assert_eq!(limited.len(), 1);
        assert_eq!(limited[0].document.heading.as_deref(), Some("From A"));
    }

    #[test]
    fn multi_root_search_fails_closed_when_a_root_cannot_be_opened() {
        let (_dir, root) = open_temp_root();
        let missing = std::path::PathBuf::from("/nonexistent-mif-store-dir/vectors.db");

        let error =
            multi_root_search(&[root, missing], &[1.0], 10, &SearchFilter::default()).unwrap_err();
        assert!(matches!(error, StoreError::MissingParentDir { .. }));
    }

    #[test]
    fn a_read_only_version_0_database_opens_and_searches_on_document_vectors() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vectors.db");
        write_v0_database(&path);
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&path, permissions.clone()).unwrap();

        let store = VectorStore::open(&path).unwrap();
        let hits = store.search(&[1.0, 0.0], 10, &SearchFilter::default());
        let filtered = store.search(
            &[1.0, 0.0],
            10,
            &SearchFilter {
                source_prefix: Some("records/".to_string()),
                ..SearchFilter::default()
            },
        );
        let by_document = store.top_k_similar(&[1.0, 0.0], 10);
        let stats = store.passage_stats();
        let version = schema_version(&store.conn);
        drop(store);
        // Restored before the assertions so the directory can always be
        // removed, on every platform.
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        std::fs::set_permissions(&path, permissions).unwrap();

        // A process that may write anything (root) upgrades the file even
        // through the read-only bit; there is then nothing to fall back from.
        if version.unwrap() == SCHEMA_VERSION {
            return;
        }
        let hits = hits.unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, "old-doc");
        assert_eq!(hits[0].heading, None);
        assert!(filtered.unwrap().is_empty());
        assert_eq!(by_document.unwrap().len(), 1);
        assert_eq!(
            stats.unwrap(),
            PassageStats {
                passage_count: 0,
                documents_without_passages: 1,
                documents_without_text: 1,
            }
        );
    }

    #[test]
    fn search_ignores_passages_left_behind_by_a_writer_that_predates_them() {
        let (_dir, store) = open_temp_store();
        store
            .upsert_document(&document(
                "doc",
                &[1.0, 0.0],
                &[
                    passage(None, &[1.0, 0.0]),
                    passage(Some("Removed"), &[0.0, 1.0]),
                ],
            ))
            .unwrap();
        // What release 0.11.0 does on re-ingesting the changed document: it
        // rewrites the document row and knows nothing of the passages.
        store
            .conn
            .execute(
                "UPDATE embeddings SET vector = ?1, content_hash = 'h-new' WHERE id = 'doc'",
                [encode_vector(&[0.6, 0.8])],
            )
            .unwrap();

        let hits = store
            .search(&[0.0, 1.0], 10, &SearchFilter::default())
            .unwrap();

        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].heading, None);
        assert!((hits[0].score - 0.8).abs() < 1e-6);
        assert_eq!(
            store.passage_stats().unwrap(),
            PassageStats {
                passage_count: 0,
                documents_without_passages: 1,
                documents_without_text: 1,
            }
        );
        // Storing it again with passages makes them current.
        store
            .upsert_document(&DocumentVectors {
                content_hash: "h-new",
                ..document("doc", &[0.6, 0.8], &[passage(Some("Kept"), &[0.0, 1.0])])
            })
            .unwrap();
        let hits = store
            .search(&[0.0, 1.0], 10, &SearchFilter::default())
            .unwrap();
        assert_eq!(hits[0].heading.as_deref(), Some("Kept"));
        assert_eq!(store.passage_stats().unwrap().passage_count, 1);
    }

    #[test]
    fn search_reports_the_earliest_of_equally_scored_passages() {
        let (_dir, store) = open_temp_store();
        store
            .upsert_document(&document(
                "doc",
                &[1.0, 0.0],
                &[
                    passage(Some("Low"), &[1.0, 0.0]),
                    passage(Some("First"), &[0.0, 1.0]),
                    passage(Some("Second"), &[0.0, 1.0]),
                    passage(None, &[0.0, 1.0]),
                ],
            ))
            .unwrap();

        for _ in 0..5 {
            let hits = store
                .search(&[0.0, 1.0], 10, &SearchFilter::default())
                .unwrap();
            assert_eq!(hits[0].heading.as_deref(), Some("First"));
        }
    }

    #[test]
    fn an_empty_filter_prefix_filters_nothing() {
        let (_dir, store) = open_temp_store();
        store.upsert("no-source", &[1.0, 0.0], "h", "t").unwrap();

        let hits = store
            .search(
                &[1.0, 0.0],
                10,
                &SearchFilter {
                    id_prefix: Some(String::new()),
                    source_prefix: Some(String::new()),
                    namespace_prefix: Some(String::new()),
                    ..Default::default()
                },
            )
            .unwrap();

        assert_eq!(hits.len(), 1);
    }

    #[test]
    fn vectors_holding_a_nan_are_never_ranked() {
        let (_dir, store) = open_temp_store();
        store
            .upsert_document(&document(
                "broken",
                &[f32::NAN, 0.0],
                &[passage(None, &[f32::NAN, 0.0])],
            ))
            .unwrap();
        store
            .upsert_document(&document(
                "partly",
                &[1.0, 0.0],
                &[
                    passage(Some("Bad"), &[f32::NAN, 1.0]),
                    passage(Some("Good"), &[1.0, 0.0]),
                ],
            ))
            .unwrap();

        let hits = store
            .search(&[1.0, 0.0], 10, &SearchFilter::default())
            .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, "partly");
        assert_eq!(hits[0].heading.as_deref(), Some("Good"));

        let by_document = store.top_k_similar(&[1.0, 0.0], 10).unwrap();
        assert_eq!(by_document.len(), 1);
        assert_eq!(by_document[0].id, "partly");
    }

    #[test]
    fn a_concept_is_one_document_in_either_case_of_its_id() {
        let upper = "urn:mif:550E8400-E29B-41D4-A716-446655440000";
        let lower = upper.to_ascii_lowercase();
        let lower = lower.as_str();
        let (_dir, store) = open_temp_store();
        store.upsert(upper, &[1.0, 0.0], "h1", "t").unwrap();
        assert_eq!(store.get(lower).unwrap().unwrap().content_hash, "h1");
        assert!(store.origin(lower).unwrap().is_some());
        assert!(store.sections(lower, None).unwrap().is_some());

        store.upsert(lower, &[1.0, 0.0], "h2", "t").unwrap();
        assert_eq!(store.ids().unwrap(), [lower]);
        assert_eq!(store.get(upper).unwrap().unwrap().content_hash, "h2");

        let keep: std::collections::HashSet<String> = [upper.to_owned()].into();
        assert!(store.prune(&keep).unwrap().is_empty());
        assert!(store.remove(upper).unwrap());
        assert_eq!(store.count().unwrap(), 0);
        let mixed = "urn:mif:550E8400-e29b-41d4-A716-446655440000";
        store.upsert(mixed, &[1.0, 0.0], "h", "t").unwrap();
        assert!(store.get(lower).unwrap().is_some());
        store.upsert(upper, &[1.0, 0.0], "h", "t").unwrap();
        assert_eq!(store.ids().unwrap(), [upper]);
        assert!(store.remove(mixed).unwrap());
        // Any other id is compared as it is written.
        store.upsert("A.md", &[1.0, 0.0], "h", "t").unwrap();
        assert!(store.get("a.md").unwrap().is_none());
    }

    #[test]
    fn a_failure_at_one_of_several_stores_keeps_its_own_advice() {
        let busy = rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY);
        let source = rusqlite::Error::SqliteFailure(busy, None);
        let failed: Result<(), _> = Err(StoreError::Query { source });
        let problem = wrap_root_error(Path::new("shared.db"), failed)
            .unwrap_err()
            .to_problem();
        assert!(problem.detail.contains("shared.db"));
        let fix = problem.suggested_fix.unwrap().description;
        assert!(fix.contains("Another process"), "{fix}");
    }

    #[test]
    fn an_id_is_looked_up_in_any_case_by_an_index() {
        let (_dir, store) = open_temp_store();
        let plan: String = store
            .conn
            .query_row(
                "EXPLAIN QUERY PLAN SELECT id FROM embeddings
                 WHERE substr(id, 1, 8) = 'urn:mif:' AND lower(id) = ?1",
                ["x"],
                |row| row.get(3),
            )
            .unwrap();
        assert!(plan.contains("embeddings_lower_id"), "{plan}");
    }

    #[test]
    fn a_first_passage_with_a_heading_is_no_summary() {
        let (_dir, store) = open_temp_store();
        let vector = [1.0_f32, 0.0];
        let scope = PassageVector {
            text: Some("Scope text"),
            ..passage(Some("Scope"), &vector)
        };
        store
            .upsert_document(&document("a", &vector, &[scope]))
            .unwrap();
        assert!(store.sections("a", None).unwrap().unwrap().is_empty());
    }

    #[test]
    fn only_a_damaged_store_is_to_be_deleted() {
        let advice = |code| {
            let source = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(code), None);
            let problem = StoreError::Query { source }.to_problem();
            problem.suggested_fix.unwrap().description
        };
        assert!(advice(rusqlite::ffi::SQLITE_CORRUPT).contains("delete"));
        assert!(advice(rusqlite::ffi::SQLITE_NOTADB).contains("delete"));
        for code in [
            rusqlite::ffi::SQLITE_BUSY,
            rusqlite::ffi::SQLITE_FULL,
            rusqlite::ffi::SQLITE_READONLY,
            rusqlite::ffi::SQLITE_CANTOPEN,
            rusqlite::ffi::SQLITE_IOERR,
        ] {
            assert!(!advice(code).contains("delete"), "{code}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_store_in_a_folder_that_may_not_be_written_is_refused() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vectors.db");
        let store = VectorStore::open(&path).unwrap();
        store.require_writable(&path).unwrap();
        let allow = |mode| {
            std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(mode)).unwrap();
        };
        allow(0o500);
        // The administrator may write there all the same.
        let refused = std::fs::write(dir.path().join("other"), "").is_err();
        let writable = store.require_writable(&path);
        allow(0o700);
        assert_eq!(writable.is_err(), refused);
    }

    #[test]
    fn an_id_with_another_prefix_is_another_document() {
        let (_dir, store) = open_temp_store();
        let id = "urn:mif:550e8400-e29b-41d4-a716-446655440000";
        store
            .upsert(&id.to_uppercase(), &[1.0, 0.0], "h", "t")
            .unwrap();
        store.upsert(id, &[1.0, 0.0], "h", "t").unwrap();
        assert_eq!(store.count().unwrap(), 2);
    }

    #[test]
    fn a_plain_upsert_leaves_no_source_of_the_document_it_replaces() {
        let (_dir, store) = open_temp_store();
        store
            .upsert_document(&DocumentVectors {
                source: Some("a.md"),
                namespace: Some("n"),
                ..document("a", &[1.0, 0.0], &[])
            })
            .unwrap();
        store.upsert("a", &[1.0, 0.0], "h2", "t").unwrap();
        assert_eq!(store.origin("a").unwrap().unwrap().source, None);
    }

    #[test]
    fn a_write_waits_for_another_process_that_is_writing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vectors.db");
        let store = VectorStore::open(&path).unwrap();
        let id = "urn:mif:550e8400-e29b-41d4-a716-446655440000";
        let while_writing = |write: &dyn Fn()| {
            let other = Connection::open(&path).unwrap();
            other.execute_batch("BEGIN IMMEDIATE").unwrap();
            let ends = std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(200));
                other.execute_batch("COMMIT").unwrap();
            });
            write();
            ends.join().unwrap();
        };
        while_writing(&|| store.upsert(id, &[1.0, 0.0], "h", "t").unwrap());
        while_writing(&|| {
            store
                .upsert_document(&document(id, &[1.0, 0.0], &[]))
                .unwrap();
        });
        while_writing(&|| assert!(store.remove(id).unwrap()));
        store.upsert("a", &[1.0, 0.0], "h", "t").unwrap();
        let keep = std::collections::HashSet::<String>::new();
        while_writing(&|| assert_eq!(store.prune(&keep).unwrap(), ["a"]));
    }

    #[test]
    fn a_copy_under_another_spelling_is_replaced_and_named() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vectors.db");
        let store = VectorStore::open(&path).unwrap();
        let lower = "urn:mif:550e8400-e29b-41d4-a716-446655440000";
        let (a, b) = (dir.path().join("a.md"), dir.path().join("b.md"));
        for (id, file) in [(lower, &a), (&lower.replace("550e", "550E"), &b)] {
            std::fs::write(file, id).unwrap();
            store
                .conn
                .execute(
                    "INSERT INTO embeddings (id, dim, vector, content_hash, updated_at, source)
                     VALUES (?1, 0, x'', 'h', 't', ?2)",
                    params![id, document_source(&path, file)],
                )
                .unwrap();
        }
        let id_in = |file: &Path| std::fs::read_to_string(file).ok();
        let other = store.replaces(&path, lower, &a, id_in).unwrap().unwrap();
        assert_eq!(other.canonicalize().unwrap(), b.canonicalize().unwrap());
    }

    #[test]
    fn a_concept_an_earlier_release_stored_twice_is_not_current() {
        let (_dir, store) = open_temp_store();
        let id = "urn:mif:550e8400-e29b-41d4-a716-446655440000";
        let vector = [1.0_f32, 0.0];
        let with_text = PassageVector {
            text: Some("Summary"),
            ..passage(None, &vector)
        };
        let passages = [with_text];
        store
            .upsert_document(&document(id, &vector, &passages))
            .unwrap();
        assert!(store.is_current(id, "h", None).unwrap());
        store
            .conn
            .execute(
                "INSERT INTO embeddings (id, dim, vector, content_hash, updated_at)
                 SELECT 'urn:mif:550E8400-E29B-41D4-A716-446655440000', dim, vector, 'old', 't'
                 FROM embeddings",
                [],
            )
            .unwrap();
        assert!(!store.is_current(id, "h", None).unwrap());
        store
            .upsert_document(&document(id, &vector, &passages))
            .unwrap();
        assert!(store.is_current(id, "h", None).unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn a_store_that_may_not_be_looked_at_does_not_count_as_empty() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let closed = dir.path().join("closed");
        std::fs::create_dir(&closed).unwrap();
        let path = closed.join("vectors.db");
        drop(VectorStore::open(&path).unwrap());
        let allow = |mode| {
            std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        allow(0o000);
        // The administrator may look at it all the same.
        let refused = path.try_exists().is_err();
        let stats = multi_root_stats(&[path]);
        allow(0o700);
        assert_eq!(stats.is_err(), refused);
    }

    #[test]
    fn ids_lists_every_stored_id_in_order() {
        let (_dir, store) = open_temp_store();
        assert!(store.ids().unwrap().is_empty());
        store.upsert("b", &[1.0, 0.0], "h", "t").unwrap();
        store
            .upsert_document(&document("a", &[1.0, 0.0], &[passage(None, &[1.0, 0.0])]))
            .unwrap();

        assert_eq!(store.ids().unwrap(), vec!["a", "b"]);
    }

    #[test]
    fn is_current_needs_the_same_hash_and_current_passages() {
        let (_dir, store) = open_temp_store();
        let with_text = PassageVector {
            text: Some("Summary"),
            ..passage(None, &[1.0, 0.0])
        };
        // Passages stored without their text are not what an ingest leaves.
        store
            .upsert_document(&document(
                "textless",
                &[1.0, 0.0],
                &[passage(None, &[1.0, 0.0])],
            ))
            .unwrap();
        assert!(!store.is_current("textless", "h", None).unwrap());
        store
            .upsert_document(&document("doc", &[1.0, 0.0], &[with_text]))
            .unwrap();
        store.upsert("legacy", &[1.0, 0.0], "h", "t").unwrap();

        assert!(store.is_current("doc", "h", None).unwrap());
        assert!(!store.is_current("doc", "other-hash", None).unwrap());
        assert!(!store.is_current("doc", "h", Some("moved/doc.md")).unwrap());
        assert!(!store.is_current("legacy", "h", None).unwrap());
        assert!(!store.is_current("missing", "h", None).unwrap());
        store
            .upsert_document(&DocumentVectors {
                source: Some("records/placed.md"),
                ..document("placed", &[1.0, 0.0], &[with_text])
            })
            .unwrap();
        assert!(
            store
                .is_current("placed", "h", Some("records/placed.md"))
                .unwrap()
        );
        assert!(
            !store
                .is_current("placed", "h", Some("elsewhere/placed.md"))
                .unwrap()
        );
        assert!(!store.is_current("placed", "h", None).unwrap());

        // A writer that predates passages rewrote the row with the same
        // hash value the caller now asks about: the passages are stale.
        store
            .conn
            .execute(
                "UPDATE embeddings SET content_hash = 'h2' WHERE id = 'doc'",
                [],
            )
            .unwrap();
        assert!(!store.is_current("doc", "h2", None).unwrap());
    }

    #[test]
    fn document_source_is_relative_to_the_tree_that_holds_the_store() {
        let vault = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(vault.path().join(".mif")).unwrap();
        std::fs::create_dir_all(vault.path().join("records")).unwrap();
        let inside = vault.path().join("records").join("a.md");
        std::fs::write(&inside, "text").unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let outside = elsewhere.path().join("b.md");
        std::fs::write(&outside, "text").unwrap();
        let db_path = vault.path().join(".mif").join("vectors.db");

        // Not relative to this process's working directory, which is the
        // crate directory under test, but to the vault around the store.
        assert_eq!(document_source(&db_path, &inside), "records/a.md");
        // A file beneath neither the vault nor the working directory keeps
        // its absolute path.
        let absolute = document_source(&db_path, &outside);
        assert!(absolute.ends_with("/b.md"), "unexpected source: {absolute}");
        assert!(Path::new(&absolute).is_absolute() || cfg!(windows));
        // A file that does not exist yet is still given a source.
        let missing = vault.path().join("records").join("missing.md");
        assert!(document_source(&db_path, &missing).ends_with("missing.md"));
    }

    #[test]
    fn what_is_stored_after_the_listing_is_not_removed() {
        let dir = tempfile::tempdir().unwrap();
        let store = VectorStore::open(&dir.path().join("vectors.db")).unwrap();
        let put = |id, updated_at| {
            store
                .upsert_document(&DocumentVectors {
                    id,
                    vector: &[1.0, 0.0],
                    content_hash: "h",
                    updated_at,
                    ..Default::default()
                })
                .unwrap();
        };
        put("a", "1");
        put("b", "1");
        let listed = store.listing().unwrap();
        put("b", "2");
        put("c", "2");
        assert_eq!(store.remove_listed(&listed).unwrap(), ["a"]);
        assert_eq!(store.ids().unwrap(), ["b", "c"]);
    }

    #[test]
    fn a_path_that_looks_like_an_address_is_the_name_of_a_file() {
        assert_eq!(plain(Path::new("file:x.db")), Path::new("./file:x.db"));
        assert_eq!(plain(Path::new("a/file:x.db")), Path::new("a/file:x.db"));
    }

    #[test]
    fn the_own_store_is_first_in_the_statistics_and_counted_once() {
        let stats = |count| CorpusStats { count, dim: None };
        let (own, other) = (PathBuf::from("own.db"), PathBuf::from("other.db"));
        let mut read = vec![(own.clone(), stats(1))];
        own_store_first(&mut read, &own);
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].1.count, 1);
        let mut read = vec![(other.clone(), stats(2))];
        own_store_first(&mut read, &own);
        let paths: Vec<_> = read.iter().map(|(path, _)| path.clone()).collect();
        assert_eq!(paths, [own, other]);
        assert_eq!(read[0].1.count, 0);
    }

    #[test]
    fn a_store_has_to_be_a_file_with_a_name() {
        assert_eq!(plain(Path::new(":memory:")), Path::new("./:memory:"));
        assert!(matches!(
            VectorStore::open(Path::new("")),
            Err(StoreError::Open { .. })
        ));
    }

    #[test]
    fn a_source_is_the_same_for_a_store_named_through_its_parent() {
        let dir = tempfile::tempdir().unwrap();
        let below = dir.path().join("x").join("y");
        std::fs::create_dir_all(&below).unwrap();
        let file = dir.path().join("x").join("f.md");
        std::fs::write(&file, "").unwrap();
        let straight = dir.path().join("x").join("vectors.db");
        let around = below.join("..").join("vectors.db");
        assert_eq!(document_source(&straight, &file), "x/f.md");
        assert_eq!(document_source(&around, &file), "x/f.md");
    }
}
