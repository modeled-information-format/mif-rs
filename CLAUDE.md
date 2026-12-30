# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

`mif-rs` is a Cargo **workspace** implementing the [MIF (Modeled Information
Format)](https://mif-spec.dev) specification in Rust (edition 2024, MSRV
1.95). Twenty members: the ten below, in dependency order, and the ten
`mif-retrieval-*` crates after them.

| Crate | Kind | Purpose |
|---|---|---|
| `mif-problem` | library | Shared RFC 9457 Problem Details envelope (`ProblemDetails`, `ToProblem` trait, `OutputFormat`) every other crate's error enum maps into |
| `mif-core` | library | Shared types: `OntologyReference`, `EntityReference`, `EntityData`, `ConceptType` |
| `mif-schema` | library | JSON Schema validation of MIF documents/citations/ontology definitions |
| `mif-ontology` | library | Ontology `extends` chain resolution, of any depth (MIF 1.6.0, section 10.8.7); each definition's entity types and relationships (`OntologyDefinition`), the view of one ontology across its chain (`ResolvedOntology`), and the check of an entity block against its entity type's schema (`check_entity`, returning `EntityViolation`s); the check of records against the ontology that they name (`OntologyCheck`), with the rule for the two ends of a relationship; plus the MIF-level classification model (MIF ADR-020): the full `EntityType` shape with `embedding_doc()`, and the `confidence` module (tiers, recalibratable `CalibrationConfig`, `assign_tier` floor+margin gate, mutual-similarity clustering) |
| `mif-frontmatter` | library | Markdown-frontmatter <-> JSON-LD projection and lossless round-trip proof, ported from the `MIF` repo's `mif_convert.py`, generalized beyond it (see "Why Generic Frontmatter Pass-Through" below) |
| `mif-resolve` | library | Resolution of `urn:mif:` identifiers to their records (ADR-030): `Identifier` (the one parser of every form), the `Source` trait that a bundle, a store, or an index implements for one caller, `Resolver` with its trail, `BundleRecords` (the source over a bundle's files and its linked bundles), `Vocabulary` (checks of entity types and relationships against a `ResolvedOntology`), and `RecordSetCheck` (the check of a set of records against their ontologies, ADR-029). `mif-cli`, `mif-mcp`, and the `mif-retrieval-*` crates resolve through it; do not write another parser or lookup |
| `mif-embed` | library | Local (offline-after-first-fetch) sentence embeddings via `candle`, `sentence-transformers/all-MiniLM-L6-v2`, and the split of a document into the passages embedded for it |
| `mif-store` | library | `SQLite`-backed vector store for document and passage embeddings, passage text, and section markdown (`rusqlite`, bundled): `query` ranks by reciprocal rank fusion of brute-force cosine similarity and FTS5 `bm25` (or cosine alone, as `search` does), `top_k_similar` by document vector |
| `mif-cli` | binary | CLI, fourteen subcommands: `validate`, `resolve`, `ontology resolve`, `ontology check`, `ingest`, `search`, `get-passage`, `find-similar`, `corpus-stats`, `remove`, `prune`, `roundtrip`, `emit-jsonld`, `emit-markdown` (the last three mirror the equivalent `mif-mcp` tools). Its Cargo feature `retrieval`, off by default and in no release, adds the commands of `mif-retrieval-commands` as `mif-cli retrieval <command>` |
| `mif-mcp` | binary | MCP server exposing fifteen tools: `validate_mif_document`, `resolve_identifier`, `resolve_ontology_reference`, `ingest_mif_document`, `search_documents`, `get_passage`, `find_similar_documents`, `corpus_stats`, `remove_document`, `roundtrip_mif_document`, `emit_jsonld_document`, `emit_markdown_document`, and the batch tools `validate_mif_corpus`, `ingest_mif_corpus` (each a task for a client that supports MCP tasks) and `check_document_set`. It also serves the mif-docs skills over the MCP skills extension, vendored under `crates/mif-mcp/skills/` from one `mif-docs-plugin` release (`VENDOR.json` pins it; `just vendor-skills <tag>` moves the pin; never edit the vendored files by hand). See ADR-024 |

The `mif-retrieval-*` crates search MIF documents and answer questions from the graph they form. They came from the `mif-retrieval` repository (ADR-027), and a release publishes them all (ADR-028). In dependency order:

| Crate | Kind | Purpose |
|---|---|---|
| `mif-retrieval-core` | library | Documents, passages, scopes, provenance, namespaces, time, decay |
| `mif-retrieval-models` | library | The embedder and the reranker, both run locally with candle, and the registry of pinned models |
| `mif-retrieval-store` | library | The index: one `SQLite` file with its schema, its scope filter, full text, and vectors. No relation to `mif-store` |
| `mif-retrieval-graph` | library | The graph: neighborhoods, paths, changes, impact, and personalized `PageRank` |
| `mif-retrieval-ingest` | library | Reads a folder of MIF documents, validates it, finds personal data (PII), resolves entities, finds what changed, and updates an index |
| `mif-retrieval-pipeline` | library | One search from question to results: route, retrieve, fuse, filter, rerank, assemble |
| `mif-retrieval-mcp` | library | The MCP server over standard input and output: eleven tools, five prompts, and resources, with the graph view and the skill that it serves. Not `mif-mcp` |
| `mif-retrieval-commands` | library | The command line that programs share: the commands `index`, `search`, `impact`, `connect`, `changes`, `gaps`, `serve`, and `entities`, with their settings, log, and exit codes. `Command::run(&Options)` returns the answer or a problem |
| `mif-retrieval-eval` | library | The evaluation: gold sets, retrieval arms, gates, and the acceptance run |
| `mif-retrieval-cli` | binary | The program `mif-retrieval`: the commands of `mif-retrieval-commands`, and `eval` |

`mif-rh`, `mif-rh-cli`, and `mif-rh-mcp`, the research-harness engine, are retired (ADR-026). Their error pages under `docs/references/errors/` stay, because released versions link to them.

Source for each crate lives at `crates/<name>/src/`. This is a **virtual
workspace** (the root `Cargo.toml` has no `[package]` section) — shared
lints live in `[workspace.lints]`, shared release profiles in the root
`[profile.*]` tables, and every member opts in via `[lints] workspace = true`.

---

## Documentation Standard: Diátaxis

All documentation in this project follows the [Diátaxis framework](https://diataxis.fr/). When adding or updating documentation — including this file, `docs/`, doc comments, and README files — classify content into one of four modes:

| Mode | Purpose | Prompt | Example |
|---|---|---|---|
| **How-to** | Task-oriented steps | "How do I…?" | Adding a new error variant, running tests |
| **Reference** | Precise, factual lookup | "What is…?" | Lint tables, cargo profiles, API signatures |
| **Explanation** | Design rationale | "Why does…?" | Why `thiserror`, why `panic = "unwind"` |
| **Tutorial** | Learning-oriented walkthrough | "Teach me…" | (Not used in CLAUDE.md; use `docs/` for tutorials) |

**Rules for contributors (human and AI):**

- Before writing documentation, decide which Diátaxis mode it belongs to. Do not mix modes in a single section.
- **How-to** sections use numbered steps and end with a verification command.
- **Reference** sections use tables or structured lists. No rationale — just facts.
- **Explanation** sections use "Why X" headings and focus on trade-offs and decisions.
- New `docs/` files must declare their Diátaxis mode in a frontmatter comment or heading.
- When extending this CLAUDE.md, place new content under the correct Diátaxis heading below.

---

<!-- Diátaxis: How-to Guides — task-oriented, practical steps -->

## How-to Guides

### Build and Run

[`just`](https://github.com/casey/just) is the local task runner. Run `just` to list all recipes.

```bash
just                  # List all recipes
just check            # The main checks (fmt + clippy + test + test-alone + doc + deny + eval-ci + test-release-check), workspace-wide
just build            # Debug build (workspace)
just build-release    # Release build (workspace)
just test-single NAME # One test by name
just coverage         # llvm-cov coverage (coverage-html for the report)
just msrv             # cargo +1.95 check — the MSRV gate
just mutants          # cargo-mutants mutation testing
just eval-ci          # The fast retrieval evaluation, without a search model
just test-models      # The tests that load the real search models; downloads them once. Run by hand
just docs-reference   # Rewrite docs/retrieval/reference/{cli,mcp-server}.md from the program; run it after a change to a command, a tool, or the version
just check-versions   # Compare the pin of every mif-* crate with the workspace version
just check-publishable # Ask crates.io if every crate can be published; a release tag runs the same check
```

<details>
<summary>Raw cargo equivalents</summary>

```bash
cargo build --workspace
cargo test --workspace --all-features
cargo test -p <crate> test_name
cargo test --workspace -- --nocapture
cargo clippy --workspace --all-targets --all-features -- -D warnings  # CI uses -D warnings
cargo fmt --all
cargo fmt --all -- --check
cargo deny check
cargo doc --workspace --no-deps --all-features
cargo +nightly miri test -p <crate>

# The main checks (run before pushing)
cargo fmt --all -- --check && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo test --workspace --all-features && just test-alone && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features && cargo deny check && just eval-ci && just test-release-check
```

</details>

CI also requires `schema-drift`, `views`, `msrv`, a site that builds, and current retrieval
reference pages (`just docs-reference --check`), and treats a rustdoc
warning as an error, which `just check` does not. `docs/runbooks/CI-TROUBLESHOOTING.md`
lists each CI job with its local command.

### Add a New Public Type or Function

1. Add it in the appropriate crate under `crates/<name>/src/`. Respect the
   dependency chain — every crate but `mif-problem` and `mif-resolve` depends on
   `mif-problem`;
   `mif-schema`, `mif-embed`, and `mif-store` also depend on `mif-core`;
   `mif-frontmatter` on `mif-schema` for its tests only; `mif-ontology` on `mif-core` and
   `mif-schema`; `mif-resolve` on `mif-core`, `mif-frontmatter`, and `mif-ontology`;
   `mif-cli`/`mif-mcp` on all eight libraries. The
   `mif-retrieval-*` crates may depend on the eight, and none of the eight on them.
2. Annotate with `#[must_use]` if it returns a value without side effects.
3. Use `const fn` only where the compiler actually allows it — see "Why Not
   All Builders Are `const fn`" below; a struct-field reassignment that
   drops an `Option<String>` (or any type with a non-trivial `Drop`) cannot
   be `const`, even via `mut self`.
4. Write a doc comment: brief summary, `# Errors` (if fallible), `# Examples`
   where practical.
5. Add a unit test in the `#[cfg(test)] mod tests` block within the same file, or, for behavior that spans files, in the crate's `tests/` folder.
6. Run `just check` before committing.

### Move to a New MIF Specification Release

1. Copy each file listed in `crates/mif-schema/src/schemas/VENDOR.json` from `https://mif-spec.dev/schema/<version>/<upstream>` over its vendored path.
2. Set `mifSpecVersion`, `source`, and every `sha256` (`shasum -a 256 <file>`) in `VENDOR.json`, and `MIF_SPEC_VERSION` in `crates/mif-schema/src/lib.rs`.
3. Read the MIF release's CHANGELOG for rule changes the schemas alone don't carry (id forms, conformance levels), and update code, fixtures, and the README compatibility table to match.
4. Add a CHANGELOG entry naming the new MIF version.
5. Verify: `just schema-drift && just check`.

### Add a New Error Variant

1. Add the variant to the relevant crate's error enum (`mif_schema::MifSchemaError`, `mif_ontology::OntologyError`), derived with `thiserror::Error`.
2. Include a `#[error("...")]` format string with meaningful context.
3. Prefer structured variants (named fields, e.g. `{ path: String, source: ... }`) over tuple variants when there are multiple pieces of context.
4. If the crate's error enum implements `ToProblem` (`mif-core`, `mif-schema`, `mif-ontology`, `mif-frontmatter`, `mif-embed`, `mif-store`, `mif-cli`'s `CliError`, `mif-mcp`'s `McpError`, and every `mif-retrieval-*` crate's error all do), you must also add a corresponding match arm in `to_problem()` (and typically `meta()`) for the new variant — the match is exhaustive, so omitting this fails to compile.
5. Choose a slug that no other error has or had: in a `mif-retrieval-*` crate, start a general one with the name of the crate. Add the page `docs/references/errors/<slug>/v1.md`, declared as Reference, and list it in `docs/references/errors/index.md`. Tests in `mif-problem` fail without the page, and when two crates use one slug.
6. Add a test exercising the new failure path, and run `just check`.

---

<!-- Diátaxis: Reference — precise, factual, information-oriented -->

## Reference

### Source Layout

| Path | Purpose |
|---|---|
| `crates/mif-core/src/{concept,entity,ontology}.rs` | `ConceptType`; `EntityReference`/`EntityId`/`EntityType`/`KnownEntityType`; `OntologyReference` |
| `crates/mif-core/src/bundle.rs` | Links between bundles (MIF 1.6.0, section 5.3.1): `linked_bundles` (the declaration in `.mif/config.yaml`), `bundle_root`, `config_root`, `config_root_of_folder`, `bundle_of_folder`, `bundle_of` (`BundlePlace`), `BundleFiles` (the one walk of a bundle's files, with its entity records), `BundleFolders` (a bundle and those it links to, each with its folder), `declared_relationship_types`, `relationship_token`, `LinkedBundleNote`/`LinkedBundleProblem`, `BundleError` |
| `crates/mif-core/src/folders.rs` | `Folders`: where the tools keep a user's vector stores and models (XDG defaults, then `config.toml`, then the command line); `distinct_files` (paths without those that lead to the same file) |
| `crates/mif-schema/src/lib.rs` | Vendored-schema validators (`validate_document`, `validate_citation`, `validate_ontology_definition`) |
| `crates/mif-schema/src/schemas/` | Vendored copies of `mif.schema.json`, `citation.schema.json`, `ontology.schema.json`, `definitions/entity-reference.schema.json`, taken from one MIF release's `https://mif-spec.dev/schema/<version>/` mirror; `VENDOR.json` pins the version (`mif_schema::MIF_SPEC_VERSION`) and each file's sha256 |
| `crates/mif-core/src/urn.rs` | Concept URNs: `concept_urn`/`concept_uuid` (deterministic UUIDv5 in the MIF namespace, matching the MIF repo's `scripts/migrate_0_1_to_1_0.py`) and `is_concept_urn`; `comparable_id`/`id_spellings` (one id in upper and lower case) |
| `crates/mif-core/src/files.rs` | `replace_file` (writes into a file, and restores it if that fails), `can_create` |
| `crates/mif-resolve/src/{identifier,resolver,files,entity,vocabulary,ontologies,report}.rs` | `Identifier`/`Reserved`/`Reason`/`Note`; `Source`/`Resolver`/`Resolution`/`Outcome`; `BundleRecords`/`FolderSource`; `EntityRecord`; `Vocabulary`/`Finding`; `Ontologies` (a bundle's `.mif/ontologies`); the JSON form. `tests/spellings.rs` lists every form whose reading changed after 0.21.0 |
| `crates/mif-resolve/src/record_set.rs` | The check of a set of records (ADR-029): `RecordSetCheck` (`new`, `within`, `give`, `record`, `finish`), `CheckReport`, `CheckFinding`, `refuse_errors`. `places.rs` (private) knows where the documents of a set are, and what a target leads to |
| `crates/mif-resolve/src/paths.rs` | The one rule for a target that is a path (MIF specification, section 5.3): `follow_path`, `BundleRecords::resolve_link`, `roots_around` |
| `crates/mif-ontology/src/lib.rs` | `OntologyMetadata`, `parse_definition`, `load_corpus_from_dir`, `resolve_chain`; `OntologyDefinition`, `parse_full_definition`, `load_definitions_from_dir`; `OntologyError` |
| `crates/mif-ontology/src/resolved.rs` | `ResolvedOntology` (`resolve`, `resolve_known`, `id`, `version`, `chain`, `missing`, `conflicts`, `namespaces`, `declares_namespace`, `traits`, `trait_cycles`, `trait_fields`, `required_fields`, `entity_type`, `entity_types`, `self_and_supertypes`, `relationship`, `relationships`, `check_relationship` (in `relationships.rs`), `is_self_or_extended_by`, `check_entity`), `Conflict`, `ConflictKind`, `TraitFields` |
| `crates/mif-ontology/src/definition.rs` | The parts of a definition: `TraitDefinition`, `NamespaceDefinition`, `comparable_namespace` |
| `crates/mif-ontology/src/check.rs` | The check of one record: `OntologyCheck`, `ProblemCode`, `Severity`, `CheckProblem`, `ontology_id`, `record_id` |
| `crates/mif-ontology/src/relationships.rs` | The rule for a relationship and its two ends, the only one in the workspace: `ResolvedOntology::check_relationship`, `LinkProblem`, `OntologyCheck::record_and_relationships`, `End`, `Target`; and the check of its `metadata` (`MetadataBlock`) |
| `crates/mif-problem/src/lib.rs` | `ProblemDetails`, `Applicability`, `SuggestedFix`, `CodeAction`, `ProblemMeta`, `OutputFormat`, the `ToProblem` trait |
| `crates/mif-frontmatter/src/lib.rs` | `normalize_text` (a document's text without a byte order mark, `\r\n` as `\n`), `parse_markdown`, `serialize_markdown`, `md_to_jsonld`, `jsonld_to_md`, `roundtrip_lossless`, `jsonld_roundtrip_lossless`; `opens_with_frontmatter` with `opening_of`/`OPENING_BYTES` (whether a file is meant as a document) |
| `crates/mif-embed/src/lib.rs` | `Embedder` (`load`, `embed`, `embed_document`, `embed_passages`, `passages`, `token_count`), `EmbeddedPassage`, `EMBEDDING_DIM` |
| `crates/mif-embed/src/passages.rs` | `passages` (a document's JSON-LD to the `Passage`s embedded for it, each with its own text and body `Span`), `sections` (the body sections as written), `PASSAGE_MAX_TOKENS` |
| `crates/mif-store/src/lib.rs` | `VectorStore` (`open`, which creates a store; `open_existing` to read and `open_existing_to_write` to remove, which do not; `require_writable`, `listing`/`remove_listed` with `ListedDocument`, `replaces`, `upsert`, `upsert_document`, `get`, `count`, `stats`, `passage_stats`, `ids`, `is_current`, `top_k_similar`, `search`, `remove`, `prune`), `StoredVector`, `DocumentVectors`/`PassageVector`, `SearchFilter`/`SearchMatch`, `document_source`, and the `multi_root_top_k_similar`/`multi_root_search`/`multi_root_get`/`multi_root_stats` cross-corpus functions |
| `crates/mif-store/src/hybrid.rs` | `VectorStore::query` (`SearchQuery`, `SearchMode`: semantic, or hybrid by reciprocal rank fusion with FTS5 `bm25`), `VectorStore::sections` (`StoredSection`), `multi_root_query`, `multi_root_sections` |
| `crates/mif-ontology/src/{confidence,entity_type}.rs` | The MIF-level classification model (ADR-020): `EntityType` with `embedding_doc()`, confidence tiers, `CalibrationConfig`, `assign_tier`. `entity_type.rs` also holds `EntityType::entity_schema`/`check_entity`/`properties` and `EntityViolation` |
| `crates/mif-cli/src/check.rs` | The command `ontology check`, and the same check for `ingest` |
| `crates/mif-mcp/src/ontology.rs` | The same check in the tools that validate and ingest (`ontologies_dir`, `strict`) |
| `crates/mif-cli/src/links.rs`, `crates/mif-mcp/src/{docset,identifier}.rs` | The callers of `mif-resolve`: `resolve` and `validate --resolve`; `check_document_set` and `resolve_identifier` |
| `crates/mif-retrieval-store/src/identifiers.rs` | `Identifiers`: the index as a `mif_resolve::Source` for one principal |
| `crates/mif-cli/src/main.rs`, `crates/mif-mcp/src/main.rs` | Thin binaries calling straight into the library crates' public functions |
| `crates/mif-retrieval-*/src/` | The retrieval crates. `docs/retrieval/explanation/architecture.md` says what each does |
| `crates/mif-retrieval-mcp/src/view/`, `crates/mif-retrieval-mcp/src/skill/` | The graph view and the skill that the retrieval server serves |
| `fixtures/`, `eval/` | Invented documents that the retrieval tests read, and the gold sets and baselines of the evaluation. See the `README.md` in each |
| `docs/retrieval/` | The documentation of `mif-retrieval`, with its specification. A test compares the index's schema with `specs/graph-rag/design.md` |
| `clippy.toml` | Clippy thresholds and test-mode exemptions (workspace-root, applies to all members) |
| `rustfmt.toml` | Formatter settings (workspace-root) |
| `deny.toml` | Supply chain policy: licenses, bans, source restrictions (workspace-root) |
| `justfile` | Local task runner recipes (the main CI checks) |
| `lefthook.yml` | Git hooks (pre-commit fmt-check; pre-push the checks of `just check`, with warnings as errors), activated via `lefthook install` |

### Error Handling

- Each library crate owns its own error enum, derived with `thiserror::Error` (`FoldersError`, `BundleError`, `MifSchemaError`, `OntologyError`, `FrontmatterError`, `EmbedError`, `StoreError`). No shared top-level error type across the workspace — each crate's errors are scoped to what it actually does.
- **Propagation**: use `?`. Never `unwrap()`, `expect()`, or `panic!()` in library code (`crates/mif-core`, `mif-schema`, `mif-ontology`, `mif-problem`, `mif-frontmatter`, `mif-resolve`, `mif-embed`, `mif-store`) — all are `deny`d workspace-wide via `[workspace.lints.clippy]`.
- **RFC 9457 Problem Details**: every library error enum implements `mif_problem::ToProblem` (`to_problem(&self) -> ProblemDetails`), mapping each variant to a stable, versioned problem-type URI via a per-variant `ProblemMeta` (see `mif-problem`'s doc comments for the pattern). `mif-cli`'s and `mif-mcp`'s own error enums (`CliError`, `McpError`) delegate to the wrapped library error's `to_problem()` for variants that wrap one, and define their own `ProblemMeta` only for binary-local variants, such as `Io`, `Json`, `Write` and `DuplicateId`. One type is an exception: `mif_resolve::SourceError` has no problem details, because no operation fails with it. It says in the trail of an answer why one place could not be read, and the answer goes on.
- **`mif-cli`**: `main()` returns `ExitCode`, selects `mif_problem::OutputFormat` via an explicit `--format pretty|json` flag (falling back to stderr TTY detection), and renders errors with `error.render(format)` — pretty text or a compact `application/problem+json` envelope. All output goes through `say` and `complain`, which survive a reader that has gone; `println!` does not, and stays denied.
- **`mif-mcp`**: `main()` returns `anyhow::Result<()>`, but its `#[tool]` methods return `String` values through the MCP protocol rather than printing. An MCP client is inherently a machine consumer, so every tool failure always renders as `error.to_problem().to_json()` (no pretty/JSON format choice).

### Ownership and Borrowing

- Prefer `&str` over `String` in function parameters.
- Prefer `&[T]` over `Vec<T>` in function parameters.
- Pass large structs by reference; pass `Copy` types by value.
- Avoid unnecessary `.clone()` — if you need ownership, take owned types in the signature.

### Type Design

- Derive `Debug` on all types. Derive `Clone`, `PartialEq`, `Eq`, `Hash` when semantically correct (clippy's `derive_partial_eq_without_eq` is a hard error — if you derive `PartialEq`, derive `Eq` too whenever the fields allow it).
- Prefer `enum` for closed sets. `mif_core::EntityType` uses a `Known(..) | Custom(String)` pattern (via `#[serde(untagged)]`) for schema fields that are a closed enum *or* a pattern-matched custom string — this preserves round-trip fidelity for values the closed variant doesn't cover; don't use `#[serde(other)]` for this, it discards the original string.
- `HashMap`-accepting public functions should be generic over `S: std::hash::BuildHasher` (clippy's `implicit_hasher`), e.g. `mif_ontology::resolve_chain<S: BuildHasher>(id: &str, corpus: &HashMap<String, OntologyMetadata, S>)`.

### Builder Pattern

Consuming-self builders, matching this workspace's convention:

```rust
#[must_use]
pub fn with_field(mut self, value: T) -> Self {
    self.field = value;
    self
}
```

**Not always `const fn`.** Reassigning `self.field` when the field's type
has a non-trivial `Drop` (e.g. `Option<String>`, `Option<SomeEnumHoldingAString>`)
requires the compiler to drop the old value first, and `String`'s destructor
is not const-evaluable in stable Rust — this fails to compile as `const fn`
even though it looks identical to a builder over `Copy` fields. Fresh struct
*construction* (`Self { field: None, .. }` in a `new()`) has no old value to
drop and stays `const fn`-able; *mutation* of an existing `self`'s
String-bearing field does not. Mark `const` only where it actually compiles
— don't assume it from this pattern alone.

### Const and Must-Use Annotations

- `#[must_use]` on all pure functions that return a value.
- `const fn` wherever the compiler allows it (see caveat above).

### Lint Configuration

Set in the workspace root `Cargo.toml`'s `[workspace.lints]` (not per-crate); every member opts in via `[lints] workspace = true`. Clippy runs with **pedantic + nursery + cargo** lint groups, all `warn` priority -1.

**Denied lints** (hard errors):

| Lint | Reason |
|---|---|
| `unwrap_used` | Use `?` or explicit match |
| `expect_used` | Use `?` or explicit match |
| `panic` | Return errors instead |
| `todo` | No placeholder code |
| `unimplemented` | No placeholder code |
| `dbg_macro` | No debug prints in production |
| `print_stdout` | Use logging; `mif-cli` prints with `say` |
| `print_stderr` | Use logging; `mif-cli` prints with `complain` |

**Allowed lints** (set explicitly in `[workspace.lints.clippy]`):

| Lint | Reason |
|---|---|
| `missing_errors_doc` | Opt-in documentation |
| `missing_panics_doc` | Opt-in documentation |
| `module_name_repetitions` | Common in Rust API design |
| `must_use_candidate` | Applied manually where meaningful |
| `redundant_pub_crate` | Allow `pub(crate)` for clarity |
| `multiple_crate_versions` | Inherent to a dependency graph pulling in `jsonschema`/`rmcp`/`tokio`; not a code-quality signal about this workspace's own code |
| `assert_is_empty` | New in clippy 1.99; its `assert_eq!(v, [] as [T; 0])` rewrite reads worse in tests than `assert!(v.is_empty())` |

The lint gate (`just check`, lefthook pre-push, CI Clippy) needs clippy 1.99 or newer: older clippy rejects `assert_is_empty` and `unused_async_trait_impl` as unknown lints under `-D warnings`. The 1.95 MSRV covers building (`cargo check`), not linting.

**Framework-imposed exceptions** (documented inline where used, not workspace-wide): `mif-mcp`'s `#[tool]`-annotated methods require an `&self` receiver for `rmcp`'s dispatch mechanism even when unused — `#[allow(clippy::unused_self)]` on that `impl` block, with a comment explaining why. The `#[tool_handler]` impl in `mif-mcp` expands to `async` trait methods with no `.await` — `#[allow(clippy::unused_async_trait_impl)]` on it.

**Clippy thresholds** (from `clippy.toml`, workspace-root, applies to every member):

| Threshold | Value |
|---|---|
| `too-many-lines-threshold` | 100 |
| `too-many-arguments-threshold` | 7 |
| `cognitive-complexity-threshold` | 25 |
| `excessive-nesting-threshold` | 4 |
| `max-struct-bools` | 3 |
| `max-fn-params-bools` | 3 |
| `pass-by-value-size-limit` | 256 bytes |
| `type-complexity-threshold` | 250 |

**Test exemptions**: `allow-unwrap-in-tests`, `allow-expect-in-tests`, `allow-dbg-in-tests`, `allow-print-in-tests` are all `true` — use plain `.unwrap()` in `#[cfg(test)]` code, not `.unwrap_or_default()` workarounds.

### Formatting

Configured in `rustfmt.toml` (workspace-root, stable options active):

| Setting | Value |
|---|---|
| `max_width` | 100 |
| `edition` | 2024 |
| `tab_spaces` | 4 |
| `hard_tabs` | false |
| `use_field_init_shorthand` | true |
| `reorder_imports` | true |
| `reorder_modules` | true |
| `newline_style` | Unix |
| `match_block_trailing_comma` | true |

### Import Ordering

Group imports in this order, separated by blank lines: `std`/`core`/`alloc`, external crates, `crate`/`super`/`self`. Alphabetical within each group (`reorder_imports = true`). rustfmt also alphabetizes `use rmcp::{A, B, C}`-style multi-imports — don't fight it.

### Doc Comments

All public items require doc comments (`missing_docs = "warn"` workspace-wide). Structure: brief one-line summary, extended description if needed, `# Errors` for fallible functions, `# Examples` where it adds value. Doc examples compile as doctests (`cargo test` runs them).

### Unsafe Code

`unsafe` code is **forbidden** (`unsafe_code = "forbid"` in `[workspace.lints.rust]`). No exceptions.

### Supply Chain Security

`deny.toml` (workspace-root) enforces:

- **Licenses**: permissive only; `deny.toml`'s `[licenses] allow` is the list. When a new dependency's license isn't in the allow-list yet, verify it's genuinely a safe permissive license before adding it (`cargo deny check licenses` names the exact crate/license) — don't blanket-allow.
- **Sources**: crates.io only; unknown registries and git sources denied.
- **Bans**: `openssl` (use `rustls`), `atty` (use `std::io::IsTerminal`), and the telemetry crates `opentelemetry`, `opentelemetry_sdk`, `opentelemetry-otlp`, and `tracing-opentelemetry`: these programs send nothing about a user off the machine (ADR-027).
- **Advisories**: a vulnerability and a yanked crate are errors. An unsound or unmaintained crate is an error only if the workspace depends on it directly. One advisory is ignored: `RUSTSEC-2026-0543` (`chrono`, unmaintained). `osv-scanner.toml` and `security-audit.yml` also ignore `RUSTSEC-2024-0436` (`paste`).
- **Wildcards**: wildcard version requirements denied.
- **Multiple versions**: set to `warn`, not `deny` — real-world dependency graphs (this one included: `hashbrown` 0.16 vs 0.17 via `jsonschema` vs `serde_norway`) routinely carry duplicate transitive versions that aren't worth pinning around.

**Dependency feature hygiene**: don't take a crate's default features blind. `jsonschema`'s defaults pull in a full `reqwest`/`rustls`/`aws-lc-rs` HTTP-resolver stack for `$ref` resolution this workspace doesn't use (all `$ref`s resolve offline via a custom `Registry` in `mif-schema`) — it's pinned `default-features = false` in `[workspace.dependencies]`. Check `cargo tree -i <suspicious-crate>` when a build pulls in something unexpected. One accepted exception (owner decision, 2026-12-22): `aws-lc-rs` is in the tree as rustls's crypto provider, because `ureq` 3.6 made it the default and `hf-hub` takes `ureq`'s default features, which this workspace cannot turn off.

### Testing

| Test type | Location |
|---|---|
| Search-model tests | `#[ignore]`d tests in `mif-retrieval-models`, `mif-retrieval-commands`, `mif-retrieval-eval`, and `mif-cli` (feature `retrieval`); `just test-models` runs them |
| Unit tests | `#[cfg(test)] mod tests` inside each crate's source files |
| Doc tests | `///` examples on public items |
| Integration tests | `crates/{mif-ontology,mif-resolve,mif-cli,mif-mcp,mif-retrieval-*}/tests/` — binary-level and cross-module behavior; prefer these over in-file `#[cfg(test)]` blocks for binary behavior. `mif-cli`'s `retrieval.rs` is the search-ranking regression test: documents that share a long boilerplate opening must each be found by text past the model's input window. Its `hybrid.rs` covers hybrid ranking, the JSON match payload, the type filters, `get-passage`, and `--ignore`. Its `output.rs` covers a reader of the output that ends early |

**Property test pattern** (if adding `proptest` to a crate that needs it — not currently a workspace dependency):

```rust
mod property_tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn my_property(input in any::<i32>()) {
            prop_assert!(some_invariant(input));
        }
    }
}
```

### CI/CD

CI runs through `pipeline.yml` (which calls `ci-checks.yml`) and `quality-gates.yml`; pull requests also run `style-gate.yml`, `spell-check.yml`, and `secrets-scan.yml`. A pull request gets the short checks. The full ones (Windows, `test-alone`, documentation, MSRV, the retrieval evaluation, the images) run only on the pull request of a release, from a branch named `release/...` or `chore/release-...`, or by hand. A push to `main` runs the short checks when `Cargo.lock` changed, to fill the caches, and otherwise none, `quality-gates.yml` runs weekly, and `ci-coverage.yml` and `code-quality.yml` run by hand. Only `CI Checks / All Checks Pass` and `pin-check / pin-check` are required to merge. Releases run through tag-triggered `release.yml` and `publish.yml`. `package-homebrew.yml` starts when `release.yml` completes, and is turned off today. Every security-gate job across `quality-gates.yml` (`sast`, `sca`, `posture`, `trivy`) and `pipeline.yml` (`pin-check`, `validate-workflows`, `docker-sign`, `docker-verify`, `gate-image`, `attest-container-scan`) calls **`modeled-information-format/.github`**'s reusable workflow catalog, not `attested-delivery/.github` — this repo forked from `attested-delivery/rust-template`, but as a member of the `modeled-information-format` org it uses the org's own security-gate infrastructure, matching every other repo in this workspace's ecosystem. (The two files don't share job *names* beyond `reusable-trivy.yml`, called by both `quality-gates.yml`'s `trivy` job and `pipeline.yml`'s `gate-image` job.)

**Multi-crate, multi-binary, not single-package**: `publish.yml`'s guard/publish logic and `release.yml`/`package-homebrew.yml`'s binary-resolution logic are driven dynamically off `cargo metadata` (`.packages[] | select(...)`, never `.packages[0]`) so they scale to any number of workspace members and `[[bin]]` targets — the binaries (`mif-cli`, `mif-mcp`, `mif-retrieval`) build on every release, and a further binary joins them with no change to that logic. The crate of a binary may have another name, as `mif-retrieval-cli` has: the workflows look it up. `release-docker.yml` always needs a change: a build step, the binary in its list, and its digest. See `docs/runbooks/RELEASING.md` for the full procedure.

**`environment: release`** gates `publish.yml`/`release.yml`/`package-homebrew.yml` (renamed from the template's `copilot`) — it has no protection rules today, so pushing a version tag publishes at once. A required reviewer on it in repo Settings would add an approval step.

Releases are orchestrated by the `/release` skill at **`.github/skills/release/SKILL.md`** (not `.claude/skills/` — that path doesn't exist in this repo). Artifact verification commands live in `SECURITY.md` § Verifying Release Artifacts.

### Cargo Profiles

Set once at the workspace root (`[profile.*]` — not member-level; profiles are workspace-only in a virtual manifest):

| Profile | Optimization | LTO | Codegen Units | Panic | Strip | Debug |
|---|---|---|---|---|---|---|
| `dev` | 0 | off | default | unwind | no | 1 (limited) |
| `release` | 3 | thin | 1 | unwind | yes | no |
| `release-debug` | 3 | thin | 1 | unwind | no | full |

---

<!-- Diátaxis: Explanation — understanding-oriented, design rationale -->

## Explanation

### Why a Virtual Workspace, Not a Root Package

The crates share a dependency chain rooted at `mif-problem`, then `mif-core`, and fanning out through `mif-schema`, `mif-ontology`, `mif-frontmatter`, `mif-resolve`, `mif-embed`, and `mif-store` to the binaries `mif-cli` and `mif-mcp` and to the `mif-retrieval-*` crates, and are versioned/released together. A workspace gives real path dependencies during development, one shared `Cargo.lock`, and CI that catches a breaking `mif-core` change in the same PR that introduces it. The root manifest has no `[package]` section (a *virtual* workspace) since no code lives at the workspace root itself — every crate is a real member under `crates/`.

### Why the Libraries Don't Depend on the Binaries

The binaries `mif-cli` and `mif-mcp` are thin consumers of the eight library crates' (`mif-core`, `mif-schema`, `mif-ontology`, `mif-problem`, `mif-frontmatter`, `mif-resolve`, `mif-embed`, `mif-store`) public APIs, not the other way around. The libraries are published independently and meant to be genuinely reusable by third parties who have no interest in a CLI or an MCP server — CLI/MCP-specific concerns (argument parsing, tool-schema derivation) stay out of the library layer entirely.

ADR-027 allows two exceptions. `mif-retrieval-commands` depends on `clap`, and only binary crates may depend on it. `mif-retrieval-mcp` depends on `rmcp`, and only `mif-retrieval-commands` and binary crates may depend on it. `mif-retrieval-eval` uses `rmcp` as a client, and only `mif-retrieval-cli` may depend on it. The test `crates/mif-retrieval-commands/tests/dependencies.rs` checks these rules with `cargo metadata`.

### Why `thiserror` for Errors

`thiserror` provides derive macros for `std::error::Error` with zero runtime overhead, generating `Display` and `From` implementations from attributes. Each library crate's error enum stays scoped to that crate's own failure modes rather than a shared top-level type, since `mif-schema` and `mif-ontology` fail in genuinely different ways (schema validation vs. corpus/graph resolution).

### Why Vendor the JSON Schema Instead of Fetching at Validate Time

A library doing an HTTP fetch on every validation call is non-deterministic and breaks offline/sandboxed CI. `mif-schema` embeds `mif.schema.json`, `citation.schema.json`, `ontology.schema.json`, and `definitions/entity-reference.schema.json` via `include_str!` and resolves `$ref`s through a custom `jsonschema::Registry` keyed by each file's own `$id` — no network access happens at validation time, and `jsonschema`'s default HTTP/file-resolver features are explicitly disabled.

### Why Generic Frontmatter Pass-Through, Not a Curated Field List

`mif_convert.py` (the canonical `MIF` repo's Python reference converter this crate ports) only recovers a fixed list of passthrough fields when projecting JSON-LD back to markdown, silently dropping any other frontmatter key on the full `md -> json-ld -> md` pipeline. `mif-frontmatter` deliberately does not reproduce that limitation: `md_to_jsonld`/`jsonld_to_md` pass every frontmatter/JSON-LD key through generically (`FRONTMATTER_ORDER` governs serialization *order* only, not which keys survive), since `mif.schema.json`'s root object doesn't set `additionalProperties: false` — unrecognized top-level keys are already spec-legal, so dropping them was a bug in the reference converter, not a behavior worth preserving. This was verified against real documents: `research-harness-template`'s own findings and Level-3 reports carry fields (`slug`, `version`, harness-specific `extensions.harness` data) the fixed Python list never anticipated, and previously failed `roundtrip_lossless` with `RoundTripDrift` until this crate stopped curating.

A second, genuinely irreducible ambiguity this surfaced: a document's `@id`/`conceptType` identity can be expressed either as MIF v1.0's `id`/`type` shorthand (projects to `@id: urn:mif:{id}`) or already-projected literal `@context`/`@type`/`@id`/`conceptType` frontmatter keys (e.g. `research-harness-template`'s reports) — both produce an identical `@id` string in JSON-LD, so there is no way to tell them apart from the JSON-LD value alone on the reverse trip. `mif_frontmatter::FrontmatterShape` (`V1Canonical` | `PreProjected`) makes this explicit: `md_to_jsonld` auto-detects it from the frontmatter it's given (a literal `@id` key present means `PreProjected`), while `jsonld_to_md` requires the caller to state it, since it has no frontmatter to inspect. `roundtrip_lossless` detects and threads it through internally; external callers converting standalone JSON-LD (no originating markdown) default to `V1Canonical`, the MIF v1.0 authoring convention.

### Why Hand-Written Types, Not Schema-to-Rust Codegen

`mif-core`'s four types (`OntologyReference`, `EntityReference`, `EntityData`, `ConceptType`) are hand-written and field-verified directly against the live schema, not generated via a tool like `typify`. The scoped 4-type surface is stable and low-drift-risk, and generic codegen doesn't naturally produce this workspace's idiomatic conventions (consuming-self builders, the closed-enum-or-custom `EntityType` fallback that preserves unknown values verbatim). Revisit codegen if/when a fuller document-type surface (a full `Mif` struct mirroring every optional field of `mif.schema.json`) gets built — that's the case where hand-maintenance drift risk would outweigh codegen's ergonomic cost.

### Why Pedantic Clippy

Enabling `pedantic`, `nursery`, and `cargo` lint groups catches subtle issues early: missing docs, inefficient patterns, cargo metadata problems. The strict deny list (`unwrap_used`, `panic`, etc.) enforces that library code handles all errors explicitly, pushing failures to the API boundary where callers can make decisions.

### Why `panic = "unwind"` in Release

Release builds use `panic = "unwind"`, so that a panic does not end a server. In `mif-mcp`, every request that panics is answered with an error. A tool call answers with the problem `mif-mcp-unfinished` in text and `isError: true`, and a batch job adds how many documents it was done with. For any other request, `Answering` in `server.rs` catches the panic and the client gets a protocol error. Neither holds the message of the panic, which may quote a document: it goes to standard error only. `clippy::panic` does not prevent every panic: an index out of range or a panic in a dependency gets past it. Unwinding makes the binaries about 15% larger than `panic = "abort"`, which they used through 0.20.0 (ADR-010, ADR-027). `strip = true` and `lto = "thin"` keep them small. The `release-debug` profile inherits these optimizations but preserves debug symbols for profiling.

### Why Ban `openssl` and `atty`

- **`openssl`**: links to a system C library with complex build requirements and CVE history. `rustls` is a Rust TLS implementation with smaller attack surface; its crypto provider here is `aws-lc-rs` (C and assembly), which needs a C compiler at build time but no system library.
- **`atty`**: unmaintained and unnecessary since Rust 1.70 added `std::io::IsTerminal` to the standard library.
