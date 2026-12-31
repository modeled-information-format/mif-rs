//! MCP server for the MIF (Modeled Information Format) ecosystem.
//!
//! Exposes fifteen operations as MCP tools, the mif-docs skills, and batch
//! jobs as tasks (see [`server`]). Among the tools: `validate_mif_document`,
//! `resolve_ontology_reference`, `ingest_mif_document`,
//! `search_documents`, `find_similar_documents`, `corpus_stats`,
//! `roundtrip_mif_document`, `emit_jsonld_document`, and
//! `emit_markdown_document`. Each is a thin wrapper calling the identical
//! `mif-schema`/`mif-ontology`/`mif-frontmatter`/`mif-embed`/`mif-store`
//! functions `mif-cli` calls — kept deliberately in lockstep rather than
//! diverging.
//!
//! An MCP client is inherently a machine consumer (there is no terminal to
//! detect), so every failure renders as a compact RFC 9457
//! `application/problem+json` envelope via [`mif_problem`] rather than plain
//! text — see [`McpError::to_problem`].

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use mif_problem::{ProblemMeta, ToProblem};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::transport::stdio;
use rmcp::{ServiceExt, schemars, tool, tool_router};

mod apps;
mod audit;
mod batch;
mod docset;
mod identifier;
mod ontology;
mod project;
mod server;
mod skills;

/// Parameters for the `validate_mif_document` tool.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct ValidateParams {
    /// Path to the MIF document (markdown with frontmatter, or a JSON-LD
    /// projection) to validate.
    file: PathBuf,
    /// MIF level floor to additionally require (1, 2, or 3). Level 1's
    /// per-document fields are already covered by the canonical schema, so
    /// the default is a plain schema validation. MIF 1.4.0 Level 1 also
    /// requires an OKF bundle, which this per-file check does not cover.
    level: Option<u8>,
    /// Directory containing ontology definition YAML files. If given, the document is
    /// also checked against the ontology that it names: its types, attributes,
    /// namespace, and relationships with their targets. An error makes
    /// the document invalid; a warning is in the answer.
    ontologies_dir: Option<PathBuf>,
    /// With `ontologies_dir`: an undeclared attribute, namespace, or
    /// `metadata` key of a relationship is an error, and not a warning. Off by default.
    strict: Option<bool>,
    /// With `ontologies_dir`: a folder that holds the document, also at a depth. If the document is in
    /// no bundle, the targets of its relationships are looked for in this folder
    /// too. To check a document again that a batch tool reported, give the `dir`
    /// of that call.
    dir: Option<PathBuf>,
    /// The shape a JSON-LD document is read in. Ignored for
    /// markdown, whose shape is auto-detected. `"v1-canonical"` (default,
    /// the MIF v1.0 authoring convention) or `"pre-projected"`.
    #[serde(default)]
    shape: Option<String>,
}

/// Parameters for the `resolve_ontology_reference` tool.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct ResolveParams {
    /// The ontology ID to resolve.
    id: String,
    /// Directory containing ontology definition YAML files.
    ontologies_dir: PathBuf,
}

/// Parameters for the `ingest_mif_document` tool.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct IngestParams {
    /// Path to the MIF document (markdown with frontmatter, or a JSON-LD
    /// projection) to ingest.
    file: PathBuf,
    /// Path to the `SQLite` vector store database. Defaults to
    /// the store kept for the project in the current directory, under
    /// `$XDG_DATA_HOME/mif/stores`, created if absent.
    db_path: Option<PathBuf>,
    /// Directory containing ontology definition YAML files. If given, the document is
    /// also checked against the ontology that it names: its types, attributes,
    /// namespace, and relationships with their targets. With an error
    /// it is not stored; a warning is in the answer.
    ontologies_dir: Option<PathBuf>,
    /// With `ontologies_dir`: an undeclared attribute, namespace, or
    /// `metadata` key of a relationship is an error, and not a warning. Off by default.
    strict: Option<bool>,
    /// With `ontologies_dir`: a folder that holds the document, also at a depth. If the document is in
    /// no bundle, the targets of its relationships are looked for in this folder
    /// too. To check a document again that a batch tool reported, give the `dir`
    /// of that call.
    dir: Option<PathBuf>,
    /// The shape a JSON-LD document is read in. Ignored for
    /// markdown, whose shape is auto-detected. `"v1-canonical"` (default,
    /// the MIF v1.0 authoring convention) or `"pre-projected"`.
    #[serde(default)]
    shape: Option<String>,
}

/// The result of successfully ingesting one MIF document.
#[derive(Debug, serde::Serialize)]
struct IngestReport {
    /// Always `"ok"` on success (the schema check is both the
    /// lint and the validation of a document; both names are kept for
    /// callers that read either).
    lint: &'static str,
    /// Always `"ok"` on success.
    validate: &'static str,
    /// Always `"lossless"` on success.
    roundtrip: &'static str,
    /// Dimensionality of the stored embedding vector.
    embedding_dim: usize,
    /// How many passages the document was embedded as: a summary passage
    /// plus one or more per body section.
    passages: usize,
    /// The embedding model's Hugging Face Hub id.
    model: &'static str,
    /// The hub commit the model files came from, when the local cache
    /// recorded it.
    #[serde(skip_serializing_if = "Option::is_none")]
    model_version: Option<String>,
    /// Whether the stored vector is L2-normalized.
    normalized: bool,
    /// Always `true` on success.
    stored: bool,
    /// The warnings of the check against the document's ontology, and what
    /// limited it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    ontology: Vec<String>,
    /// The document ID the embedding was stored under.
    id: String,
    /// The vector store database path used.
    db: String,
    /// Says that the store of an earlier release is there and not used, or
    /// that the document replaced that of another file with the same id.
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
}

/// Parameters for the `search_documents` tool.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct SearchParams {
    /// The query text to embed and rank stored documents against.
    query: String,
    /// Path to the `SQLite` vector store database. Defaults to
    /// the store kept for the project in the current directory, under
    /// `$XDG_DATA_HOME/mif/stores`.
    db_path: Option<PathBuf>,
    /// Additional `SQLite` vector store database(s) to search alongside
    /// `db_path` (or its default), merged into one ranked list: by cosine
    /// similarity in `semantic` mode; in `hybrid` mode cosine similarities
    /// are ranked together and each document keeps the lexical rank it has
    /// in its own store. Empty or omitted means single-root search. A root listed more
    /// than once (the same path given as both `db_path` and in
    /// `extra_db_paths`, or repeated within `extra_db_paths`) is read
    /// once.
    #[serde(default)]
    extra_db_paths: Vec<PathBuf>,
    /// Maximum number of ranked results to return. Defaults to 10.
    limit: Option<usize>,
    /// Only documents whose id starts with this, in the letter case it was
    /// stored with.
    id_prefix: Option<String>,
    /// Only documents whose source path, as recorded at ingest, starts with
    /// this. The path is relative to the directory that holds the store's
    /// own directory (for `vault/.mif/vectors.db`, `vault`); for the
    /// default store, and one named `vectors.db` or `./vectors.db`, to the
    /// current directory at ingest. Documents ingested before sources were recorded never match.
    source_prefix: Option<String>,
    /// Only documents whose MIF namespace starts with this. `semantic`, `episodic`,
    /// and `procedural` are the same with and without an underscore in front.
    namespace_prefix: Option<String>,
    /// Only documents whose ontology entity type (`entity.entity_type`) is
    /// exactly one of these. Empty or omitted means any. Documents ingested
    /// before types were recorded never match.
    #[serde(default)]
    entity_types: Vec<String>,
    /// No document whose ontology entity type is exactly one of these.
    #[serde(default)]
    exclude_entity_types: Vec<String>,
    /// Only documents whose concept type (`conceptType`) is exactly one of
    /// these. Empty or omitted means any.
    #[serde(default)]
    concept_types: Vec<String>,
    /// No document whose concept type is exactly one of these.
    #[serde(default)]
    exclude_concept_types: Vec<String>,
    /// How to rank. `hybrid` (the default) fuses the semantic ranking with
    /// a lexical one over passage text, so an identifier or an exact term
    /// is found by the text that holds it. `semantic` ranks by cosine
    /// similarity alone.
    mode: Option<SearchModeParam>,
}

/// The `mode` of a `search_documents` call.
#[derive(Debug, Clone, Copy, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
enum SearchModeParam {
    /// Rank by cosine similarity alone.
    Semantic,
    /// Rank by reciprocal rank fusion of cosine similarity and `bm25`.
    Hybrid,
}

/// Parameters for the `get_passage` tool.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct GetPassageParams {
    /// The id of an ingested document (as reported by `ingest_mif_document`
    /// and `search_documents`).
    id: String,
    /// The heading of the section to return, as `search_documents` reports
    /// it. Omit for what a match with no heading points at: the document's
    /// summary, then any text before its first heading.
    heading: Option<String>,
    /// Path to the `SQLite` vector store database. Defaults to
    /// the store kept for the project in the current directory, under
    /// `$XDG_DATA_HOME/mif/stores`.
    db_path: Option<PathBuf>,
    /// Additional `SQLite` vector store database(s) to look in after
    /// `db_path` (or its default). The document comes from the first root,
    /// in that order, that holds it.
    #[serde(default)]
    extra_db_paths: Vec<PathBuf>,
}

/// Where a passage or a section sits in its document's body: character
/// offsets (the first character is 0; `end_char` is just past the last) and
/// lines (the first line is 1), both counted from the start of the body.
#[derive(Debug, Default, serde::Serialize)]
struct SpanEntry {
    /// Offset of the first character.
    start_char: usize,
    /// Offset just past the last character.
    end_char: usize,
    /// The line the text starts on.
    start_line: usize,
    /// The line the text ends on.
    end_line: usize,
}

impl From<mif_store::PassageSpan> for SpanEntry {
    fn from(span: mif_store::PassageSpan) -> Self {
        Self {
            start_char: span.start_char,
            end_char: span.end_char,
            start_line: span.start_line,
            end_line: span.end_line,
        }
    }
}

/// One section returned by `get_passage`.
#[derive(Debug, serde::Serialize)]
struct SectionEntry {
    /// The section's heading; `null` for the document's summary and for
    /// text before its first heading.
    heading: Option<String>,
    /// The section's markdown as it was written, or the summary's text.
    text: String,
    /// Where the section sits in the document's body; `null` for the
    /// summary alone.
    span: Option<SpanEntry>,
}

/// The result of a `get_passage` call.
#[derive(Debug, serde::Serialize)]
struct GetPassageResult {
    /// The document's id.
    id: String,
    /// The sections with the heading asked for, in document order: more
    /// than one when the heading occurs more than once.
    sections: Vec<SectionEntry>,
    /// The store root the document came from, when more than one root was
    /// queried.
    #[serde(skip_serializing_if = "Option::is_none")]
    root: Option<String>,
}

/// Parameters for the `remove_document` tool.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct RemoveParams {
    /// The id of the document to remove (as returned by
    /// `ingest_mif_document`).
    id: String,
    /// Path to the `SQLite` vector store database. Defaults to
    /// the store kept for the project in the current directory, under
    /// `$XDG_DATA_HOME/mif/stores`.
    db_path: Option<PathBuf>,
}

/// The result of a `remove_document` call.
#[derive(Debug, serde::Serialize)]
struct RemoveReport {
    /// The id that was asked for.
    id: String,
    /// Whether anything was stored for the id, and so removed.
    removed: bool,
    /// The vector store database path used.
    db: String,
}

/// Parameters for the `find_similar_documents` tool.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct FindSimilarParams {
    /// The id of an already-ingested document (as returned by
    /// `ingest_mif_document`).
    id: String,
    /// Path to the `SQLite` vector store database. Defaults to
    /// the store kept for the project in the current directory, under
    /// `$XDG_DATA_HOME/mif/stores`.
    db_path: Option<PathBuf>,
    /// Additional `SQLite` vector store database(s) to search alongside
    /// `db_path` (or its default). See `search_documents`'
    /// `extra_db_paths` for the exact semantics. `id` is looked up across
    /// every root (`db_path` first, then `extra_db_paths` in order) and
    /// excluded from the merged results wherever it appears.
    #[serde(default)]
    extra_db_paths: Vec<PathBuf>,
    /// Maximum number of ranked results to return, excluding `id` itself.
    /// Defaults to 10.
    limit: Option<usize>,
}

/// Parameters for the `corpus_stats` tool.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct CorpusStatsParams {
    /// Path to the `SQLite` vector store database. Defaults to
    /// the store kept for the project in the current directory, under
    /// `$XDG_DATA_HOME/mif/stores`.
    db_path: Option<PathBuf>,
    /// Additional `SQLite` vector store database(s) to summarize alongside
    /// `db_path` (or its default). See `search_documents`' `extra_db_paths`
    /// for the exact semantics.
    #[serde(default)]
    extra_db_paths: Vec<PathBuf>,
}

/// Parameters for the `roundtrip_mif_document` tool.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct RoundtripParams {
    /// Path to the MIF document (markdown with frontmatter, or a JSON-LD
    /// projection) to check.
    file: PathBuf,
    /// The shape a JSON-LD document is read in. Ignored
    /// for markdown input, whose shape is auto-detected. `"v1-canonical"`
    /// (default, the MIF v1.0 authoring convention) or `"pre-projected"`.
    #[serde(default)]
    shape: Option<String>,
}

/// Parameters for the `emit_jsonld_document` tool.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct EmitJsonldParams {
    /// Path to the MIF document (markdown with frontmatter, or a JSON-LD
    /// projection) to project.
    file: PathBuf,
    /// Write the JSON-LD projection to this path, inside the project folder,
    /// instead of returning it inline.
    #[serde(default)]
    out: Option<PathBuf>,
    /// The shape a JSON-LD document is read in. Ignored
    /// for markdown input, whose shape is auto-detected. `"v1-canonical"`
    /// (default, the MIF v1.0 authoring convention) or `"pre-projected"`.
    #[serde(default)]
    shape: Option<String>,
}

/// Parameters for the `emit_markdown_document` tool.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct EmitMarkdownParams {
    /// Path to the JSON-LD MIF document to project.
    file: PathBuf,
    /// Write the markdown to this path, inside the project folder, instead of
    /// returning it inline.
    #[serde(default)]
    out: Option<PathBuf>,
    /// The shape a JSON-LD document is read in: `"v1-canonical"` (default, the
    /// MIF v1.0 authoring convention) or `"pre-projected"`.
    #[serde(default)]
    shape: Option<String>,
}

/// The default result limit for `search_documents`/`find_similar_documents`
/// when the caller does not specify one.
const DEFAULT_LIMIT: usize = 10;

/// One ranked match returned by `search_documents`/`find_similar_documents`.
#[derive(Debug, Default, serde::Serialize)]
struct MatchEntry {
    /// The matching document's id.
    id: String,
    /// What the matches are ordered by. From `find_similar_documents`, and
    /// from `search_documents` in `semantic` mode, the cosine similarity to
    /// the query, in `-1.0..=1.0`. From `search_documents` in `hybrid` mode,
    /// the reciprocal rank fusion of the document's cosine rank and its
    /// lexical rank, which is never above `2/61`; compare `cosine` instead
    /// when a similarity threshold is wanted.
    score: f32,
    /// Cosine similarity of the query to the document's best-matching
    /// passage, from `search_documents` in either mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    cosine: Option<f32>,
    /// The `bm25` value of the document's best lexical match (more negative
    /// is more relevant), from `search_documents` in `hybrid` mode when a
    /// passage of the document holds a query term.
    #[serde(skip_serializing_if = "Option::is_none")]
    bm25: Option<f32>,
    /// The path the document was ingested from.
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    /// The document's title.
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    /// The document's ontology entity type, from `search_documents`.
    #[serde(skip_serializing_if = "Option::is_none")]
    entity_type: Option<String>,
    /// The document's concept type, from `search_documents`.
    #[serde(skip_serializing_if = "Option::is_none")]
    concept_type: Option<String>,
    /// The matching passage's own text, from `search_documents`. Pass
    /// `heading` to `get_passage` for the whole section as written.
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    /// Where that text sits in the document's body.
    #[serde(skip_serializing_if = "Option::is_none")]
    span: Option<SpanEntry>,
    /// The heading of the document's best-matching passage, from
    /// `search_documents`. Omitted when that passage has no heading (the
    /// summary, or text before the first heading), for a document ingested
    /// before passages existed, and always by `find_similar_documents`.
    #[serde(skip_serializing_if = "Option::is_none")]
    heading: Option<String>,
    /// The store root this match came from, when more than one root was
    /// queried (`extra_db_paths` was non-empty). Omitted entirely for
    /// single-root queries, so the JSON shape single-root callers already
    /// depend on is unchanged.
    #[serde(skip_serializing_if = "Option::is_none")]
    root: Option<String>,
}

/// The result of a `search_documents`/`find_similar_documents` query.
#[derive(Debug, serde::Serialize)]
struct SearchResult {
    /// Ranked matches, most similar first.
    matches: Vec<MatchEntry>,
}

/// One additional store root's own statistics, nested under
/// [`CorpusStatsResult::extra_roots`].
#[derive(Debug, serde::Serialize)]
struct RootStats {
    /// The vector store database path.
    db: String,
    /// Total number of embeddings stored at this root.
    count: u64,
    /// The dimensionality of a stored embedding at this root, if non-empty.
    dim: Option<usize>,
}

