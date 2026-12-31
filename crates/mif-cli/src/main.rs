//! Command-line interface for the MIF (Modeled Information Format) ecosystem.
//!
//! All output goes through `say` and `complain`, which go on when the reader
//! has gone. `println!` does not, and the workspace's lints refuse it.
//!
//! Errors are reported through [`mif_problem`]'s RFC 9457 pattern: pretty
//! text by default on a terminal, or a compact `application/problem+json`
//! envelope when `--format json` is given or stderr is not a terminal (see
//! [`mif_problem::OutputFormat::select`]).

mod check;
mod links;
#[cfg(feature = "retrieval")]
mod retrieval;

use std::collections::{HashMap, HashSet};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use mif_problem::{OutputFormat, ProblemMeta, ToProblem};

#[derive(Debug, Parser)]
#[command(
    name = "mif-cli",
    version,
    about = "CLI for the MIF (Modeled Information Format) ecosystem"
)]
struct Cli {
    /// Error rendering format. Defaults to `pretty` on a terminal and `json`
    /// otherwise. Given as `json`, it also makes `search`, `get-passage`,
    /// `resolve` and `ontology check` print their results as JSON; without the flag they print
    /// text.
    #[cfg_attr(
        feature = "retrieval",
        doc = "For the commands of `retrieval`, `json` means the same as `--json`."
    )]
    #[arg(long, global = true, value_parser = ["pretty", "json"])]
    format: Option<String>,
    /// The folder for vector stores that are not named by a path. Defaults to
    /// the `data_dir` in `$XDG_CONFIG_HOME/mif/config.toml`, or else
    /// `$XDG_DATA_HOME/mif`.
    #[cfg_attr(
        feature = "retrieval",
        doc = "For the commands of `retrieval`, the folder for indexes instead. It \
               defaults to the `index_dir` in `$XDG_CONFIG_HOME/mif-retrieval/config.toml`, \
               or else `$XDG_DATA_HOME/mif-retrieval`."
    )]
    #[arg(long, global = true, value_name = "DIR")]
    data_dir: Option<PathBuf>,
    /// The folder for downloaded models. Defaults to the `cache_dir` in
    /// `$XDG_CONFIG_HOME/mif/config.toml`, or else `$XDG_CACHE_HOME/mif`.
    #[arg(long, global = true, value_name = "DIR")]
    cache_dir: Option<PathBuf>,
    #[command(subcommand)]
    command: AnyCommand,
}

/// The commands of this program, and those that a feature adds.
#[derive(Debug, Subcommand)]
enum AnyCommand {
    #[command(flatten)]
    Mif(Command),
    /// Search a folder of MIF documents and answer questions from the graph
    /// that they form, as the program `mif-retrieval` does. These commands use
    /// an index of their own, and not the vector stores of `ingest` and
    /// `search`.
    #[cfg(feature = "retrieval")]
    #[command(subcommand)]
    Retrieval(mif_retrieval_commands::Command),
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Validate a MIF document against the canonical schema. No side
    /// effects: no embedding model load, no vector store write.
    Validate {
        /// Path to the MIF document (markdown with frontmatter, or a
        /// JSON-LD projection) to validate.
        file: PathBuf,
        /// MIF level floor to additionally require (1, 2, or 3). Level 1's
        /// per-document fields are already covered by the canonical schema,
        /// so the default is a plain schema validation. MIF 1.4.0 Level 1
        /// also requires an OKF bundle, which this per-file check does not
        /// cover.
        #[arg(long, default_value_t = 1)]
        level: u8,
        /// Also resolve each relationship target that is a `urn:mif:`
        /// identifier or a path to a file. A concept is looked for in the document's bundle, then in
        /// each bundle its `.mif/config.yaml` declares under
        /// `linked_bundles`, in the order declared (MIF 1.6.0, section
        /// 5.3.1); an entity in the bundle only. A path starts at the
        /// document's folder, or with a `/` in front at the root of the bundle
        /// (section 5.3). A target that does not
        /// resolve is reported and leaves the document valid, and so is one
        /// that the ontology does not admit.
        #[arg(long)]
        resolve: bool,
        /// The root of the bundle to resolve in. It needs no
        /// `.mif/config.yaml`. Defaults to the nearest folder above the
        /// document that has one; without either, nothing is resolved.
        #[arg(long, value_name = "DIR", requires = "resolve")]
        bundle: Option<PathBuf>,
        /// The folder of ontology definition YAML files to check the types of
        /// the resolved links against, if the document names an ontology.
        /// Defaults to `.mif/ontologies` in the bundle, if it is there.
        #[arg(long, value_name = "DIR", requires = "resolve")]
        ontologies_dir: Option<PathBuf>,
        /// The shape a JSON-LD document is read in. One that does not
        /// survive the round trip in the default shape may be
        /// `pre-projected`.
        /// Ignored for markdown input, whose shape is auto-detected.
        /// Defaults to the MIF v1.0 authoring convention.
        #[arg(long, value_parser = ["v1-canonical", "pre-projected"], default_value = "v1-canonical")]
        shape: String,
    },
    /// Resolve one `urn:mif:` identifier to its record, and show where it was
    /// looked for. No side effects. The exit code is 0 if it leads to one
    /// record, and 1 if it does not: `unresolved`, `ambiguous`, `malformed`,
    /// or `not-dereferenceable` for a form that MIF gives no lookup rule.
    Resolve(links::ResolveArguments),
    /// Ontology-related operations.
    Ontology {
        #[command(subcommand)]
        command: OntologyCommand,
    },
    /// Lint, validate, prove a lossless round trip, embed, and store MIF
    /// documents. Each document is embedded as a summary passage plus one or
    /// more passages per body section. With one file, a failure is that
    /// file's own error; with several files or a directory, every file is
    /// attempted, unless the store cannot be used, the model cannot be
    /// loaded or the output cannot be written, which ends the run. Each failure is reported on stderr as one plain text line
    /// (`FILE: error: ...`, whatever `--format` says, ahead of the final
    /// error), and the exit code is non-zero if any failed.
    Ingest {
        /// MIF documents (markdown with frontmatter, or JSON-LD
        /// projections) to ingest. A directory stands for every `.md` file
        /// with frontmatter beneath it. Hidden directories,
        /// `node_modules` and links to directories are not entered.
        #[arg(required = true, num_args = 1.., value_name = "FILE")]
        files: Vec<PathBuf>,
        /// Path to the `SQLite` vector store database. Defaults to
        /// the store kept for the project in the current directory, under
        /// `$XDG_DATA_HOME/mif/stores`, created if absent.
        #[arg(long)]
        db_path: Option<PathBuf>,
        /// Skip a document the store already holds with the same content,
        /// the same recorded path, and current passages.
        #[arg(long)]
        changed_only: bool,
        /// Leave out files and directories beneath a directory argument
        /// that match this pattern. Repeatable. A pattern with no `/`
        /// matches a file or directory name at any depth (`drafts`,
        /// `*.draft.md`); one with a `/` matches the path relative to the
        /// directory argument (`notes/archive/**`). `*` and `?` stay within
        /// one path component and `**` crosses them. A matching directory
        /// is not entered. A file named as an argument itself is always
        /// ingested, even from a hidden or ignored directory; `prune` does
        /// not look there, nor in `node_modules` or a linked directory, so its next run removes that document unless
        /// the file is also reachable from the prune root.
        #[arg(long, value_name = "GLOB")]
        ignore: Vec<String>,
        /// Also check each document against the ontology that it names, with
        /// the ontology definition YAML files in this directory, as
        /// `ontology check` does. A document with an error is not stored; a
        /// warning is a line on stderr.
        #[arg(long, value_name = "DIR")]
        ontologies_dir: Option<PathBuf>,
        /// With `--ontologies-dir`: an undeclared attribute, namespace, or `metadata` key
        /// of a relationship is an error, and not a warning.
        #[arg(long, requires = "ontologies_dir")]
        strict: bool,
        /// The shape a JSON-LD document is read in. One that does not
        /// survive the round trip in the default shape may be
        /// `pre-projected`.
        /// Ignored for markdown input, whose shape is auto-detected.
        /// Defaults to the MIF v1.0 authoring convention.
        #[arg(long, value_parser = ["v1-canonical", "pre-projected"], default_value = "v1-canonical")]
        shape: String,
    },
    /// Free-text search over previously ingested documents, by meaning and,
    /// by default, by exact terms as well (see `--mode`).
    Search {
        /// The query text to embed and rank stored documents against.
        /// Accepts a value starting with `-` (free-authored prose); the
        /// accepted trade-off is that an unrecognized flag-like token
        /// (e.g. a typo'd `--flag`) is silently accepted as this
        /// positional instead of producing an "unknown argument" error.
        #[arg(allow_hyphen_values = true)]
        query: String,
        /// Path to the `SQLite` vector store database. Defaults to
        /// the store kept for the project in the current directory, under
        /// `$XDG_DATA_HOME/mif/stores`.
        #[arg(long)]
        db_path: Option<PathBuf>,
        /// Additional `SQLite` vector store database(s) to search alongside
        /// `--db-path` (or its default), merged into one ranked list: by
        /// cosine similarity in `semantic` mode; in `hybrid` mode cosine
        /// similarities are ranked together and each document keeps the
        /// lexical rank it has in its own store. Repeatable (`--extra-db-path a --extra-db-path
        /// b`). A store that is named more than once is read once.
        #[arg(long)]
        extra_db_path: Vec<PathBuf>,
        /// Maximum number of ranked results to return.
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Only documents whose id starts with this, in the letter case it
        /// was stored with.
        #[arg(long)]
        id_prefix: Option<String>,
        /// Only documents whose source path, as recorded at ingest, starts
        /// with this. The path is relative to the directory that holds the
        /// store's own directory (for `vault/.mif/vectors.db`, `vault`); for the default store, and
        /// one named `vectors.db` or `./vectors.db`, to the current directory
        /// at ingest.
        /// Documents ingested before sources were recorded never match.
        #[arg(long)]
        source_prefix: Option<String>,
        /// Only documents whose MIF namespace starts with this. `semantic`,
        /// `episodic`, and `procedural` are the same with and without an
        /// underscore in front.
        #[arg(long)]
        namespace_prefix: Option<String>,
        /// Only documents whose ontology entity type (`entity.entity_type`)
        /// is exactly this. Repeatable: any of the values given matches.
        /// Documents ingested before types were recorded never match.
        #[arg(long, value_name = "TYPE")]
        entity_type: Vec<String>,
        /// No document whose ontology entity type is exactly this.
        /// Repeatable.
        #[arg(long, value_name = "TYPE")]
        exclude_entity_type: Vec<String>,
        /// Only documents whose concept type (`conceptType`) is exactly
        /// this. Repeatable: any of the values given matches.
        #[arg(long, value_name = "TYPE")]
        concept_type: Vec<String>,
        /// No document whose concept type is exactly this. Repeatable.
        #[arg(long, value_name = "TYPE")]
        exclude_concept_type: Vec<String>,
        /// How to rank. `hybrid` fuses the semantic ranking with a lexical
        /// one over passage text, so an identifier or an exact term is
        /// found by the text that holds it; the score is then a reciprocal
        /// rank fusion value, not a cosine similarity. `semantic` ranks by
        /// cosine similarity alone, as releases before 0.13.0 did.
        #[arg(long, value_parser = ["semantic", "hybrid"], default_value = "hybrid")]
        mode: String,
        /// Append the heading of each document's best-matching passage to
        /// its result line, as `[Heading]`.
        #[arg(long)]
        show_passage: bool,
    },
    /// Print one section of an ingested document as it was written. A
    /// heading that occurs more than once in the document prints each
    /// occurrence. With no `--heading`, prints the document's summary and
    /// then any text before its first heading, which is what a match with
    /// no heading points at.
    GetPassage {
        /// The id of the document (as reported by `ingest` and `search`).
        id: String,
        /// The section's heading, as `search` reports it. Omit for the
        /// document's summary and the text before its first heading.
        #[arg(long)]
        heading: Option<String>,
        /// Path to the `SQLite` vector store database. Defaults to
        /// the store kept for the project in the current directory, under
        /// `$XDG_DATA_HOME/mif/stores`.
        #[arg(long)]
        db_path: Option<PathBuf>,
        /// Additional `SQLite` vector store database(s) to look in after
        /// `--db-path` (or its default). The document comes from the first
        /// root, in that order, that holds it.
        #[arg(long)]
        extra_db_path: Vec<PathBuf>,
    },
    /// Remove one document's vectors from the vector store.
    Remove {
        /// The id of the document to remove (as reported by `ingest`).
        id: String,
        /// Path to the `SQLite` vector store database. Defaults to
        /// the store kept for the project in the current directory, under
        /// `$XDG_DATA_HOME/mif/stores`.
        #[arg(long)]
        db_path: Option<PathBuf>,
    },
    /// Remove from the vector store every document that no longer exists
    /// under a directory. A document exists if a `.md` file with
    /// frontmatter, or a JSON-LD file, beneath the directory carries its id. So
    /// does a file of another kind that the document was stored from.
    /// Hidden directories are not looked in, as `ingest` does not ingest
    /// from them, so a copy left in one does not keep a document. Neither
    /// does a file in a hidden, ignored or linked directory, or in
    /// `node_modules`, that `ingest` was given by name, or whose directory
    /// it was given: that document is removed. If a file may be a stored document
    /// but gives no id, nothing is removed, and the error names it.
    Prune {
        /// The directory holding the documents to keep.
        #[arg(long)]
        root: PathBuf,
        /// Path to the `SQLite` vector store database. Defaults to
        /// the store kept for the project in the current directory, under
        /// `$XDG_DATA_HOME/mif/stores`.
        #[arg(long)]
        db_path: Option<PathBuf>,
        /// List what would be removed without removing it.
        #[arg(long)]
        dry_run: bool,
        /// Do not count files and directories that match this pattern.
        /// Repeatable. See `ingest`'s `--ignore` for the pattern rules.
        #[arg(long, value_name = "GLOB")]
        ignore: Vec<String>,
    },
    /// Find previously ingested documents similar to an already-ingested one.
    FindSimilar {
        /// The id of an already-ingested document (as reported by `ingest`).
        id: String,
        /// Path to the `SQLite` vector store database. Defaults to
        /// the store kept for the project in the current directory, under
        /// `$XDG_DATA_HOME/mif/stores`.
        #[arg(long)]
        db_path: Option<PathBuf>,
        /// Additional `SQLite` vector store database(s) to search alongside
        /// `--db-path` (or its default). See `search`'s `--extra-db-path`
        /// for the exact semantics. `id` is looked up across every root (the
        /// first root, in `--db-path` then `--extra-db-path` order, that has
        /// it), and excluded from the merged results wherever it appears.
        #[arg(long)]
        extra_db_path: Vec<PathBuf>,
        /// Maximum number of ranked results to return (excluding `id`
        /// itself).
        #[arg(long, default_value_t = 10)]
        limit: usize,
    },
    /// Summary statistics over the vector store.
    CorpusStats {
        /// Path to the `SQLite` vector store database. Defaults to
        /// the store kept for the project in the current directory, under
        /// `$XDG_DATA_HOME/mif/stores`.
        #[arg(long)]
        db_path: Option<PathBuf>,
        /// Additional `SQLite` vector store database(s) to summarize
        /// alongside `--db-path` (or its default). See `search`'s
        /// `--extra-db-path` for the exact semantics.
        #[arg(long)]
        extra_db_path: Vec<PathBuf>,
    },
    /// Prove a MIF document's markdown <-> JSON-LD round trip is lossless.
    /// "Lossless" means format fidelity only (no field silently dropped or
    /// changed by the projection) — unlike `validate`, this does not check
    /// schema conformance. Pure: no db, no embedder. Exits non-zero on
    /// drift.
    Roundtrip {
        /// Path to the MIF document (markdown with frontmatter, or a
        /// JSON-LD projection) to check.
        file: PathBuf,
        /// The shape a JSON-LD document is read in. One that does not
        /// survive the round trip in the default shape may be
        /// `pre-projected`.
        /// Ignored for markdown input, whose shape is auto-detected.
        /// Defaults to the MIF v1.0 authoring convention.
        #[arg(long, value_parser = ["v1-canonical", "pre-projected"], default_value = "v1-canonical")]
        shape: String,
    },
    /// Project a MIF document to its canonical JSON-LD form, proving the
    /// round trip is lossless (format fidelity, not schema conformance) in
    /// the process. Pure: no db, no embedder.
    EmitJsonld {
        /// Path to the MIF document (markdown with frontmatter, or a
        /// JSON-LD projection) to project.
        file: PathBuf,
        /// Write the JSON-LD projection to this path instead of stdout.
        #[arg(long)]
        out: Option<PathBuf>,
        /// The shape a JSON-LD document is read in. One that does not
        /// survive the round trip in the default shape may be
        /// `pre-projected`.
        /// Ignored for markdown input, whose shape is auto-detected.
        /// Defaults to the MIF v1.0 authoring convention.
        #[arg(long, value_parser = ["v1-canonical", "pre-projected"], default_value = "v1-canonical")]
        shape: String,
    },
    /// Project a JSON-LD MIF document to its canonical
    /// markdown-with-frontmatter form, proving the round trip is lossless
    /// in the process. Pure: no db, no embedder.
    EmitMarkdown {
        /// Path to the JSON-LD MIF document to project.
        file: PathBuf,
        /// Write the markdown to this path instead of stdout.
        #[arg(long)]
        out: Option<PathBuf>,
        /// The shape a JSON-LD document is read in. One that does not
        /// survive the round trip in the default shape may be
        /// `pre-projected`. Defaults to the MIF
        /// v1.0 authoring convention.
        #[arg(long, value_parser = ["v1-canonical", "pre-projected"], default_value = "v1-canonical")]
        shape: String,
    },
}

#[derive(Debug, Subcommand)]
enum OntologyCommand {
    /// Resolve an ontology's `extends` chain.
    Resolve {
        /// The ontology ID to resolve.
        id: String,
        /// Directory containing ontology definition YAML files.
        #[arg(long)]
        ontologies_dir: PathBuf,
    },
    /// Check records against the ontologies that they name (MIF
    /// specification, sections 4.3 and 10.8): types, attributes, namespaces,
    /// and relationships with their targets. No side effects.
    ///
    /// Each problem is one line on stdout, `FILE: error: CODE at PLACE: ...`
    /// or `warning`, and with `--format json` there is one JSON report
    /// instead. The exit code is 2 if there is an error, and 0 with warnings
    /// alone.
    Check {
        /// The records: MIF documents (markdown with frontmatter, or JSON-LD
        /// projections). A directory stands for every `.md` file with
        /// frontmatter beneath it, but for `index.md` and `log.md`. Hidden
        /// directories, `node_modules` and links to directories are not
        /// entered.
        #[arg(required = true, num_args = 1.., value_name = "PATH")]
        paths: Vec<PathBuf>,
        /// Directory containing ontology definition YAML files. Directories
        /// inside it are not read.
        #[arg(long, value_name = "DIR")]
        ontologies_dir: PathBuf,
        /// Report an undeclared attribute, namespace, or `metadata` key of a
        /// relationship as an error, and not as a warning. A target that cannot
        /// be found stays a warning.
        #[arg(long)]
        strict: bool,
    },
}