/// The result of a `corpus_stats` query.
///
/// `count`/`dim`/`db` describe the primary root alone: `db_path`, or its
/// default, or the first of `extra_db_paths` when the store of an earlier
/// release is among them and there is no default one.
/// `total_count` and `extra_roots` are populated only when `extra_db_paths`
/// was non-empty and omitted entirely otherwise, so a single-root query's
/// JSON output carries no multi-root field.
#[derive(Debug, serde::Serialize)]
struct CorpusStatsResult {
    /// Total number of embeddings stored at the primary root.
    count: u64,
    /// The dimensionality of a stored embedding at the primary root, if
    /// non-empty.
    dim: Option<usize>,
    /// The primary vector store database path used.
    db: String,
    /// The project folder the server works on.
    #[serde(skip_serializing_if = "Option::is_none")]
    project: Option<String>,
    /// Where the project folder was learned from: `--project`,
    /// `MIF_PROJECT_DIR`, or the folder the server was started in.
    #[serde(skip_serializing_if = "Option::is_none")]
    project_from: Option<&'static str>,
    /// How many passage vectors the primary root holds. Only present for a
    /// single-root query.
    #[serde(skip_serializing_if = "Option::is_none")]
    passages: Option<u64>,
    /// How many of the primary root's documents have no passages, because
    /// they have not been ingested since passages existed. Only present for
    /// a single-root query.
    #[serde(skip_serializing_if = "Option::is_none")]
    documents_without_passages: Option<u64>,
    /// How many of the primary root's documents have no passage text, so
    /// `hybrid` search ranks them by their vectors alone until they are
    /// ingested again. Only present for a single-root query.
    #[serde(skip_serializing_if = "Option::is_none")]
    documents_without_text: Option<u64>,
    /// The summed count across the primary root and every `extra_db_paths`
    /// root. Only present when `extra_db_paths` was non-empty.
    #[serde(skip_serializing_if = "Option::is_none")]
    total_count: Option<u64>,
    /// Each `extra_db_paths` root's own statistics, in the order given.
    /// Empty (and omitted from the JSON output) for a single-root query.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    extra_roots: Vec<RootStats>,
    /// Says that the store of an earlier release is there and not used.
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
}

/// Errors reported by the `mif-mcp` binary itself.
#[derive(Debug, thiserror::Error)]
enum McpError {
    /// Failed to read an input file.
    #[error("failed to read {path}: {source}")]
    Io {
        /// The path that failed to read.
        path: String,
        /// The underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// Failed to write a file, or to create the folder of a new store.
    #[error("failed to write {path}: {source}")]
    Write {
        /// The path that could not be written.
        path: String,
        /// The underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// The input file was not valid JSON.
    #[error("failed to parse {path} as JSON: {source}{hint}")]
    Json {
        /// The path that failed to parse.
        path: String,
        /// What to do about it, when the file was read as JSON only because
        /// it did not open with frontmatter; empty otherwise.
        hint: &'static str,
        /// The underlying parse error.
        #[source]
        source: serde_json::Error,
    },
    /// Schema validation failed.
    #[error(transparent)]
    Schema(#[from] mif_schema::MifSchemaError),
    /// Ontology loading or resolution failed.
    #[error(transparent)]
    Ontology(#[from] mif_ontology::OntologyError),
    /// Frontmatter parsing, projection, or round-trip verification failed.
    #[error(transparent)]
    Frontmatter(#[from] mif_frontmatter::FrontmatterError),
    /// Computing the document's embedding failed.
    #[error(transparent)]
    Embed(#[from] mif_embed::EmbedError),
    /// The folder for vector stores could not be found.
    #[error(transparent)]
    Folders(#[from] mif_core::FoldersError),
    /// Storing the embedding vector failed.
    #[error(transparent)]
    Store(#[from] mif_store::StoreError),
    /// A bundle's configuration cannot be used.
    #[error(transparent)]
    Bundle(#[from] mif_core::BundleError),
    /// `resolve_identifier` was given no bundle, and the project folder is none.
    #[error("no bundle was given, and the project folder has no .mif/config.yaml")]
    NoBundle,
    /// A tool that writes was given a path outside the project folder.
    #[error("{path} is outside the project folder {project}")]
    OutsideProject {
        /// The path that was refused.
        path: String,
        /// The project folder.
        project: String,
    },
    /// A tool was called with arguments it does not take.
    #[error("the arguments are not the tool's: {0}")]
    Arguments(String),
    /// The project folder is the root of the file system, so every path is
    /// inside it and none can be told to be the project's.
    #[error("{path} is refused: the project folder, {project}, is the root of the file system")]
    NoProject {
        /// The path that was refused.
        path: String,
        /// The project folder.
        project: String,
    },
    /// A batch came to a document whose id an earlier file of the same run
    /// has. A store holds one document per id, so storing it
    /// would replace the first.
    #[error(
        "the id '{id}' is that of {first} too, which this run came to first: {path} is not stored"
    )]
    DuplicateId {
        /// The id both files have.
        id: String,
        /// The file that was not stored.
        path: String,
        /// The file that was.
        first: String,
    },
    /// `find_similar_documents` or `get_passage` named an id that was never
    /// ingested.
    #[error("no document with id '{0}' has been ingested into this vector store")]
    DocumentNotFound(String),
    /// `get_passage` found the document but nothing stored for it under the
    /// heading asked for.
    #[error(
        "no {} is stored for document '{id}'",
        heading.as_ref().map_or_else(|| "summary".to_string(), |heading| format!("section headed '{heading}'"))
    )]
    SectionNotFound {
        /// The document that was found.
        id: String,
        /// The heading asked for; `None` for the summary.
        heading: Option<String>,
    },
    /// An error of the store or the model ended a corpus ingest that had
    /// already come to some documents.
    #[error("{source}. {so_far}")]
    Ended {
        /// What ended it.
        #[source]
        source: Box<Self>,
        /// What had become of the documents before that.
        so_far: String,
    },
    /// A tool panicked. Nothing here says why: the message of a panic may
    /// quote a document, and is written to standard error alone.
    #[error(
        "the call did not finish, because of a defect in the server{}",
        so_far.map_or_else(String::new, |(done, total)| {
            format!(". Before that, it was done with {done} of {total} documents")
        })
    )]
    Unfinished {
        /// How many documents of how many a batch job was done with.
        so_far: Option<(usize, usize)>,
    },
    /// A JSON-LD projection could not be serialized to JSON text.
    #[error("failed to serialize JSON-LD: {source}")]
    JsonSerialize {
        /// The underlying serialization error.
        #[source]
        source: serde_json::Error,
    },
}

impl McpError {
    /// This error as a problem that says what to do about it.
    #[must_use]
    fn advise(&self, advice: &str) -> mif_problem::ProblemDetails {
        self.meta()
            .into_details(env!("CARGO_PKG_NAME"), self.to_string())
            .with_suggested_fix(mif_problem::SuggestedFix::new(
                advice,
                mif_problem::Applicability::MaybeIncorrect,
            ))
    }

    #[must_use]
    const fn meta(&self) -> ProblemMeta {
        match self {
            Self::Io { .. } => ProblemMeta {
                slug: "mif-mcp-io",
                version: "v1",
                title: "Failed to read an input file",
                status: 500,
                exit_code: 1,
            },
            Self::Write { .. } => ProblemMeta {
                slug: "mif-mcp-write-failure",
                version: "v1",
                title: "Failed to write a file",
                status: 500,
                exit_code: 1,
            },
            Self::Json { .. } => ProblemMeta {
                slug: "mif-mcp-invalid-json",
                version: "v1",
                title: "Input file is not valid JSON",
                status: 400,
                exit_code: 2,
            },
            Self::NoBundle => ProblemMeta {
                slug: "mif-mcp-no-bundle",
                version: "v1",
                title: "No bundle to resolve in",
                status: 404,
                exit_code: 2,
            },
            Self::OutsideProject { .. } => ProblemMeta {
                slug: "mif-mcp-outside-project",
                version: "v1",
                title: "The path is outside the project folder",
                status: 403,
                exit_code: 2,
            },
            Self::Arguments(_) => ProblemMeta {
                slug: "mif-mcp-invalid-arguments",
                version: "v1",
                title: "The arguments are not the tool's",
                status: 400,
                exit_code: 2,
            },
            Self::NoProject { .. } => ProblemMeta {
                slug: "mif-mcp-no-project",
                version: "v1",
                title: "The project folder is the root of the file system",
                status: 403,
                exit_code: 2,
            },
            Self::DuplicateId { .. } => ProblemMeta {
                slug: "mif-mcp-duplicate-id",
                version: "v1",
                title: "Two documents of one run have the same id",
                status: 409,
                exit_code: 2,
            },
            Self::DocumentNotFound(_) => ProblemMeta {
                slug: "mif-mcp-document-not-found",
                version: "v1",
                title: "No document with the given id has been ingested",
                status: 404,
                exit_code: 3,
            },
            Self::SectionNotFound { .. } => ProblemMeta {
                slug: "mif-mcp-section-not-found",
                version: "v1",
                title: "No such section is stored for the document",
                status: 404,
                exit_code: 3,
            },
            Self::JsonSerialize { .. } => ProblemMeta {
                slug: "mif-mcp-json-serialize-failure",
                version: "v1",
                title: "Failed to serialize JSON-LD to text",
                status: 500,
                exit_code: 1,
            },
            Self::Unfinished { .. } => ProblemMeta {
                slug: "mif-mcp-unfinished",
                version: "v1",
                title: "The call did not finish",
                status: 500,
                exit_code: 1,
            },
            // Schema/Ontology/Frontmatter/Embed/Store carry their own
            // `ProblemMeta` internally; see `to_problem` below, which
            // delegates to them directly.
            Self::Schema(_)
            | Self::Ontology(_)
            | Self::Frontmatter(_)
            | Self::Embed(_)
            | Self::Folders(_)
            | Self::Bundle(_)
            | Self::Store(_)
            | Self::Ended { .. } => ProblemMeta {
                slug: "delegated",
                version: "v1",
                title: "Delegated error",
                status: 500,
                exit_code: 1,
            },
        }
    }
}

impl ToProblem for McpError {
    fn to_problem(&self) -> mif_problem::ProblemDetails {
        match self {
            Self::Schema(inner) => inner.to_problem(),
            Self::Ontology(inner) => inner.to_problem(),
            Self::Frontmatter(inner) => inner.to_problem(),
            Self::Embed(inner) => inner.to_problem(),
            Self::Folders(inner) => inner.to_problem(),
            Self::Bundle(inner) => inner.to_problem(),
            Self::Store(inner) => inner.to_problem(),
            Self::Write { source, .. } => {
                let (status, fix) = mif_problem::classify_write_error(source);
                let mut problem = self
                    .meta()
                    .into_details(env!("CARGO_PKG_NAME"), self.to_string());
                problem.status = status;
                problem.with_suggested_fix(fix)
            },
            Self::Io { source, .. } => {
                let (status, fix, action) = mif_problem::classify_io_error(source);
                let mut problem = self
                    .meta()
                    .into_details(env!("CARGO_PKG_NAME"), self.to_string());
                problem.status = status;
                problem.with_suggested_fix(fix).with_code_action(action)
            },
            Self::DocumentNotFound(_) => self
                .advise(
                    "Ingest the document first with the `ingest_mif_document` tool, or check \
                     the id for a typo.",
                )
                .with_code_action(mif_problem::CodeAction::new(
                    "Ingest the document first",
                    "quickfix",
                    mif_problem::Applicability::MaybeIncorrect,
                )),
            Self::DuplicateId { .. } => self.advise(
                "Give one of the two documents an id of its own, or leave the copy out, \
                     then ingest again.",
            ),
            Self::OutsideProject { .. } => self.advise(
                "Use a path inside the project folder. To ingest documents from elsewhere, \
                     name the store to put them in with `db_path`. To work on another folder, \
                     start the server with `--project <folder>` or `MIF_PROJECT_DIR` naming \
                     it. Tools that only read, such as `validate_mif_document`, take any path.",
            ),
            Self::NoBundle => self.advise(
                "Name the root folder of the bundle with `bundle`, or start the server with \
                     `--project <folder>` naming a folder that has a `.mif/config.yaml`.",
            ),
            Self::Arguments(_) => self.advise(
                "Call the tool again with the arguments its input schema lists in \
                     `tools/list`, each of the type given there.",
            ),
            Self::NoProject { .. } => self.advise(
                "Start the server with `--project <folder>` or `MIF_PROJECT_DIR` naming the \
                     folder to work on. To ingest documents without one, name the store to put \
                     them in with `db_path`.",
            ),
            Self::SectionNotFound { heading: None, .. } => self.advise(
                "Name a heading that `search_documents` reports. A document ingested by a \
                     release before 0.13.0 has no summary until it is ingested again.",
            ),
            Self::SectionNotFound { .. } => self.advise(
                "Use a heading exactly as `search_documents` reports it. A document \
                     ingested by a release before 0.13.0 has no sections until it is ingested \
                     again.",
            ),
            Self::Json { .. } => self.advise(
                "For JSON-LD, correct the syntax. `emit_markdown_document` takes nothing \
                     else. For another tool, open a markdown document with a block of YAML \
                     frontmatter between two lines that are exactly `---`.",
            ),
            Self::Unfinished { .. } => self.advise(
                "Report what the server wrote to standard error. A corpus ingest keeps the \
                     documents that it had stored; with `changed_only`, the next one leaves \
                     them alone.",
            ),
            Self::Ended { source, .. } => {
                let mut problem = source.to_problem();
                problem.detail = self.to_string();
                problem
            },
            Self::JsonSerialize { .. } => self
                .meta()
                .into_details(env!("CARGO_PKG_NAME"), self.to_string()),
        }
    }
}

/// Validates one MIF document: projects markdown-with-frontmatter or
/// JSON-LD input to JSON-LD via [`project_to_jsonld`] (proving the
/// markdown <-> JSON-LD round trip is lossless either way), then
/// schema-checks the result against the canonical schema and the requested
/// `level` floor (1, 2, or 3; defaults to 1). Unlike
/// [`ingest_mif_document_inner`], this has no side effects: no embedding
/// model load, no vector store write. Returns the JSON-LD.
///
/// # Errors
///
/// Returns [`McpError`] if the file cannot be read, is not valid
/// JSON-LD/frontmatter, does not round-trip losslessly, does not conform to
/// the canonical MIF schema, does not satisfy the requested level floor, or
/// `level` is not 1, 2, or 3.
fn validate_mif_document_inner(
    file: &Path,
    level: Option<u8>,
    shape: mif_frontmatter::FrontmatterShape,
) -> Result<serde_json::Value, McpError> {
    let contents = std::fs::read_to_string(file).map_err(|source| McpError::Io {
        path: file.display().to_string(),
        source,
    })?;
    let jsonld = project_to_jsonld(file, &contents, shape)?;
    let level = mif_schema::Level::try_from(level.unwrap_or(1))?;
    mif_schema::validate_level(&jsonld, level)?;
    Ok(jsonld)
}

/// Validates one document, and checks it against the ontology it names if the
/// call asks for that. The verdict is the first line; warnings of the check
/// follow it.
fn validate_one(params: &ValidateParams) -> Result<String, McpError> {
    let shape = parse_shape(params.shape.as_deref())?;
    let file = &params.file;
    let ontologies = params.ontologies_dir.as_deref();
    let fit = ontology::Fit::of_one(ontologies, params.strict, file, params.dir.as_deref())?;
    let jsonld = validate_mif_document_inner(file, params.level, shape)?;
    let mut lines = vec![format!("{}: valid", file.display())];
    let (warnings, notes) = fit.check_one(file, &jsonld)?;
    lines.extend(warnings);
    lines.extend(notes.into_iter().map(|note| format!("note: {note}")));
    Ok(lines.join("\n"))
}

fn resolve_ontology_reference_inner(id: &str, ontologies_dir: &Path) -> Result<String, McpError> {
    let corpus = mif_ontology::load_corpus_from_dir(ontologies_dir)?;
    let chain = mif_ontology::resolve_chain(id, &corpus)?;
    Ok(chain
        .iter()
        .map(|ontology| format!("{} ({})", ontology.id, ontology.version))
        .collect::<Vec<_>>()
        .join(" -> "))
}

/// Projects `contents` to a JSON-LD document and proves the markdown <->
/// JSON-LD round trip is lossless, dispatching on whether `contents` is
/// markdown-with-frontmatter (starts with `---`) or already JSON-LD. A
/// leading UTF-8 BOM (common in files saved by some Windows editors) is
/// stripped first so it doesn't defeat that dispatch.
fn project_to_jsonld(
    path: &Path,
    contents: &str,
    shape: mif_frontmatter::FrontmatterShape,
) -> Result<serde_json::Value, McpError> {
    let jsonld = jsonld_of(path, contents)?;
    if is_markdown(contents) {
        mif_frontmatter::roundtrip_lossless(without_mark(contents))?;
    } else {
        // mif_frontmatter::jsonld_roundtrip_lossless proves the JSON-LD ->
        // markdown -> JSON-LD round trip is genuinely lossless (compares
        // reconstructed values against the original, not merely that the
        // derived markdown is stable under a further cycle — real data
        // loss, like a `timestamp` field with no backing
        // `created`/`modified` to regenerate it from, must surface here).
        mif_frontmatter::jsonld_roundtrip_lossless(&jsonld, shape)?;
    }
    Ok(jsonld)
}

/// `contents` without a leading byte order mark.
#[must_use]
fn without_mark(contents: &str) -> &str {
    contents.strip_prefix('\u{feff}').unwrap_or(contents)
}

/// Whether `contents` is markdown with frontmatter, and not JSON-LD.
#[must_use]
fn is_markdown(contents: &str) -> bool {
    without_mark(contents).trim_start().starts_with("---")
}

/// The JSON-LD form of `contents`, with no proof of a round trip.
fn jsonld_of(path: &Path, contents: &str) -> Result<serde_json::Value, McpError> {
    let contents = without_mark(contents);
    if is_markdown(contents) {
        let (frontmatter, body) = mif_frontmatter::parse_markdown(contents)?;
        return Ok(mif_frontmatter::md_to_jsonld(&frontmatter, &body)?);
    }
    serde_json::from_str(contents).map_err(|source| McpError::Json {
        path: path.display().to_string(),
        hint: mif_frontmatter::no_frontmatter_hint(path, contents),
        source,
    })
}

/// A stable, non-cryptographic hash of `contents`, used only to detect
/// whether a document's content changed since it was last ingested. FNV-1a
/// is used rather than `std`'s `DefaultHasher`, whose algorithm is
/// explicitly documented as unstable across Rust versions and would make
/// this "stable" claim false for a value that outlives a single build.
///
/// The hash is of the text as `mif_frontmatter::normalize_text` gives it,
/// which is the text the document was read as: saving a document with the
/// other line endings, or with a byte order mark, does not change it.
#[must_use]
fn content_hash(contents: &str) -> String {
    const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
    let contents = mif_frontmatter::normalize_text(contents);
    let mut hash = FNV_OFFSET_BASIS;
    for byte in contents.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    format!("{hash:016x}")
}

/// Runs the full ingestion pipeline for one MIF document: validate (lint),
/// prove a lossless round trip, embed its passages, and store them.
///
/// A document that does not pass the check in `fit` is not stored.
fn ingest_mif_document_inner(
    file: &Path,
    db_path: Option<&Path>,
    shape: mif_frontmatter::FrontmatterShape,
    fit: ontology::Fit,
) -> Result<IngestReport, McpError> {
    let mut run = IngestRun::default();
    let document = prepare(file, db_path, shape, &run)?;
    let (mut found, notes) = fit.check_one(file, &document.jsonld)?;
    found.extend(notes);
    let mut report = run.store(document, db_path)?;
    report.ontology = found;
    Ok(report)
}

/// The ingest that a call of the tool asks for.
fn ingest_document(params: &IngestParams) -> Result<IngestReport, McpError> {
    let shape = parse_shape(params.shape.as_deref())?;
    let ontologies = params.ontologies_dir.as_deref();
    let file = &params.file;
    let fit = ontology::Fit::of_one(ontologies, params.strict, file, params.dir.as_deref())?;
    ingest_mif_document_inner(file, params.db_path.as_deref(), shape, fit)
}

/// The vector store one ingest writes to.
#[derive(Debug)]
struct OpenStore {
    path: PathBuf,
    /// Says that the store of an earlier release is there and not used.
    note: Option<String>,
    store: mif_store::VectorStore,
}

/// What the documents of one ingest share.
#[derive(Debug, Default)]
struct IngestRun {
    /// The store, opened when the first document that validates needs it.
    open: Option<OpenStore>,
    /// The embedding model, loaded when the first document needs it.
    embedder: Option<mif_embed::Embedder>,
    /// The file each id of this run was stored from, or found unchanged in.
    stored: HashMap<String, PathBuf>,
    /// One line for each document that took the place of another file's.
    replaced: Vec<String>,
}

impl IngestRun {
    /// Opens the store of `db_path`, or else the project's, if there is one,
    /// and says whether there is. It creates none.
    ///
    /// # Errors
    ///
    /// Returns [`McpError`] if it is there and cannot be opened.
    fn open_existing(&mut self, db_path: Option<&Path>) -> Result<bool, McpError> {
        if self.open.is_none() && resolve_ingest_path(db_path)?.0.exists() {
            self.open = Some(open_ingest_store(db_path)?);
        }
        Ok(self.open.is_some())
    }

    /// Opens the store, if there is one, and loads the model, each once. The
    /// store comes first, so one that cannot be used costs no wait.
    ///
    /// # Errors
    ///
    /// Returns [`McpError`] if the store cannot be opened, or the model
    /// cannot be loaded.
    fn ready(&mut self, db_path: Option<&Path>) -> Result<(), McpError> {
        if self.open_existing(db_path)?
            && let Some(open) = &self.open
        {
            open.store.require_writable(&open.path)?;
        } else {
            let path = resolve_ingest_path(db_path)?.0;
            mif_core::can_create(&path).map_err(|source| McpError::Write {
                path: path.display().to_string(),
                source,
            })?;
        }
        self.model().map(drop)
    }

    /// The model, loaded on first use.
    ///
    /// # Errors
    ///
    /// Returns [`McpError::Embed`] if it cannot be loaded.
    fn model(&mut self) -> Result<&mif_embed::Embedder, McpError> {
        let embedder = match self.embedder.take() {
            Some(embedder) => embedder,
            None => mif_embed::Embedder::load()?,
        };
        Ok(self.embedder.insert(embedder))
    }

    /// Opens the store, and creates it if it is not there. This comes last,
    /// when there is something to write: a store with nothing in it would
    /// pass for a project with no documents.
    ///
    /// # Errors
    ///
    /// Returns [`McpError`] if the store cannot be opened or created.
    fn create(&mut self, db_path: Option<&Path>) -> Result<&OpenStore, McpError> {
        let open = match self.open.take() {
            Some(open) => open,
            None => open_ingest_store(db_path)?,
        };
        Ok(self.open.insert(open))
    }

    /// Whether the open store holds `document` with the same content, the
    /// same recorded path and current passages. If so, its id counts as
    /// stored in this run.
    ///
    /// # Errors
    ///
    /// Returns [`McpError`] if the store cannot be queried.
    fn is_current(&mut self, document: &Prepared) -> Result<bool, McpError> {
        let Some(open) = &self.open else {
            return Ok(false);
        };
        let source = mif_store::document_source(&open.path, &document.file);
        let hash = content_hash(&document.contents);
        let current = open.store.is_current(&document.id, &hash, Some(&source))?;
        if current {
            self.stored
                .insert(mif_core::comparable_id(&document.id), document.file.clone());
        }
        Ok(current)
    }
}

/// Opens the store of an ingest, and creates it and its folder if absent.
fn open_ingest_store(db_path: Option<&Path>) -> Result<OpenStore, McpError> {
    let private = db_path.is_none();
    let (path, note) = resolve_ingest_path(db_path)?;
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        mif_core::create_folder(parent, private).map_err(|source| McpError::Write {
            path: parent.display().to_string(),
            source,
        })?;
    }
    let store = mif_store::VectorStore::open(&path)?;
    Ok(OpenStore { path, note, store })
}

/// Refuses to store `file` under `id` when another file of the same run was
/// stored under it. One file reached twice, by a link or by being named
/// twice, is not two documents.
fn check_id_is_free(
    id: &str,
    file: &Path,
    stored: &HashMap<String, PathBuf>,
) -> Result<(), McpError> {
    let same = |first: &Path| {
        let first = first.canonicalize().ok();
        first.is_some() && first == file.canonicalize().ok()
    };
    match stored.get(&mif_core::comparable_id(id)) {
        Some(first) if !same(first) => Err(McpError::DuplicateId {
            id: id.to_owned(),
            path: file.display().to_string(),
            first: first.display().to_string(),
        }),
        _ => Ok(()),
    }
}

/// A document that is ready to be stored.
#[derive(Debug)]
struct Prepared {
    file: PathBuf,
    contents: String,
    jsonld: serde_json::Value,
    id: String,
}

/// Reads and validates `file`, and checks that it may be stored in `run`.
/// It needs neither the store nor the model.
fn prepare(
    file: &Path,
    db_path: Option<&Path>,
    shape: mif_frontmatter::FrontmatterShape,
    run: &IngestRun,
) -> Result<Prepared, McpError> {
    // A store the caller named is their say on where the documents go, so
    // only the project's own store is kept to the project's documents.
    if db_path.is_none() {
        in_project(file)?;
    }
    let contents = std::fs::read_to_string(file).map_err(|source| McpError::Io {
        path: file.display().to_string(),
        source,
    })?;

    let jsonld = project_to_jsonld(file, &contents, shape)?;
    mif_schema::validate_document(&jsonld)?;

    let id = jsonld
        .get("@id")
        .and_then(serde_json::Value::as_str)
        .map_or_else(|| file.display().to_string(), ToString::to_string);
    check_id_is_free(&id, file, &run.stored)?;
    Ok(Prepared {
        file: file.to_path_buf(),
        contents,
        jsonld,
        id,
    })
}

impl IngestRun {
    /// Embeds `document` and stores it.
    ///
    /// # Errors
    ///
    /// Returns [`McpError`] if the store cannot be opened or written, or the
    /// model cannot be loaded or run.
    fn store(
        &mut self,
        document: Prepared,
        db_path: Option<&Path>,
    ) -> Result<IngestReport, McpError> {
        self.ready(db_path)?;
        let embedded = self.embed(&document)?;
        self.write(document, &embedded, db_path)
    }

    /// The passages of `document`, embedded with the model.
    ///
    /// # Errors
    ///
    /// Returns [`McpError::Embed`] if the model cannot be loaded or run.
    fn embed(&mut self, document: &Prepared) -> Result<Embedded, McpError> {
        let embedder = self.model()?;
        Ok(Embedded {
            passages: embedder.embed_document(&document.jsonld)?,
            model: embedder.model_id(),
            model_version: embedder.model_revision().map(str::to_owned),
        })
    }

    /// Writes `document` with what [`Self::embed`] made of it.
    ///
    /// # Errors
    ///
    /// Returns [`McpError`] if the store cannot be opened or written.
    fn write(
        &mut self,
        document: Prepared,
        embedded: &Embedded,
        db_path: Option<&Path>,
    ) -> Result<IngestReport, McpError> {
        let open = self.create(db_path)?;
        let other = open
            .store
            .replaces(&open.path, &document.id, &document.file, id_named_in)?;
        let mut report = write_document(&document, embedded, open)?;
        if let Some(other) = other {
            let replaced = format!(
                "{} replaced {} in the store, which is still there and has the same id.",
                document.file.display(),
                other.display()
            );
            let note = report.note.take();
            report.note =
                Some(note.map_or_else(|| replaced.clone(), |note| format!("{note} {replaced}")));
            self.replaced.push(replaced);
        }
        self.stored
            .insert(mif_core::comparable_id(&document.id), document.file);
        Ok(report)
    }
}

/// A document as the model gives it.
#[derive(Debug)]
struct Embedded {
    passages: Vec<mif_embed::EmbeddedPassage>,
    model: &'static str,
    model_version: Option<String>,
}

fn write_document(
    document: &Prepared,
    embedded: &Embedded,
    open: &OpenStore,
) -> Result<IngestReport, McpError> {
    let Prepared {
        file,
        contents,
        jsonld,
        id,
    } = document;
    let stored = &embedded.passages;
    let summary = stored.first().map_or(&[][..], |p| p.vector.as_slice());
    let passages: Vec<mif_store::PassageVector<'_>> = stored
        .iter()
        .map(|p| mif_store::PassageVector {
            heading: p.heading.as_deref(),
            vector: &p.vector,
            text: Some(&p.text),
            span: p.span.map(store_span),
            section: p.section,
        })
        .collect();
    let written = mif_embed::passages::sections(jsonld);
    let sections: Vec<mif_store::SectionText<'_>> = written
        .iter()
        .map(|section| mif_store::SectionText {
            heading: section.heading.as_deref(),
            text: &section.text,
            span: store_span(section.span),
        })
        .collect();

    let hash = content_hash(contents);
    let updated_at = chrono::Utc::now().to_rfc3339();
    let source = mif_store::document_source(&open.path, file);
    open.store.upsert_document(&mif_store::DocumentVectors {
        id,
        vector: summary,
        passages: &passages,
        content_hash: &hash,
        updated_at: &updated_at,
        source: Some(&source),
        namespace: text_at(jsonld, "namespace"),
        title: text_at(jsonld, "title"),
        entity_type: jsonld
            .get("entity")
            .and_then(|entity| text_at(entity, "entity_type")),
        // `memoryType` is the deprecated name of `conceptType`.
        concept_type: text_at(jsonld, "conceptType").or_else(|| text_at(jsonld, "memoryType")),
        sections: &sections,
    })?;
    Ok(IngestReport {
        lint: "ok",
        validate: "ok",
        roundtrip: "lossless",
        embedding_dim: summary.len(),
        passages: passages.len(),
        model: embedded.model,
        model_version: embedded.model_version.clone(),
        normalized: mif_embed::NORMALIZED,
        ontology: Vec::new(),
        stored: true,
        id: id.clone(),
        db: open.path.display().to_string(),
        note: open.note.clone(),
    })
}

/// The id named in `file`, if one can be read. The rest of the document may
/// have any mistake.
#[must_use]
fn id_named_in(file: &Path) -> Option<String> {
    mif_frontmatter::named_id(&std::fs::read_to_string(file).ok()?)
}

/// A string field of a JSON object.
#[must_use]
fn text_at<'a>(value: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(serde_json::Value::as_str)
}

/// A span from the passage builder as the store records it.
#[must_use]
const fn store_span(span: mif_embed::passages::Span) -> mif_store::PassageSpan {
    mif_store::PassageSpan {
        start_char: span.start_char,
        end_char: span.end_char,
        start_line: span.start_line,
        end_line: span.end_line,
    }
}

/// Removes one document's vectors from the vector store.
fn remove_document_inner(id: &str, db_path: Option<&Path>) -> Result<RemoveReport, McpError> {
    let db_path = resolve_db_path(db_path)?;
    let store = mif_store::VectorStore::open_existing_to_write(&db_path)?;
    Ok(RemoveReport {
        id: id.to_string(),
        removed: store.remove(id)?,
        db: db_path.display().to_string(),
    })
}

/// Refuses a path a tool would write to, or ingest, that is outside the
/// project folder. A link to nothing has no place inside or outside it, so
/// a path through one is refused as what it is: one that cannot be read.
fn in_project(path: &Path) -> Result<(), McpError> {
    if let Some(project) = project::current().filter(|project| project.is_root()) {
        return Err(McpError::NoProject {
            path: path.display().to_string(),
            project: project.folder.display().to_string(),
        });
    }
    project::allows(path).map_err(|project| {
        if let Some((link, source)) = project::broken_link(path, project) {
            return McpError::Io {
                path: link.display().to_string(),
                source,
            };
        }
        McpError::OutsideProject {
            path: path.display().to_string(),
            project: project.display().to_string(),
        }
    })
}

/// The vector store to read or remove from: `db_path`, or else the one kept
/// for the project in the current directory ([`mif_core::Folders::store`]).
fn resolve_db_path(db_path: Option<&Path>) -> Result<PathBuf, McpError> {
    match db_path {
        Some(path) => Ok(path.to_path_buf()),
        None => Ok(mif_core::Folders::load()?.filled_store_here()?),
    }
}

/// The vector store to ingest into, which is created if it is not there, and
/// what to tell the client if an earlier release stored documents elsewhere.
fn resolve_ingest_path(db_path: Option<&Path>) -> Result<(PathBuf, Option<String>), McpError> {
    if let Some(path) = db_path {
        return Ok((path.to_path_buf(), None));
    }
    let store = mif_core::Folders::load()?.store_here()?;
    Ok((store, earlier_store_note(&[])))
}

/// What to say while the store of an earlier release is there and not `named`.
#[must_use]
fn earlier_store_note(named: &[PathBuf]) -> Option<String> {
    let earlier = mif_core::unused_earlier_store(named)?;
    Some(format!(
        "the documents in {} are not used unless it is named with db_path; ingest all of them \
         again, then delete it.",
        earlier.display()
    ))
}

/// The vector stores to query: the one [`resolve_db_path`] gives, followed by
/// every `extra_db_paths` in the order given. The default one is left
/// out when the store of an earlier release is named instead of it (see
/// [`mif_core::Folders::filled_stores_here`]).
fn resolve_db_paths(db_path: Option<&Path>, extra: &[PathBuf]) -> Result<Vec<PathBuf>, McpError> {
    let Some(path) = db_path else {
        return Ok(mif_core::Folders::load()?.filled_stores_here(extra)?);
    };
    // An extra store may be one that nothing was stored in yet. The one
    // named as the store itself is refused when it is not there, as it is
    // with no extra ones: a mistyped path would pass for an empty store.
    drop(mif_store::VectorStore::open_existing(path)?);
    let mut roots = vec![path.to_path_buf()];
    roots.extend_from_slice(extra);
    Ok(mif_core::distinct_files(roots))
}

/// Converts `mif-store`'s single-root similarity matches into this tool's
/// result shape. `root` is always omitted from the output (see
/// [`MatchEntry::root`]).
///
/// A non-finite score (NaN/±inf) is clamped to `0.0`, as a safeguard: the
/// store leaves out a match with one, and JSON cannot hold it.
#[must_use]
fn to_search_result(matches: Vec<mif_store::SimilarityMatch>) -> SearchResult {
    SearchResult {
        matches: matches
            .into_iter()
            .map(|m| MatchEntry {
                id: m.id,
                score: if m.score.is_finite() { m.score } else { 0.0 },
                root: None,
                ..MatchEntry::default()
            })
            .collect(),
    }
}

/// Converts `mif-store`'s multi-root similarity matches into this tool's
/// result shape, including which root each match came from. Applies the
/// same non-finite-score clamp as [`to_search_result`].
#[must_use]
fn to_rooted_search_result(matches: Vec<mif_store::RootedMatch>) -> SearchResult {
    SearchResult {
        matches: matches
            .into_iter()
            .map(|m| MatchEntry {
                id: m.id,
                score: if m.score.is_finite() { m.score } else { 0.0 },
                root: Some(m.root.display().to_string()),
                ..MatchEntry::default()
            })
            .collect(),
    }
}

/// Embeds `query` and ranks previously ingested documents by `mode`: the
/// cosine similarity of each document's best-matching passage, or that
/// ranking fused with a lexical one over passage text (a document ingested
/// before passages existed is ranked by its one document vector). Scores
/// are always finite: the store never ranks a vector whose score is not.
///
/// When `extra_db_paths` is empty, this queries only the resolved `db_path`
/// root. Otherwise it queries `db_path` (or its default) together with
/// every `extra_db_paths` root, merged into one ranked list by
/// [`mif_store::multi_root_query`].
fn search_documents_inner(
    query: &str,
    db_path: Option<&Path>,
    extra_db_paths: &[PathBuf],
    limit: usize,
    mode: mif_store::SearchMode,
    filter: &mif_store::SearchFilter,
) -> Result<SearchResult, McpError> {
    // The stores first: with nothing stored, the answer is that, and not a
    // model to download.
    let roots = if extra_db_paths.is_empty() {
        vec![resolve_db_path(db_path)?]
    } else {
        resolve_db_paths(db_path, extra_db_paths)?
    };
    let single = match roots.as_slice() {
        [root] if extra_db_paths.is_empty() => Some(mif_store::VectorStore::open_existing(root)?),
        roots => {
            mif_store::check_roots(roots)?;
            None
        },
    };
    let embedder = mif_embed::Embedder::load()?;
    let vector = embedder.embed(query)?;
    let search = mif_store::SearchQuery {
        vector: &vector,
        text: query,
        mode,
        limit,
        filter,
    };

    if let Some(store) = single {
        let matches = store.query(&search)?;
        return Ok(SearchResult {
            matches: matches.into_iter().map(|m| match_entry(m, None)).collect(),
        });
    }

    let matches = mif_store::multi_root_query(&roots, &search)?;
    Ok(SearchResult {
        matches: matches
            .into_iter()
            .map(|m| match_entry(m.document, Some(m.root.display().to_string())))
            .collect(),
    })
}

/// One `search_documents` match in this tool's result shape.
#[must_use]
fn match_entry(matched: mif_store::SearchMatch, root: Option<String>) -> MatchEntry {
    MatchEntry {
        id: matched.id,
        score: matched.score,
        cosine: Some(matched.cosine),
        bm25: matched.bm25,
        path: matched.source,
        title: matched.title,
        entity_type: matched.entity_type,
        concept_type: matched.concept_type,
        heading: matched.heading,
        text: matched.text,
        span: matched.span.map(SpanEntry::from),
        root,
    }
}

/// Returns the sections of an ingested document headed `heading`, as they
/// were written, or with no `heading` the document's summary and the text
/// before its first heading. The document
/// comes from the first root (`db_path`, then each of `extra_db_paths` in
/// order) that holds it.
fn get_passage_inner(
    id: &str,
    heading: Option<&str>,
    db_path: Option<&Path>,
    extra_db_paths: &[PathBuf],
) -> Result<GetPassageResult, McpError> {
    // One root is asked directly, so its failures are its own and not a
    // multi-root one.
    let found = if extra_db_paths.is_empty() {
        let root = resolve_db_path(db_path)?;
        mif_store::VectorStore::open_existing(&root)?
            .sections(id, heading)?
            .map(|sections| (root, sections))
    } else {
        let roots = resolve_db_paths(db_path, extra_db_paths)?;
        mif_store::multi_root_sections(&roots, id, heading)?
    };
    let (root, sections) = found.ok_or_else(|| McpError::DocumentNotFound(id.to_string()))?;
    if sections.is_empty() {
        return Err(McpError::SectionNotFound {
            id: id.to_string(),
            heading: heading.map(ToString::to_string),
        });
    }
    Ok(GetPassageResult {
        id: id.to_string(),
        sections: sections
            .into_iter()
            .map(|section| SectionEntry {
                heading: section.heading,
                text: section.text,
                span: section.span.map(SpanEntry::from),
            })
            .collect(),
        root: (!extra_db_paths.is_empty()).then(|| root.display().to_string()),
    })
}

/// Finds documents similar to an already-ingested one, identified by `id`.
///
/// Follows the same single-root-unless-`extra_db_paths`-given behavior as
/// [`search_documents_inner`]. With more than one root, `id` is looked up
/// across every root (`db_path` first, then `extra_db_paths` in order) and
/// excluded from the merged results wherever it appears across every root,
/// not just the one it was found in — see [`mif_store::RootedMatch`]'s doc
/// comment for why that distinction matters once roots can carry colliding
/// ids.
fn find_similar_documents_inner(
    id: &str,
    db_path: Option<&Path>,
    extra_db_paths: &[PathBuf],
    limit: usize,
) -> Result<SearchResult, McpError> {
    let wanted = mif_core::comparable_id(id);
    // The whole ranking is asked for, and cut to `limit` once the anchor is
    // out of it: each root may hold the anchor, under more than one spelling.
    if extra_db_paths.is_empty() {
        let db_path = resolve_db_path(db_path)?;
        let store = mif_store::VectorStore::open_existing(&db_path)?;
        let anchor = store
            .get(id)?
            .ok_or_else(|| McpError::DocumentNotFound(id.to_string()))?;
        let matches: Vec<_> = store
            .top_k_similar(&anchor.vector, usize::MAX)?
            .into_iter()
            .filter(|m| mif_core::comparable_id(&m.id) != wanted)
            .take(limit)
            .collect();
        let mut result = to_search_result(matches);
        for entry in &mut result.matches {
            name_match(&store, entry)?;
        }
        return Ok(result);
    }

    let roots = resolve_db_paths(db_path, extra_db_paths)?;
    let (_root, anchor) = mif_store::multi_root_get(&roots, id)?
        .ok_or_else(|| McpError::DocumentNotFound(id.to_string()))?;
    let matches: Vec<_> = mif_store::multi_root_top_k_similar(&roots, &anchor.vector, usize::MAX)?
        .into_iter()
        .filter(|m| mif_core::comparable_id(&m.id) != wanted)
        .take(limit)
        .collect();
    // Each match says which root it came from; a root is opened once.
    let mut stores: Vec<(PathBuf, mif_store::VectorStore)> = Vec::new();
    let mut entries = Vec::with_capacity(matches.len());
    for found in matches {
        let at = if let Some(at) = stores.iter().position(|(root, _)| *root == found.root) {
            at
        } else {
            let store = mif_store::VectorStore::open_existing(&found.root)?;
            stores.push((found.root.clone(), store));
            stores.len() - 1
        };
        let mut result = to_rooted_search_result(vec![found]);
        if let (Some(mut entry), Some((root, store))) = (result.matches.pop(), stores.get(at)) {
            name_match(store, &mut entry).map_err(|source| mif_store::StoreError::RootFailure {
                root: root.display().to_string(),
                source: Box::new(source),
            })?;
            entries.push(entry);
        }
    }
    Ok(SearchResult { matches: entries })
}

/// Fills in the path and title of a match that came with its id alone, so
/// the answer names the document as a search's does.
fn name_match(
    store: &mif_store::VectorStore,
    entry: &mut MatchEntry,
) -> Result<(), mif_store::StoreError> {
    if let Some(origin) = store.origin(&entry.id)? {
        entry.path = origin.source;
        entry.title = origin.title;
    }
    Ok(())
}

/// Summarizes the vector store's contents.
///
/// Follows the same single-root-unless-`extra_db_paths`-given behavior as
/// [`search_documents_inner`]. With more than one root, `total_count` and
/// `extra_roots` are populated alongside the primary root's own
/// `count`/`dim`/`db` — see [`CorpusStatsResult`]'s doc comment.
fn corpus_stats_inner(
    db_path: Option<&Path>,
    extra_db_paths: &[PathBuf],
) -> Result<CorpusStatsResult, McpError> {
    if extra_db_paths.is_empty() {
        let db_path = resolve_db_path(db_path)?;
        let store = mif_store::VectorStore::open_existing(&db_path)?;
        let stats = store.stats()?;
        let passages = store.passage_stats()?;
        return Ok(CorpusStatsResult {
            count: stats.count,
            dim: stats.dim,
            db: db_path.display().to_string(),
            project: project::current().map(|p| p.folder.display().to_string()),
            project_from: project::current().map(|p| p.source.describe()),
            passages: Some(passages.passage_count),
            documents_without_passages: Some(passages.documents_without_passages),
            documents_without_text: Some(passages.documents_without_text),
            total_count: None,
            extra_roots: Vec::new(),
            note: None,
        });
    }

    let roots = resolve_db_paths(db_path, extra_db_paths)?;
    let multi = mif_store::multi_root_stats(&roots)?;
    // The default store is left out when it is not there. If the store of an
    // earlier release is among the others, the first of them is the primary
    // one; if not, nothing is stored for this project, and the answer has to say so.
    let mut per_root = multi.per_root;
    if db_path.is_none() && mif_core::unused_earlier_store(&[]).is_none() {
        mif_store::own_store_first(&mut per_root, &mif_core::Folders::load()?.store_here()?);
    }
    // `per_root`'s first entry is always the primary root's own
    // stats — reuse it directly instead of re-querying the database a
    // second time, which would both waste a query and open a race where
    // the primary root's contents could change between the two calls.
    // `unwrap_or_else` (not `unwrap`/`expect`, which this crate's lints
    // deny) supplies an empty-store fallback for the genuinely unreachable
    // case where `per_root` is empty despite `roots` never being — cheaper
    // and just as panic-free as re-querying, without the race or the
    // redundant `SELECT COUNT(*)`.
    let mut per_root = per_root.into_iter();
    let (primary_db_path, primary_stats) = per_root.next().unwrap_or_else(|| {
        (
            roots.first().cloned().unwrap_or_default(),
            mif_store::CorpusStats {
                count: 0,
                dim: None,
            },
        )
    });
    let extra_roots = per_root
        .map(|(db, stats)| RootStats {
            db: db.display().to_string(),
            count: stats.count,
            dim: stats.dim,
        })
        .collect();

    Ok(CorpusStatsResult {
        count: primary_stats.count,
        dim: primary_stats.dim,
        db: primary_db_path.display().to_string(),
        project: project::current().map(|p| p.folder.display().to_string()),
        project_from: project::current().map(|p| p.source.describe()),
        passages: None,
        documents_without_passages: None,
        documents_without_text: None,
        total_count: Some(multi.total_count),
        extra_roots,
        note: None,
    })
}

/// Parses an optional `shape` string into a
/// [`mif_frontmatter::FrontmatterShape`], via
/// [`mif_frontmatter::FrontmatterShape::try_from`]. Absent defaults to
/// [`mif_frontmatter::FrontmatterShape::V1Canonical`]; any string other than
/// `"v1-canonical"`/`"pre-projected"` is rejected rather than silently
/// falling back — unlike `mif-cli`'s `--shape`, this parameter is not
/// gated by `clap`, so an MCP caller's typo must surface as an error, not a
/// silently wrong reconstruction.
///
/// # Errors
///
/// Returns [`McpError::Frontmatter`] wrapping
/// [`mif_frontmatter::FrontmatterError::UnknownShape`] for an unrecognized
/// string.
fn parse_shape(shape: Option<&str>) -> Result<mif_frontmatter::FrontmatterShape, McpError> {
    shape.map_or(Ok(mif_frontmatter::FrontmatterShape::V1Canonical), |s| {
        Ok(mif_frontmatter::FrontmatterShape::try_from(s)?)
    })
}

/// Proves a MIF document's markdown <-> JSON-LD round trip is lossless, by
/// running [`project_to_jsonld`]'s existing round-trip proof and discarding
/// the projected result. `shape` only affects standalone JSON-LD input;
/// markdown input's shape is auto-detected and ignores it. Pure: no db, no
/// embedder, deterministic output.
///
/// # Errors
///
/// Returns [`McpError`] if the file cannot be read, is not valid
/// JSON-LD/frontmatter, `shape` is unrecognized, or the document does not
/// round-trip losslessly.
fn roundtrip_mif_document_inner(
    file: &Path,
    shape: mif_frontmatter::FrontmatterShape,
) -> Result<String, McpError> {
    let contents = std::fs::read_to_string(file).map_err(|source| McpError::Io {
        path: file.display().to_string(),
        source,
    })?;
    project_to_jsonld(file, &contents, shape)?;
    Ok(format!("{}: roundtrip lossless", file.display()))
}

/// Projects a MIF document (markdown-with-frontmatter or already JSON-LD)
/// to its canonical JSON-LD form via [`project_to_jsonld`] (proving the
/// round trip is lossless in the process), then returns or writes it.
/// `shape` only affects standalone JSON-LD input; markdown input's shape is
/// auto-detected and ignores it. Pure: no db, no embedder.
///
/// # Errors
///
/// Returns [`McpError`] if the file cannot be read, is not valid
/// JSON-LD/frontmatter, `shape` is unrecognized, the document does not
/// round-trip losslessly, the projection cannot be serialized, or (when
/// `out` is given) the output path cannot be written.
fn emit_jsonld_document_inner(
    file: &Path,
    out: Option<&Path>,
    shape: mif_frontmatter::FrontmatterShape,
) -> Result<String, McpError> {
    let contents = std::fs::read_to_string(file).map_err(|source| McpError::Io {
        path: file.display().to_string(),
        source,
    })?;
    let jsonld = project_to_jsonld(file, &contents, shape)?;
    let pretty = serde_json::to_string_pretty(&jsonld)
        .map_err(|source| McpError::JsonSerialize { source })?;
    if let Some(out) = out {
        in_project(out)?;
        mif_core::replace_file(out, format!("{pretty}\n").as_bytes()).map_err(|source| {
            McpError::Write {
                path: out.display().to_string(),
                source,
            }
        })?;
        Ok(format!(
            "{}: wrote JSON-LD to {}",
            file.display(),
            out.display()
        ))
    } else {
        Ok(pretty)
    }
}

/// Projects a JSON-LD MIF document to its canonical
/// markdown-with-frontmatter form, proving the round trip is lossless in
/// the process, then returns or writes it. Pure: no db, no embedder.
///
/// # Errors
///
/// Returns [`McpError`] if the file cannot be read, is not valid JSON, does
/// not round-trip losslessly, or (when `out` is given) the output path
/// cannot be written.
fn emit_markdown_document_inner(
    file: &Path,
    out: Option<&Path>,
    shape: mif_frontmatter::FrontmatterShape,
) -> Result<String, McpError> {
    let contents = std::fs::read_to_string(file).map_err(|source| McpError::Io {
        path: file.display().to_string(),
        source,
    })?;
    // Strip a leading UTF-8 BOM (common in files saved by some Windows
    // editors), matching `project_to_jsonld`'s handling of the same case.
    let contents = contents.strip_prefix('\u{feff}').unwrap_or(&contents);
    let jsonld: serde_json::Value =
        serde_json::from_str(contents).map_err(|source| McpError::Json {
            path: file.display().to_string(),
            hint: "",
            source,
        })?;
    let (frontmatter, body) = mif_frontmatter::jsonld_roundtrip_lossless(&jsonld, shape)?;
    let markdown = mif_frontmatter::serialize_markdown(&frontmatter, &body)?;
    if let Some(out) = out {
        in_project(out)?;
        mif_core::replace_file(out, markdown.as_bytes()).map_err(|source| McpError::Write {
            path: out.display().to_string(),
            source,
        })?;
        Ok(format!(
            "{}: wrote markdown to {}",
            file.display(),
            out.display()
        ))
    } else {
        Ok(markdown)
    }
}

#[derive(Debug, Clone)]
struct Mif;

// rmcp's #[tool] macro requires an instance method (&self receiver) for its
// dispatch mechanism, even though these handlers are stateless.
#[allow(clippy::unused_self)]
#[tool_router]
impl Mif {
    #[tool(
        description = "Check one MIF document (markdown with frontmatter, or JSON-LD) against the \
                        canonical MIF schema, an optional level floor (1, 2 or 3; default 1), and \
                        a lossless round trip. Use it after writing or editing a document, and \
                        before ingesting one. With `ontologies_dir` it also checks the document \
                        against the ontology that it names. Answers with a one-line verdict, \
                        followed by any warnings of that check, or a problem saying \
                        what failed and how to fix it. Reads only. For a whole directory use \
                        `validate_mif_corpus`.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    fn validate_mif_document(&self, Parameters(params): Parameters<ValidateParams>) -> String {
        validate_one(&params).unwrap_or_else(|error| error.to_problem().to_json())
    }