/// Errors reported by the `mif-cli` binary itself.
#[derive(Debug, thiserror::Error)]
enum CliError {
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
        /// What to do when the file may be meant as markdown; empty otherwise.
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
    /// A bundle's configuration cannot be used.
    #[error(transparent)]
    Bundle(#[from] mif_core::BundleError),
    /// `resolve` was given no bundle, and the current folder is in none.
    #[error("no bundle was given, and neither this folder nor one above it has a .mif/config.yaml")]
    NoBundle,
    /// Storing the embedding vector failed.
    #[error(transparent)]
    Store(#[from] mif_store::StoreError),
    /// A batch came to a document whose id an earlier file of the same run
    /// was stored under. A store holds one document per id, so storing it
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
    /// `find-similar` or `get-passage` named an id that was never ingested.
    #[error("no document with id '{0}' has been ingested into this vector store")]
    DocumentNotFound(String),
    /// A JSON-LD projection could not be serialized to JSON text.
    #[error("failed to serialize JSON-LD: {source}")]
    JsonSerialize {
        /// The underlying serialization error.
        #[source]
        source: serde_json::Error,
    },
    /// One or more documents of a multi-document `ingest` failed.
    #[error("{}", batch_message(*failed, *total, *folders))]
    IngestBatch {
        /// How many documents failed.
        failed: usize,
        /// How many documents were attempted.
        total: usize,
        /// How many folders could not be read.
        folders: usize,
    },
    /// `ontology check` could not check every document.
    #[error("{}", not_checked_message(*failed, *total, *errors))]
    NotChecked {
        /// How many documents and folders could not be checked.
        failed: usize,
        /// How many documents were found.
        total: usize,
        /// How many errors the check of the others found.
        errors: usize,
    },
    /// `prune` came to a file that may be a stored document, and cannot tell.
    #[error("cannot tell which document {path} is, so nothing was removed: {reason}")]
    UnclearDocument {
        /// The file.
        path: String,
        /// Why its id is not known.
        reason: String,
    },
    /// `prune` found no stored document under its root, and so would have removed
    /// every vector in the store.
    #[error("no stored document found under {root}; refusing to prune every vector in the store")]
    PruneEmptyRoot {
        /// The directory that was scanned.
        root: String,
    },
    /// `get-passage` found the document but nothing stored for it under the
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
    /// An `--ignore` pattern is not a valid glob.
    #[error("invalid --ignore pattern '{pattern}': {source}")]
    InvalidIgnore {
        /// The pattern as given.
        pattern: String,
        /// Why it could not be read.
        #[source]
        source: globset::Error,
    },
}

/// The problem type of [`CliError::NotChecked`].
const NOT_CHECKED: ProblemMeta = ProblemMeta {
    slug: "mif-cli-documents-not-checked",
    version: "v1",
    title: "Some documents could not be checked",
    status: 422,
    exit_code: 2,
};

impl CliError {
    #[must_use]
    const fn meta(&self) -> ProblemMeta {
        match self {
            Self::Io { .. } => ProblemMeta {
                slug: "mif-cli-io",
                version: "v1",
                title: "Failed to read an input file",
                status: 500,
                exit_code: 1,
            },
            Self::Write { .. } => ProblemMeta {
                slug: "mif-cli-write-failure",
                version: "v1",
                title: "Failed to write a file",
                status: 500,
                exit_code: 1,
            },
            Self::Json { .. } => ProblemMeta {
                slug: "mif-cli-invalid-json",
                version: "v1",
                title: "Input file is not valid JSON",
                status: 400,
                exit_code: 2,
            },
            Self::DuplicateId { .. } => ProblemMeta {
                slug: "mif-cli-duplicate-id",
                version: "v1",
                title: "Two documents of one run have the same id",
                status: 409,
                exit_code: 2,
            },
            Self::DocumentNotFound(_) => ProblemMeta {
                slug: "mif-cli-document-not-found",
                version: "v1",
                title: "No document with the given id has been ingested",
                status: 404,
                exit_code: 3,
            },
            Self::JsonSerialize { .. } => ProblemMeta {
                slug: "mif-cli-json-serialize-failure",
                version: "v1",
                title: "Failed to serialize JSON-LD to text",
                status: 500,
                exit_code: 1,
            },
            Self::NoBundle => ProblemMeta {
                slug: "mif-cli-no-bundle",
                version: "v1",
                title: "No bundle to resolve in",
                status: 404,
                exit_code: 2,
            },
            Self::IngestBatch { .. } => ProblemMeta {
                slug: "mif-cli-ingest-batch-failed",
                version: "v1",
                title: "Some documents were not ingested",
                status: 422,
                exit_code: 2,
            },
            Self::NotChecked { .. } => NOT_CHECKED,
            Self::UnclearDocument { .. } => ProblemMeta {
                slug: "mif-cli-unclear-document",
                version: "v1",
                title: "A file may be a stored document",
                status: 422,
                exit_code: 2,
            },
            Self::PruneEmptyRoot { .. } => ProblemMeta {
                slug: "mif-cli-prune-empty-root",
                version: "v1",
                // As it was released: a title does not change for a type. The
                // message says that it is of the stored documents.
                title: "No MIF document found under the prune root",
                status: 400,
                exit_code: 2,
            },
            Self::SectionNotFound { .. } => ProblemMeta {
                slug: "mif-cli-section-not-found",
                version: "v1",
                title: "No such section is stored for the document",
                status: 404,
                exit_code: 3,
            },
            Self::InvalidIgnore { .. } => ProblemMeta {
                slug: "mif-cli-invalid-ignore-pattern",
                version: "v1",
                title: "An --ignore pattern is not a valid glob",
                status: 400,
                exit_code: 2,
            },
            // The wrapped library errors carry their own
            // `ProblemMeta` internally; these arms are only reached if
            // `to_problem` needs a CLI-level fallback, which it does not
            // (see `to_problem` below).
            Self::Schema(_)
            | Self::Ontology(_)
            | Self::Frontmatter(_)
            | Self::Embed(_)
            | Self::Folders(_)
            | Self::Bundle(_)
            | Self::Store(_) => ProblemMeta {
                slug: "delegated",
                version: "v1",
                title: "Delegated error",
                status: 500,
                exit_code: 1,
            },
        }
    }
}

impl ToProblem for CliError {
    fn to_problem(&self) -> mif_problem::ProblemDetails {
        let details = || {
            let name = env!("CARGO_PKG_NAME");
            self.meta().into_details(name, self.to_string())
        };
        let advise = |text: &str| {
            let maybe = mif_problem::Applicability::MaybeIncorrect;
            details().with_suggested_fix(mif_problem::SuggestedFix::new(text, maybe))
        };
        match self {
            Self::Schema(inner) => inner.to_problem(),
            Self::Ontology(inner) => inner.to_problem(),
            Self::Frontmatter(inner) => inner.to_problem(),
            Self::Embed(inner) => inner.to_problem(),
            Self::Folders(inner) => inner.to_problem(),
            Self::Bundle(inner) => inner.to_problem(),
            Self::Store(inner) => inner.to_problem(),
            Self::Write { source, path } => {
                let (status, fix) = mif_problem::classify_write_error(source);
                let mut problem = details();
                problem.status = status;
                problem.with_suggested_fix(if path == STANDARD_OUTPUT {
                    output_advice()
                } else {
                    fix
                })
            },
            Self::Io { source, .. } => {
                let (status, fix, action) = mif_problem::classify_io_error(source);
                let mut problem = details();
                problem.status = status;
                problem.with_suggested_fix(fix).with_code_action(action)
            },
            Self::DuplicateId { .. } => {
                details().with_suggested_fix(mif_problem::SuggestedFix::new(
                    "Give one of the two documents an id of its own, or leave the copy out, \
                     then ingest again.",
                    mif_problem::Applicability::MaybeIncorrect,
                ))
            },
            Self::DocumentNotFound(_) => details()
                .with_suggested_fix(mif_problem::SuggestedFix::new(
                    "Ingest the document first with `mif-cli ingest`, or check the id for a \
                     typo.",
                    mif_problem::Applicability::MaybeIncorrect,
                ))
                .with_code_action(mif_problem::CodeAction::new(
                    "Ingest the document first",
                    "quickfix",
                    mif_problem::Applicability::MaybeIncorrect,
                )),
            Self::IngestBatch { .. } => {
                details().with_suggested_fix(mif_problem::SuggestedFix::new(
                    "Fix each document named on stderr, make each folder named there readable, \
                     and ingest again; the documents that succeeded are stored.",
                    mif_problem::Applicability::MaybeIncorrect,
                ))
            },
            Self::NoBundle => advise("Give the root of the bundle with `--bundle`."),
            Self::NotChecked { .. } => advise(
                "Correct what the output names for each document or folder: the document until \
                 `mif-cli validate` accepts it, the `.mif/config.yaml` of its bundle, or the \
                 right to read the folder. Then check again.",
            ),
            Self::UnclearDocument { .. } => advise(
                "Correct the file, or leave it out with `--ignore` if it is no document. To \
                 remove what is stored for it, use `mif-cli remove`.",
            ),
            Self::PruneEmptyRoot { .. } => advise(
                "Check `--root` names the directory that holds the ingested documents. If each \
                 id has changed, ingest the documents again first. If they are gone, remove \
                 them with `mif-cli remove`.",
            ),
            Self::SectionNotFound { heading: None, .. } => {
                details().with_suggested_fix(mif_problem::SuggestedFix::new(
                    "Name a heading that `mif-cli search --show-passage` reports. A document \
                     ingested by a release before 0.13.0 has no summary until it is ingested \
                     again.",
                    mif_problem::Applicability::MaybeIncorrect,
                ))
            },
            Self::SectionNotFound { .. } => {
                details().with_suggested_fix(mif_problem::SuggestedFix::new(
                    "Use a heading exactly as `mif-cli search --show-passage` reports it. A \
                     document ingested by a release before 0.13.0 has no sections until it is \
                     ingested again.",
                    mif_problem::Applicability::MaybeIncorrect,
                ))
            },
            Self::InvalidIgnore { .. } => advise(
                "Write the pattern as a glob: `*` and `?` within one path component, `**` \
                 across them, `[abc]` for a character class.",
            ),
            Self::Json { .. } => details().with_suggested_fix(mif_problem::SuggestedFix::new(
                "For JSON-LD, correct the syntax. `emit-markdown` takes nothing else. For \
                 another command, open a markdown document with a block of YAML frontmatter \
                 between two lines that are exactly `---`.",
                mif_problem::Applicability::MaybeIncorrect,
            )),
            Self::JsonSerialize { .. } => details(),
        }
    }
}

/// What [`CliError::Write`] names when the output cannot be written.
const STANDARD_OUTPUT: &str = "the standard output";

/// What to do when the output could not be written.
#[must_use]
fn output_advice() -> mif_problem::SuggestedFix {
    mif_problem::SuggestedFix::new(
        "Check where the output is sent, and that the disk there is not full, then retry.",
        mif_problem::Applicability::MaybeIncorrect,
    )
}

/// Prints `line`. A reader that has gone, such as `head`, is no failure: an
/// ingest goes on without it.
///
/// # Errors
///
/// Returns [`CliError::Write`] if the output cannot be written for any other
/// reason, such as a full disk.
fn say(line: &str) -> Result<(), CliError> {
    print(format_args!("{line}\n"))
}

/// Prints `text` as it is on stdout.
fn print(text: std::fmt::Arguments<'_>) -> Result<(), CliError> {
    use std::io::Write as _;

    let mut out = std::io::stdout().lock();
    match out.write_fmt(text).and_then(|()| out.flush()) {
        Err(source) if source.kind() != std::io::ErrorKind::BrokenPipe => Err(CliError::Write {
            path: STANDARD_OUTPUT.to_owned(),
            source,
        }),
        _ => Ok(()),
    }
}

/// Prints `line` on stderr. There is nowhere to report that this failed.
fn complain(line: std::fmt::Arguments<'_>) {
    use std::io::Write as _;

    drop(writeln!(std::io::stderr(), "{line}"));
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    mif_core::set_folder_arguments(mif_core::FolderSettings {
        data_dir: cli.data_dir.clone(),
        cache_dir: cli.cache_dir.clone(),
    });
    let format = OutputFormat::select(cli.format.as_deref(), std::io::stderr().is_terminal());
    let json = cli.format.as_deref() == Some("json");
    match cli.command {
        // It ended well, and found something to look at.
        AnyCommand::Mif(Command::Resolve(asked)) => match links::resolve(&asked, json) {
            Ok(answer) if !answer.found => match say(&answer.text) {
                Ok(()) => ExitCode::FAILURE,
                failed => finish(failed, format),
            },
            answer => finish(answer.and_then(|answer| say(&answer.text)), format),
        },
        AnyCommand::Mif(command) => finish(
            run(&command, json).and_then(|message| say(&message)),
            format,
        ),
        #[cfg(feature = "retrieval")]
        AnyCommand::Retrieval(command) => {
            let options = mif_retrieval_commands::Options {
                data_dir: cli.data_dir,
                cache_dir: cli.cache_dir,
                format: cli.format.map(|_| format),
            };
            retrieval::run(command, &options, format)
        },
    }
}

/// Reports an error, if there is one, and returns the exit code.
fn finish<E: ToProblem>(done: Result<(), E>, format: OutputFormat) -> ExitCode {
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            complain(format_args!("{}", error.render(format)));
            ExitCode::from(error.to_problem().exit_code.unwrap_or(1))
        },
    }
}

/// `corpus-stats`, with the note about an earlier release's store on stderr
/// when the default store is the one read.
fn corpus_stats_noted(
    db_path: Option<&Path>,
    extra_db_path: &[PathBuf],
) -> Result<String, CliError> {
    let stats = corpus_stats(db_path, extra_db_path)?;
    if let Some(note) = earlier_store_note(extra_db_path).filter(|_| db_path.is_none()) {
        complain(format_args!("{note}"));
    }
    Ok(stats)
}

/// The shape `--shape` names.
fn shape_of(name: &str) -> Result<mif_frontmatter::FrontmatterShape, CliError> {
    Ok(mif_frontmatter::FrontmatterShape::try_from(name)?)
}

/// The mode that `--mode` names.
fn search_mode(name: &str) -> mif_store::SearchMode {
    if name == "semantic" {
        mif_store::SearchMode::Semantic
    } else {
        mif_store::SearchMode::Hybrid
    }
}

/// Runs one subcommand of `ontology`.
fn run_ontology(command: &OntologyCommand, json: bool) -> Result<String, CliError> {
    match command {
        OntologyCommand::Resolve { id, ontologies_dir } => resolve(id, ontologies_dir),
        OntologyCommand::Check {
            paths,
            ontologies_dir,
            strict,
        } => check::check(paths, ontologies_dir, *strict, json),
    }
}

/// Runs one subcommand. `json` is whether `--format json` was given, which
/// `search` and `get-passage` print their results by.
fn run(command: &Command, json: bool) -> Result<String, CliError> {
    match command {
        Command::Validate {
            file,
            level,
            resolve,
            bundle,
            ontologies_dir,
            shape,
        } => {
            let places = links::Places::new(bundle.as_deref(), ontologies_dir.as_deref());
            validate(file, *level, resolve.then_some(places), shape_of(shape)?)
        },
        Command::Resolve(asked) => links::resolve(asked, json).map(|answer| answer.text),
        Command::Ontology { command } => run_ontology(command, json),
        Command::Ingest {
            files,
            db_path,
            changed_only,
            ignore,
            ontologies_dir,
            strict,
            shape,
        } => {
            let mut context = IngestContext::new(db_path.as_deref())?;
            context.shape = shape_of(shape)?;
            context.check = check::for_ingest(ontologies_dir.as_deref(), *strict)?;
            ingest_paths(files, context, *changed_only, ignore)
        },
        Command::Search {
            query,
            db_path,
            extra_db_path,
            limit,
            id_prefix,
            source_prefix,
            namespace_prefix,
            entity_type,
            exclude_entity_type,
            concept_type,
            exclude_concept_type,
            mode,
            show_passage,
        } => search(
            query,
            db_path.as_deref(),
            extra_db_path,
            &SearchOptions {
                limit: *limit,
                filter: mif_store::SearchFilter {
                    id_prefix: id_prefix.clone(),
                    source_prefix: source_prefix.clone(),
                    namespace_prefix: namespace_prefix.clone(),
                    entity_types: entity_type.clone(),
                    exclude_entity_types: exclude_entity_type.clone(),
                    concept_types: concept_type.clone(),
                    exclude_concept_types: exclude_concept_type.clone(),
                },
                mode: search_mode(mode),
                show_passage: *show_passage,
                json,
            },
        ),
        Command::GetPassage {
            id,
            heading,
            db_path,
            extra_db_path,
        } => get_passage(
            id,
            heading.as_deref(),
            db_path.as_deref(),
            extra_db_path,
            json,
        ),
        Command::Remove { id, db_path } => remove(id, db_path.as_deref()),
        Command::Prune {
            root,
            db_path,
            dry_run,
            ignore,
        } => prune(root, db_path.as_deref(), *dry_run, ignore),
        Command::FindSimilar {
            id,
            db_path,
            extra_db_path,
            limit,
        } => find_similar(id, db_path.as_deref(), extra_db_path, *limit),
        Command::CorpusStats {
            db_path,
            extra_db_path,
        } => corpus_stats_noted(db_path.as_deref(), extra_db_path),
        Command::Roundtrip { file, shape } => roundtrip(file, shape_of(shape)?),
        Command::EmitJsonld { file, out, shape } => {
            emit_jsonld(file, out.as_deref(), shape_of(shape)?)
        },
        Command::EmitMarkdown { file, out, shape } => {
            emit_markdown(file, out.as_deref(), shape_of(shape)?)
        },
    }
}

/// The vector store to read or remove from: `--db-path`, or else the one kept
/// for the project in the current directory ([`mif_core::Folders::store`]).
fn resolve_db_path(db_path: Option<&Path>) -> Result<PathBuf, CliError> {
    match db_path {
        Some(path) => Ok(path.to_path_buf()),
        None => Ok(mif_core::Folders::load()?.filled_store_here()?),
    }
}

/// The vector store to ingest into, which is created if it is not there, and
/// what to say if an earlier release stored documents elsewhere.
fn resolve_ingest_path(db_path: Option<&Path>) -> Result<(PathBuf, Option<String>), CliError> {
    if let Some(path) = db_path {
        return Ok((path.to_path_buf(), None));
    }
    let store = mif_core::Folders::load()?.store_here()?;
    let note = earlier_store_note(&[]);
    Ok((store, note))
}

/// What to say while the store of an earlier release is there and not `named`.
#[must_use]
fn earlier_store_note(named: &[PathBuf]) -> Option<String> {
    let earlier = mif_core::unused_earlier_store(named)?;
    Some(format!(
        "note: the documents in {} are not used unless it is named with --db-path; ingest all of \
         them again, then delete it",
        earlier.display()
    ))
}