    #[tool(
        description = "Resolve an ontology's `extends` chain from a directory of ontology \
                        definition files. Use it to see which ontologies a document's ontology \
                        inherits from, or to check that an ontology id exists. Answers with the \
                        chain as `id (version) -> id (version)`, the base first and the \
                        ontology asked for last, or a problem naming the id that is not there. Reads only.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    fn resolve_ontology_reference(
        &self,
        Parameters(ResolveParams { id, ontologies_dir }): Parameters<ResolveParams>,
    ) -> String {
        resolve_ontology_reference_inner(&id, &ontologies_dir)
            .unwrap_or_else(|error| error.to_problem().to_json())
    }

    #[tool(
        description = "Resolve one `urn:mif:` identifier to its record: a concept in the bundle \
                        or in one that it links to, or an entity of the bundle. Use it to find \
                        what a relationship target names, or why it names nothing. Answers with \
                        `outcome` (`found`, `ambiguous`, `unresolved`, `malformed`, or \
                        `not-dereferenceable` for a form that MIF gives no lookup rule), the \
                        `record` with its path, the `trail` of where it was looked for, and \
                        `findings` where the ontology does not have its entity type. To read the \
                        record, open its path; to check every link of a document set, use \
                        check_document_set with `resolve_links`. Reads only.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    fn resolve_identifier(
        &self,
        Parameters(params): Parameters<identifier::ResolveIdentifierParams>,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> String {
        match identifier::resolve(&params, &server::stopped(context)) {
            // Nobody waits for this answer; it must not pass for one.
            Ok(None) => r#"{"cancelled":true}"#.to_owned(),
            Ok(Some(answer)) => answer.to_string(),
            Err(error) => error.to_problem().to_json(),
        }
    }

    #[tool(
        description = "Add one MIF document to the vector store so it can be searched: validate \
                        it, prove a lossless round trip, embed it as a summary passage plus \
                        passages per body section, and store them. Use it after a document passes \
                        `validate_mif_document`; ingesting the same file again replaces what was \
                        stored. With `ontologies_dir`, a document that does not fit its ontology \
                        is not stored. Answers with the stored id, the passage count and the store's \
                        path. The first call downloads the embedding model once. For a whole \
                        directory use `ingest_mif_corpus`; follow with `search_documents`.",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    fn ingest_mif_document(&self, Parameters(params): Parameters<IngestParams>) -> String {
        match ingest_document(&params) {
            Ok(report) => serde_json::to_string(&report).unwrap_or_else(|_| "{}".to_string()),
            Err(error) => error.to_problem().to_json(),
        }
    }

    #[tool(
        description = "Find ingested documents by free text. Use it to answer which document \
                        covers a topic, or to find an identifier such as `P23` by the text that \
                        holds it. By default (`mode: hybrid`) documents are ranked by meaning and \
                        exact terms together, `score` is a fusion value and `cosine` is the \
                        similarity to compare against a threshold; `mode: semantic` ranks by \
                        cosine alone. Each match has the document's id, path, title and types, and \
                        the matching passage's heading and text. Prefixes and type lists narrow \
                        what is ranked; `limit` defaults to 10. Reads only. Read a matched section \
                        with `get_passage`; if nothing is stored, ingest first.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    fn search_documents(&self, Parameters(params): Parameters<SearchParams>) -> String {
        let mode = match params.mode {
            Some(SearchModeParam::Semantic) => mif_store::SearchMode::Semantic,
            Some(SearchModeParam::Hybrid) | None => mif_store::SearchMode::Hybrid,
        };
        match search_documents_inner(
            &params.query,
            params.db_path.as_deref(),
            &params.extra_db_paths,
            params.limit.unwrap_or(DEFAULT_LIMIT),
            mode,
            &mif_store::SearchFilter {
                id_prefix: params.id_prefix,
                source_prefix: params.source_prefix,
                namespace_prefix: params.namespace_prefix,
                entity_types: params.entity_types,
                exclude_entity_types: params.exclude_entity_types,
                concept_types: params.concept_types,
                exclude_concept_types: params.exclude_concept_types,
            },
        ) {
            Ok(result) => serde_json::to_string(&result).unwrap_or_else(|_| "{}".to_string()),
            Err(error) => error.to_problem().to_json(),
        }
    }

    #[tool(
        description = "Read one section of an ingested document as it was written. Use it to \
                        quote or check what a `search_documents` match says, by the `id` and \
                        `heading` the match reports, without opening the whole file. A heading \
                        that occurs more than once returns each occurrence. With no heading, \
                        returns the document's summary and any text before its first heading. \
                        Reads only.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    fn get_passage(
        &self,
        Parameters(GetPassageParams {
            id,
            heading,
            db_path,
            extra_db_paths,
        }): Parameters<GetPassageParams>,
    ) -> String {
        match get_passage_inner(&id, heading.as_deref(), db_path.as_deref(), &extra_db_paths) {
            Ok(result) => serde_json::to_string(&result).unwrap_or_else(|_| "{}".to_string()),
            Err(error) => error.to_problem().to_json(),
        }
    }

    #[tool(
        description = "Delete one document's vectors, passages and text from the vector store, by \
                        its id. Use it when a document was deleted or renamed, so search stops \
                        returning it. The file itself is not touched. Answers with `removed`, \
                        which says whether anything was stored for the id. Ingest the document \
                        again to undo it.",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    fn remove_document(
        &self,
        Parameters(RemoveParams { id, db_path }): Parameters<RemoveParams>,
    ) -> String {
        match remove_document_inner(&id, db_path.as_deref()) {
            Ok(report) => serde_json::to_string(&report).unwrap_or_else(|_| "{}".to_string()),
            Err(error) => error.to_problem().to_json(),
        }
    }

    #[tool(
        description = "Find ingested documents most similar to one that is already ingested, by \
                        its id. Use it to suggest what a document should link to, or to spot \
                        near-duplicates; the document itself is left out. Answers with ranked \
                        matches and their similarity. `limit` defaults to 10. Reads only. Get an \
                        id from `search_documents`; treat a match as a suggestion, not a verdict.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    fn find_similar_documents(
        &self,
        Parameters(FindSimilarParams {
            id,
            db_path,
            extra_db_paths,
            limit,
        }): Parameters<FindSimilarParams>,
    ) -> String {
        match find_similar_documents_inner(
            &id,
            db_path.as_deref(),
            &extra_db_paths,
            limit.unwrap_or(DEFAULT_LIMIT),
        ) {
            Ok(result) => serde_json::to_string(&result).unwrap_or_else(|_| "{}".to_string()),
            Err(error) => error.to_problem().to_json(),
        }
    }

    #[tool(
        description = "Report what the vector store holds: the document count, the embedding \
                        size, and for a single store the passage counts and how many documents \
                        need ingesting again. Use it to check that an ingest worked, or whether \
                        anything is stored before searching. With `extra_db_paths`, also a total \
                        and a count per store. Reads only.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    fn corpus_stats(
        &self,
        Parameters(CorpusStatsParams {
            db_path,
            extra_db_paths,
        }): Parameters<CorpusStatsParams>,
    ) -> String {
        match corpus_stats_inner(db_path.as_deref(), &extra_db_paths) {
            Ok(mut result) => {
                result.note = earlier_store_note(&extra_db_paths).filter(|_| db_path.is_none());
                serde_json::to_string(&result).unwrap_or_else(|_| "{}".to_string())
            },
            Err(error) => error.to_problem().to_json(),
        }
    }

    #[tool(
        description = "Prove that one MIF document converts markdown to JSON-LD and back with \
                        nothing lost. Use it when only the round trip is in question; \
                        `validate_mif_document` runs this check too, with the schema. Answers with \
                        a one-line verdict, or a problem naming what drifted. Reads only: no \
                        store, no embedding model.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    fn roundtrip_mif_document(
        &self,
        Parameters(RoundtripParams { file, shape }): Parameters<RoundtripParams>,
    ) -> String {
        parse_shape(shape.as_deref())
            .and_then(|shape| roundtrip_mif_document_inner(&file, shape))
            .unwrap_or_else(|error| error.to_problem().to_json())
    }

    #[tool(
        description = "Convert one MIF document to its canonical JSON-LD form, proving the round \
                        trip is lossless on the way. Use it when another program needs the \
                        JSON-LD. Answers with the JSON-LD, or, when `out` is given, writes it to \
                        that path, replacing any file there. No store, no embedding model. The \
                        reverse is `emit_markdown_document`.",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    fn emit_jsonld_document(
        &self,
        Parameters(EmitJsonldParams { file, out, shape }): Parameters<EmitJsonldParams>,
    ) -> String {
        parse_shape(shape.as_deref())
            .and_then(|shape| emit_jsonld_document_inner(&file, out.as_deref(), shape))
            .unwrap_or_else(|error| error.to_problem().to_json())
    }

    #[tool(
        description = "Convert one JSON-LD MIF document to its canonical \
                        markdown-with-frontmatter form, proving the round trip is lossless on the \
                        way. Use it to turn JSON-LD back into a document a person edits. Answers \
                        with the markdown, or, when `out` is given, writes it to that path, \
                        replacing any file there. No store, no embedding model. The reverse is \
                        `emit_jsonld_document`.",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    fn emit_markdown_document(
        &self,
        Parameters(EmitMarkdownParams { file, out, shape }): Parameters<EmitMarkdownParams>,
    ) -> String {
        parse_shape(shape.as_deref())
            .and_then(|shape| emit_markdown_document_inner(&file, out.as_deref(), shape))
            .unwrap_or_else(|error| error.to_problem().to_json())
    }

    #[tool(
        description = "Validate every MIF markdown document beneath a directory, as \
                        `validate_mif_document` does for one, and answer with counts and the \
                        failures. With `ontologies_dir` it also checks each document against the \
                        ontology that it names. Use it in place of one call per file. A client that \
                        supports MCP tasks gets a task to poll and may cancel it. Reads only. \
                        Fix a listed file, then check it with `validate_mif_document`.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    fn validate_mif_corpus(
        &self,
        Parameters(params): Parameters<batch::ValidateCorpusParams>,
    ) -> String {
        run_batch(&batch::Job::Validate(params))
    }

    #[tool(
        description = "Ingest every MIF markdown document beneath a directory into the vector \
                        store, as `ingest_mif_document` does for one, loading the embedding \
                        model once. Use it to index or refresh a whole corpus in place of one \
                        call per file; with `changed_only`, documents that did not change are \
                        left alone. With `ontologies_dir`, a document that does not fit its \
                        ontology is not stored. Answers with counts and the failures. An error of the \
                        store or the model ends it, and says how far it got. A client that \
                        supports MCP tasks gets a task to poll and may cancel it. Writes the \
                        store, and one line to the audit log for each document it stores or \
                        fails to store. Follow with \
                        `search_documents` or `corpus_stats`.",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    fn ingest_mif_corpus(
        &self,
        Parameters(params): Parameters<batch::IngestCorpusParams>,
    ) -> String {
        run_batch(&batch::Job::Ingest(params))
    }

    #[tool(
        description = "Check that a set of MIF documents is link-complete: every \
                        `relationships[]` target of a member is another member, by its \
                        `urn:mif:` id, by its path from the bundle's root (`/spec/b.md`; the \
                        folder with `.mif/config.yaml`, or else the one that holds the set), \
                        or by a path from the declaring document's folder, and no two members \
                        share an id. Use it after writing a document set, such as one the \
                        doc-set-planner skill plans. Reads only. Answers `complete` and what \
                        is unresolved. `resolve_links: true` also looks for `urn:mif:` targets \
                        in linked bundles and among the bundle's entities, and holds both ends \
                        of each relationship to the ontology. `links: true` also lists the \
                        members and the links between them, as many as fit; leave it off unless \
                        you need the graph.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    fn check_document_set(
        &self,
        Parameters(params): Parameters<docset::CheckDocumentSetParams>,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> String {
        match docset::check(&params, &server::stopped(context)) {
            // Nobody waits for this answer; it must not pass for a report.
            Ok(None) => r#"{"cancelled":true}"#.to_owned(),
            Ok(Some(report)) => serde_json::to_string(&report).unwrap_or_else(|_| "{}".to_string()),
            Err(error) => error.to_problem().to_json(),
        }
    }
}

/// Runs a batch job to its report, for a caller that cannot name its
/// client: the server itself goes through [`server`].
#[must_use]
fn run_batch(job: &batch::Job) -> String {
    match job.run("unknown", &batch::Unwatched) {
        Ok(report) => report.render(),
        Err(error) => error.to_problem().to_json(),
    }
}

/// Serves over standard input and output.
#[derive(Debug, clap::Parser)]
#[command(name = "mif-mcp", version, about)]
struct Arguments {
    /// The folder for vector stores that are not named by a path. Defaults to
    /// the `data_dir` in `$XDG_CONFIG_HOME/mif/config.toml`, or else
    /// `$XDG_DATA_HOME/mif`.
    #[arg(long, value_name = "DIR")]
    data_dir: Option<PathBuf>,
    /// The folder for downloaded models. Defaults to the `cache_dir` in
    /// `$XDG_CONFIG_HOME/mif/config.toml`, or else `$XDG_CACHE_HOME/mif`.
    #[arg(long, value_name = "DIR")]
    cache_dir: Option<PathBuf>,
    /// Serve the skills beneath this folder, each a folder with a
    /// `SKILL.md`, in place of the mif-docs skills built in.
    #[arg(long, value_name = "DIR", conflicts_with = "no_skills")]
    skills_dir: Option<PathBuf>,
    /// Serve no skills.
    #[arg(long)]
    no_skills: bool,
    /// The project folder: relative paths resolve against it, its store is
    /// the default, and tools that write refuse paths outside it, except an
    /// ingest that names its store with `db_path`, which takes documents
    /// from anywhere. Defaults to `MIF_PROJECT_DIR`, or else the folder the server was started in.
    #[arg(long, value_name = "DIR")]
    project: Option<PathBuf>,
    /// Serve no interactive views (MCP Apps). Every tool answers in text
    /// either way.
    #[arg(long)]
    no_apps: bool,
}

/// How long the server waits, once the session has ended, for a job to reach
/// its next document. One that is loading the model is not waited for longer.
const SHUTDOWN: std::time::Duration = std::time::Duration::from_secs(10);

fn main() -> anyhow::Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let ended = runtime.block_on(serve());
    runtime.shutdown_timeout(SHUTDOWN);
    ended
}