/// The vector stores to query: the one [`resolve_db_path`] gives, followed by
/// every `--extra-db-path` in the order given. The default one is left
/// out when the store of an earlier release is named instead of it (see
/// [`mif_core::Folders::filled_stores_here`]).
fn resolve_db_paths(db_path: Option<&Path>, extra: &[PathBuf]) -> Result<Vec<PathBuf>, CliError> {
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

/// Formats a ranked similarity result list for display, one line per match.
#[must_use]
fn format_matches(matches: &[mif_store::SimilarityMatch]) -> String {
    if matches.is_empty() {
        return "(no matches)".to_string();
    }
    matches
        .iter()
        .map(|m| format!("{:.4}  {}", m.score, m.id))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Formats a multi-root ranked similarity result list for display, one line
/// per match. Unlike [`format_matches`], each line also shows which root
/// produced the match — with more than one root queried, two matches can
/// share an `id` (the same document copied into multiple roots), so the
/// root is what tells them apart.
#[must_use]
fn format_rooted_matches(matches: &[mif_store::RootedMatch]) -> String {
    if matches.is_empty() {
        return "(no matches)".to_string();
    }
    matches
        .iter()
        .map(|m| format!("{:.4}  {}  (root={})", m.score, m.id, m.root.display()))
        .collect::<Vec<_>>()
        .join("\n")
}

/// How `search` ranks and prints.
#[derive(Debug, Clone, Default)]
struct SearchOptions {
    /// Maximum number of ranked results to return.
    limit: usize,
    /// Which stored documents to rank.
    filter: mif_store::SearchFilter,
    /// How to rank them.
    mode: mif_store::SearchMode,
    /// Whether to append each match's passage heading to its line.
    show_passage: bool,
    /// Whether to print the matches as JSON, with everything known about
    /// each, instead of one text line per match.
    json: bool,
}

/// The ` [Heading]` suffix of a result line, when headings are asked for
/// and the best-matching passage has one.
#[must_use]
fn passage_suffix(heading: Option<&str>, show_passage: bool) -> String {
    heading
        .filter(|_| show_passage)
        .map_or_else(String::new, |heading| format!("  [{heading}]"))
}

/// Formats `search` results for display, one line per document, in the
/// same `score  id` form as [`format_matches`].
#[must_use]
fn format_search_matches(
    matches: &[mif_store::SearchMatch],
    show_passage: bool,
    places: usize,
) -> String {
    if matches.is_empty() {
        return "(no matches)".to_string();
    }
    matches
        .iter()
        .map(|m| {
            let passage = passage_suffix(m.heading.as_deref(), show_passage);
            format!("{:.places$}  {}{passage}", m.score, m.id)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Formats multi-root `search` results for display, in the same form as
/// [`format_rooted_matches`].
#[must_use]
fn format_rooted_search_matches(
    matches: &[mif_store::RootedSearchMatch],
    show_passage: bool,
    places: usize,
) -> String {
    if matches.is_empty() {
        return "(no matches)".to_string();
    }
    matches
        .iter()
        .map(|m| {
            let passage = passage_suffix(m.document.heading.as_deref(), show_passage);
            format!(
                "{:.places$}  {}  (root={}){passage}",
                m.document.score,
                m.document.id,
                m.root.display()
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// How many decimal places a score is printed to. A cosine similarity keeps
/// the four places it has always had. A fusion score is small and falls off
/// slowly with rank, so it needs six for neighbouring results to differ.
#[must_use]
const fn score_places(mode: mif_store::SearchMode) -> usize {
    match mode {
        mif_store::SearchMode::Semantic => 4,
        mif_store::SearchMode::Hybrid => 6,
    }
}

/// A span as JSON: its character offsets and lines in the document body.
#[must_use]
fn span_json(span: mif_store::PassageSpan) -> serde_json::Value {
    serde_json::json!({
        "start_char": span.start_char,
        "end_char": span.end_char,
        "start_line": span.start_line,
        "end_line": span.end_line,
    })
}

/// One `search` match as JSON: the document, the passage that matched, and
/// the scores. A field with nothing to report is `null`; `root` is present
/// only for a multi-root search.
#[must_use]
fn match_json(matched: &mif_store::SearchMatch, root: Option<&Path>) -> serde_json::Value {
    let mut entry = serde_json::json!({
        "id": matched.id,
        "score": matched.score,
        "cosine": matched.cosine,
        "bm25": matched.bm25,
        "path": matched.source,
        "title": matched.title,
        "entity_type": matched.entity_type,
        "concept_type": matched.concept_type,
        "heading": matched.heading,
        "text": matched.text,
        "span": matched.span.map(span_json),
    });
    if let (Some(root), Some(fields)) = (root, entry.as_object_mut()) {
        fields.insert("root".to_string(), root.display().to_string().into());
    }
    entry
}

/// Serializes a result as pretty-printed JSON text.
fn to_json_text(value: &serde_json::Value) -> Result<String, CliError> {
    serde_json::to_string_pretty(value).map_err(|source| CliError::JsonSerialize { source })
}

/// Validates one MIF document: projects markdown-with-frontmatter or
/// JSON-LD input to JSON-LD via [`project_to_jsonld`] (proving the
/// markdown <-> JSON-LD round trip is lossless either way), then
/// schema-checks the result against the canonical schema and the requested
/// `level` floor (1, 2, or 3). Unlike [`ingest_one`], this has no side effects:
/// no embedding model load, no vector store write.
///
/// # Errors
///
/// Returns [`CliError`] if the file cannot be read, is not valid
/// JSON-LD/frontmatter, does not round-trip losslessly, does not conform to
/// the canonical MIF schema, does not satisfy the requested level floor, or
/// `level` is not 1, 2, or 3.
fn validate(
    file: &Path,
    level: u8,
    resolve: Option<links::Places<'_>>,
    shape: mif_frontmatter::FrontmatterShape,
) -> Result<String, CliError> {
    let contents = std::fs::read_to_string(file).map_err(|source| CliError::Io {
        path: file.display().to_string(),
        source,
    })?;
    let jsonld = project_to_jsonld(file, &contents, shape)?;
    let level = mif_schema::Level::try_from(level)?;
    mif_schema::validate_level(&jsonld, level)?;
    let mut report = format!("{}: valid", file.display());
    if let Some(places) = resolve {
        for line in links::report(file, &jsonld, places)? {
            report.push('\n');
            report.push_str(&line);
        }
    }
    Ok(report)
}

fn resolve(id: &str, ontologies_dir: &Path) -> Result<String, CliError> {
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
) -> Result<serde_json::Value, CliError> {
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
fn jsonld_of(path: &Path, contents: &str) -> Result<serde_json::Value, CliError> {
    let contents = without_mark(contents);
    if is_markdown(contents) {
        let (frontmatter, body) = mif_frontmatter::parse_markdown(contents)?;
        return Ok(mif_frontmatter::md_to_jsonld(&frontmatter, &body)?);
    }
    serde_json::from_str(contents).map_err(|source| CliError::Json {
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

/// What an ingest needs once a document has validated: the embedding model
/// and the vector store, each set up on first use. A document that fails
/// validation therefore costs neither, and a run over many documents loads
/// the model once.
#[derive(Debug)]
struct IngestContext {
    /// How to read a JSON-LD document that does not say it itself.
    shape: mif_frontmatter::FrontmatterShape,
    /// The check against the ontologies, if it was asked for.
    check: Option<mif_resolve::RecordSetCheck<'static>>,
    db_path: PathBuf,
    /// Whether the store is the default one, which is for the user alone.
    private: bool,
    /// Printed once the store is open, so not for a run that stores nothing.
    note: Option<String>,
    embedder: Option<mif_embed::Embedder>,
    store: Option<mif_store::VectorStore>,
    /// How many documents of this run were left alone, as they did not change.
    unchanged: usize,
    /// The file each id of this run was stored from, or found unchanged in.
    stored: HashMap<String, PathBuf>,
}

impl IngestContext {
    fn new(db_path: Option<&Path>) -> Result<Self, CliError> {
        let private = db_path.is_none();
        let (db_path, note) = resolve_ingest_path(db_path)?;
        Ok(Self {
            shape: mif_frontmatter::FrontmatterShape::V1Canonical,
            check: None,
            db_path,
            private,
            note,
            embedder: None,
            store: None,
            unchanged: 0,
            stored: HashMap::new(),
        })
    }

    /// Names what the run was given to the check, if there is one.
    ///
    /// # Errors
    ///
    /// Returns [`CliError::Ontology`] if there is a check and no document.
    fn give(&mut self, given: &[PathBuf], is_empty: bool) -> Result<(), CliError> {
        if let Some(mut check) = self.check.take() {
            if is_empty {
                return Ok(mif_resolve::refuse_errors(&check.finish().problems)?);
            }
            check.give(given);
            self.check = Some(check);
        }
        Ok(())
    }

    /// Checks the document in `file` against its ontology, if that was asked
    /// for, and prints the warnings.
    ///
    /// # Errors
    ///
    /// Returns [`CliError::Ontology`] if it does not fit, or if that cannot be
    /// found out.
    fn fits(&mut self, file: &Path, jsonld: &serde_json::Value) -> Result<(), CliError> {
        let Some(check) = &mut self.check else {
            return Ok(());
        };
        let findings = check.record(file, jsonld)?;
        mif_resolve::refuse_errors(&findings)?;
        for warning in findings {
            complain(format_args!("{warning}"));
        }
        Ok(())
    }

    /// Prints what limited the check, if there was one, and how many documents
    /// had nothing to be checked against.
    fn end_check(&mut self) {
        let Some(check) = self.check.take() else {
            return;
        };
        let report = check.finish();
        for note in report.notes {
            complain(format_args!("note: {note}"));
        }
        // What concerns a document was printed with it.
        // A run without a document was refused before, so an empty set here has documents
        // that could not be checked, and each has its own line.
        let empty = mif_ontology::ProblemCode::NoRecords;
        let of_the_set = report.problems.iter().filter(|one| one.file.is_none());
        for found in of_the_set.filter(|one| one.code != empty) {
            complain(format_args!("{found}"));
        }
        if report.without_ontology > 0 {
            complain(format_args!(
                "note: {} of {} document(s) name no ontology, so there was nothing to check \
                 them against",
                report.without_ontology, report.records
            ));
        }
    }

    fn embedder(&mut self) -> Result<&mif_embed::Embedder, CliError> {
        let embedder = match self.embedder.take() {
            Some(embedder) => embedder,
            None => mif_embed::Embedder::load()?,
        };
        Ok(self.embedder.insert(embedder))
    }

    fn store(&mut self) -> Result<&mif_store::VectorStore, CliError> {
        let store = if let Some(store) = self.store.take() {
            store
        } else {
            if let Some(parent) = self.db_path.parent()
                && !parent.as_os_str().is_empty()
            {
                let made = mif_core::create_folder(parent, self.private);
                made.map_err(|source| CliError::Write {
                    path: parent.display().to_string(),
                    source,
                })?;
            }
            let store = mif_store::VectorStore::open(&self.db_path)?;
            if let Some(note) = self.note.take() {
                complain(format_args!("{note}"));
            }
            store
        };
        Ok(self.store.insert(store))
    }
}

/// Ingests every document named by `paths` (see `ingest`'s `FILE`
/// argument).
///
/// One file that is not a directory is ingested by [`ingest_one`], and its
/// failure is the command's failure. Anything else is a batch: each result line is printed as it is
/// produced, each
/// failure is reported on stderr, and the batch goes on to the next file.
///
/// # Errors
///
/// For one file, that file's own [`CliError`]. For a batch,
/// [`CliError::Io`] if the only path is a directory that cannot be read, or
/// [`CliError::IngestBatch`] if any document failed or any other directory
/// could not be read. An error of the store,
/// of loading the model or of writing the output ends the batch.
fn ingest_paths(
    paths: &[PathBuf],
    mut context: IngestContext,
    changed_only: bool,
    ignore: &[String],
) -> Result<String, CliError> {
    let ignore = Ignore::new(ignore)?;
    if let [file] = paths
        && !file.is_dir()
    {
        context.give(paths, false)?;
        let done = ingest_one(file, &mut context, changed_only);
        context.end_check();
        return done;
    }

    let mut files = Vec::new();
    let mut unread = Vec::new();
    let mut passed_over = Vec::new();
    for path in paths {
        if path.is_dir() {
            let mut found = Vec::new();
            match walk(path, path, &ignore, &mut found, &mut unread) {
                Err(error) if paths.len() > 1 => unread.push((path.clone(), error)),
                walked => walked?,
            }
            let (documents, others): (Vec<_>, Vec<_>) = found
                .into_iter()
                .filter(|file| file.extension().is_some_and(|ext| ext == "md"))
                .partition(|file| is_markdown_document(file));
            files.extend(documents);
            passed_over.extend(others);
        } else {
            files.push(path.clone());
        }
    }

    let mut seen = HashSet::new();
    unread.retain(|(folder, _)| {
        seen.insert(folder.canonicalize().unwrap_or_else(|_| folder.clone()))
    });
    for (folder, error) in &unread {
        complain(format_args!("{}: error: {error}", folder.display()));
    }
    // One file named twice, or reached by a link too, is one document.
    let given = [paths, &files].concat();
    let files = mif_core::distinct_files(files);
    if !files.is_empty() || unread.is_empty() {
        context.give(&given, files.is_empty())?;
    }
    let mut failed = 0;
    for (done, file) in files.iter().enumerate() {
        match ingest_one(file, &mut context, changed_only) {
            Ok(line) => {
                if let Err(error) = say(&line) {
                    context.end_check();
                    ended(file, done + 1, failed, files.len(), &context);
                    return Err(error);
                }
            },
            // Not the fault of one document: the next would fail as well.
            Err(error)
                if matches!(error, CliError::Store(_) | CliError::Write { .. })
                    || (matches!(error, CliError::Embed(_)) && context.embedder.is_none()) =>
            {
                context.end_check();
                ended(file, done, failed, files.len(), &context);
                return Err(error);
            },
            Err(error) => {
                failed += 1;
                complain(format_args!("{}: error: {error}", file.display()));
            },
        }
    }
    context.end_check();
    let unchanged = match context.unchanged {
        0 => String::new(),
        count => format!(", {count} unchanged"),
    };
    let passed_over = match mif_core::distinct_files(passed_over).len() {
        0 => String::new(),
        count => format!(", {count} `.md` without frontmatter passed over"),
    };
    if failed + unread.len() > 0 {
        let stored = files.len() - failed - context.unchanged;
        complain(format_args!(
            "ingested {stored} documents{unchanged}{passed_over}"
        ));
        return Err(CliError::IngestBatch {
            failed,
            total: files.len(),
            folders: unread.len(),
        });
    }
    Ok(format!(
        "ingested {} documents{unchanged}{passed_over} (db={})",
        files.len() - context.unchanged,
        context.db_path.display()
    ))
}

/// Says that an ingest of `total` files ended at `file`, once it was through
/// with `done` of them.
fn ended(file: &Path, done: usize, failed: usize, total: usize, context: &IngestContext) {
    let unchanged = context.unchanged;
    complain(format_args!(
        "{}: the ingest ended here; of {total} documents, {} were stored, {unchanged} were \
         unchanged and {failed} failed",
        file.display(),
        done - failed - unchanged
    ));
}

/// What an `ingest` of several files says when part of it failed.
#[must_use]
fn batch_message(failed: usize, total: usize, folders: usize) -> String {
    let documents = format!("{failed} of {total} documents were not ingested");
    let unread = match folders {
        0 => return documents,
        1 => "1 folder could not be read".to_owned(),
        _ => format!("{folders} folders could not be read"),
    };
    if failed == 0 {
        format!("{unread}; no document failed")
    } else {
        format!("{documents}, and {unread}")
    }
}

/// What an `ontology check` says when it could not check everything.
#[must_use]
fn not_checked_message(failed: usize, total: usize, errors: usize) -> String {
    let unchecked = match failed {
        1 => "1 document or folder".to_owned(),
        _ => format!("{failed} documents or folders"),
    };
    let found = match total {
        1 => "1 document".to_owned(),
        _ => format!("{total} documents"),
    };
    let unchecked = format!("{unchecked} could not be checked, with {found} found");
    match errors {
        0 => unchecked,
        1 => format!("{unchecked}; the check of the others found 1 error"),
        _ => format!("{unchecked}; the check of the others found {errors} errors"),
    }
}

/// Refuses to store `file` under `id` when another file of the same run was
/// stored under it. One file reached twice, by a link or by being named
/// twice, is not two documents.
fn check_id_is_free(
    id: &str,
    file: &Path,
    stored: &HashMap<String, PathBuf>,
) -> Result<(), CliError> {
    let same = |first: &Path| {
        let first = first.canonicalize().ok();
        first.is_some() && first == file.canonicalize().ok()
    };
    match stored.get(&mif_core::comparable_id(id)) {
        Some(first) if !same(first) => Err(CliError::DuplicateId {
            id: id.to_owned(),
            path: file.display().to_string(),
            first: first.display().to_string(),
        }),
        _ => Ok(()),
    }
}

/// Runs the full ingestion pipeline for one MIF document: validate (lint),
/// prove a lossless round trip, embed its passages, and store them, with
/// the model and store taken from `context`. With `changed_only`, a
/// document the store already holds with the same content, the same recorded
/// path and current passages is left alone.
///
/// # Errors
///
/// Returns [`CliError`] if the file cannot be read, does not conform to the
/// canonical MIF schema, does not round-trip losslessly, the embedding model
/// cannot be loaded or run, or the vector store cannot be opened or written.
fn ingest_one(
    file: &Path,
    context: &mut IngestContext,
    changed_only: bool,
) -> Result<String, CliError> {
    let contents = std::fs::read_to_string(file).map_err(|source| CliError::Io {
        path: file.display().to_string(),
        source,
    })?;

    let jsonld = project_to_jsonld(file, &contents, context.shape)?;
    mif_schema::validate_document(&jsonld)?;

    let id = jsonld
        .get("@id")
        .and_then(serde_json::Value::as_str)
        .map_or_else(|| file.display().to_string(), ToString::to_string);
    check_id_is_free(&id, file, &context.stored)?;
    context.fits(file, &jsonld)?;
    let hash = content_hash(&contents);
    let db = context.db_path.display().to_string();
    let source = mif_store::document_source(&context.db_path, file);
    if changed_only
        && context.db_path.exists()
        && context.store()?.is_current(&id, &hash, Some(&source))?
    {
        context
            .stored
            .insert(mif_core::comparable_id(&id), file.to_path_buf());
        context.unchanged += 1;
        return Ok(format!(
            "{}: unchanged stored=false (id={id}, db={db})",
            file.display()
        ));
    }

    // A store that is there and cannot be opened is found out before the
    // model is loaded. One that is not there is created last, when there is
    // something to write: a store with nothing in it would pass for a project with no documents.
    if context.db_path.exists() {
        let path = context.db_path.clone();
        context.store()?.require_writable(&path)?;
    } else {
        mif_core::can_create(&context.db_path).map_err(|source| CliError::Write {
            path: db.clone(),
            source,
        })?;
    }
    let embedder = context.embedder()?;
    let stored = embedder.embed_document(&jsonld)?;
    let model = embedder.model_id();
    let model_version = embedder
        .model_revision()
        .map_or_else(String::new, |revision| format!(" model_version={revision}"));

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
    let written = mif_embed::passages::sections(&jsonld);
    let sections: Vec<mif_store::SectionText<'_>> = written
        .iter()
        .map(|section| mif_store::SectionText {
            heading: section.heading.as_deref(),
            text: &section.text,
            span: store_span(section.span),
        })
        .collect();
    let updated_at = chrono::Utc::now().to_rfc3339();
    let path = context.db_path.clone();
    let store = context.store()?;
    let other = store.replaces(&path, &id, file, id_named_in)?;
    store.upsert_document(&mif_store::DocumentVectors {
        id: &id,
        vector: summary,
        passages: &passages,
        content_hash: &hash,
        updated_at: &updated_at,
        source: Some(&source),
        namespace: text_at(&jsonld, "namespace"),
        title: text_at(&jsonld, "title"),
        entity_type: jsonld
            .get("entity")
            .and_then(|entity| text_at(entity, "entity_type")),
        // `memoryType` is the deprecated name of `conceptType`.
        concept_type: text_at(&jsonld, "conceptType").or_else(|| text_at(&jsonld, "memoryType")),
        sections: &sections,
    })?;
    if let Some(other) = other {
        complain(format_args!(
            "note: {} replaced {} in the store, which is still there and has the same id",
            file.display(),
            other.display()
        ));
    }
    context
        .stored
        .insert(mif_core::comparable_id(&id), file.to_path_buf());

    Ok(format!(
        "{}: lint=ok validate=ok roundtrip=lossless embedding_dim={} passages={} model={model}{model_version} normalized={} stored=true (id={id}, db={db})",
        file.display(),
        summary.len(),
        passages.len(),
        mif_embed::NORMALIZED,
    ))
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

/// The `--ignore` patterns of an `ingest` or a `prune`.
///
/// A pattern with no `/` is matched against a file or directory name, so it
/// applies at any depth; one with a `/` is matched against the path
/// relative to the directory being walked. `*` and `?` stay within one
/// path component, and `**` crosses them.
#[derive(Debug)]
struct Ignore {
    names: globset::GlobSet,
    paths: globset::GlobSet,
}

impl Ignore {
    fn new(patterns: &[String]) -> Result<Self, CliError> {
        let mut names = globset::GlobSetBuilder::new();
        let mut paths = globset::GlobSetBuilder::new();
        for pattern in patterns {
            let invalid = |source| CliError::InvalidIgnore {
                pattern: pattern.clone(),
                source,
            };
            // `drafts/` names the directory `drafts`; `/notes` is anchored
            // to the walked directory, which every path pattern already is.
            let trimmed = pattern.trim_end_matches('/');
            let anchored = trimmed.contains('/');
            let glob = globset::GlobBuilder::new(trimmed.trim_start_matches('/'))
                .literal_separator(true)
                .build()
                .map_err(invalid)?;
            if anchored {
                paths.add(glob);
            } else {
                names.add(glob);
            }
        }
        let invalid = |source| CliError::InvalidIgnore {
            pattern: patterns.join(" "),
            source,
        };
        Ok(Self {
            names: names.build().map_err(invalid)?,
            paths: paths.build().map_err(invalid)?,
        })
    }

    /// Whether the entry at `path`, beneath the walked directory `root`, is
    /// left out.
    #[must_use]
    fn matches(&self, root: &Path, path: &Path) -> bool {
        path.file_name()
            .is_some_and(|name| self.names.is_match(name))
            || path
                .strip_prefix(root)
                .is_ok_and(|relative| self.paths.is_match(relative))
    }
}

/// Collects every file beneath `dir`, in path order, including files
/// reached through a symbolic link, leaving out whatever `ignore` matches
/// (by its path relative to `root`, the directory the walk started at).
/// `.git`, `node_modules`, and any directory whose name starts with a dot
/// are never entered. Symbolic links to directories are not followed. A
/// folder beneath `dir` that cannot be read is added to `unread`, and the
/// walk goes on.
///
/// # Errors
///
/// Returns [`CliError::Io`] if `dir` itself cannot be read.
fn walk(
    dir: &Path,
    root: &Path,
    ignore: &Ignore,
    out: &mut Vec<PathBuf>,
    unread: &mut Vec<(PathBuf, CliError)>,
) -> Result<(), CliError> {
    let io_error = |source| CliError::Io {
        path: dir.display().to_string(),
        source,
    };
    let mut entries = std::fs::read_dir(dir)
        .map_err(io_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(io_error)?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        if ignore.matches(root, &path) {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        // An entry that cannot be examined fails by itself, when it is read.
        let Ok(file_type) = entry.file_type() else {
            out.push(path);
            continue;
        };
        // A link to a file is that file; a link to a directory is not
        // entered, since it may lead back into the tree being walked.
        if file_type.is_file()
            || (file_type.is_symlink() && (path.is_file() || is_broken_document(&path)))
        {
            out.push(path);
        } else if file_type.is_dir()
            && name != "node_modules"
            && !name.starts_with('.')
            && let Err(error) = walk(&path, root, ignore, out, unread)
        {
            unread.push((path, error));
        }
    }
    Ok(())
}

/// Whether the symbolic link `link` has the name of a document, and a target
/// that cannot be reached. It stands for a document that cannot be read now, which is not
/// the same as there being none. Emacs marks a file with unsaved changes with
/// a link named `.#`, which stands for nothing.
#[must_use]
fn is_broken_document(link: &Path) -> bool {
    let name = link.file_name().unwrap_or_default().to_string_lossy();
    !name.starts_with(".#")
        && link
            .extension()
            .is_some_and(|ext| ext == "md" || ext == "json" || ext == "jsonld")
        && std::fs::metadata(link).is_err()
}

/// Whether `file` is a `.md` file that opens with frontmatter. One that
/// cannot be read counts as well: it may be a document, and leaving it out
/// would hide that it was never looked at.
#[must_use]
fn is_markdown_document(file: &Path) -> bool {
    file.extension().is_some_and(|ext| ext == "md")
        && first_bytes(file).map_or(true, |start| {
            mif_frontmatter::opens_with_frontmatter(&start)
        })
}

/// As much of `file` as tells whether it opens with frontmatter.
fn first_bytes(file: &Path) -> std::io::Result<Vec<u8>> {
    mif_frontmatter::opening_of(std::fs::File::open(file)?)
}

/// The id that the `@id` and `id` of a document give it, as `ingest` reads
/// them: a document with an `@id` has no other. `None` if it has neither.
///
/// # Errors
///
/// Says so if the one that counts is empty, as one that is not text is given.
fn id_from(literal: Option<&str>, short: Option<&str>) -> Result<Option<String>, String> {
    let Some(id) = literal.or(short) else {
        return Ok(None);
    };
    if id.trim().is_empty() {
        return Err("its id is empty, or is not text".to_owned());
    }
    Ok(Some(literal.map_or_else(
        || format!("urn:mif:{id}"),
        ToOwned::to_owned,
    )))
}

/// The id a JSON-LD document names.
fn id_in_json(value: &serde_json::Value) -> Result<Option<String>, String> {
    id_from(
        value.get("@id").map(|id| id.as_str().unwrap_or_default()),
        None,
    )
}

/// Whether what stands where the frontmatter of `contents` would be has a
/// line that gives an id. It ends at the closing `---`, or where there is
/// none, at the first empty line: what comes after is text, and may show a
/// document as a sample.
#[must_use]
fn frontmatter_gives_id(contents: &str) -> bool {
    let contents = mif_frontmatter::normalize_text(contents);
    let lines: Vec<&str> = contents
        .split(['\n', '\r'])
        .skip_while(|line| line.trim().is_empty())
        .skip(1)
        .collect();
    let end = lines
        .iter()
        .position(|line| line.starts_with("---"))
        .or_else(|| lines.iter().position(|line| line.trim().is_empty()))
        .unwrap_or(lines.len());
    lines.iter().take(end).any(|line| {
        let quotes = ['"', '\'', ' '];
        let key = line.trim_start_matches([' ', '\t', '{', '"', '\'']);
        key.strip_prefix('@')
            .unwrap_or(key)
            .strip_prefix("id")
            .is_some_and(|rest| rest.trim_start_matches(quotes).starts_with(':'))
    })
}

/// The id a markdown document names. A page that only opens with a rule, or
/// has two, is no document: what follows the first rule cannot be read as
/// frontmatter, and no line of it gives an id.
fn id_in_markdown(contents: &str) -> Result<Option<String>, String> {
    match mif_frontmatter::parse_markdown(contents) {
        Ok((frontmatter, _body)) => id_from(
            frontmatter
                .get("@id")
                .map(|id| id.as_str().unwrap_or_default()),
            frontmatter
                .get("id")
                .map(|id| id.as_str().unwrap_or_default()),
        ),
        Err(_) if !frontmatter_gives_id(contents) => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

/// The id named in `file`, whatever its extension, if one can be read. The
/// rest of the document may have any mistake.
#[must_use]
fn id_named_in(file: &Path) -> Option<String> {
    mif_frontmatter::named_id(&std::fs::read_to_string(file).ok()?)
}

/// The id `ingest` stores a document under, read from the file without
/// validating it: `None` for a file that is not a MIF document.
///
/// # Errors
///
/// Returns [`CliError::UnclearDocument`] if the file cannot be read, or may be
/// a document whose id cannot be read right now. That is no reason to treat
/// the document as gone.
fn document_id(file: &Path) -> Result<Option<String>, CliError> {
    let extension = file.extension().and_then(std::ffi::OsStr::to_str);
    if !matches!(extension, Some("md" | "json" | "jsonld")) {
        return Ok(None);
    }
    let unclear = |reason| CliError::UnclearDocument {
        path: file.display().to_string(),
        reason,
    };
    let unread = |error: std::io::Error| unclear(error.to_string());
    if extension != Some("md") {
        // Any JSON file may sit under the root; only one that is text and
        // parses as an object with an `@id` is a document.
        // A `.jsonld` file is meant to be one.
        let contents = std::fs::read(file).map_err(unread)?;
        let contents = contents
            .strip_prefix("\u{feff}".as_bytes())
            .unwrap_or(&contents);
        return match serde_json::from_slice(contents) {
            Ok(value) => id_in_json(&value).map_err(unclear),
            Err(error) if extension == Some("jsonld") => Err(unclear(error.to_string())),
            Err(_) => Ok(None),
        };
    }
    // As `ingest` tells a document from any other markdown file.
    let start = first_bytes(file).map_err(unread)?;
    if !mif_frontmatter::opens_with_frontmatter(&start) {
        return Ok(None);
    }
    let contents = std::fs::read_to_string(file).map_err(unread)?;
    id_in_markdown(&contents).map_err(unclear)
}

/// The documents of `stale` that are not gone after all: each was stored from
/// one of `files`, full paths under the root that [`document_id`] gives no id
/// for, and that file has its id.
///
/// A source is relative to a folder that is not recorded: the one that holds
/// the store's own, or the one the ingest ran in, if the file is reached by a
/// link or the store was named by another path. So the current folder, the
/// root and each folder above it are tried too. That may find a page that has
/// nothing to do with the document, and stop for it: a needless stop is better
/// than a document removed though it is there.
///
/// # Errors
///
/// Returns [`CliError::UnclearDocument`] if such a file names no id. Whatever
/// is wrong with it, the document is not gone.
fn still_there(
    store: &mif_store::VectorStore,
    [db_path, root]: [&Path; 2],
    stale: &[mif_store::ListedDocument],
    files: &HashSet<PathBuf>,
) -> Result<Vec<String>, CliError> {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    // What an earlier release took for the folder of a store named through `..`.
    let of_store = db_path.parent().and_then(Path::parent);
    let bases: Vec<PathBuf> = mif_store::source_bases(db_path)
        .chain(of_store.map(Path::to_path_buf))
        .chain([PathBuf::new()])
        .chain(root.ancestors().map(Path::to_path_buf))
        .collect();
    let mut there = Vec::new();
    for mif_store::ListedDocument { id, .. } in stale {
        let Some(source) = store.origin(id)?.and_then(|origin| origin.source) else {
            continue;
        };
        let found: Vec<PathBuf> = bases
            .iter()
            .filter_map(|base| base.join(&source).canonicalize().ok())
            .filter(|file| files.contains(file))
            .collect();
        let mut unnamed = None;
        let mut has_it = false;
        for file in &found {
            match id_named_in(file) {
                Some(now) => has_it |= mif_core::comparable_id(&now) == mif_core::comparable_id(id),
                None => unnamed = unnamed.or(Some(file)),
            }
        }
        if has_it {
            there.push(id.clone());
        } else if let Some(file) = unnamed {
            return Err(CliError::UnclearDocument {
                path: file.display().to_string(),
                reason: format!(
                    "{id} may have been stored from it, and no id can be read in it now"
                ),
            });
        }
    }
    Ok(there)
}

/// Removes one document's vectors from the vector store.
///
/// # Errors
///
/// Returns [`CliError`] if the vector store cannot be opened or written.
fn remove(id: &str, db_path: Option<&Path>) -> Result<String, CliError> {
    let db_path = resolve_db_path(db_path)?;
    let store = mif_store::VectorStore::open_existing_to_write(&db_path)?;
    let outcome = if store.remove(id)? {
        "removed"
    } else {
        "not stored"
    };
    Ok(format!("{id}: {outcome} (db={})", db_path.display()))
}

/// Removes from the vector store every document whose id is carried by no
/// file under `root`, or with `dry_run` only lists them.
///
/// # Errors
///
/// Returns [`CliError::PruneEmptyRoot`] if no stored document is found under
/// `root`, [`CliError::UnclearDocument`] if a file may be a stored document but
/// gives no id, or [`CliError`] if `root` cannot be read or the vector store
/// cannot be opened or written. Nothing is removed then.
fn prune(
    root: &Path,
    db_path: Option<&Path>,
    dry_run: bool,
    ignore: &[String],
) -> Result<String, CliError> {
    let db_path = resolve_db_path(db_path)?;
    let store = if dry_run {
        mif_store::VectorStore::open_existing(&db_path)?
    } else {
        mif_store::VectorStore::open_existing_to_write(&db_path)?
    };
    // Before the files are read: what is stored after this is not on the list,
    // and is not removed.
    let mut stale = store.listing()?;
    let mut files = Vec::new();
    let mut unread = Vec::new();
    walk(root, root, &Ignore::new(ignore)?, &mut files, &mut unread)?;
    // The documents in a folder that cannot be read are not gone.
    if let Some((_, error)) = unread.into_iter().next() {
        return Err(error);
    }
    let mut keep = HashSet::new();
    let mut unnamed = HashSet::new();
    for file in &files {
        match document_id(file)? {
            Some(id) => drop(keep.insert(id)),
            None => unnamed.extend(file.canonicalize()),
        }
    }
    let stored = stale.len();
    let kept: HashSet<String> = keep.iter().map(|id| mif_core::comparable_id(id)).collect();
    stale.retain(|listed| !kept.contains(&mif_core::comparable_id(&listed.id)));
    let there = still_there(&store, [&db_path, root], &stale, &unnamed)?;
    stale.retain(|listed| !there.contains(&listed.id));
    keep.extend(there);
    if keep.is_empty() || (stored > 0 && stale.len() == stored) {
        return Err(CliError::PruneEmptyRoot {
            root: root.display().to_string(),
        });
    }
    let (removed, verb) = if dry_run {
        let ids = stale.into_iter().map(|listed| listed.id).collect();
        (ids, "would prune")
    } else {
        (store.remove_listed(&stale)?, "pruned")
    };
    let found: HashSet<String> = keep.iter().map(|id| mif_core::comparable_id(id)).collect();
    let mut lines: Vec<String> = removed.iter().map(|id| format!("{verb} {id}")).collect();
    lines.push(format!(
        "{verb} {} documents, {} found under {} (db={})",
        removed.len(),
        found.len(),
        root.display(),
        db_path.display()
    ));
    Ok(lines.join("\n"))
}

/// Embeds `query` and ranks previously ingested documents by
/// `options.mode`: the cosine similarity of each document's best-matching
/// passage, or that ranking fused with a lexical one over passage text (a
/// document ingested before passages existed is ranked by its one document
/// vector).
///
/// When `extra_db_path` is empty, this queries only the resolved `db_path`
/// root, identically to single-root usage before multi-root support existed.
/// Otherwise it queries `db_path` (or its default) together with every
/// `extra_db_path` root, merged into one ranked list by
/// [`mif_store::multi_root_query`].
///
/// # Errors
///
/// Returns [`CliError`] if the embedding model cannot be loaded or run, or
/// any queried vector store root cannot be opened or queried.
fn search(
    query: &str,
    db_path: Option<&Path>,
    extra_db_path: &[PathBuf],
    options: &SearchOptions,
) -> Result<String, CliError> {
    // The stores first: with nothing stored, the answer is that, and not a
    // model to download.
    let roots = if extra_db_path.is_empty() {
        vec![resolve_db_path(db_path)?]
    } else {
        resolve_db_paths(db_path, extra_db_path)?
    };
    let single = match roots.as_slice() {
        [root] if extra_db_path.is_empty() => Some(mif_store::VectorStore::open_existing(root)?),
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
        mode: options.mode,
        limit: options.limit,
        filter: &options.filter,
    };

    if let Some(store) = single {
        let matches = store.query(&search)?;
        if options.json {
            let matches: Vec<_> = matches.iter().map(|m| match_json(m, None)).collect();
            return to_json_text(&serde_json::json!({ "matches": matches }));
        }
        return Ok(format_search_matches(
            &matches,
            options.show_passage,
            score_places(options.mode),
        ));
    }

    let matches = mif_store::multi_root_query(&roots, &search)?;
    if options.json {
        let matches: Vec<_> = matches
            .iter()
            .map(|m| match_json(&m.document, Some(&m.root)))
            .collect();
        return to_json_text(&serde_json::json!({ "matches": matches }));
    }
    Ok(format_rooted_search_matches(
        &matches,
        options.show_passage,
        score_places(options.mode),
    ))
}

/// Prints the sections of an ingested document headed `heading`, as they
/// were written, or with no `heading` the document's summary and the text
/// before its first heading.
///
/// With `extra_db_path`, the document comes from the first root (`db_path`,
/// then each `extra_db_path` in order) that holds it.
///
/// # Errors
///
/// Returns [`CliError::DocumentNotFound`] if `id` is in no queried root,
/// [`CliError::SectionNotFound`] if the document has nothing stored under
/// `heading`, or [`CliError`] if a vector store root cannot be opened or
/// queried.
fn get_passage(
    id: &str,
    heading: Option<&str>,
    db_path: Option<&Path>,
    extra_db_path: &[PathBuf],
    json: bool,
) -> Result<String, CliError> {
    // One root is asked directly, so its failures are its own and not a
    // multi-root one.
    let found = if extra_db_path.is_empty() {
        let root = resolve_db_path(db_path)?;
        mif_store::VectorStore::open_existing(&root)?
            .sections(id, heading)?
            .map(|sections| (root, sections))
    } else {
        let roots = resolve_db_paths(db_path, extra_db_path)?;
        mif_store::multi_root_sections(&roots, id, heading)?
    };
    let (root, sections) = found.ok_or_else(|| CliError::DocumentNotFound(id.to_string()))?;
    if sections.is_empty() {
        return Err(CliError::SectionNotFound {
            id: id.to_string(),
            heading: heading.map(ToString::to_string),
        });
    }
    if !json {
        return Ok(sections
            .iter()
            .map(|section| section.text.as_str())
            .collect::<Vec<_>>()
            .join("\n\n"));
    }
    let sections: Vec<_> = sections
        .iter()
        .map(|section| {
            serde_json::json!({
                "heading": section.heading,
                "text": section.text,
                "span": section.span.map(span_json),
            })
        })
        .collect();
    let mut result = serde_json::json!({ "id": id, "sections": sections });
    if let (false, Some(fields)) = (extra_db_path.is_empty(), result.as_object_mut()) {
        fields.insert("root".to_string(), root.display().to_string().into());
    }
    to_json_text(&result)
}

/// Finds documents similar to an already-ingested one, identified by `id`.
///
/// Follows the same single-root-unless-`extra_db_path`-given behavior as
/// [`search`]. With more than one root, `id` is looked up across every root
/// (the first, in `db_path` then `extra_db_path` order, that has it) and
/// excluded from the merged results wherever it appears across every root,
/// not just the one it was found in — see
/// [`mif_store::RootedMatch`]'s doc comment for why that distinction
/// matters once roots can carry colliding ids.
///
/// # Errors
///
/// Returns [`CliError::DocumentNotFound`] if `id` has never been ingested
/// into any queried root, or [`CliError`] if any queried vector store root
/// cannot be opened or queried.
fn find_similar(
    id: &str,
    db_path: Option<&Path>,
    extra_db_path: &[PathBuf],
    limit: usize,
) -> Result<String, CliError> {
    let wanted = mif_core::comparable_id(id);
    // The whole ranking is asked for, and cut to `limit` once the anchor is
    // out of it: each root may hold the anchor, under more than one spelling.
    if extra_db_path.is_empty() {
        let db_path = resolve_db_path(db_path)?;
        let store = mif_store::VectorStore::open_existing(&db_path)?;
        let anchor = store
            .get(id)?
            .ok_or_else(|| CliError::DocumentNotFound(id.to_string()))?;
        let matches: Vec<_> = store
            .top_k_similar(&anchor.vector, usize::MAX)?
            .into_iter()
            .filter(|m| mif_core::comparable_id(&m.id) != wanted)
            .take(limit)
            .collect();
        return Ok(format_matches(&matches));
    }

    let roots = resolve_db_paths(db_path, extra_db_path)?;
    let (_root, anchor) = mif_store::multi_root_get(&roots, id)?
        .ok_or_else(|| CliError::DocumentNotFound(id.to_string()))?;
    let matches: Vec<_> = mif_store::multi_root_top_k_similar(&roots, &anchor.vector, usize::MAX)?
        .into_iter()
        .filter(|m| mif_core::comparable_id(&m.id) != wanted)
        .take(limit)
        .collect();
    Ok(format_rooted_matches(&matches))
}

/// Summarizes the vector store's contents.
///
/// A single root also reports how many passages it holds and how many of
/// its documents have none (documents not ingested since passages existed).
///
/// Follows the same single-root-unless-`extra_db_path`-given behavior as
/// [`search`]. With more than one root, the output leads with the summed
/// `total_count` across every root, followed by one line per root showing
/// that root's own count and (if non-empty) representative dimensionality.
///
/// # Errors
///
/// Returns [`CliError`] if any queried vector store root cannot be opened or
/// queried.
fn corpus_stats(db_path: Option<&Path>, extra_db_path: &[PathBuf]) -> Result<String, CliError> {
    if extra_db_path.is_empty() {
        let db_path = resolve_db_path(db_path)?;
        let store = mif_store::VectorStore::open_existing(&db_path)?;
        let stats = store.stats()?;
        let passages = store.passage_stats()?;
        return Ok(stats.dim.map_or_else(
            || format!("count=0 db={}", db_path.display()),
            |dim| {
                format!(
                    "count={} dim={dim} db={} passages={} documents_without_passages={} \
                     documents_without_text={}",
                    stats.count,
                    db_path.display(),
                    passages.passage_count,
                    passages.documents_without_passages,
                    passages.documents_without_text
                )
            },
        ));
    }

    let roots = resolve_db_paths(db_path, extra_db_path)?;
    let multi = mif_store::multi_root_stats(&roots)?;
    let mut per_root = multi.per_root;
    if db_path.is_none() && mif_core::unused_earlier_store(&[]).is_none() {
        let own = mif_core::Folders::load()?.store_here()?;
        mif_store::own_store_first(&mut per_root, &own);
    }
    let mut lines = vec![format!("total_count={}", multi.total_count)];
    lines.extend(per_root.iter().map(|(root, stats)| {
        stats.dim.map_or_else(
            || format!("  count=0 db={}", root.display()),
            |dim| format!("  count={} dim={dim} db={}", stats.count, root.display()),
        )
    }));
    Ok(lines.join("\n"))
}

/// Proves a MIF document's markdown <-> JSON-LD round trip is lossless, by
/// running [`project_to_jsonld`]'s existing round-trip proof and discarding
/// the projected result. `shape` only affects standalone JSON-LD input (see
/// [`mif_frontmatter::FrontmatterShape`]); markdown input's shape is
/// auto-detected and ignores it. Pure: no db, no embedder, deterministic
/// output.
///
/// # Errors
///
/// Returns [`CliError`] if the file cannot be read, is not valid
/// JSON-LD/frontmatter, or does not round-trip losslessly.
fn roundtrip(file: &Path, shape: mif_frontmatter::FrontmatterShape) -> Result<String, CliError> {
    let contents = std::fs::read_to_string(file).map_err(|source| CliError::Io {
        path: file.display().to_string(),
        source,
    })?;
    project_to_jsonld(file, &contents, shape)?;
    Ok(format!("{}: roundtrip lossless", file.display()))
}

/// Projects a MIF document (markdown-with-frontmatter or already JSON-LD)
/// to its canonical JSON-LD form via [`project_to_jsonld`] (proving the
/// round trip is lossless in the process), then prints or writes it.
/// `shape` only affects standalone JSON-LD input; markdown input's shape is
/// auto-detected and ignores it. Pure: no db, no embedder.
///
/// # Errors
///
/// Returns [`CliError`] if the file cannot be read, is not valid
/// JSON-LD/frontmatter, does not round-trip losslessly, the projection
/// cannot be serialized, or (when `out` is given) the output path cannot be
/// written.
fn emit_jsonld(
    file: &Path,
    out: Option<&Path>,
    shape: mif_frontmatter::FrontmatterShape,
) -> Result<String, CliError> {
    let contents = std::fs::read_to_string(file).map_err(|source| CliError::Io {
        path: file.display().to_string(),
        source,
    })?;
    let jsonld = project_to_jsonld(file, &contents, shape)?;
    let pretty = serde_json::to_string_pretty(&jsonld)
        .map_err(|source| CliError::JsonSerialize { source })?;
    if let Some(out) = out {
        mif_core::replace_file(out, format!("{pretty}\n").as_bytes()).map_err(|source| {
            CliError::Write {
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
/// the process, then prints or writes it. Pure: no db, no embedder.
///
/// # Errors
///
/// Returns [`CliError`] if the file cannot be read, is not valid JSON, does
/// not round-trip losslessly, or (when `out` is given) the output path
/// cannot be written.
fn emit_markdown(
    file: &Path,
    out: Option<&Path>,
    shape: mif_frontmatter::FrontmatterShape,
) -> Result<String, CliError> {
    let contents = std::fs::read_to_string(file).map_err(|source| CliError::Io {
        path: file.display().to_string(),
        source,
    })?;
    // Strip a leading UTF-8 BOM (common in files saved by some Windows
    // editors), matching `project_to_jsonld`'s handling of the same case.
    let contents = contents.strip_prefix('\u{feff}').unwrap_or(&contents);
    let jsonld: serde_json::Value =
        serde_json::from_str(contents).map_err(|source| CliError::Json {
            path: file.display().to_string(),
            hint: "",
            source,
        })?;
    let (frontmatter, body) = mif_frontmatter::jsonld_roundtrip_lossless(&jsonld, shape)?;
    let markdown = mif_frontmatter::serialize_markdown(&frontmatter, &body)?;
    if let Some(out) = out {
        mif_core::replace_file(out, markdown.as_bytes()).map_err(|source| CliError::Write {
            path: out.display().to_string(),
            source,
        })?;
        Ok(format!(
            "{}: wrote markdown to {}",
            file.display(),
            out.display()
        ))
    } else {
        Ok(markdown.trim_end_matches('\n').to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use mif_frontmatter::FrontmatterShape;
    use mif_problem::{OutputFormat, ToProblem};

    use super::{
        CliError, Command, IngestContext, OntologyCommand, SearchOptions, corpus_stats,
        emit_jsonld, emit_markdown, find_similar, ingest_one, ingest_paths, passage_suffix, prune,
        remove, resolve, roundtrip, run, search, validate,
    };

    /// Runs a subcommand the way a call without `--format json` does.
    fn run_text(command: &Command) -> Result<String, CliError> {
        run(command, false)
    }

    /// Ingests one document, as `mif-cli ingest FILE` does.
    fn ingest(file: &Path, db_path: Option<&Path>) -> Result<String, CliError> {
        ingest_one(file, &mut IngestContext::new(db_path)?, false)
    }

    /// Default search options with a result limit.
    fn top(limit: usize) -> SearchOptions {
        SearchOptions {
            limit,
            ..SearchOptions::default()
        }
    }

    /// A conformant markdown document with a title, a definition, and two
    /// body sections.
    fn sectioned_document(name: &str, title: &str, scope: &str, owner: &str) -> String {
        format!(
            "---\nid: {}\ntype: semantic\ncreated: 2026-07-02T00:00:00Z\nnamespace: records/{name}\n\
             title: {title}\n---\n\n# {title}\n\n## Scope\n\n{scope}\n\n## Owner\n\n{owner}\n\n\
             ## Relationships\n\n- relates-to [Other](other.md)\n",
            mif_core::concept_uuid(name)
        )
    }

    fn write_temp_file(contents: &str) -> tempfile::NamedTempFile {
        let file = tempfile::NamedTempFile::new().unwrap();
        fs::write(file.path(), contents).unwrap();
        file
    }

    // `cargo test` runs tests in parallel threads within one process. Every
    // test below that ingests or searches loads the embedding model, and on
    // a cold cache each load races the others to download and lock the same
    // model blob — `hf-hub`'s lock acquisition is not reliably concurrent
    // across platforms (observed failing on macOS/Windows CI, passing on
    // Linux). Warming the cache once, serialized through `Once`, means every
    // real `Embedder::load()` call below hits an already-populated cache and
    // never contends on the download lock.
    fn warm_embedding_model_cache() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            let _ = mif_embed::Embedder::load();
        });
    }

    fn ingest_with(
        paths: &[PathBuf],
        db_path: Option<&Path>,
        changed_only: bool,
        ignore: &[String],
        shape: mif_frontmatter::FrontmatterShape,
    ) -> Result<String, CliError> {
        let mut context = IngestContext::new(db_path)?;
        context.shape = shape;
        ingest_paths(paths, context, changed_only, ignore)
    }

    #[test]
    fn validate_accepts_a_conformant_document() {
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
        assert_eq!(
            validate(
                file.path(),
                1,
                None,
                mif_frontmatter::FrontmatterShape::V1Canonical
            )
            .unwrap(),
            format!("{}: valid", file.path().display())
        );
    }

    #[test]
    fn validate_accepts_a_conformant_markdown_document() {
        // Regression test for mif-rs#39: `validate` must accept
        // markdown-with-frontmatter directly. `validate`'s own code path
        // never references `mif_embed`/`mif_store`, so the absence of
        // side effects (unlike `ingest`) is a structural property, not
        // one this test runs an assertion against.
        let file = write_temp_file(VALID_MARKDOWN_FIXTURE);
        assert_eq!(
            validate(
                file.path(),
                1,
                None,
                mif_frontmatter::FrontmatterShape::V1Canonical
            )
            .unwrap(),
            format!("{}: valid", file.path().display())
        );
    }

    #[test]
    fn validate_accepts_a_markdown_document_with_a_leading_byte_order_mark() {
        // Regression test: a leading UTF-8 BOM (common in files saved by
        // some Windows editors) must not defeat project_to_jsonld's
        // markdown-vs-JSON-LD dispatch.
        let file = write_temp_file(&format!("\u{feff}{VALID_MARKDOWN_FIXTURE}"));
        assert_eq!(
            validate(
                file.path(),
                1,
                None,
                mif_frontmatter::FrontmatterShape::V1Canonical
            )
            .unwrap(),
            format!("{}: valid", file.path().display())
        );
    }

    #[test]
    fn validate_rejects_a_non_conformant_document() {
        let file = write_temp_file(r#"{"content": "missing required fields"}"#);
        let error = validate(
            file.path(),
            1,
            None,
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap_err();
        assert!(error.to_string().contains("failed schema validation"));
    }

    #[test]
    fn validate_reports_invalid_json() {
        let file = write_temp_file("not json");
        let error = validate(
            file.path(),
            1,
            None,
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap_err();
        assert!(error.to_string().contains("failed to parse"));
    }

    #[test]
    fn validate_reports_missing_file() {
        let missing = std::path::Path::new("/nonexistent/mif-cli-test-fixture.json");
        let error = validate(
            missing,
            1,
            None,
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap_err();
        assert!(error.to_string().contains("failed to read"));
    }

    #[test]
    fn validate_l2_rejects_a_document_missing_the_l2_floor_fields() {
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
        let error = validate(
            file.path(),
            2,
            None,
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap_err();
        assert!(error.to_string().contains("L2 level floor"));
        assert!(error.to_string().contains("namespace"));
    }

    #[test]
    fn validate_l2_accepts_a_document_with_the_l2_floor_fields() {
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
        assert_eq!(
            validate(
                file.path(),
                2,
                None,
                mif_frontmatter::FrontmatterShape::V1Canonical
            )
            .unwrap(),
            format!("{}: valid", file.path().display())
        );
    }

    #[test]
    fn validate_rejects_an_out_of_range_level() {
        let file = write_temp_file(VALID_MARKDOWN_FIXTURE);
        let error = validate(
            file.path(),
            9,
            None,
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap_err();
        assert!(error.to_string().contains("unsupported MIF level"));
    }

    #[test]
    fn resolve_prints_the_extends_chain() {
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
        assert_eq!(
            resolve("domain", dir.path()).unwrap(),
            "mif-base (1.0.0) -> domain (1.0.0)"
        );
    }

    #[test]
    fn resolve_reports_unknown_ontology() {
        let dir = tempfile::tempdir().unwrap();
        let error = resolve("missing", dir.path()).unwrap_err();
        assert!(error.to_string().contains("not found"));
    }

    #[test]
    fn invalid_document_error_renders_as_problem_json() {
        let file = write_temp_file(r#"{"content": "missing required fields"}"#);
        let error = validate(
            file.path(),
            1,
            None,
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap_err();
        let json = error.render(OutputFormat::Json);
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        for member in [
            "type",
            "title",
            "status",
            "detail",
            "instance",
            "retry_after",
        ] {
            assert!(value.get(member).is_some(), "missing {member}");
        }
        assert_eq!(
            value["type"],
            "https://modeled-information-format.github.io/mif-rs/references/errors/invalid-document/v1"
        );
    }

    #[test]
    fn missing_file_io_error_classifies_as_a_404_maybe_incorrect_problem() {
        let error = validate(
            std::path::Path::new("/nonexistent/mif-cli-fixture.json"),
            1,
            None,
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap_err();
        let problem = error.to_problem();
        assert_eq!(problem.status, 404);
        assert_eq!(
            problem.suggested_fix.unwrap().applicability,
            mif_problem::Applicability::MaybeIncorrect
        );
    }

    #[test]
    fn a_directory_given_for_a_file_is_a_mistaken_path() {
        // Windows refuses to open a directory with "access denied", which
        // `std::io` gives as `ErrorKind::PermissionDenied`, so there it is the
        // status of a file that may not be read.
        let dir = tempfile::tempdir().unwrap();
        let error = validate(
            dir.path(),
            1,
            None,
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap_err();
        let problem = error.to_problem();
        #[cfg(not(windows))]
        {
            assert_eq!(problem.status, 400);
            assert_eq!(
                problem.suggested_fix.unwrap().applicability,
                mif_problem::Applicability::MaybeIncorrect
            );
        }
        #[cfg(windows)]
        {
            assert_eq!(problem.status, 403);
            assert_eq!(
                problem.suggested_fix.unwrap().applicability,
                mif_problem::Applicability::MaybeIncorrect
            );
        }
    }

    #[test]
    fn unknown_ontology_error_renders_as_problem_json() {
        let dir = tempfile::tempdir().unwrap();
        let error = resolve("missing", dir.path()).unwrap_err();
        let problem = error.to_problem();
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/ontology-not-found/v1"
        );
        assert_eq!(problem.status, 404);
    }

    #[test]
    fn pretty_render_matches_error_prefixed_display() {
        let error = validate(
            std::path::Path::new("/nonexistent/mif-cli-fixture.json"),
            1,
            None,
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap_err();
        assert_eq!(
            error.render(OutputFormat::Pretty),
            format!("Error: {error}")
        );
    }

    const VALID_MARKDOWN_FIXTURE: &str = "---
id: 89886348-4773-5732-88b5-84366da76468
type: semantic
created: 2026-07-02T00:00:00Z
---

Test content.
";

    // Triggers a genuine RoundTripDrift: a non-string frontmatter key
    // (`123: ...`) is silently dropped by `md_to_jsonld`'s generic
    // pass-through loop, so the recovered markdown differs from the
    // original. See mif-frontmatter's own
    // `non_string_top_level_frontmatter_key_is_dropped_and_causes_roundtrip_drift`.
    const DRIFTING_MARKDOWN_FIXTURE: &str = "---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\ntype: semantic\n123: orphaned-value\n---\n\nBody.\n";

    #[test]
    fn roundtrip_accepts_a_conformant_markdown_document() {
        let file = write_temp_file(VALID_MARKDOWN_FIXTURE);
        assert_eq!(
            roundtrip(file.path(), FrontmatterShape::V1Canonical).unwrap(),
            format!("{}: roundtrip lossless", file.path().display())
        );
    }

    #[test]
    fn roundtrip_accepts_a_conformant_jsonld_document() {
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
        assert_eq!(
            roundtrip(file.path(), FrontmatterShape::V1Canonical).unwrap(),
            format!("{}: roundtrip lossless", file.path().display())
        );
    }

    #[test]
    fn roundtrip_rejects_a_drifting_document() {
        let file = write_temp_file(DRIFTING_MARKDOWN_FIXTURE);
        let error = roundtrip(file.path(), FrontmatterShape::V1Canonical).unwrap_err();
        assert!(matches!(error, CliError::Frontmatter(_)));
    }

    #[test]
    fn roundtrip_rejects_json_ld_input_whose_fields_do_not_survive_the_trip() {
        // Regression: a prior version of `project_to_jsonld` only proved
        // the markdown DERIVED from JSON-LD input was stable under a
        // further cycle, never that the derived markdown (and its
        // reconstructed JSON-LD) actually matched the ORIGINAL input. A
        // `timestamp` field with no backing `created`/`modified` to
        // regenerate it from is silently dropped by `jsonld_to_md` (it is
        // documented as always a derived-only mirror) — real data loss
        // that must now surface as drift, not a false "lossless" report.
        let file = write_temp_file(
            r#"{
                "@context": "https://mif-spec.dev/schema/context.jsonld",
                "@type": "Concept",
                "@id": "urn:mif:86444d37-f6ca-5b8e-a594-378fcb9d3e7e",
                "conceptType": "semantic",
                "content": "Test content.",
                "timestamp": "2026-01-01T00:00:00Z"
            }"#,
        );
        let error = roundtrip(file.path(), FrontmatterShape::V1Canonical).unwrap_err();
        assert!(matches!(error, CliError::Frontmatter(_)));
    }

    #[test]
    fn roundtrip_accepts_json_ld_input_whose_timestamp_is_consistently_derived() {
        // The non-regression counterpart: a schema-valid document (with
        // `created`, whose `timestamp` is exactly what `md_to_jsonld` would
        // (re)compute from it) must still report lossless — the stricter
        // check above must not produce false positives on real documents.
        let file = write_temp_file(
            r#"{
                "@context": "https://mif-spec.dev/schema/context.jsonld",
                "@type": "Concept",
                "@id": "urn:mif:33be700f-6122-5746-a35e-59205992dbf9",
                "conceptType": "semantic",
                "content": "Test content.",
                "created": "2026-01-01T00:00:00Z",
                "timestamp": "2026-01-01T00:00:00Z"
            }"#,
        );
        assert_eq!(
            roundtrip(file.path(), FrontmatterShape::V1Canonical).unwrap(),
            format!("{}: roundtrip lossless", file.path().display())
        );
    }

    #[test]
    fn emit_jsonld_rejects_json_ld_input_whose_fields_do_not_survive_the_trip() {
        let file = write_temp_file(
            r#"{
                "@context": "https://mif-spec.dev/schema/context.jsonld",
                "@type": "Concept",
                "@id": "urn:mif:eee2ea61-690e-51ca-924e-868bbf304c12",
                "conceptType": "semantic",
                "content": "Test content.",
                "timestamp": "2026-01-01T00:00:00Z"
            }"#,
        );
        let error = emit_jsonld(file.path(), None, FrontmatterShape::V1Canonical).unwrap_err();
        assert!(matches!(error, CliError::Frontmatter(_)));
    }

    #[test]
    fn emit_jsonld_prints_the_projection_to_stdout_by_default() {
        let file = write_temp_file(VALID_MARKDOWN_FIXTURE);
        let output = emit_jsonld(file.path(), None, FrontmatterShape::V1Canonical).unwrap();
        let value: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(value["@id"], "urn:mif:89886348-4773-5732-88b5-84366da76468");
        assert_eq!(value["conceptType"], "semantic");
    }

    #[test]
    fn emit_jsonld_writes_to_the_out_path_when_given() {
        let file = write_temp_file(VALID_MARKDOWN_FIXTURE);
        let out_dir = tempfile::tempdir().unwrap();
        let out_path = out_dir.path().join("out.json");
        let message =
            emit_jsonld(file.path(), Some(&out_path), FrontmatterShape::V1Canonical).unwrap();
        assert!(message.contains("wrote JSON-LD to"));
        let written = fs::read_to_string(&out_path).unwrap();
        let value: serde_json::Value = serde_json::from_str(&written).unwrap();
        assert_eq!(value["@id"], "urn:mif:89886348-4773-5732-88b5-84366da76468");
    }

    #[test]
    fn emit_jsonld_rejects_a_drifting_document() {
        let file = write_temp_file(DRIFTING_MARKDOWN_FIXTURE);
        let error = emit_jsonld(file.path(), None, FrontmatterShape::V1Canonical).unwrap_err();
        assert!(matches!(error, CliError::Frontmatter(_)));
    }

    #[test]
    fn emit_markdown_prints_the_projection_to_stdout_by_default() {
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
        let output = emit_markdown(
            file.path(),
            None,
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap();
        assert!(output.starts_with("---\n"));
        assert!(output.contains("Test content."));
    }

    #[test]
    fn emit_markdown_accepts_json_ld_with_a_leading_byte_order_mark() {
        // Regression: emit_markdown parsed JSON directly, unlike
        // project_to_jsonld (used by validate/ingest/roundtrip/emit-jsonld),
        // which strips a leading UTF-8 BOM first. A BOM-prefixed file that
        // every other command accepted failed here.
        let mut contents = "\u{feff}".to_string();
        contents.push_str(
            r#"{
                "@context": "https://mif-spec.dev/schema/context.jsonld",
                "@type": "Concept",
                "@id": "urn:mif:24b316e1-6c73-5df2-af96-15bf0c95da4b",
                "conceptType": "semantic",
                "content": "Test content.",
                "created": "2026-07-02T00:00:00Z"
            }"#,
        );
        let file = write_temp_file(&contents);
        let output = emit_markdown(
            file.path(),
            None,
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap();
        assert!(output.starts_with("---\n"));
    }

    #[test]
    fn emit_markdown_writes_to_the_out_path_when_given() {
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
        let out_dir = tempfile::tempdir().unwrap();
        let out_path = out_dir.path().join("out.md");
        let message = emit_markdown(
            file.path(),
            Some(&out_path),
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap();
        assert!(message.contains("wrote markdown to"));
        let written = fs::read_to_string(&out_path).unwrap();
        assert!(written.starts_with("---\n"));
    }

    #[test]
    fn emit_markdown_rejects_invalid_json() {
        let file = write_temp_file("not json");
        let error = emit_markdown(
            file.path(),
            None,
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap_err();
        assert!(matches!(error, CliError::Json { .. }));
    }

    #[test]
    fn emit_markdown_rejects_json_ld_input_whose_fields_do_not_survive_the_trip() {
        // Regression: emit_markdown used to only check the DERIVED
        // markdown's own stability (mif_frontmatter::roundtrip_lossless on
        // its own output), never fidelity to the ORIGINAL JSON-LD — the
        // exact bug class fixed for roundtrip/emit-jsonld, but missed here
        // on the first pass since emit_markdown has a separate code path.
        let file = write_temp_file(
            r#"{
                "@context": "https://mif-spec.dev/schema/context.jsonld",
                "@type": "Concept",
                "@id": "urn:mif:ee4a4a1e-9424-5575-b1be-8b1f80e13172",
                "conceptType": "semantic",
                "content": "Test content.",
                "timestamp": "2026-01-01T00:00:00Z"
            }"#,
        );
        let error = emit_markdown(
            file.path(),
            None,
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap_err();
        assert!(matches!(error, CliError::Frontmatter(_)));
    }

    #[test]
    fn json_serialize_error_maps_to_a_versioned_problem_type() {
        let source = serde_json::from_str::<serde_json::Value>("not json").unwrap_err();
        let error = CliError::JsonSerialize { source };
        let problem = error.to_problem();
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/mif-cli-json-serialize-failure/v1"
        );
        assert_eq!(problem.status, 500);
        assert_eq!(problem.exit_code, Some(1));
    }

    #[test]
    fn frontmatter_shape_try_from_rejects_an_unknown_shape_name() {
        let error = mif_frontmatter::FrontmatterShape::try_from("PreProjected").unwrap_err();
        assert!(matches!(
            error,
            mif_frontmatter::FrontmatterError::UnknownShape(_)
        ));
    }

    #[test]
    fn ingest_accepts_a_conformant_markdown_document_and_stores_it() {
        warm_embedding_model_cache();
        let file = write_temp_file(VALID_MARKDOWN_FIXTURE);
        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");

        let message = ingest(file.path(), Some(&db_path)).unwrap();
        assert!(message.contains("lint=ok"));
        assert!(message.contains("validate=ok"));
        assert!(message.contains("roundtrip=lossless"));
        assert!(message.contains("embedding_dim=384"));
        assert!(message.contains("model=sentence-transformers/all-MiniLM-L6-v2"));
        assert!(message.contains("normalized=true"));
        assert!(message.contains("stored=true"));

        let store = mif_store::VectorStore::open(&db_path).unwrap();
        assert_eq!(store.count().unwrap(), 1);
        let stored = store
            .get("urn:mif:89886348-4773-5732-88b5-84366da76468")
            .unwrap()
            .unwrap();
        assert_eq!(stored.dim, 384);
    }

    #[test]
    fn ingest_accepts_a_conformant_jsonld_document() {
        warm_embedding_model_cache();
        let file = write_temp_file(
            r#"{
                "@context": "https://mif-spec.dev/schema/context.jsonld",
                "@type": "Concept",
                "@id": "urn:mif:992e1654-6276-56a1-b993-3e529112a8ac",
                "conceptType": "semantic",
                "content": "Other content.",
                "created": "2026-07-02T00:00:00Z"
            }"#,
        );
        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");

        let message = ingest(file.path(), Some(&db_path)).unwrap();
        assert!(message.contains("embedding_dim=384"));

        let store = mif_store::VectorStore::open(&db_path).unwrap();
        assert!(
            store
                .get("urn:mif:992e1654-6276-56a1-b993-3e529112a8ac")
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn ingest_rejects_invalid_document_and_writes_no_row() {
        warm_embedding_model_cache();
        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");

        // First, a valid ingest establishes a baseline row count.
        let valid_file = write_temp_file(VALID_MARKDOWN_FIXTURE);
        ingest(valid_file.path(), Some(&db_path)).unwrap();
        let store = mif_store::VectorStore::open(&db_path).unwrap();
        assert_eq!(store.count().unwrap(), 1);

        // An invalid document (missing required `type`/conceptType) must
        // fail before ever touching the store.
        let invalid_file = write_temp_file(
            "---
id: 9c2bd382-34e9-52cf-b952-7fe33b0069ad
created: 2026-07-02T00:00:00Z
---

No type field.
",
        );
        let error = ingest(invalid_file.path(), Some(&db_path)).unwrap_err();
        assert!(error.to_string().contains("failed schema validation"));

        let store = mif_store::VectorStore::open(&db_path).unwrap();
        assert_eq!(store.count().unwrap(), 1);
    }

    #[test]
    fn ingest_invalid_document_renders_as_problem_json() {
        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");
        let invalid_file = write_temp_file(
            "---
id: bf762c6d-debd-5113-9d65-73ddb163b89f
created: 2026-07-02T00:00:00Z
---

No type field.
",
        );

        let error = ingest(invalid_file.path(), Some(&db_path)).unwrap_err();
        let json = error.render(OutputFormat::Json);
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        for member in [
            "type",
            "title",
            "status",
            "detail",
            "instance",
            "retry_after",
            "suggested_fix",
            "code_actions",
        ] {
            assert!(value.get(member).is_some(), "missing {member}");
        }
        assert_eq!(
            value["type"],
            "https://modeled-information-format.github.io/mif-rs/references/errors/invalid-document/v1"
        );
    }

    #[test]
    fn ingest_missing_file_classifies_as_a_404_maybe_incorrect_problem() {
        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");
        let error = ingest(
            std::path::Path::new("/nonexistent/mif-cli-fixture.json"),
            Some(&db_path),
        )
        .unwrap_err();
        assert_eq!(error.to_problem().status, 404);
    }

    #[test]
    fn ingest_reports_an_io_error_when_the_db_parent_directory_cannot_be_created() {
        let file = write_temp_file(VALID_MARKDOWN_FIXTURE);
        // `blocker` is a plain file, so `mif_core::can_create` refuses a path
        // through it, before the model is loaded.
        let parent_dir = tempfile::tempdir().unwrap();
        let blocker = parent_dir.path().join("blocker");
        fs::write(&blocker, "not a directory").unwrap();
        let db_path = blocker.join("subdir").join("vectors.db");

        let error = ingest(file.path(), Some(&db_path)).unwrap_err();
        #[cfg(not(windows))]
        assert_eq!(error.to_problem().status, 400);
        assert!(error.to_string().starts_with("failed to write"), "{error}");
    }

    #[test]
    fn ingest_reports_the_real_file_path_on_a_json_ld_parse_error() {
        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");
        let file = write_temp_file("not valid json");

        let error = ingest(file.path(), Some(&db_path)).unwrap_err();
        let message = error.to_string();
        assert!(
            message.contains(&file.path().display().to_string()),
            "expected the real file path in {message:?}, not the ingest-input placeholder"
        );
    }

    #[test]
    fn exit_code_reflects_the_mapped_problem_type_not_a_flat_failure() {
        let io_error = CliError::Io {
            path: "x".to_string(),
            source: std::io::Error::from(std::io::ErrorKind::NotFound),
        };
        assert_eq!(io_error.to_problem().exit_code, Some(1));

        let json_error = CliError::Json {
            hint: "",
            path: "x".to_string(),
            source: serde_json::from_str::<serde_json::Value>("not json").unwrap_err(),
        };
        assert_eq!(json_error.to_problem().exit_code, Some(2));

        let not_found =
            CliError::DocumentNotFound("urn:mif:eb333609-17f6-53ad-88bb-2faf7e0bcef8".to_string());
        assert_eq!(not_found.to_problem().exit_code, Some(3));
    }

    #[test]
    fn delegated_error_variants_render_a_sane_problem_if_ever_directly_matched() {
        // `meta()`'s Schema/Ontology/Frontmatter/Embed/Store arm is dead in
        // practice — `to_problem()` always delegates to the inner error
        // instead of calling `meta()` for these variants — but it exists as
        // a defensive fallback. Exercise it directly so that fallback stays
        // provably sane (500, non-panicking) rather than untested.
        for error in [
            CliError::Frontmatter(mif_frontmatter::FrontmatterError::MissingFrontmatter),
            CliError::Embed(mif_embed::EmbedError::Folders(
                mif_core::FoldersError::NoHome {
                    variable: "XDG_CACHE_HOME",
                },
            )),
            CliError::Store(mif_store::StoreError::MissingParentDir {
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
    fn run_dispatches_every_subcommand_to_its_handler() {
        let ontologies_dir = tempfile::tempdir().unwrap();
        fs::write(
            ontologies_dir.path().join("base.yaml"),
            "ontology:\n  id: base\n  version: 1.0.0\n",
        )
        .unwrap();
        let resolve_result = run_text(&Command::Ontology {
            command: OntologyCommand::Resolve {
                id: "base".to_string(),
                ontologies_dir: ontologies_dir.path().to_path_buf(),
            },
        });
        assert!(resolve_result.is_ok());

        let missing_file = tempfile::tempdir().unwrap().path().join("missing.json");
        let validate_result = run_text(&Command::Validate {
            shape: "v1-canonical".to_owned(),
            file: missing_file,
            level: 1,
            resolve: false,
            bundle: None,
            ontologies_dir: None,
        });
        assert!(validate_result.is_err());

        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");
        warm_embedding_model_cache();
        let doc_file = write_temp_file(VALID_MARKDOWN_FIXTURE);
        let ingest_result = run_text(&Command::Ingest {
            ontologies_dir: None,
            strict: false,
            shape: "v1-canonical".to_owned(),
            files: vec![doc_file.path().to_path_buf()],
            db_path: Some(db_path.clone()),
            changed_only: false,
            ignore: Vec::new(),
        });
        assert!(ingest_result.is_ok());

        let search_result = run_text(&Command::Search {
            query: "test content".to_string(),
            db_path: Some(db_path.clone()),
            extra_db_path: Vec::new(),
            limit: 5,
            id_prefix: None,
            source_prefix: None,
            namespace_prefix: None,
            entity_type: Vec::new(),
            exclude_entity_type: Vec::new(),
            concept_type: Vec::new(),
            exclude_concept_type: Vec::new(),
            mode: "hybrid".to_string(),
            show_passage: false,
        });
        assert!(search_result.is_ok());

        let find_similar_result = run_text(&Command::FindSimilar {
            id: "urn:mif:89886348-4773-5732-88b5-84366da76468".to_string(),
            db_path: Some(db_path.clone()),
            extra_db_path: Vec::new(),
            limit: 5,
        });
        assert!(find_similar_result.is_ok());

        let corpus_stats_result = run_text(&Command::CorpusStats {
            db_path: Some(db_path),
            extra_db_path: Vec::new(),
        });
        assert!(corpus_stats_result.is_ok());
    }

    fn ingest_fixture(db_path: &std::path::Path, id: &str, content: &str) {
        warm_embedding_model_cache();
        let file = write_temp_file(&format!(
            "---\nid: {}\ntype: semantic\ncreated: 2026-07-02T00:00:00Z\n---\n\n{content}\n",
            mif_core::concept_uuid(id)
        ));
        ingest(file.path(), Some(db_path)).unwrap();
    }

    #[test]
    fn search_ranks_ingested_documents_by_relevance() {
        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");
        ingest_fixture(
            &db_path,
            "memory:cats",
            "Cats are small domesticated felines.",
        );
        ingest_fixture(
            &db_path,
            "memory:finance",
            "Quarterly revenue exceeded analyst expectations.",
        );

        let result = search("A furry pet cat", Some(&db_path), &[], &top(10)).unwrap();
        let first_line = result.lines().next().unwrap();
        assert!(first_line.ends_with("urn:mif:25b66725-81a9-5064-8d02-01eba8cb8cf6"));
    }

    #[test]
    fn search_reports_no_matches_on_an_empty_store() {
        warm_embedding_model_cache();
        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");
        mif_store::VectorStore::open(&db_path).unwrap();

        let result = search("anything", Some(&db_path), &[], &top(10)).unwrap();
        assert_eq!(result, "(no matches)");
    }

    #[test]
    fn find_similar_excludes_the_anchor_document_itself() {
        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");
        ingest_fixture(&db_path, "memory:a", "Cats are small domesticated felines.");
        ingest_fixture(&db_path, "memory:b", "Dogs are loyal domesticated canines.");

        let result = find_similar(
            "urn:mif:85c307af-aa7c-5f4f-9568-0ec847cf2b06",
            Some(&db_path),
            &[],
            10,
        )
        .unwrap();
        assert!(!result.contains(&mif_core::concept_urn("memory:a")));
        assert!(result.contains(&mif_core::concept_urn("memory:b")));
    }

    #[test]
    fn find_similar_reports_document_not_found() {
        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");
        mif_store::VectorStore::open(&db_path).unwrap();

        let error = find_similar(
            "urn:mif:eb333609-17f6-53ad-88bb-2faf7e0bcef8",
            Some(&db_path),
            &[],
            10,
        )
        .unwrap_err();
        let problem = error.to_problem();
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/mif-cli-document-not-found/v1"
        );
        assert_eq!(problem.status, 404);
    }

    #[test]
    fn a_command_given_a_store_that_is_not_there_says_so_and_creates_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let typo = dir.path().join("typo.db");
        let real = dir.path().join("real.db");
        mif_store::VectorStore::open(&real).unwrap();
        let document = VALID_MARKDOWN_FIXTURE;
        fs::write(dir.path().join("a.md"), document).unwrap();
        for result in [
            corpus_stats(Some(&typo), &[]),
            corpus_stats(Some(&typo), std::slice::from_ref(&real)),
            search(
                "anything",
                Some(&typo),
                std::slice::from_ref(&real),
                &top(10),
            ),
            search("anything", Some(&typo), &[], &top(10)),
            crate::get_passage("urn:mif:a", None, Some(&typo), &[], false),
            find_similar("urn:mif:a", Some(&typo), &[], 10),
            remove("urn:mif:a", Some(&typo)),
            prune(dir.path(), Some(&typo), true, &[]),
            prune(dir.path(), Some(&typo), false, &[]),
        ] {
            let problem = result.unwrap_err().to_problem();
            assert!(
                problem.problem_type.ends_with("/store-not-found/v1"),
                "{problem:?}"
            );
            assert!(!typo.exists());
        }
    }

    #[test]
    fn corpus_stats_reports_count_and_dim() {
        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");
        mif_store::VectorStore::open(&db_path).unwrap();
        assert_eq!(
            corpus_stats(Some(&db_path), &[]).unwrap(),
            format!("count=0 db={}", db_path.display())
        );

        ingest_fixture(&db_path, "memory:one", "Some content.");
        let result = corpus_stats(Some(&db_path), &[]).unwrap();
        assert!(result.contains("count=1"));
        assert!(result.contains("dim=384"));
    }

    #[test]
    fn search_with_extra_db_path_merges_and_ranks_across_roots() {
        let db_dir_a = tempfile::tempdir().unwrap();
        let db_path_a = db_dir_a.path().join("vectors.db");
        let db_dir_b = tempfile::tempdir().unwrap();
        let db_path_b = db_dir_b.path().join("vectors.db");
        ingest_fixture(
            &db_path_a,
            "memory:cats",
            "Cats are small domesticated felines.",
        );
        ingest_fixture(
            &db_path_b,
            "memory:finance",
            "Quarterly revenue exceeded analyst expectations.",
        );

        let result = search(
            "A furry pet cat",
            Some(&db_path_a),
            std::slice::from_ref(&db_path_b),
            &top(10),
        )
        .unwrap();
        let first_line = result.lines().next().unwrap();
        assert!(first_line.contains("urn:mif:25b66725-81a9-5064-8d02-01eba8cb8cf6"));
        assert!(first_line.contains(&format!("root={}", db_path_a.display())));
        assert!(result.contains("urn:mif:0cca8466-0a4a-5535-b5c0-f683edf1bfb1"));
    }

    #[test]
    fn find_similar_with_extra_db_path_excludes_the_anchor_from_every_root() {
        let db_dir_a = tempfile::tempdir().unwrap();
        let db_path_a = db_dir_a.path().join("vectors.db");
        let db_dir_b = tempfile::tempdir().unwrap();
        let db_path_b = db_dir_b.path().join("vectors.db");
        ingest_fixture(
            &db_path_a,
            "memory:a",
            "Cats are small domesticated felines.",
        );
        ingest_fixture(
            &db_path_b,
            "memory:b",
            "Dogs are loyal domesticated canines.",
        );

        let result = find_similar(
            "urn:mif:85c307af-aa7c-5f4f-9568-0ec847cf2b06",
            Some(&db_path_a),
            std::slice::from_ref(&db_path_b),
            10,
        )
        .unwrap();
        assert!(!result.contains(&mif_core::concept_urn("memory:a")));
        assert!(result.contains(&mif_core::concept_urn("memory:b")));
    }

    #[test]
    fn find_similar_still_returns_a_real_match_when_the_anchor_id_collides_across_every_root() {
        // Regression test: the ranking asked for used to be sized as `limit + 1`
        // regardless of root count, on the assumption that the anchor id
        // occupies exactly one slot. Once the same id is ingested into every
        // queried root (a realistic multi-root scenario -- see
        // RootedMatch's doc comment), the anchor occupies one slot PER root
        // it lives in, so a tight `limit` could get crowded out entirely by
        // duplicate anchor copies before the exclusion filter ever ran,
        // silently returning zero results even though a real match exists.
        // No embedder needed here -- upsert crafted vectors directly.
        let db_dir_a = tempfile::tempdir().unwrap();
        let db_path_a = db_dir_a.path().join("vectors.db");
        let db_dir_b = tempfile::tempdir().unwrap();
        let db_path_b = db_dir_b.path().join("vectors.db");

        // Anchor lives in BOTH roots (identical vector, so both copies tie
        // for the highest possible cosine similarity, 1.0, against
        // themselves).
        mif_store::VectorStore::open(&db_path_a)
            .unwrap()
            .upsert("anchor", &[1.0, 0.0], "h", "t")
            .unwrap();
        mif_store::VectorStore::open(&db_path_b)
            .unwrap()
            .upsert("anchor", &[1.0, 0.0], "h", "t")
            .unwrap();
        // A real, genuinely-similar (but not identical) match, ranked just
        // behind the two anchor copies.
        mif_store::VectorStore::open(&db_path_b)
            .unwrap()
            .upsert("match", &[0.9, 0.1], "h", "t")
            .unwrap();

        let result = find_similar(
            "anchor",
            Some(&db_path_a),
            std::slice::from_ref(&db_path_b),
            1,
        )
        .unwrap();

        assert!(
            result.contains("match"),
            "expected the real match to survive anchor-collision exclusion, got: {result}"
        );
    }

    #[test]
    fn find_similar_with_extra_db_path_finds_the_anchor_in_a_non_primary_root() {
        // The anchor lives only in --extra-db-path, not the primary
        // --db-path root; multi_root_get must still locate it there.
        let db_dir_a = tempfile::tempdir().unwrap();
        let db_path_a = db_dir_a.path().join("vectors.db");
        mif_store::VectorStore::open(&db_path_a).unwrap();
        let db_dir_b = tempfile::tempdir().unwrap();
        let db_path_b = db_dir_b.path().join("vectors.db");
        ingest_fixture(
            &db_path_b,
            "memory:a",
            "Cats are small domesticated felines.",
        );
        ingest_fixture(
            &db_path_b,
            "memory:b",
            "Dogs are loyal domesticated canines.",
        );

        let result = find_similar(
            "urn:mif:85c307af-aa7c-5f4f-9568-0ec847cf2b06",
            Some(&db_path_a),
            std::slice::from_ref(&db_path_b),
            10,
        )
        .unwrap();
        assert!(!result.contains(&mif_core::concept_urn("memory:a")));
        assert!(result.contains(&mif_core::concept_urn("memory:b")));
    }

    #[test]
    fn corpus_stats_with_extra_db_path_reports_a_total_and_a_per_root_breakdown() {
        let db_dir_a = tempfile::tempdir().unwrap();
        let db_path_a = db_dir_a.path().join("vectors.db");
        let db_dir_b = tempfile::tempdir().unwrap();
        let db_path_b = db_dir_b.path().join("vectors.db");
        ingest_fixture(&db_path_a, "memory:one", "Some content.");
        ingest_fixture(&db_path_b, "memory:two", "Other content.");
        ingest_fixture(&db_path_b, "memory:three", "More content.");

        let result = corpus_stats(Some(&db_path_a), std::slice::from_ref(&db_path_b)).unwrap();
        assert!(result.contains("total_count=3"));
        assert!(result.contains(&format!("count=1 dim=384 db={}", db_path_a.display())));
        assert!(result.contains(&format!("count=2 dim=384 db={}", db_path_b.display())));
    }

    #[test]
    fn corpus_stats_with_extra_db_path_treats_a_not_yet_created_root_as_zero() {
        let db_dir_a = tempfile::tempdir().unwrap();
        let db_path_a = db_dir_a.path().join("vectors.db");
        ingest_fixture(&db_path_a, "memory:one", "Some content.");
        let not_yet_created_dir = tempfile::tempdir().unwrap();
        let not_yet_created_path = not_yet_created_dir.path().join("vectors.db");

        let result = corpus_stats(
            Some(&db_path_a),
            std::slice::from_ref(&not_yet_created_path),
        )
        .unwrap();
        assert!(result.contains("total_count=1"));
        assert!(result.contains(&format!("count=0 db={}", not_yet_created_path.display())));
    }

    #[test]
    fn ingest_stores_a_summary_and_one_passage_per_section() {
        warm_embedding_model_cache();
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("vectors.db");
        let file = dir.path().join("cats.md");
        fs::write(
            &file,
            sectioned_document(
                "cats",
                "Cats",
                "Cats are small domesticated felines.",
                "The veterinary team looks after them.",
            ),
        )
        .unwrap();

        let message = ingest(&file, Some(&db_path)).unwrap();

        // Summary, the Scope section, and the Owner section; the
        // Relationships section is not embedded.
        assert!(message.contains("embedding_dim=384 passages=3 model="));
        let store = mif_store::VectorStore::open(&db_path).unwrap();
        assert_eq!(store.passage_stats().unwrap().passage_count, 3);
        let stats = corpus_stats(Some(&db_path), &[]).unwrap();
        assert!(
            stats.ends_with("passages=3 documents_without_passages=0 documents_without_text=0")
        );
    }

    #[test]
    fn search_shows_the_matching_passage_only_when_asked() {
        warm_embedding_model_cache();
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("vectors.db");
        let file = dir.path().join("cats.md");
        fs::write(
            &file,
            sectioned_document(
                "cats",
                "Cats",
                "Cats are small domesticated felines.",
                "Quarterly revenue exceeded analyst expectations.",
            ),
        )
        .unwrap();
        ingest(&file, Some(&db_path)).unwrap();
        let id = format!("urn:mif:{}", mif_core::concept_uuid("cats"));
        let query = "revenue beat what analysts expected this quarter";

        let plain = search(query, Some(&db_path), &[], &top(10)).unwrap();
        let shown = search(
            query,
            Some(&db_path),
            &[],
            &SearchOptions {
                show_passage: true,
                ..top(10)
            },
        )
        .unwrap();

        assert!(plain.ends_with(&id), "unexpected plain output: {plain}");
        assert!(
            shown.ends_with(&format!("{id}  [Owner]")),
            "unexpected output: {shown}"
        );
    }

    #[test]
    fn search_filters_by_source_and_namespace_prefix() {
        warm_embedding_model_cache();
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(".mif")).unwrap();
        let db_path = dir.path().join(".mif").join("vectors.db");
        for (folder, name) in [("capabilities", "cats"), ("notes", "dogs")] {
            fs::create_dir(dir.path().join(folder)).unwrap();
            let file = dir.path().join(folder).join(format!("{name}.md"));
            fs::write(
                &file,
                sectioned_document(name, name, "Small domesticated animals.", "A team."),
            )
            .unwrap();
            ingest(&file, Some(&db_path)).unwrap();
        }
        let cats = format!("urn:mif:{}", mif_core::concept_uuid("cats"));
        let source_prefix = "capabilities/".to_string();
        let filtered = |filter: mif_store::SearchFilter| {
            let options = SearchOptions { filter, ..top(10) };
            search("domesticated animals", Some(&db_path), &[], &options).unwrap()
        };

        assert_eq!(
            filtered(mif_store::SearchFilter::default()).lines().count(),
            2
        );
        let by_source = filtered(mif_store::SearchFilter {
            source_prefix: Some(source_prefix),
            ..mif_store::SearchFilter::default()
        });
        assert_eq!(by_source.lines().count(), 1);
        assert!(by_source.ends_with(&cats));
        let by_namespace = filtered(mif_store::SearchFilter {
            namespace_prefix: Some("records/cat".to_string()),
            ..mif_store::SearchFilter::default()
        });
        assert_eq!(by_namespace.lines().count(), 1);
        assert!(by_namespace.ends_with(&cats));
    }

    #[test]
    fn ingest_of_a_directory_attempts_every_document_and_reports_failures() {
        warm_embedding_model_cache();
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("out").join("vectors.db");
        let docs = dir.path().join("docs");
        fs::create_dir_all(docs.join("nested")).unwrap();
        fs::create_dir_all(docs.join(".hidden")).unwrap();
        fs::write(
            docs.join("a.md"),
            sectioned_document("a", "A", "Alpha.", "Team."),
        )
        .unwrap();
        fs::write(
            docs.join("nested").join("b.md"),
            sectioned_document("b", "B", "Beta.", "Team."),
        )
        .unwrap();
        fs::write(
            docs.join("broken.md"),
            "---\nid: not-a-uuid\n---\n\nBody.\n",
        )
        .unwrap();
        fs::write(docs.join("README.md"), "# No frontmatter\n").unwrap();
        fs::write(docs.join("data.json"), "{}").unwrap();
        fs::write(
            docs.join(".hidden").join("c.md"),
            sectioned_document("c", "C", "Gamma.", "Team."),
        )
        .unwrap();

        let error = ingest_with(
            &[docs],
            Some(&db_path),
            false,
            &[],
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap_err();

        assert!(matches!(
            error,
            CliError::IngestBatch {
                failed: 1,
                total: 3,
                folders: 0
            }
        ));
        assert_eq!(error.to_problem().exit_code, Some(2));
        let store = mif_store::VectorStore::open(&db_path).unwrap();
        assert_eq!(store.count().unwrap(), 2);
    }

    #[test]
    fn a_document_that_needs_the_other_shape_is_validated_and_stored_with_it() {
        warm_embedding_model_cache();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.json");
        // `timestamp` differs from `created`, so only the shape that passes
        // each key through keeps it.
        let text = r#"{"@context": "https://mif-spec.dev/schema/context.jsonld",
            "@type": "Concept", "@id": "urn:mif:86444d37-f6ca-5b8e-a594-378fcb9d3e7e",
            "conceptType": "semantic", "content": "Test content.",
            "created": "2026-01-01T00:00:00Z", "timestamp": "2026-01-02T00:00:00Z"}"#;
        fs::write(&file, text).unwrap();
        let db_path = dir.path().join("vectors.db");
        let files = [file.clone()];
        for (shape, accepted) in [
            (mif_frontmatter::FrontmatterShape::V1Canonical, false),
            (mif_frontmatter::FrontmatterShape::PreProjected, true),
        ] {
            assert_eq!(validate(&file, 1, None, shape).is_ok(), accepted);
            let ingested = ingest_with(&files, Some(&db_path), false, &[], shape);
            assert_eq!(ingested.is_ok(), accepted, "{ingested:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_read_is_a_failure_and_its_documents_are_not_gone() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let docs = dir.path().join("docs");
        let closed = docs.join("closed");
        fs::create_dir_all(&closed).unwrap();
        fs::write(docs.join("rule.md"), "----------\nNo document.\n").unwrap();
        let db_path = dir.path().join("vectors.db");
        mif_store::VectorStore::open(&db_path).unwrap();
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
        // The administrator may read it all the same.
        let refused = fs::read_dir(&closed).is_err();
        let ingested = ingest_with(
            std::slice::from_ref(&docs),
            Some(&db_path),
            false,
            &[],
            mif_frontmatter::FrontmatterShape::V1Canonical,
        );
        let pruned = prune(&docs, Some(&db_path), true, &[]);
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o700)).unwrap();
        if refused {
            let error = ingested.unwrap_err();
            assert!(
                matches!(
                    error,
                    CliError::IngestBatch {
                        failed: 0,
                        total: 0,
                        folders: 1
                    }
                ),
                "{error}"
            );
            assert!(matches!(pruned.unwrap_err(), CliError::Io { .. }));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_document_behind_a_broken_link_is_reported_and_not_taken_for_gone() {
        let dir = tempfile::tempdir().unwrap();
        let docs = dir.path().join("docs");
        fs::create_dir(&docs).unwrap();
        let db_path = dir.path().join("vectors.db");
        mif_store::VectorStore::open(&db_path).unwrap();
        std::os::unix::fs::symlink("nowhere.md", docs.join("link.md")).unwrap();

        let error = ingest_with(
            std::slice::from_ref(&docs),
            Some(&db_path),
            false,
            &[],
            mif_frontmatter::FrontmatterShape::V1Canonical,
        );
        let error = error.unwrap_err();
        assert!(
            matches!(
                error,
                CliError::IngestBatch {
                    failed: 1,
                    total: 1,
                    folders: 0
                }
            ),
            "{error}"
        );
        let error = prune(&docs, Some(&db_path), true, &[]).unwrap_err();
        assert!(matches!(error, CliError::UnclearDocument { .. }), "{error}");
    }

    #[test]
    fn a_batch_reports_a_shared_id_and_a_file_it_cannot_read() {
        warm_embedding_model_cache();
        let dir = tempfile::tempdir().unwrap();
        let docs = dir.path().join("docs");
        fs::create_dir(&docs).unwrap();
        let db_path = dir.path().join("vectors.db");
        fs::write(docs.join("a.md"), VALID_MARKDOWN_FIXTURE).unwrap();
        fs::write(docs.join("b.md"), VALID_MARKDOWN_FIXTURE).unwrap();
        fs::write(docs.join("c.md"), b"---\ntitle: caf\xe9\n---\n").unwrap();

        // The second run finds a.md unchanged, and b.md still shares its id.
        for changed_only in [false, true] {
            let error = ingest_with(
                std::slice::from_ref(&docs),
                Some(&db_path),
                changed_only,
                &[],
                mif_frontmatter::FrontmatterShape::V1Canonical,
            );
            let error = error.unwrap_err();
            assert!(
                matches!(
                    error,
                    CliError::IngestBatch {
                        failed: 2,
                        total: 3,
                        folders: 0
                    }
                ),
                "{error}"
            );
        }
    }

    #[test]
    fn ingest_with_changed_only_skips_what_the_store_already_holds() {
        warm_embedding_model_cache();
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("vectors.db");
        let file = dir.path().join("a.md");
        fs::write(&file, sectioned_document("a", "A", "Alpha.", "Team.")).unwrap();
        let files = [file.clone()];

        let first = ingest_with(
            &files,
            Some(&db_path),
            true,
            &[],
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap();
        let second = ingest_with(
            &files,
            Some(&db_path),
            true,
            &[],
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap();
        fs::write(
            &file,
            sectioned_document("a", "A", "Alpha, revised.", "Team."),
        )
        .unwrap();
        let third = ingest_with(
            &files,
            Some(&db_path),
            true,
            &[],
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap();
        let unconditional = ingest_with(
            &files,
            Some(&db_path),
            false,
            &[],
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap();

        assert!(first.contains("stored=true"));
        assert!(second.contains(": unchanged stored=false (id=urn:mif:"));
        assert!(third.contains("stored=true"));
        assert!(unconditional.contains("stored=true"));
    }

    #[test]
    fn ingest_of_several_files_reports_a_total() {
        warm_embedding_model_cache();
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("vectors.db");
        let files: Vec<PathBuf> = ["a", "b"]
            .iter()
            .map(|name| {
                let file = dir.path().join(format!("{name}.md"));
                fs::write(&file, sectioned_document(name, name, "Text.", "Team.")).unwrap();
                file
            })
            .collect();

        let message = ingest_with(
            &files,
            Some(&db_path),
            false,
            &[],
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap();

        assert_eq!(
            message,
            format!("ingested 2 documents (db={})", db_path.display())
        );
    }

    /// A store holding three documents by id, with no model involved.
    fn store_with(db_path: &Path, ids: &[&str]) {
        let store = mif_store::VectorStore::open(db_path).unwrap();
        for id in ids {
            store.upsert(id, &[1.0, 0.0], "h", "t").unwrap();
        }
    }

    #[test]
    fn remove_deletes_one_document_and_says_when_there_was_none() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("vectors.db");
        store_with(&db_path, &["urn:mif:a", "urn:mif:b"]);

        assert_eq!(
            remove("urn:mif:a", Some(&db_path)).unwrap(),
            format!("urn:mif:a: removed (db={})", db_path.display())
        );
        assert_eq!(
            remove("urn:mif:a", Some(&db_path)).unwrap(),
            format!("urn:mif:a: not stored (db={})", db_path.display())
        );
        let store = mif_store::VectorStore::open(&db_path).unwrap();
        assert_eq!(store.ids().unwrap(), vec!["urn:mif:b"]);
    }

    #[test]
    fn prune_removes_documents_that_no_file_under_the_root_carries() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("vectors.db");
        let root = dir.path().join("vault");
        fs::create_dir_all(root.join(".hidden")).unwrap();
        fs::write(root.join("short.md"), "---\nid: kept-short\n---\n\nBody.\n").unwrap();
        fs::create_dir_all(root.join("nested")).unwrap();
        fs::write(
            root.join("nested").join("literal.md"),
            "---\n'@id': urn:mif:kept-literal\n---\n\nBody.\n",
        )
        .unwrap();
        // `ingest` never reads a hidden directory, so a copy left in one
        // (a trash folder, say) does not keep its document.
        fs::write(
            root.join(".hidden").join("copy.md"),
            "---\nid: gone-a\n---\n\nBody.\n",
        )
        .unwrap();
        fs::write(root.join("doc.json"), r#"{"@id": "urn:mif:kept-json"}"#).unwrap();
        fs::write(root.join("plain.md"), "# No frontmatter\n").unwrap();
        fs::write(root.join("other.json"), "not json").unwrap();
        fs::write(root.join("binary.json"), [0xff_u8, 0xfe, 0x00]).unwrap();
        store_with(
            &db_path,
            &[
                "urn:mif:kept-short",
                "urn:mif:kept-literal",
                "urn:mif:kept-json",
                "urn:mif:gone-b",
                "urn:mif:gone-a",
            ],
        );

        let dry = prune(&root, Some(&db_path), true, &[]).unwrap();
        let store = mif_store::VectorStore::open(&db_path).unwrap();
        assert_eq!(store.count().unwrap(), 5);
        assert!(dry.starts_with("would prune urn:mif:gone-a\nwould prune urn:mif:gone-b\n"));
        assert!(dry.contains("would prune 2 documents, 3 found under"));

        let done = prune(&root, Some(&db_path), false, &[]).unwrap();
        assert!(done.starts_with("pruned urn:mif:gone-a\npruned urn:mif:gone-b\n"));
        assert_eq!(
            store.ids().unwrap(),
            vec![
                "urn:mif:kept-json",
                "urn:mif:kept-literal",
                "urn:mif:kept-short"
            ]
        );
    }

    #[test]
    fn prune_refuses_a_root_with_no_documents() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("vectors.db");
        let root = dir.path().join("empty");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("plain.md"), "# No frontmatter\n").unwrap();
        store_with(&db_path, &["urn:mif:a"]);

        let error = prune(&root, Some(&db_path), false, &[]).unwrap_err();

        assert!(matches!(error, CliError::PruneEmptyRoot { .. }));
        let problem = error.to_problem();
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/mif-cli-prune-empty-root/v1"
        );
        assert_eq!(problem.status, 400);
        let store = mif_store::VectorStore::open(&db_path).unwrap();
        assert_eq!(store.count().unwrap(), 1);
    }

    #[test]
    fn prune_never_takes_a_document_with_a_mistake_for_gone() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.md");
        for rule in [
            "---\n\nA rule, and text.\n",
            "---\n---\nBody\n",
            "---\n\nProse.\n\n---\n\nMore.\n",
            "---\nA: b: c\n---\n",
            "---\nText.\n\n```\nid: x\n```\n",
            "---\n\nWrite to help@id.example.\n---\n\n# Page\n",
        ] {
            std::fs::write(&file, rule).unwrap();
            assert_eq!(super::document_id(&file).unwrap(), None, "{rule}");
        }
        for text in [
            "--- \nid: a\n---\nBody\n",
            "---\nid: a\nBody\n",
            "\n---\nid: a\n---\nBody\n",
            "---\nid:\n---\nBody\n",
            "---\nid: 7\n---\nBody\n",
            "---\nid: \"\"\n---\nBody\n",
            "---\n\"@id\": [a\n---\nBody\n",
            "---\n'@id': \"\"\nid: a\n---\nBody\n",
            "---\n'@id': 7\nid: a\n---\nBody\n",
            "---\r'id' : a\r---\rBody\r",
        ] {
            std::fs::write(&file, text).unwrap();
            assert!(super::document_id(&file).is_err(), "{text}");
        }
        // Not UTF-8, and no document either: `ingest` passes it over.
        std::fs::write(&file, b"# Caf\xe9\n").unwrap();
        assert_eq!(super::document_id(&file).unwrap(), None);
        let json = dir.path().join("a.json");
        std::fs::write(&json, b"\"\xe9\"").unwrap();
        assert_eq!(super::document_id(&json).unwrap(), None);
        let jsonld = dir.path().join("a.jsonld");
        std::fs::write(&jsonld, r#"{"@id": "urn:mif:a",}"#).unwrap();
        assert!(super::document_id(&jsonld).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn prune_stops_at_a_json_document_that_cannot_be_read() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.jsonld");
        std::fs::write(&file, r#"{"@id": "urn:mif:a"}"#).unwrap();
        assert_eq!(
            super::document_id(&file).unwrap().as_deref(),
            Some("urn:mif:a")
        );
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
        // The administrator may read it all the same.
        if std::fs::read(&file).is_err() {
            assert!(super::document_id(&file).is_err());
        }

        let link = dir.path().join("b.jsonld");
        std::os::unix::fs::symlink(dir.path().join("gone"), &link).unwrap();
        assert!(super::is_broken_document(&link));
        assert!(super::document_id(&link).is_err());
    }

    #[test]
    fn prune_stops_on_frontmatter_it_cannot_read_and_removes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("vectors.db");
        let root = dir.path().join("vault");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("ok.md"), "---\nid: kept\n---\n\nBody.\n").unwrap();
        fs::write(root.join("bad.md"), "---\nid: [unclosed\n---\n\nBody.\n").unwrap();
        store_with(&db_path, &["urn:mif:kept", "urn:mif:maybe-bad"]);

        let error = prune(&root, Some(&db_path), false, &[]).unwrap_err();

        assert!(error.to_string().contains("bad.md"), "{error}");
        assert!(matches!(error, CliError::UnclearDocument { .. }));
        let store = mif_store::VectorStore::open(&db_path).unwrap();
        assert_eq!(store.count().unwrap(), 2);
    }

    #[test]
    fn prune_stops_at_the_file_a_document_was_stored_from_whatever_is_wrong_with_it() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("vault");
        fs::create_dir_all(root.join(".mif")).unwrap();
        let db_path = root.join(".mif").join("vectors.db");
        fs::write(root.join("ok.md"), "---\nid: kept\n---\n\nBody.\n").unwrap();
        let (note, json) = (root.join("a.md"), root.join("b.json"));
        store_with(&db_path, &["urn:mif:kept"]);
        let store = mif_store::VectorStore::open(&db_path).unwrap();
        for (id, file) in [("urn:mif:a", &note), ("urn:mif:b", &json)] {
            fs::write(file, "").unwrap();
            store
                .upsert_document(&mif_store::DocumentVectors {
                    id,
                    vector: &[1.0, 0.0],
                    content_hash: "h",
                    updated_at: "t",
                    source: Some(&mif_store::document_source(&db_path, file)),
                    ..Default::default()
                })
                .unwrap();
        }
        let run = |dry_run| prune(&root, Some(&db_path), dry_run, &[]);
        // Another key, no frontmatter at all, and no JSON.
        for (note_text, json_text, culprit) in [
            ("---\nidd: a\n---\n", r#"{"@id": "urn:mif:b"}"#, "a.md"),
            ("Body.\n", r#"{"@id": "urn:mif:b"}"#, "a.md"),
            ("---\nid: a\n---\n", r#"{"@id": "urn:mif:b",}"#, "b.json"),
        ] {
            fs::write(&note, note_text).unwrap();
            fs::write(&json, json_text).unwrap();
            for dry_run in [true, false] {
                let error = run(dry_run).unwrap_err().to_string();
                assert!(error.contains(culprit), "{error}");
            }
            assert_eq!(store.count().unwrap(), 3);
        }
        // A plain page below, with the path of a document that is gone.
        let docs = root.join("docs");
        fs::create_dir(&docs).unwrap();
        fs::write(docs.join("a.md"), "A page.\n").unwrap();
        fs::write(docs.join("d.md"), "---\nid: kept\n---\n").unwrap();
        fs::remove_file(&note).unwrap();
        // It may be the document, so nothing is removed until it is left out.
        prune(&docs, Some(&db_path), true, &[]).unwrap_err();
        prune(&docs, Some(&db_path), true, &["a.md".to_owned()]).unwrap();
        fs::remove_dir_all(&docs).unwrap();
        fs::write(&json, r#"{"@id": "urn:mif:b"}"#).unwrap();
        // A document with another extension, which was ingested by name.
        let other = root.join("c.markdown");
        fs::write(&other, "---\nid: c\n1: no round trip\n---\n\nBody.\n").unwrap();
        fs::write(&note, "---\nid: a\n---\n").unwrap();
        store
            .upsert_document(&mif_store::DocumentVectors {
                id: "urn:mif:c",
                vector: &[1.0, 0.0],
                content_hash: "h",
                updated_at: "t",
                // Relative to the folder above, where the ingest ran.
                source: Some("vault/c.markdown"),
                ..Default::default()
            })
            .unwrap();
        run(false).unwrap();
        assert_eq!(store.count().unwrap(), 4);
        fs::remove_file(&other).unwrap();
        // A file that has another id now, and one that is gone, are clear.
        fs::write(&note, "---\nid: other\n---\n").unwrap();
        fs::remove_file(&json).unwrap();
        run(false).unwrap();
        assert_eq!(store.ids().unwrap(), ["urn:mif:kept"]);
    }

    #[test]
    fn prune_does_not_empty_a_store_for_a_folder_with_other_pages() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("vectors.db");
        let root = dir.path().join("site");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("page.md"), "---\nid: intro\n---\n").unwrap();
        store_with(&db_path, &["urn:mif:a", "urn:mif:b"]);
        for dry_run in [true, false] {
            let error = prune(&root, Some(&db_path), dry_run, &[]).unwrap_err();
            assert!(matches!(error, CliError::PruneEmptyRoot { .. }), "{error}");
        }
        fs::write(root.join("a.md"), "---\nid: a\n---\n").unwrap();
        let said = prune(&root, Some(&db_path), false, &[]).unwrap();
        assert!(said.starts_with("pruned urn:mif:b\n"), "{said}");
    }

    #[test]
    fn prune_finds_the_file_of_a_document_that_was_stored_from_another_folder() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("vault");
        fs::create_dir(&root).unwrap();
        let db_path = dir.path().join("stores").join("one").join("vectors.db");
        fs::create_dir_all(db_path.parent().unwrap()).unwrap();
        let store = mif_store::VectorStore::open(&db_path).unwrap();
        for (id, source) in [
            ("urn:mif:a", "vault/a.markdown"),
            ("urn:mif:b", "vault/b.md"),
        ] {
            store
                .upsert_document(&mif_store::DocumentVectors {
                    id,
                    vector: &[1.0, 0.0],
                    content_hash: "h",
                    updated_at: "t",
                    source: Some(source),
                    ..Default::default()
                })
                .unwrap();
        }
        // The one document there has another extension, and is enough.
        fs::write(root.join("a.markdown"), "---\nid: a\n---\n").unwrap();
        fs::write(root.join("b.md"), "Body.\n").unwrap();
        let error = prune(&root, Some(&db_path), false, &[]).unwrap_err();
        assert!(error.to_string().contains("b.md"), "{error}");
        assert_eq!(store.count().unwrap(), 2);
        fs::remove_file(root.join("b.md")).unwrap();
        prune(&root, Some(&db_path), false, &[]).unwrap();
        assert_eq!(store.ids().unwrap(), ["urn:mif:a"]);
        // Another document has the same path from a folder tried earlier.
        fs::create_dir(root.join("vault")).unwrap();
        fs::write(root.join("vault/a.markdown"), "---\nid: z\n---\n").unwrap();
        let line = prune(&root, Some(&db_path), false, &[]).unwrap();
        assert!(line.starts_with("pruned 0 documents"), "{line}");
    }

    #[test]
    fn prune_finds_a_file_when_the_store_is_named_through_its_parent() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("project");
        fs::create_dir_all(project.join("stores/sub")).unwrap();
        let db_path = project.join("stores/sub/../vectors.db");
        fs::write(project.join("a.markdown"), "---\nid: a\n---\n").unwrap();
        fs::write(project.join("b.md"), "---\nid: b\n---\n").unwrap();
        let store = mif_store::VectorStore::open(&db_path).unwrap();
        for (id, file) in [("urn:mif:a", "a.markdown"), ("urn:mif:b", "b.md")] {
            let source = mif_store::document_source(&db_path, &project.join(file));
            assert_eq!(source, file);
            store
                .upsert_document(&mif_store::DocumentVectors {
                    id,
                    vector: &[1.0, 0.0],
                    content_hash: "h",
                    updated_at: "t",
                    source: Some(&source),
                    ..Default::default()
                })
                .unwrap();
        }
        let line = prune(dir.path(), Some(&db_path), false, &[]).unwrap();
        assert!(line.starts_with("pruned 0 documents"), "{line}");
        assert_eq!(store.count().unwrap(), 2);
    }

    #[test]
    fn a_store_that_cannot_be_created_is_found_out_before_the_model_is_loaded() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("file"), "").unwrap();
        let doc = tempfile::NamedTempFile::with_suffix(".md").unwrap();
        fs::write(doc.path(), VALID_MARKDOWN_FIXTURE).unwrap();
        let db_path = dir.path().join("file/x/vectors.db");
        let mut context = IngestContext::new(Some(&db_path)).unwrap();
        let error = ingest_one(doc.path(), &mut context, false).unwrap_err();
        assert!(matches!(error, CliError::Write { .. }), "{error}");
        assert!(context.embedder.is_none());
        mif_core::can_create(&dir.path().join("new/x/vectors.db")).unwrap();
        // Nothing is left behind.
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn the_message_of_a_batch_says_what_failed() {
        let said = [(1, 5, 0), (0, 5, 1), (2, 5, 2)]
            .map(|(failed, total, folders)| super::batch_message(failed, total, folders));
        assert_eq!(said[0], "1 of 5 documents were not ingested");
        assert_eq!(said[1], "1 folder could not be read; no document failed");
        assert_eq!(
            said[2],
            "2 of 5 documents were not ingested, and 2 folders could not be read"
        );
    }

    #[test]
    fn ingest_batch_error_maps_to_its_own_problem_type() {
        let problem = CliError::IngestBatch {
            failed: 2,
            total: 5,
            folders: 0,
        }
        .to_problem();
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/mif-cli-ingest-batch-failed/v1"
        );
        assert_eq!(problem.status, 422);
        assert_eq!(problem.detail, "2 of 5 documents were not ingested");
    }

    #[test]
    fn passage_suffix_is_empty_unless_asked_for_and_present() {
        assert_eq!(passage_suffix(Some("Scope"), true), "  [Scope]");
        assert_eq!(passage_suffix(Some("Scope"), false), "");
        assert_eq!(passage_suffix(None, true), "");
    }

    #[test]
    fn ingest_with_changed_only_stores_a_moved_document_under_its_new_source() {
        warm_embedding_model_cache();
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join(".mif")).unwrap();
        fs::create_dir_all(dir.path().join("active")).unwrap();
        fs::create_dir_all(dir.path().join("retired")).unwrap();
        let db_path = dir.path().join(".mif").join("vectors.db");
        let before = dir.path().join("active").join("a.md");
        let after = dir.path().join("retired").join("a.md");
        fs::write(&before, sectioned_document("a", "A", "Alpha.", "Team.")).unwrap();
        ingest_with(
            std::slice::from_ref(&before),
            Some(&db_path),
            true,
            &[],
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap();

        fs::rename(&before, &after).unwrap();
        let moved = ingest_with(
            std::slice::from_ref(&after),
            Some(&db_path),
            true,
            &[],
            mif_frontmatter::FrontmatterShape::V1Canonical,
        )
        .unwrap();

        assert!(moved.contains("stored=true"), "unexpected output: {moved}");
        let under = |prefix: &str| {
            let options = SearchOptions {
                filter: mif_store::SearchFilter {
                    source_prefix: Some(prefix.to_string()),
                    ..mif_store::SearchFilter::default()
                },
                ..top(10)
            };
            search("alpha", Some(&db_path), &[], &options).unwrap()
        };
        assert_eq!(under("active/"), "(no matches)");
        assert_eq!(under("retired/").lines().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn prune_keeps_a_document_that_is_a_symbolic_link_to_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("vectors.db");
        let root = dir.path().join("vault");
        let elsewhere = dir.path().join("elsewhere");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&elsewhere).unwrap();
        fs::write(root.join("plain.md"), "---\nid: plain\n---\n\nBody.\n").unwrap();
        fs::write(elsewhere.join("real.md"), "---\nid: linked\n---\n\nBody.\n").unwrap();
        std::os::unix::fs::symlink(elsewhere.join("real.md"), root.join("link.md")).unwrap();
        // A link back to the root must not send the walk round in circles.
        std::os::unix::fs::symlink(&root, root.join("loop")).unwrap();
        store_with(
            &db_path,
            &["urn:mif:plain", "urn:mif:linked", "urn:mif:gone"],
        );

        let done = prune(&root, Some(&db_path), false, &[]).unwrap();

        assert!(done.starts_with("pruned urn:mif:gone\n"), "{done}");
        let store = mif_store::VectorStore::open(&db_path).unwrap();
        assert_eq!(
            store.ids().unwrap(),
            vec!["urn:mif:linked", "urn:mif:plain"]
        );
    }
}

#[cfg(test)]
mod ignore_tests {
    use std::fs;

    use super::{CliError, Ignore, prune, walk};

    fn tree() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for file in [
            "keep.md",
            "keep.draft.md",
            "notes/a.md",
            "notes/b.draft.md",
            "notes/archive/old.md",
            "archive/top.md",
            "deep/archive/low.md",
            ".trash/gone.md",
        ] {
            let path = dir.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            let id = file.replace(['/', '.'], "-");
            fs::write(path, format!("---\nid: {id}\n---\n\nBody.\n")).unwrap();
        }
        dir
    }

    fn walked(dir: &tempfile::TempDir, patterns: &[&str]) -> Vec<String> {
        let patterns: Vec<String> = patterns.iter().map(ToString::to_string).collect();
        let mut found = Vec::new();
        walk(
            dir.path(),
            dir.path(),
            &Ignore::new(&patterns).unwrap(),
            &mut found,
            &mut Vec::new(),
        )
        .unwrap();
        found
            .iter()
            .map(|path| {
                path.strip_prefix(dir.path())
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect()
    }

    #[test]
    fn a_walk_skips_hidden_directories_and_nothing_else_by_default() {
        let dir = tree();

        assert_eq!(
            walked(&dir, &[]),
            vec![
                "archive/top.md",
                "deep/archive/low.md",
                "keep.draft.md",
                "keep.md",
                "notes/a.md",
                "notes/archive/old.md",
                "notes/b.draft.md",
            ]
        );
    }

    #[test]
    fn a_pattern_without_a_slash_matches_a_name_at_any_depth() {
        let dir = tree();

        assert_eq!(
            walked(&dir, &["*.draft.md"]),
            vec![
                "archive/top.md",
                "deep/archive/low.md",
                "keep.md",
                "notes/a.md",
                "notes/archive/old.md",
            ]
        );
        assert_eq!(
            walked(&dir, &["archive/"]),
            vec!["keep.draft.md", "keep.md", "notes/a.md", "notes/b.draft.md"]
        );
    }

    #[test]
    fn a_pattern_with_a_slash_matches_the_path_from_the_walked_directory() {
        let dir = tree();

        assert_eq!(
            walked(&dir, &["notes/archive/**", "/archive"]),
            vec![
                "deep/archive/low.md",
                "keep.draft.md",
                "keep.md",
                "notes/a.md",
                "notes/b.draft.md",
            ]
        );
        // `*` stays within one path component; `**` crosses them.
        assert_eq!(
            walked(&dir, &["*/*.md"]),
            vec![
                "deep/archive/low.md",
                "keep.draft.md",
                "keep.md",
                "notes/archive/old.md",
            ]
        );
        // `**/` also stands for no directory at all.
        assert!(walked(&dir, &["**/*.md"]).is_empty());
    }

    #[test]
    fn an_unreadable_pattern_is_reported_with_the_pattern() {
        let error = Ignore::new(&["notes/[".to_string()]).err().unwrap();

        assert!(matches!(&error, CliError::InvalidIgnore { pattern, .. } if pattern == "notes/["));
        assert!(error.to_string().contains("notes/["));
    }

    #[test]
    fn prune_does_not_count_what_it_is_told_to_ignore() {
        let dir = tree();
        let db_dir = tempfile::tempdir().unwrap();
        let db_path = db_dir.path().join("vectors.db");
        let store = mif_store::VectorStore::open(&db_path).unwrap();
        for id in [
            "keep-md",
            "notes-a-md",
            "notes-archive-old-md",
            "-trash-gone-md",
        ] {
            store
                .upsert(&format!("urn:mif:{id}"), &[1.0, 0.0], "h", "t")
                .unwrap();
        }

        let dry = prune(
            dir.path(),
            Some(&db_path),
            true,
            &["notes/archive/**".to_string()],
        )
        .unwrap();

        assert!(dry.starts_with(
            "would prune urn:mif:-trash-gone-md\nwould prune urn:mif:notes-archive-old-md\n"
        ));
        assert_eq!(store.count().unwrap(), 4);
    }
}