async fn serve() -> anyhow::Result<()> {
    let mut arguments = <Arguments as clap::Parser>::parse();
    // Settling the project folder changes the working directory, so a
    // relative folder argument is fixed to where the server was started
    // first: that is where the caller wrote it.
    for path in [
        &mut arguments.data_dir,
        &mut arguments.cache_dir,
        &mut arguments.skills_dir,
    ]
    .into_iter()
    .flatten()
    {
        *path = std::path::absolute(&*path)?;
    }
    project::settle(arguments.project)?;
    mif_core::set_folder_arguments(mif_core::FolderSettings {
        data_dir: arguments.data_dir,
        cache_dir: arguments.cache_dir,
    });
    let source = match (arguments.skills_dir, arguments.no_skills) {
        (_, true) => skills::SkillSource::Off,
        (Some(dir), false) => skills::SkillSource::Dir(dir),
        (None, false) => skills::SkillSource::Embedded,
    };
    // Loading reads every skill file with blocking I/O.
    let built_in = matches!(source, skills::SkillSource::Embedded);
    let loaded = tokio::task::spawn_blocking(move || {
        let catalog = skills::load(&source)?;
        let left_out = match (&source, &catalog) {
            (skills::SkillSource::Dir(dir), Some(catalog)) => skills::left_out(dir, catalog),
            _ => None,
        };
        Ok::<_, skills::SkillsError>((catalog, left_out))
    })
    .await?;
    let (catalog, problem) = match loaded {
        Ok(loaded) => loaded,
        // No tool needs the skills, so a temporary folder that cannot be
        // written is not a reason to serve nothing. A folder the caller
        // named is: they asked for those skills.
        Err(error) if built_in => (
            None,
            Some(format!("The built-in skills are not being served: {error}")),
        ),
        Err(error) => return Err(error.into()),
    };
    let server = server::Server::new(catalog, built_in, problem, !arguments.no_apps);
    let stopping = server.stopping();
    let ended = server::answering(server)
        .serve(stdio())
        .await?
        .waiting()
        .await;
    // A job on a blocking thread outlives the session unless it is told.
    stopping.store(true, std::sync::atomic::Ordering::Relaxed);
    ended?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use mif_problem::ToProblem;

    use super::{
        CorpusStatsParams, EmitJsonldParams, EmitMarkdownParams, FindSimilarParams,
        GetPassageParams, IngestParams, IngestRun, McpError, Mif, Parameters, RemoveParams,
        ResolveParams, RoundtripParams, SearchParams, ValidateParams, ingest_mif_document_inner,
        to_search_result,
    };

    fn write_temp_file(contents: &str) -> tempfile::NamedTempFile {
        let file = tempfile::NamedTempFile::new().unwrap();
        fs::write(file.path(), contents).unwrap();
        file
    }

    // See the identical helper in mif-cli's test module: cargo test runs
    // tests in parallel, and every test below that ingests or searches
    // loads the embedding model. On a cold cache each load races the others
    // to download and lock the same model blob, which is not reliably
    // concurrent across platforms. Warming the cache once, serialized
    // through `Once`, avoids the race entirely.
    pub(crate) fn warm_embedding_model_cache() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            let _ = mif_embed::Embedder::load();
        });
    }

    #[test]
    fn validate_tool_accepts_a_conformant_document() {
        let file = write_temp_file(
            r#"{
                "@context": "https://mif-spec.dev/schema/context.jsonld",
                "@type": "Concept",
                "@id": "urn:mif:89886348-4773-5732-88b5-84366da76468",
                "conceptType": "semantic",
                "content": "Test content.",
                "created": "2026-07-02T00:00:00Z"
            }"#,
        );
        let result = Mif.validate_mif_document(Parameters(ValidateParams {
            ontologies_dir: None,
            strict: None,
            dir: None,
            shape: None,
            file: file.path().to_path_buf(),
            level: None,
        }));
        assert!(result.ends_with(": valid"));
    }

    #[test]
    fn validate_tool_accepts_a_conformant_markdown_document() {
        // Regression test for mif-rs#39: `validate_mif_document` must
        // accept markdown-with-frontmatter directly. Its code path never
        // references `mif_embed`/`mif_store`, so the absence of side
        // effects (unlike `ingest_mif_document`) is a structural
        // property, not one this test runs an assertion against.
        let file = write_temp_file(VALID_MARKDOWN_FIXTURE);
        let result = Mif.validate_mif_document(Parameters(ValidateParams {
            ontologies_dir: None,
            strict: None,
            dir: None,
            shape: None,
            file: file.path().to_path_buf(),
            level: None,
        }));
        assert!(result.ends_with(": valid"));
    }

    #[test]
    fn validate_tool_accepts_a_markdown_document_with_a_leading_byte_order_mark() {
        // Regression test: a leading UTF-8 BOM (common in files saved by
        // some Windows editors) must not defeat project_to_jsonld's
        // markdown-vs-JSON-LD dispatch.
        let file = write_temp_file(&format!("\u{feff}{VALID_MARKDOWN_FIXTURE}"));
        let result = Mif.validate_mif_document(Parameters(ValidateParams {
            ontologies_dir: None,
            strict: None,
            dir: None,
            shape: None,
            file: file.path().to_path_buf(),
            level: None,
        }));
        assert!(result.ends_with(": valid"));
    }

    #[test]
    fn validate_tool_reports_invalid_document_as_problem_json() {
        let file = write_temp_file(r#"{"content": "missing required fields"}"#);
        let result = Mif.validate_mif_document(Parameters(ValidateParams {
            ontologies_dir: None,
            strict: None,
            dir: None,
            shape: None,
            file: file.path().to_path_buf(),
            level: None,
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(
            value["type"],
            "https://modeled-information-format.github.io/mif-rs/references/errors/invalid-document/v1"
        );
        assert_eq!(value["status"], 422);
    }

    #[test]
    fn validate_tool_reports_a_level_floor_violation_as_problem_json() {
        let file = write_temp_file(
            r#"{
                "@context": "https://mif-spec.dev/schema/context.jsonld",
                "@type": "Concept",
                "@id": "urn:mif:89886348-4773-5732-88b5-84366da76468",
                "conceptType": "semantic",
                "content": "Test content.",
                "created": "2026-07-02T00:00:00Z"
            }"#,
        );
        let result = Mif.validate_mif_document(Parameters(ValidateParams {
            ontologies_dir: None,
            strict: None,
            dir: None,
            shape: None,
            file: file.path().to_path_buf(),
            level: Some(2),
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(
            value["type"],
            "https://modeled-information-format.github.io/mif-rs/references/errors/level-floor-violation/v1"
        );
        assert_eq!(value["status"], 422);
    }

    #[test]
    fn validate_tool_accepts_a_document_satisfying_the_l2_floor() {
        let file = write_temp_file(
            r#"{
                "@context": "https://mif-spec.dev/schema/context.jsonld",
                "@type": "Concept",
                "@id": "urn:mif:89886348-4773-5732-88b5-84366da76468",
                "conceptType": "semantic",
                "content": "Test content.",
                "created": "2026-07-02T00:00:00Z",
                "namespace": "test",
                "modified": "2026-07-02T00:00:00Z",
                "temporal": {}
            }"#,
        );
        let result = Mif.validate_mif_document(Parameters(ValidateParams {
            ontologies_dir: None,
            strict: None,
            dir: None,
            shape: None,
            file: file.path().to_path_buf(),
            level: Some(2),
        }));
        assert!(result.ends_with(": valid"));
    }

    #[test]
    fn validate_tool_reports_an_out_of_range_level_as_problem_json() {
        let file = write_temp_file(VALID_MARKDOWN_FIXTURE);
        let result = Mif.validate_mif_document(Parameters(ValidateParams {
            ontologies_dir: None,
            strict: None,
            dir: None,
            shape: None,
            file: file.path().to_path_buf(),
            level: Some(9),
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(
            value["type"],
            "https://modeled-information-format.github.io/mif-rs/references/errors/unsupported-level/v1"
        );
        assert_eq!(value["status"], 400);
    }

    #[test]
    fn validate_tool_reports_missing_file_as_problem_json() {
        let result = Mif.validate_mif_document(Parameters(ValidateParams {
            ontologies_dir: None,
            strict: None,
            dir: None,
            shape: None,
            file: "/nonexistent/mif-mcp-test-fixture.json".into(),
            level: None,
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(
            value["type"],
            "https://modeled-information-format.github.io/mif-rs/references/errors/mif-mcp-io/v1"
        );
        assert_eq!(value["status"], 404);
        assert_eq!(value["suggested_fix"]["applicability"], "maybe_incorrect");
    }

    #[test]
    fn validate_tool_takes_a_directory_given_for_a_file_as_a_mistaken_path() {
        // Windows refuses to open a directory with "access denied", which
        // `std::io` gives as `ErrorKind::PermissionDenied`, so there it is the
        // status of a file that may not be read.
        let dir = tempfile::tempdir().unwrap();
        let result = Mif.validate_mif_document(Parameters(ValidateParams {
            ontologies_dir: None,
            strict: None,
            dir: None,
            shape: None,
            file: dir.path().to_path_buf(),
            level: None,
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(
            value["type"],
            "https://modeled-information-format.github.io/mif-rs/references/errors/mif-mcp-io/v1"
        );
        #[cfg(not(windows))]
        {
            assert_eq!(value["status"], 400);
            assert_eq!(value["suggested_fix"]["applicability"], "maybe_incorrect");
        }
        #[cfg(windows)]
        {
            assert_eq!(value["status"], 403);
            assert_eq!(value["suggested_fix"]["applicability"], "maybe_incorrect");
        }
    }

    #[test]
    fn validate_tool_reports_invalid_json_as_problem_json() {
        let file = write_temp_file("not json");
        let result = Mif.validate_mif_document(Parameters(ValidateParams {
            ontologies_dir: None,
            strict: None,
            dir: None,
            shape: None,
            file: file.path().to_path_buf(),
            level: None,
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(
            value["type"],
            "https://modeled-information-format.github.io/mif-rs/references/errors/mif-mcp-invalid-json/v1"
        );
    }

    #[test]
    fn resolve_tool_returns_the_extends_chain() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("mif-base.yaml"),
            "ontology:\n  id: mif-base\n  version: 1.0.0\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("domain.yaml"),
            "ontology:\n  id: domain\n  version: 1.0.0\n  extends: [mif-base]\n",
        )
        .unwrap();
        let result = Mif.resolve_ontology_reference(Parameters(ResolveParams {
            id: "domain".to_string(),
            ontologies_dir: dir.path().to_path_buf(),
        }));
        assert_eq!(result, "mif-base (1.0.0) -> domain (1.0.0)");
    }

    #[test]
    fn resolve_tool_reports_unknown_ontology_as_problem_json() {
        let dir = tempfile::tempdir().unwrap();
        let result = Mif.resolve_ontology_reference(Parameters(ResolveParams {
            id: "missing".to_string(),
            ontologies_dir: dir.path().to_path_buf(),
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(
            value["type"],
            "https://modeled-information-format.github.io/mif-rs/references/errors/ontology-not-found/v1"
        );
        assert_eq!(value["status"], 404);
    }

    const VALID_MARKDOWN_FIXTURE: &str = "---
id: b5fa5261-dc51-526b-94bd-4e0a90575a23
type: semantic
created: 2026-07-02T00:00:00Z
---

Test content via MCP.
";

    #[test]
    fn the_tools_read_a_crlf_document_as_its_lf_twin() {
        // The test writes the `\r\n` bytes itself, so it does not depend
        // on how git checked the repository out.
        let crlf = VALID_MARKDOWN_FIXTURE.replace('\n', "\r\n");
        assert!(crlf.starts_with("---\r\n"));
        let with_mark = format!("\u{feff}{crlf}");
        let lf_file = write_temp_file(VALID_MARKDOWN_FIXTURE);
        let emit = |file: &tempfile::NamedTempFile| {
            Mif.emit_jsonld_document(Parameters(EmitJsonldParams {
                file: file.path().to_path_buf(),
                out: None,
                shape: None,
            }))
        };
        let from_lf = emit(&lf_file);
        assert!(from_lf.contains("\"content\": \"Test content via MCP.\""));

        for contents in [&crlf, &with_mark] {
            let file = write_temp_file(contents);
            let validated = Mif.validate_mif_document(Parameters(ValidateParams {
                ontologies_dir: None,
                strict: None,
                dir: None,
                shape: None,
                file: file.path().to_path_buf(),
                level: None,
            }));
            assert!(validated.ends_with(": valid"), "{validated}");
            let roundtrip = Mif.roundtrip_mif_document(Parameters(RoundtripParams {
                file: file.path().to_path_buf(),
                shape: None,
            }));
            assert!(roundtrip.ends_with("roundtrip lossless"), "{roundtrip}");
            assert_eq!(emit(&file), from_lf);
        }
        assert_eq!(
            super::content_hash(&crlf),
            super::content_hash(VALID_MARKDOWN_FIXTURE),
            "one document, saved two ways, is not a changed document"
        );
        assert_eq!(
            super::content_hash(&with_mark),
            super::content_hash(VALID_MARKDOWN_FIXTURE)
        );
    }

    // See the identical fixture and its rationale in mif-cli's test module.
    const DRIFTING_MARKDOWN_FIXTURE: &str = "---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\ntype: semantic\n123: orphaned-value\n---\n\nBody.\n";

    #[test]
    fn roundtrip_tool_accepts_a_conformant_document() {
        let file = write_temp_file(VALID_MARKDOWN_FIXTURE);
        let result = Mif.roundtrip_mif_document(Parameters(RoundtripParams {
            file: file.path().to_path_buf(),
            shape: None,
        }));
        assert!(result.ends_with("roundtrip lossless"));
    }

    #[test]
    fn roundtrip_tool_reports_a_drifting_document_as_problem_json() {
        let file = write_temp_file(DRIFTING_MARKDOWN_FIXTURE);
        let result = Mif.roundtrip_mif_document(Parameters(RoundtripParams {
            file: file.path().to_path_buf(),
            shape: None,
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(
            value["type"],
            "https://modeled-information-format.github.io/mif-rs/references/errors/roundtrip-drift/v1"
        );
    }

    #[test]
    fn roundtrip_tool_reports_json_ld_field_loss_as_problem_json() {
        // See the identical regression in mif-cli's test module: a
        // `timestamp` field with no backing `created`/`modified` to
        // regenerate it from must surface as drift, not a false "lossless"
        // report.
        let file = write_temp_file(
            r#"{
                "@context": "https://mif-spec.dev/schema/context.jsonld",
                "@type": "Concept",
                "@id": "urn:mif:59926f1a-b15c-507b-9892-102bdb68ea12",
                "conceptType": "semantic",
                "content": "Test content.",
                "timestamp": "2026-01-01T00:00:00Z"
            }"#,
        );
        let result = Mif.roundtrip_mif_document(Parameters(RoundtripParams {
            file: file.path().to_path_buf(),
            shape: None,
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(
            value["type"],
            "https://modeled-information-format.github.io/mif-rs/references/errors/roundtrip-drift/v1"
        );
    }

    #[test]
    fn roundtrip_tool_accepts_json_ld_whose_timestamp_is_consistently_derived() {
        // Non-regression counterpart: must not false-positive on a
        // schema-valid document.
        let file = write_temp_file(
            r#"{
                "@context": "https://mif-spec.dev/schema/context.jsonld",
                "@type": "Concept",
                "@id": "urn:mif:c4659898-f80c-5ed8-b51a-346fe7761464",
                "conceptType": "semantic",
                "content": "Test content.",
                "created": "2026-01-01T00:00:00Z",
                "timestamp": "2026-01-01T00:00:00Z"
            }"#,
        );
        let result = Mif.roundtrip_mif_document(Parameters(RoundtripParams {
            file: file.path().to_path_buf(),
            shape: None,
        }));
        assert!(result.ends_with("roundtrip lossless"));
    }

    #[test]
    fn roundtrip_tool_reports_an_unrecognized_shape_as_problem_json() {
        // Unlike mif-cli's clap-gated `--shape`, this MCP parameter is not
        // pre-validated — an unrecognized string must surface as an error,
        // not silently fall back to a default (the asymmetry a prior
        // version of this tool had).
        let file = write_temp_file(VALID_MARKDOWN_FIXTURE);
        let result = Mif.roundtrip_mif_document(Parameters(RoundtripParams {
            file: file.path().to_path_buf(),
            shape: Some("PreProjected".to_string()),
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(
            value["type"],
            "https://modeled-information-format.github.io/mif-rs/references/errors/unknown-frontmatter-shape/v1"
        );
    }

    #[test]
    fn emit_jsonld_tool_returns_the_projection_inline_by_default() {
        let file = write_temp_file(VALID_MARKDOWN_FIXTURE);
        let result = Mif.emit_jsonld_document(Parameters(EmitJsonldParams {
            file: file.path().to_path_buf(),
            out: None,
            shape: None,
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(value["@id"], "urn:mif:b5fa5261-dc51-526b-94bd-4e0a90575a23");
    }

    #[test]
    fn emit_jsonld_tool_writes_to_the_out_path_when_given() {
        let file = write_temp_file(VALID_MARKDOWN_FIXTURE);
        let out_dir = tempfile::tempdir().unwrap();
        let out_path = out_dir.path().join("out.json");
        let result = Mif.emit_jsonld_document(Parameters(EmitJsonldParams {
            file: file.path().to_path_buf(),
            out: Some(out_path.clone()),
            shape: None,
        }));
        assert!(result.contains("wrote JSON-LD to"));
        let written = fs::read_to_string(&out_path).unwrap();
        let value: serde_json::Value = serde_json::from_str(&written).unwrap();
        assert_eq!(value["@id"], "urn:mif:b5fa5261-dc51-526b-94bd-4e0a90575a23");
    }

    #[test]
    fn emit_markdown_tool_returns_the_projection_inline_by_default() {
        let file = write_temp_file(
            r#"{
                "@context": "https://mif-spec.dev/schema/context.jsonld",
                "@type": "Concept",
                "@id": "urn:mif:fc18fc75-8739-57c7-b477-cb29aeeae77c",
                "conceptType": "semantic",
                "content": "Test content.",
                "created": "2026-07-02T00:00:00Z"
            }"#,
        );
        let result = Mif.emit_markdown_document(Parameters(EmitMarkdownParams {
            file: file.path().to_path_buf(),
            out: None,
            shape: None,
        }));
        assert!(result.starts_with("---\n"));
    }

    #[test]
    fn emit_markdown_tool_accepts_json_ld_with_a_leading_byte_order_mark() {
        // See the identical regression in mif-cli's test module.
        let mut contents = "\u{feff}".to_string();
        contents.push_str(
            r#"{
                "@context": "https://mif-spec.dev/schema/context.jsonld",
                "@type": "Concept",
                "@id": "urn:mif:1e4ccfc8-08d1-5265-8d79-f5c1741d2eb1",
                "conceptType": "semantic",
                "content": "Test content.",
                "created": "2026-07-02T00:00:00Z"
            }"#,
        );
        let file = write_temp_file(&contents);
        let result = Mif.emit_markdown_document(Parameters(EmitMarkdownParams {
            file: file.path().to_path_buf(),
            out: None,
            shape: None,
        }));
        assert!(result.starts_with("---\n"));
    }

    #[test]
    fn emit_markdown_tool_reports_invalid_json_as_problem_json() {
        let file = write_temp_file("not json");
        let result = Mif.emit_markdown_document(Parameters(EmitMarkdownParams {
            file: file.path().to_path_buf(),
            out: None,
            shape: None,
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(
            value["type"],
            "https://modeled-information-format.github.io/mif-rs/references/errors/mif-mcp-invalid-json/v1"
        );
    }

    #[test]
    fn emit_markdown_tool_reports_json_ld_field_loss_as_problem_json() {
        // See the identical regression in mif-cli's test module.
        let file = write_temp_file(
            r#"{
                "@context": "https://mif-spec.dev/schema/context.jsonld",
                "@type": "Concept",
                "@id": "urn:mif:a2e0bc13-4f55-5f5f-8af8-3614942752c8",
                "conceptType": "semantic",
                "content": "Test content.",
                "timestamp": "2026-01-01T00:00:00Z"
            }"#,
        );
        let result = Mif.emit_markdown_document(Parameters(EmitMarkdownParams {
            file: file.path().to_path_buf(),
            out: None,
            shape: None,
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(
            value["type"],
            "https://modeled-information-format.github.io/mif-rs/references/errors/roundtrip-drift/v1"
        );
    }

    #[test]
    fn json_serialize_error_maps_to_a_versioned_problem_type() {
        let source = serde_json::from_str::<serde_json::Value>("not json").unwrap_err();
        let error = McpError::JsonSerialize { source };
        let problem = error.to_problem();
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/mif-mcp-json-serialize-failure/v1"
        );
        assert_eq!(problem.status, 500);
        assert_eq!(problem.exit_code, Some(1));
    }

    #[test]
    fn ingest_tool_accepts_a_conformant_document_and_stores_it() {
        warm_embedding_model_cache();
        let file = write_temp_file(VALID_MARKDOWN_FIXTURE);
        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");

        let result = Mif.ingest_mif_document(Parameters(IngestParams {
            ontologies_dir: None,
            strict: None,
            dir: None,
            shape: None,
            file: file.path().to_path_buf(),
            db_path: Some(db_path.clone()),
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(value["lint"], "ok");
        assert_eq!(value["validate"], "ok");
        assert_eq!(value["roundtrip"], "lossless");
        assert_eq!(value["embedding_dim"], 384);
        assert_eq!(value["passages"], 2);
        assert_eq!(value["model"], mif_embed::MODEL_ID);
        assert_eq!(value["normalized"], true);
        assert_eq!(value["stored"], true);

        let store = mif_store::VectorStore::open(&db_path).unwrap();
        assert_eq!(store.count().unwrap(), 1);
    }

    #[test]
    fn ingest_tool_reports_invalid_document_as_problem_json_and_writes_no_row() {
        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");
        let invalid_file = write_temp_file(
            "---
id: 718131aa-848a-597c-9fda-ba9420e771a8
created: 2026-07-02T00:00:00Z
---

No type field.
",
        );

        let result = Mif.ingest_mif_document(Parameters(IngestParams {
            ontologies_dir: None,
            strict: None,
            dir: None,
            shape: None,
            file: invalid_file.path().to_path_buf(),
            db_path: Some(db_path.clone()),
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(
            value["type"],
            "https://modeled-information-format.github.io/mif-rs/references/errors/invalid-document/v1"
        );

        let store = mif_store::VectorStore::open(&db_path).unwrap();
        assert_eq!(store.count().unwrap(), 0);
    }

    #[test]
    fn an_anchor_stored_in_both_cases_takes_no_place_from_the_matches() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("vectors.db");
        let store = mif_store::VectorStore::open(&db_path).unwrap();
        let lower = "urn:mif:550e8400-e29b-41d4-a716-446655440000";
        let upper = "urn:mif:550E8400-E29B-41D4-A716-446655440000";
        store.upsert("near", &[0.9, 0.1], "h", "t").unwrap();
        store.upsert("old", &[1.0, 0.0], "h", "t").unwrap();
        store.upsert(lower, &[1.0, 0.0], "h", "t").unwrap();
        // As a release that compared ids exactly left it.
        rusqlite::Connection::open(&db_path)
            .unwrap()
            .execute("UPDATE embeddings SET id = ?1 WHERE id = 'old'", [upper])
            .unwrap();
        for extra in [Vec::new(), vec![dir.path().join("none.db")]] {
            let found =
                crate::find_similar_documents_inner(lower, Some(&db_path), &extra, 1).unwrap();
            assert_eq!(found.matches.len(), 1);
            assert_eq!(found.matches[0].id, "near");
        }
    }

    #[test]
    fn a_batch_does_not_replace_a_document_with_another_of_the_same_id() {
        warm_embedding_model_cache();
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("vectors.db");
        let first = dir.path().join("a.md");
        let copy = dir.path().join("b.md");
        let text = sectioned_document("shared", "The first text.", "Nobody.");
        std::fs::write(&first, &text).unwrap();
        std::fs::write(&copy, text.replace("first", "second")).unwrap();

        let mut run = IngestRun::default();
        let ingest_with =
            |file: &std::path::Path, db: Option<&std::path::Path>, run: &mut IngestRun| {
                let document = crate::prepare(
                    file,
                    db,
                    mif_frontmatter::FrontmatterShape::V1Canonical,
                    run,
                )?;
                run.store(document, db)
            };
        ingest_with(&first, Some(&db_path), &mut run).unwrap();
        let error = ingest_with(&copy, Some(&db_path), &mut run).unwrap_err();
        let problem = error.to_problem();
        assert_eq!(problem.status, 409);
        assert!(problem.detail.contains("a.md"), "{}", problem.detail);
        assert!(problem.detail.contains("b.md"), "{}", problem.detail);
        // The same file again is the same document.
        ingest_with(&first, Some(&db_path), &mut run).unwrap();

        let id = mif_core::concept_urn("shared");
        let kept = crate::get_passage_inner(&id, Some("Scope"), Some(&db_path), &[]).unwrap();
        assert!(kept.sections[0].text.contains("first"));
    }

    #[test]
    fn a_file_that_cannot_be_written_is_not_reported_as_one_that_cannot_be_read() {
        let file = write_temp_file(&sectioned_document("written", "Text.", "Nobody."));
        let out = std::env::current_dir()
            .unwrap()
            .join("no-such-folder/out.json");
        let shape = mif_frontmatter::FrontmatterShape::V1Canonical;
        let error = crate::emit_jsonld_document_inner(file.path(), Some(&out), shape).unwrap_err();
        let problem = error.to_problem();
        assert!(
            problem.problem_type.ends_with("/mif-mcp-write-failure/v1"),
            "{problem:?}"
        );
        assert_eq!(problem.status, 404);
        assert!(problem.detail.starts_with("failed to write"));
    }

    #[test]
    fn ingest_reports_the_real_file_path_on_a_json_ld_parse_error() {
        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");
        let file = write_temp_file("not valid json");

        let error = ingest_mif_document_inner(
            file.path(),
            Some(&db_path),
            mif_frontmatter::FrontmatterShape::V1Canonical,
            crate::ontology::Fit::default(),
        )
        .unwrap_err();
        let message = error.to_string();
        assert!(
            message.contains(&file.path().display().to_string()),
            "expected the real file path in {message:?}, not the ingest-input placeholder"
        );
    }

    #[test]
    fn delegated_error_variants_render_a_sane_problem_if_ever_directly_matched() {
        // See the identical rationale in mif-cli's test module: `meta()`'s
        // Schema/Ontology/Frontmatter/Embed/Store arm is dead in practice
        // but exists as a defensive fallback — exercise it directly.
        for error in [
            McpError::Frontmatter(mif_frontmatter::FrontmatterError::MissingFrontmatter),
            McpError::Embed(mif_embed::EmbedError::Folders(
                mif_core::FoldersError::NoHome {
                    variable: "XDG_CACHE_HOME",
                },
            )),
            McpError::Store(mif_store::StoreError::MissingParentDir {
                path: "test".to_string(),
            }),
        ] {
            let problem = error.to_problem();
            assert!(problem.status >= 400, "status was {}", problem.status);
            // `to_problem()` never actually calls `meta()` for these
            // variants (it delegates to the inner error instead), so
            // `meta()`'s own fallback arm needs a direct call to cover.
            let meta = error.meta();
            assert_eq!(meta.status, 500);
        }
    }

    #[test]
    fn ingest_tool_missing_file_reports_a_404_problem() {
        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");
        let error = ingest_mif_document_inner(
            std::path::Path::new("/nonexistent/mif-mcp-fixture.json"),
            Some(&db_path),
            mif_frontmatter::FrontmatterShape::V1Canonical,
            crate::ontology::Fit::default(),
        )
        .unwrap_err();
        assert_eq!(error.to_problem().status, 404);
    }

    #[test]
    fn ingest_tool_reports_an_io_error_when_the_db_parent_directory_cannot_be_created() {
        warm_embedding_model_cache();
        let file = write_temp_file(VALID_MARKDOWN_FIXTURE);
        let parent_dir = tempfile::tempdir().unwrap();
        let blocker = parent_dir.path().join("blocker");
        fs::write(&blocker, "not a directory").unwrap();
        let db_path = blocker.join("subdir").join("vectors.db");

        let error = ingest_mif_document_inner(
            file.path(),
            Some(&db_path),
            mif_frontmatter::FrontmatterShape::V1Canonical,
            crate::ontology::Fit::default(),
        )
        .unwrap_err();
        assert!(error.to_string().starts_with("failed to write"), "{error}");
        #[cfg(not(windows))]
        assert_eq!(error.to_problem().status, 400);
    }

    #[test]
    fn search_tool_reports_a_problem_when_the_store_cannot_be_opened() {
        // A directory can't be opened as a SQLite database file.
        let db_dir = tempfile::tempdir().unwrap();
        let result = Mif.search_documents(Parameters(SearchParams {
            query: "anything".to_string(),
            db_path: Some(db_dir.path().to_path_buf()),
            extra_db_paths: Vec::new(),
            limit: None,
            id_prefix: None,
            source_prefix: None,
            namespace_prefix: None,
            entity_types: Vec::new(),
            exclude_entity_types: Vec::new(),
            concept_types: Vec::new(),
            exclude_concept_types: Vec::new(),
            mode: None,
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert!(value.get("status").is_some());
    }

    #[test]
    fn corpus_stats_tool_reports_a_problem_when_the_store_cannot_be_opened() {
        let db_dir = tempfile::tempdir().unwrap();
        let result = Mif.corpus_stats(Parameters(CorpusStatsParams {
            db_path: Some(db_dir.path().to_path_buf()),
            extra_db_paths: Vec::new(),
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert!(value.get("status").is_some());
    }

    #[test]
    fn to_search_result_clamps_a_non_finite_score_to_zero() {
        let result = to_search_result(vec![
            mif_store::SimilarityMatch {
                id: "urn:mif:85c307af-aa7c-5f4f-9568-0ec847cf2b06".to_string(),
                score: f32::NAN,
            },
            mif_store::SimilarityMatch {
                id: "urn:mif:2ee433d5-2bf0-51ad-9944-a4927e39dbd9".to_string(),
                score: f32::INFINITY,
            },
        ]);
        // A non-finite score would otherwise fail serde_json::to_string
        // for the whole result; assert it serializes cleanly at 0.0.
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("\"score\":0.0"));
    }

    fn ingest_fixture(db_path: &std::path::Path, id: &str, content: &str) {
        warm_embedding_model_cache();
        let file = write_temp_file(&format!(
            "---\nid: {}\ntype: semantic\ncreated: 2026-07-02T00:00:00Z\n---\n\n{content}\n",
            mif_core::concept_uuid(id)
        ));
        Mif.ingest_mif_document(Parameters(IngestParams {
            ontologies_dir: None,
            strict: None,
            dir: None,
            shape: None,
            file: file.path().to_path_buf(),
            db_path: Some(db_path.to_path_buf()),
        }));
    }

    #[test]
    fn search_tool_ranks_ingested_documents_by_relevance() {
        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");
        ingest_fixture(&db_path, "mcp:cats", "Cats are small domesticated felines.");
        ingest_fixture(
            &db_path,
            "mcp:finance",
            "Quarterly revenue exceeded analyst expectations.",
        );

        let result = Mif.search_documents(Parameters(SearchParams {
            query: "A furry pet cat".to_string(),
            db_path: Some(db_path),
            extra_db_paths: Vec::new(),
            limit: None,
            id_prefix: None,
            source_prefix: None,
            namespace_prefix: None,
            entity_types: Vec::new(),
            exclude_entity_types: Vec::new(),
            concept_types: Vec::new(),
            exclude_concept_types: Vec::new(),
            mode: None,
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(
            value["matches"][0]["id"],
            "urn:mif:c834ffc1-2cb2-5816-9640-7f814edc143a"
        );
        // `.is_null()` on indexed access can't distinguish a missing key
        // from a key present with a JSON `null` value -- `skip_serializing_if`
        // is supposed to omit `root` entirely for single-root queries, so
        // assert the key is actually absent.
        assert!(value["matches"][0].get("root").is_none());
    }

    #[test]
    fn search_tool_with_extra_db_paths_merges_and_ranks_across_roots() {
        let db_dir_a = tempfile::tempdir().unwrap();
        let db_path_a = db_dir_a.path().join("vectors.db");
        let db_dir_b = tempfile::tempdir().unwrap();
        let db_path_b = db_dir_b.path().join("vectors.db");
        ingest_fixture(
            &db_path_a,
            "mcp:cats",
            "Cats are small domesticated felines.",
        );
        ingest_fixture(
            &db_path_b,
            "mcp:finance",
            "Quarterly revenue exceeded analyst expectations.",
        );

        let result = Mif.search_documents(Parameters(SearchParams {
            query: "A furry pet cat".to_string(),
            db_path: Some(db_path_a.clone()),
            extra_db_paths: vec![db_path_b],
            limit: None,
            id_prefix: None,
            source_prefix: None,
            namespace_prefix: None,
            entity_types: Vec::new(),
            exclude_entity_types: Vec::new(),
            concept_types: Vec::new(),
            exclude_concept_types: Vec::new(),
            mode: None,
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        let matches = value["matches"].as_array().unwrap();
        assert_eq!(
            matches[0]["id"],
            "urn:mif:c834ffc1-2cb2-5816-9640-7f814edc143a"
        );
        assert_eq!(matches[0]["root"], db_path_a.display().to_string());
        assert!(
            matches.iter().any(
                |m| m["id"].as_str().unwrap() == "urn:mif:5c9448eb-cc78-5a87-b5ff-4436a8e08eca"
            )
        );
    }

    #[test]
    fn find_similar_tool_excludes_the_anchor_document_itself() {
        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");
        ingest_fixture(&db_path, "mcp:a", "Cats are small domesticated felines.");
        ingest_fixture(&db_path, "mcp:b", "Dogs are loyal domesticated canines.");

        let result = Mif.find_similar_documents(Parameters(FindSimilarParams {
            id: "urn:mif:e9102de6-c15d-5144-a51d-f2d60dcb1edf".to_string(),
            db_path: Some(db_path),
            extra_db_paths: Vec::new(),
            limit: None,
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        let ids: Vec<&str> = value["matches"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["id"].as_str().unwrap())
            .collect();
        assert!(!ids.contains(&"urn:mif:e9102de6-c15d-5144-a51d-f2d60dcb1edf"));
        assert!(ids.contains(&"urn:mif:e1a0fca4-f6b3-5599-89c2-c8a60ef9cb39"));
        // A match is named as a search's is: by the path it was ingested from.
        for found in value["matches"].as_array().unwrap() {
            assert!(found["path"].is_string(), "{found}");
        }
    }

    #[test]
    fn find_similar_tool_with_extra_db_paths_excludes_the_anchor_from_every_root() {
        let db_dir_a = tempfile::tempdir().unwrap();
        let db_path_a = db_dir_a.path().join("vectors.db");
        let db_dir_b = tempfile::tempdir().unwrap();
        let db_path_b = db_dir_b.path().join("vectors.db");
        ingest_fixture(&db_path_a, "mcp:a", "Cats are small domesticated felines.");
        ingest_fixture(&db_path_b, "mcp:b", "Dogs are loyal domesticated canines.");

        let result = Mif.find_similar_documents(Parameters(FindSimilarParams {
            id: "urn:mif:e9102de6-c15d-5144-a51d-f2d60dcb1edf".to_string(),
            db_path: Some(db_path_a),
            extra_db_paths: vec![db_path_b],
            limit: None,
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        let ids: Vec<&str> = value["matches"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["id"].as_str().unwrap())
            .collect();
        assert!(!ids.contains(&"urn:mif:e9102de6-c15d-5144-a51d-f2d60dcb1edf"));
        assert!(ids.contains(&"urn:mif:e1a0fca4-f6b3-5599-89c2-c8a60ef9cb39"));
        // A match is named as a search's is: by the path it was ingested from.
        for found in value["matches"].as_array().unwrap() {
            assert!(found["path"].is_string(), "{found}");
        }
    }

    #[test]
    fn find_similar_documents_still_returns_a_real_match_when_the_anchor_id_collides_across_every_root()
     {
        // Regression test, mirroring mif-cli's equivalent: the ranking asked for used
        // to be sized as `limit + 1` regardless of root count, on the
        // assumption that the anchor id occupies exactly one slot. Once the
        // same id is ingested into every queried root, the anchor occupies
        // one slot PER root it lives in, so a tight `limit` could get
        // crowded out entirely by duplicate anchor copies before the
        // exclusion filter ever ran, silently returning zero results even
        // though a real match exists. No embedder needed -- upsert crafted
        // vectors directly.
        let db_dir_a = tempfile::tempdir().unwrap();
        let db_path_a = db_dir_a.path().join("vectors.db");
        let db_dir_b = tempfile::tempdir().unwrap();
        let db_path_b = db_dir_b.path().join("vectors.db");

        mif_store::VectorStore::open(&db_path_a)
            .unwrap()
            .upsert("anchor", &[1.0, 0.0], "h", "t")
            .unwrap();
        mif_store::VectorStore::open(&db_path_b)
            .unwrap()
            .upsert("anchor", &[1.0, 0.0], "h", "t")
            .unwrap();
        mif_store::VectorStore::open(&db_path_b)
            .unwrap()
            .upsert("match", &[0.9, 0.1], "h", "t")
            .unwrap();

        let result = Mif.find_similar_documents(Parameters(FindSimilarParams {
            id: "anchor".to_string(),
            db_path: Some(db_path_a),
            extra_db_paths: vec![db_path_b],
            limit: Some(1),
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        let found_match = value["matches"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["id"].as_str().unwrap() == "match");
        assert!(
            found_match,
            "expected the real match to survive anchor-collision exclusion, got: {value}"
        );
    }

    #[test]
    fn find_similar_tool_with_extra_db_paths_finds_the_anchor_in_a_non_primary_root() {
        // The anchor lives only in extra_db_paths, not the primary db_path
        // root; multi_root_get must still locate it there.
        let db_dir_a = tempfile::tempdir().unwrap();
        let db_path_a = db_dir_a.path().join("vectors.db");
        mif_store::VectorStore::open(&db_path_a).unwrap();
        let db_dir_b = tempfile::tempdir().unwrap();
        let db_path_b = db_dir_b.path().join("vectors.db");
        ingest_fixture(&db_path_b, "mcp:a", "Cats are small domesticated felines.");
        ingest_fixture(&db_path_b, "mcp:b", "Dogs are loyal domesticated canines.");

        let result = Mif.find_similar_documents(Parameters(FindSimilarParams {
            id: "urn:mif:e9102de6-c15d-5144-a51d-f2d60dcb1edf".to_string(),
            db_path: Some(db_path_a),
            extra_db_paths: vec![db_path_b],
            limit: None,
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        let ids: Vec<&str> = value["matches"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["id"].as_str().unwrap())
            .collect();
        assert!(!ids.contains(&"urn:mif:e9102de6-c15d-5144-a51d-f2d60dcb1edf"));
        assert!(ids.contains(&"urn:mif:e1a0fca4-f6b3-5599-89c2-c8a60ef9cb39"));
        // A match is named as a search's is: by the path it was ingested from.
        for found in value["matches"].as_array().unwrap() {
            assert!(found["path"].is_string(), "{found}");
        }
    }

    #[test]
    fn find_similar_tool_with_extra_db_paths_excludes_a_colliding_anchor_id_from_every_root() {
        // The same id is ingested into both roots. Excluding the anchor
        // must remove both copies from the merged results, not just the
        // one it happened to be looked up in -- see RootedMatch's doc
        // comment for why this is the load-bearing reason `root` exists.
        let db_dir_a = tempfile::tempdir().unwrap();
        let db_path_a = db_dir_a.path().join("vectors.db");
        let db_dir_b = tempfile::tempdir().unwrap();
        let db_path_b = db_dir_b.path().join("vectors.db");
        ingest_fixture(
            &db_path_a,
            "mcp:shared",
            "Cats are small domesticated felines.",
        );
        ingest_fixture(
            &db_path_b,
            "mcp:shared",
            "Cats are small domesticated felines.",
        );
        ingest_fixture(
            &db_path_b,
            "mcp:other",
            "Dogs are loyal domesticated canines.",
        );

        let result = Mif.find_similar_documents(Parameters(FindSimilarParams {
            id: "urn:mif:4451f08f-6dde-5fa9-a2a1-e379ddca4327".to_string(),
            db_path: Some(db_path_a),
            extra_db_paths: vec![db_path_b],
            limit: None,
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        let ids: Vec<&str> = value["matches"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["id"].as_str().unwrap())
            .collect();
        assert!(
            !ids.contains(&"urn:mif:4451f08f-6dde-5fa9-a2a1-e379ddca4327"),
            "the anchor id must be excluded from every root's copy, not just one: {ids:?}"
        );
        assert!(ids.contains(&"urn:mif:4bf8b8c8-e381-50d4-ad8d-57cdf255387c"));
    }

    #[test]
    fn find_similar_tool_reports_document_not_found_as_problem_json() {
        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");
        mif_store::VectorStore::open(&db_path).unwrap();

        let result = Mif.find_similar_documents(Parameters(FindSimilarParams {
            id: "urn:mif:ae263eb9-85ea-582a-bf6e-8bc35f949c5e".to_string(),
            db_path: Some(db_path),
            extra_db_paths: Vec::new(),
            limit: None,
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(
            value["type"],
            "https://modeled-information-format.github.io/mif-rs/references/errors/mif-mcp-document-not-found/v1"
        );
        assert_eq!(value["status"], 404);
    }

    #[test]
    fn a_tool_given_a_store_that_is_not_there_says_so_and_creates_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let typo = dir.path().join("typo.db");
        let real = dir.path().join("real.db");
        mif_store::VectorStore::open(&real).unwrap();
        let extra = std::slice::from_ref(&real);
        let named = Some(typo.as_path());
        let filter = mif_store::SearchFilter::default();
        let mode = mif_store::SearchMode::Hybrid;
        for error in [
            crate::corpus_stats_inner(named, &[]).unwrap_err(),
            crate::corpus_stats_inner(named, extra).unwrap_err(),
            crate::get_passage_inner("urn:mif:a", None, named, extra).unwrap_err(),
            crate::search_documents_inner("anything", named, &[], 10, mode, &filter).unwrap_err(),
            crate::get_passage_inner("urn:mif:a", None, named, &[]).unwrap_err(),
            crate::find_similar_documents_inner("urn:mif:a", named, &[], 10).unwrap_err(),
            crate::remove_document_inner("urn:mif:a", named).unwrap_err(),
        ] {
            let problem = error.to_problem();
            assert!(
                problem.problem_type.ends_with("/store-not-found/v1"),
                "{problem:?}"
            );
            assert!(!typo.exists());
        }
    }

    #[test]
    fn corpus_stats_tool_reports_count_and_dim() {
        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");
        mif_store::VectorStore::open(&db_path).unwrap();

        let empty = Mif.corpus_stats(Parameters(CorpusStatsParams {
            db_path: Some(db_path.clone()),
            extra_db_paths: Vec::new(),
        }));
        let value: serde_json::Value = serde_json::from_str(&empty).unwrap();
        assert_eq!(value["count"], 0);
        // `dim` is always present (its type is `Option<usize>` with no
        // `skip_serializing_if`), so `null` here is the real serialized
        // value, not a missing key -- indexed `.is_null()` is correct.
        assert!(value["dim"].is_null());
        // `total_count`/`extra_roots` use `skip_serializing_if` and are
        // meant to be OMITTED for a single-root query, not merely `null` --
        // `.is_null()` on indexed access can't tell a missing key from a
        // key present with a JSON `null` value, so assert the keys are
        // actually absent instead.
        assert!(value.get("total_count").is_none());
        // `extra_roots` is skip-serialized when empty (see
        // `CorpusStatsResult::extra_roots`'s doc comment), so a single-root
        // query's JSON has no `extra_roots` key at all rather than `[]`.
        assert!(value.get("extra_roots").is_none());

        ingest_fixture(&db_path, "mcp:one", "Some content.");
        let result = Mif.corpus_stats(Parameters(CorpusStatsParams {
            db_path: Some(db_path),
            extra_db_paths: Vec::new(),
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(value["count"], 1);
        assert_eq!(value["dim"], 384);
    }

    #[test]
    fn corpus_stats_tool_with_extra_db_paths_reports_a_total_and_a_per_root_breakdown() {
        let db_dir_a = tempfile::tempdir().unwrap();
        let db_path_a = db_dir_a.path().join("vectors.db");
        let db_dir_b = tempfile::tempdir().unwrap();
        let db_path_b = db_dir_b.path().join("vectors.db");
        ingest_fixture(&db_path_a, "mcp:one", "Some content.");
        ingest_fixture(&db_path_b, "mcp:two", "Other content.");
        ingest_fixture(&db_path_b, "mcp:three", "More content.");

        let result = Mif.corpus_stats(Parameters(CorpusStatsParams {
            db_path: Some(db_path_a.clone()),
            extra_db_paths: vec![db_path_b.clone()],
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(value["count"], 1);
        assert_eq!(value["dim"], 384);
        assert_eq!(value["db"], db_path_a.display().to_string());
        assert_eq!(value["total_count"], 3);
        let extra_roots = value["extra_roots"].as_array().unwrap();
        assert_eq!(extra_roots.len(), 1);
        assert_eq!(extra_roots[0]["db"], db_path_b.display().to_string());
        assert_eq!(extra_roots[0]["count"], 2);
        assert_eq!(extra_roots[0]["dim"], 384);
    }

    #[test]
    fn corpus_stats_tool_with_extra_db_paths_treats_a_not_yet_created_root_as_zero() {
        let db_dir_a = tempfile::tempdir().unwrap();
        let db_path_a = db_dir_a.path().join("vectors.db");
        ingest_fixture(&db_path_a, "mcp:one", "Some content.");
        let not_yet_created_dir = tempfile::tempdir().unwrap();
        let not_yet_created_path = not_yet_created_dir.path().join("vectors.db");

        let result = Mif.corpus_stats(Parameters(CorpusStatsParams {
            db_path: Some(db_path_a),
            extra_db_paths: vec![not_yet_created_path.clone()],
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(value["total_count"], 1);
        let extra_roots = value["extra_roots"].as_array().unwrap();
        assert_eq!(extra_roots.len(), 1);
        assert_eq!(
            extra_roots[0]["db"],
            not_yet_created_path.display().to_string()
        );
        assert_eq!(extra_roots[0]["count"], 0);
        assert!(extra_roots[0]["dim"].is_null());
    }

    /// A conformant markdown document with a title, a namespace, and two
    /// body sections.
    fn sectioned_document(name: &str, scope: &str, owner: &str) -> String {
        format!(
            "---\nid: {}\ntype: semantic\ncreated: 2026-07-02T00:00:00Z\nnamespace: records/{name}\n\
             title: {name}\n---\n\n# {name}\n\n## Scope\n\n{scope}\n\n## Owner\n\n{owner}\n",
            mif_core::concept_uuid(name)
        )
    }

    #[test]
    fn search_tool_returns_the_matching_passage_heading_and_honors_filters() {
        warm_embedding_model_cache();
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("vectors.db");
        for (name, owner) in [
            ("cats", "Quarterly revenue exceeded analyst expectations."),
            ("dogs", "The kennel team looks after them."),
        ] {
            let file = dir.path().join(format!("{name}.md"));
            std::fs::write(
                &file,
                sectioned_document(name, "Small domesticated animals.", owner),
            )
            .unwrap();
            let report = Mif.ingest_mif_document(Parameters(IngestParams {
                ontologies_dir: None,
                strict: None,
                dir: None,
                shape: None,
                file,
                db_path: Some(db_path.clone()),
            }));
            let report: serde_json::Value = serde_json::from_str(&report).unwrap();
            assert_eq!(report["passages"], 3, "unexpected ingest report: {report}");
        }
        let search = |namespace_prefix: Option<&str>| -> serde_json::Value {
            let result = Mif.search_documents(Parameters(SearchParams {
                query: "revenue beat what analysts expected this quarter".to_string(),
                db_path: Some(db_path.clone()),
                extra_db_paths: Vec::new(),
                limit: None,
                id_prefix: None,
                source_prefix: None,
                namespace_prefix: namespace_prefix.map(ToString::to_string),
                entity_types: Vec::new(),
                exclude_entity_types: Vec::new(),
                concept_types: Vec::new(),
                exclude_concept_types: Vec::new(),
                mode: None,
            }));
            serde_json::from_str(&result).unwrap()
        };

        let all = search(None);
        let matches = all["matches"].as_array().unwrap();
        assert_eq!(matches.len(), 2);
        assert_eq!(
            matches[0]["id"],
            format!("urn:mif:{}", mif_core::concept_uuid("cats"))
        );
        assert_eq!(matches[0]["heading"], "Owner");
        assert!(matches[0].get("root").is_none());

        let dogs_only = search(Some("records/dogs"));
        let matches = dogs_only["matches"].as_array().unwrap();
        assert_eq!(matches.len(), 1);
        assert_eq!(
            matches[0]["id"],
            format!("urn:mif:{}", mif_core::concept_uuid("dogs"))
        );
    }

    /// Ingests two documents, one typed and with a repeated heading, into a
    /// store beside them. Returns the directory, the store's path, and the
    /// typed document's id.
    fn consent_corpus() -> (tempfile::TempDir, std::path::PathBuf, String) {
        warm_embedding_model_cache();
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join(".mif")).unwrap();
        let db_path = dir.path().join(".mif").join("vectors.db");
        let consent = format!("urn:mif:{}", mif_core::concept_uuid("consent"));
        let documents = [
            (
                "consent",
                "entity:\n  name: consent\n  entity_type: practice\n",
                "## Scope\n\nPractice P23 applies to every [intake form](forms/intake.md).\n\n\
                 ## Notes\n\nFirst note.\n\n## Owner\n\nThe privacy office.\n\n## Notes\n\nSecond note.",
            ),
            (
                "privacy",
                "",
                "## Scope\n\nRules for collecting and keeping information about people.",
            ),
        ];
        for (name, entity, body) in documents {
            let file = dir.path().join(format!("{name}.md"));
            std::fs::write(
                &file,
                format!(
                    "---\nid: {}\ntype: semantic\ncreated: 2026-07-02T00:00:00Z\ntitle: {name}\n\
                     {entity}---\n\n# {name}\n\nAn introduction.\n\n{body}\n",
                    mif_core::concept_uuid(name)
                ),
            )
            .unwrap();
            let report = Mif.ingest_mif_document(Parameters(IngestParams {
                ontologies_dir: None,
                strict: None,
                dir: None,
                shape: None,
                file,
                db_path: Some(db_path.clone()),
            }));
            let report: serde_json::Value = serde_json::from_str(&report).unwrap();
            assert_eq!(report["stored"], true, "unexpected ingest report: {report}");
        }
        (dir, db_path, consent)
    }

    #[test]
    fn search_tool_returns_the_matching_passage_with_its_document() {
        let (_dir, db_path, consent) = consent_corpus();
        let search = |arguments: serde_json::Value| -> serde_json::Value {
            let mut arguments = arguments;
            arguments["db_path"] = db_path.display().to_string().into();
            let params: SearchParams = serde_json::from_value(arguments).unwrap();
            serde_json::from_str(&Mif.search_documents(Parameters(params))).unwrap()
        };

        // Hybrid is the default: the identifier is found by its passage.
        let found = search(serde_json::json!({ "query": "P23" }));
        let top = &found["matches"][0];
        assert_eq!(top["id"], consent);
        assert_eq!(top["path"], "consent.md");
        assert_eq!(top["title"], "consent");
        assert_eq!(top["entity_type"], "practice");
        assert_eq!(top["concept_type"], "semantic");
        assert_eq!(top["heading"], "Scope");
        assert_eq!(top["text"], "Practice P23 applies to every intake form.");
        assert_eq!(top["span"]["start_line"], 7);
        assert!(top["bm25"].as_f64().unwrap() < 0.0);
        assert!(top["score"].as_f64().unwrap() <= 2.0 / 61.0 + 1e-6);
        assert!(found["matches"][1].get("bm25").is_none());

        let semantic = search(serde_json::json!({ "query": "P23", "mode": "semantic" }));
        let top = &semantic["matches"][0];
        assert_eq!(top["score"], top["cosine"]);
        assert!(top.get("bm25").is_none());
        assert!(
            serde_json::from_value::<SearchParams>(
                serde_json::json!({ "query": "x", "mode": "lexical" })
            )
            .is_err()
        );

        let typed = search(serde_json::json!({ "query": "people", "entity_types": ["practice"] }));
        assert_eq!(typed["matches"].as_array().unwrap().len(), 1);
        assert_eq!(typed["matches"][0]["id"], consent);
        let untyped =
            search(serde_json::json!({ "query": "people", "exclude_entity_types": ["practice"] }));
        assert_eq!(untyped["matches"].as_array().unwrap().len(), 1);
        let none =
            search(serde_json::json!({ "query": "people", "exclude_concept_types": ["semantic"] }));
        assert!(none["matches"].as_array().unwrap().is_empty());
    }

    #[test]
    fn get_passage_tool_returns_a_section_as_it_was_written() {
        let (_dir, db_path, consent) = consent_corpus();
        let passage = |id: &str, heading: Option<&str>| -> serde_json::Value {
            let result = Mif.get_passage(Parameters(GetPassageParams {
                id: id.to_string(),
                heading: heading.map(ToString::to_string),
                db_path: Some(db_path.clone()),
                extra_db_paths: Vec::new(),
            }));
            serde_json::from_str(&result).unwrap()
        };
        let scope = passage(&consent, Some("Scope"));
        assert_eq!(scope["id"], consent);
        assert!(scope.get("root").is_none());
        assert_eq!(
            scope["sections"][0]["text"],
            "## Scope\n\nPractice P23 applies to every [intake form](forms/intake.md)."
        );
        assert_eq!(scope["sections"][0]["span"]["start_line"], 5);
        let notes = passage(&consent, Some("Notes"));
        let texts: Vec<_> = notes["sections"]
            .as_array()
            .unwrap()
            .iter()
            .map(|section| section["text"].as_str().unwrap())
            .collect();
        assert_eq!(
            texts,
            vec!["## Notes\n\nFirst note.", "## Notes\n\nSecond note."]
        );
        let summary = passage(&consent, None);
        assert!(summary["sections"][0]["heading"].is_null());
        assert!(summary["sections"][0]["span"].is_null());
        assert!(
            summary["sections"][0]["text"]
                .as_str()
                .unwrap()
                .starts_with("consent")
        );

        let unknown_heading = passage(&consent, Some("Absent"));
        assert_eq!(unknown_heading["status"], 404);
        assert_eq!(
            unknown_heading["type"],
            "https://modeled-information-format.github.io/mif-rs/references/errors/mif-mcp-section-not-found/v1"
        );
        let unknown_id = passage("urn:mif:absent", Some("Scope"));
        assert_eq!(
            unknown_id["type"],
            "https://modeled-information-format.github.io/mif-rs/references/errors/mif-mcp-document-not-found/v1"
        );

        let stats = Mif.corpus_stats(Parameters(CorpusStatsParams {
            db_path: Some(db_path.clone()),
            extra_db_paths: Vec::new(),
        }));
        let stats: serde_json::Value = serde_json::from_str(&stats).unwrap();
        assert_eq!(stats["documents_without_text"], 0);
    }

    #[test]
    fn remove_tool_deletes_a_document_and_reports_whether_it_was_stored() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("vectors.db");
        mif_store::VectorStore::open(&db_path)
            .unwrap()
            .upsert("urn:mif:a", &[1.0, 0.0], "h", "t")
            .unwrap();
        let remove = || -> serde_json::Value {
            let result = Mif.remove_document(Parameters(RemoveParams {
                id: "urn:mif:a".to_string(),
                db_path: Some(db_path.clone()),
            }));
            serde_json::from_str(&result).unwrap()
        };

        assert_eq!(remove()["removed"], true);
        assert_eq!(remove()["removed"], false);
        let store = mif_store::VectorStore::open(&db_path).unwrap();
        assert_eq!(store.count().unwrap(), 0);
    }

    #[test]
    fn corpus_stats_tool_reports_passage_counts_for_a_single_root() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("vectors.db");
        mif_store::VectorStore::open(&db_path)
            .unwrap()
            .upsert("urn:mif:a", &[1.0, 0.0], "h", "t")
            .unwrap();

        let result = Mif.corpus_stats(Parameters(CorpusStatsParams {
            db_path: Some(db_path),
            extra_db_paths: Vec::new(),
        }));
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(value["count"], 1);
        assert_eq!(value["passages"], 0);
        assert_eq!(value["documents_without_passages"], 1);
    }
}
