<p align="center">
  <img src=".github/social-preview.png" width="860"
       alt="mif-rs, a Rust implementation of MIF. The chevron-M mark and wordmark on a dark
            field, the promise Validate. Resolve. Embed. Search., and its four core crates —
            mif-schema, mif-ontology, mif-embed, mif-store — as machine-cyan and human-amber
            chips.">
</p>

# mif-rs

<!-- Badges -->
[![CI](https://github.com/modeled-information-format/mif-rs/actions/workflows/pipeline.yml/badge.svg)](https://github.com/modeled-information-format/mif-rs/actions/workflows/pipeline.yml)
[![Rust Version](https://img.shields.io/badge/rust-1.95%2B-dea584?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/license-MIT-green)](https://github.com/modeled-information-format/mif-rs/blob/main/LICENSE)
[![Clippy](https://img.shields.io/badge/linting-clippy-orange?logo=rust&logoColor=white)](https://github.com/rust-lang/rust-clippy)
[![cargo-deny](https://img.shields.io/badge/security-cargo--deny-blue?logo=rust&logoColor=white)](https://github.com/EmbarkStudios/cargo-deny)
[![Security: gitleaks](https://img.shields.io/badge/security-gitleaks-blue?logo=git&logoColor=white)](https://github.com/gitleaks/gitleaks)
[![Dependabot](https://img.shields.io/badge/dependabot-enabled-025e8c?logo=dependabot)](https://docs.github.com/en/code-security/dependabot)

Rust implementation of the [MIF (Modeled Information Format)](https://mif-spec.dev) specification.

## Crates

| Crate | Kind | Purpose |
|---|---|---|
| [`mif-core`](crates/mif-core) | library | Shared types: `OntologyReference`, `EntityReference`, `EntityData`, `ConceptType` |
| [`mif-schema`](crates/mif-schema) | library | JSON Schema validation of MIF documents, citations, and ontology definitions |
| [`mif-ontology`](crates/mif-ontology) | library | Ontology `extends` chain resolution, of any depth, the entity types and relationships a chain defines, and a check of an entity block against its type, and the check of a record against the ontology that it names (`OntologyCheck`) |
| [`mif-resolve`](crates/mif-resolve) | library | Resolution of `urn:mif:` identifiers, of concepts and of entities, to their records, with checks against an ontology, and the check of a set of records (`RecordSetCheck`) |
| [`mif-problem`](crates/mif-problem) | library | RFC 9457 Problem Details error envelopes |
| [`mif-frontmatter`](crates/mif-frontmatter) | library | Markdown frontmatter <-> JSON-LD lossless round-trip |
| [`mif-embed`](crates/mif-embed) | library | Local sentence-embedding inference |
| [`mif-store`](crates/mif-store) | library | `SQLite` vector store for document embeddings |
| [`mif-cli`](crates/mif-cli) | binary | Command-line interface (`validate`, `resolve`, `ontology resolve`, `ontology check`, `ingest`, `search`, `get-passage`, `find-similar`, `corpus-stats`, `remove`, `prune`, `roundtrip`, `emit-jsonld`, `emit-markdown`) |
| [`mif-mcp`](crates/mif-mcp) | binary | MCP server exposing most of the same operations as tools (not `prune`), whole-directory validation and ingestion as tasks, and the mif-docs skills |
| [`mif-retrieval-cli`](crates/mif-retrieval-cli) | binary | The program `mif-retrieval`: searches a folder of MIF documents by words and by meaning, answers questions from the graph of their relationships, and serves both to an agent over MCP |

`mif-retrieval` has libraries of its own, `mif-retrieval-*`. They are parts of the program, and
not an interface to build on.
`mif-cli` offers the same commands, as `mif-cli retrieval <command>`,
[when it is built with the feature `retrieval`](docs/retrieval/how-to/build-mif-cli-with-retrieval.md).
See the [documentation of `mif-retrieval`](docs/retrieval/index.md).

`mif-rh`, `mif-rh-cli`, and `mif-rh-mcp`, the research-harness engine, are retired. Version
0.19.1 is their last release: it stays on crates.io and gets no more fixes
([ADR-026](docs/adr/ADR-026-retire-the-mif-rh-crates.md)).

## MIF specification compatibility

`mif-schema` vendors the canonical MIF JSON Schemas from one MIF release,
exposed as `mif_schema::MIF_SPEC_VERSION` and recorded with sha256s in
[`crates/mif-schema/src/schemas/VENDOR.json`](crates/mif-schema/src/schemas/VENDOR.json).
CI's `schema-drift` job (`just schema-drift` locally) checks the vendored
files against that release's immutable mirror at
`https://mif-spec.dev/schema/<version>/`.

| mif-rs | MIF specification | Notes |
|---|---|---|
| 0.22.0 | 1.8.0 | `mif-resolve` finds the record that a `urn:mif:` identifier names, a concept or an entity, and `mif-cli`, `mif-mcp`, and `mif-retrieval` resolve through it. `mif-cli ontology check` checks records against the ontologies that they name, and so do `ingest` and the tools of `mif-mcp` when they are given a folder of ontologies. An ontology can give the ordinary words for a relationship, and a search reads them. **Breaking:** `mif-core` no longer has `BundleLinks` and `Resolution`; `OntologyError` has new variants; `mif-retrieval index` upgrades an index to version 3, which 0.21.0 cannot read; `check_document_set` no longer looks for a path target without a leading `/` from the root of the bundle; an `OntologyDefinition` that is built field by field needs two more fields. The [changelog](CHANGELOG.md) has the full list |
| 0.21.0 | 1.6.0 | The program `mif-retrieval` is part of this workspace, and `mif-cli` offers its commands when it is built with the feature `retrieval`. A panic no longer ends the `mif-mcp` server, and `mif-cli` ends with exit code 101 after one. `mif-core` no longer calls a `urn:mif:bundle:` identifier malformed |
| 0.20.0 | 1.6.0 | `mif-rh`, `mif-rh-cli` and `mif-rh-mcp` are retired. **Breaking:** `check_document_set` takes a path target from the root of the bundle, so a set that was complete by a looser match is so no longer; `mif-mcp` refuses to write, or to ingest without a named store, while the project folder is the root of the file system; `mif_store::StoreError` is `non_exhaustive`. A command that reads never creates a store, and `mif-cli prune` removes only documents that are gone |
| 0.19.1 | 1.6.0 | `mif-schema` checks a field's `format` (`date-time`, `date`, `uri`) as well as its type, so `invalidatedAtTime: yesterday` is invalid; a date alone is accepted in a `date-time` field. The help and documentation no longer say an `extends` chain has three tiers. |
| 0.19.0 | 1.6.0 | Links between bundles: `mif-core` resolves a `urn:mif:<uuid>` target in the bundles a bundle declares under `linked_bundles`, `mif-cli validate` adds `--resolve`, and `mif-mcp`'s `check_document_set` adds `resolve_links`; the vendored schemas carry the `provenance.wasRevisionOf` and `invalidatedAtTime` fields |
| 0.18.1 | 1.5.0 | A markdown document saved with Windows (`\r\n`) line endings or a byte order mark is read as the same document saved with `\n`; `mif-frontmatter` adds `normalize_text` |
| 0.18.0 | 1.5.0 | `mif-mcp` adds a document-set graph view and a search explorer view, marks problems as errors, refuses unknown arguments, names similar documents, and serves the mif-docs-plugin v0.12.0 skills |
| 0.17.0 | 1.5.0 | `mif-mcp` serves the mif-docs skills, runs whole-directory jobs as tasks, serves a corpus report view, and works on a project folder named with `--project` or `MIF_PROJECT_DIR`; a tool that writes refuses a path outside it |
| 0.16.0 | 1.5.0 | Vector stores and models are kept in the XDG folders; without `--db-path` the store is no longer `.mif/vectors.db` |
| 0.15.0 | 1.5.0 | An ontology reference's `version` may be the literal `latest`, the version of the definition loaded for that id; `mif-core` adds `OntologyReference::resolved_version` and `agrees_with` |
| 0.14.0 | 1.4.2 | No schema change; `mif-ontology` returns the entity types and relationships an `extends` chain defines and checks an entity block against its type, and its loaders refuse a duplicate entity type name and a duplicate ontology id (breaking: four new `OntologyError` variants, and `load_corpus_from_dir` is stricter) |
| 0.13.0 | 1.4.2 | No schema change; `search` ranks in hybrid mode by default (semantic plus exact terms), a match carries the passage that matched, and `get-passage` fetches one section (re-ingest to get passage text, types, and sections; `--mode semantic` gives the 0.12.0 ranking) |
| 0.12.0 | 1.4.2 | No schema change; documents are embedded as passages and `search` ranks each document by its best-matching passage (re-ingest to get the new ranking) |
| 0.11.0 | 1.4.2 | No schema change; `ingest` reports the embedding model, revision, and normalization |
| 0.10.0 | 1.4.2 | Concept `@id` must be `urn:mif:<uuid>`; `memoryType` alone satisfies the type check (rules introduced in MIF 1.4.0) |
| 0.6.0 – 0.9.0 | 1.2.0 – 1.3.0 | Vendored schemas are byte-identical across these MIF releases |

## Installation

The tools, with Rust 1.95 or later and a C compiler:

```bash
cargo install --locked mif-cli mif-mcp mif-retrieval-cli
```

The crate `mif-retrieval-cli` installs the program `mif-retrieval`.

Without Rust, take a ready-made binary for Linux, macOS, or Windows from a
[GitHub Release](docs/distribution/PACKAGE-MANAGERS.md#from-a-github-release), or
run a [container image](docs/distribution/DOCKER-REGISTRIES.md).

The libraries, in a Rust project:

```bash
cargo add mif-core mif-schema mif-ontology mif-resolve mif-problem mif-frontmatter mif-embed mif-store
```

## Quick start

A MIF document is a markdown file that opens with at least an `id` (a UUID), a
`type` (`semantic`, `episodic`, or `procedural`), and the date it was `created`.
Save this as `cats.md`. For a document of your own, `uuidgen` prints a new `id`:

```markdown
---
id: 3f0b6c1e-8a52-4d7b-9c1f-2e6a4b5d7c80
type: semantic
created: 2026-12-27T00:00:00Z
title: Cats
---

# Cats

A cat is a small furry animal that people keep as a pet.
```

Check it, store it, and find it by meaning:

```console
$ mif-cli validate cats.md
cats.md: valid
$ mif-cli ingest cats.md
cats.md: lint=ok validate=ok roundtrip=lossless ... stored=true (id=urn:mif:3f0b6c1e-..., db=...)
$ mif-cli search "a furry pet"
0.032787  urn:mif:3f0b6c1e-8a52-4d7b-9c1f-2e6a4b5d7c80
```

The first `ingest` or `search` downloads the embedding model once, from
`huggingface.co`. After that, everything runs offline.

Next: every command in the [`mif-cli` README](crates/mif-cli/README.md), or give
the same operations to an AI agent with [`mif-mcp`](crates/mif-mcp/README.md). An
error names a page in the [error reference](https://mif-spec.dev/mif-rs/references/errors/).

### From Rust

```rust
let document: serde_json::Value = serde_json::from_str(&contents)?;
mif_schema::validate_document(&document)?;
```

This takes a document's JSON-LD form. `mif_frontmatter::md_to_jsonld` makes it from markdown.

### Folders

What the tools keep for a user is in the folders of the [XDG Base Directory
Specification](https://specifications.freedesktop.org/basedir-spec/latest/), on
every platform. `$XDG_CONFIG_HOME/mif/config.toml` overrides the defaults, and
the command line overrides both.

| In `config.toml` | Argument | Default | Holds |
| --- | --- | --- | --- |
| `data_dir` | `--data-dir` | `$XDG_DATA_HOME/mif` | `stores/<folder>-<digest>/vectors.db`, one vector store for each project folder |
| `cache_dir` | `--cache-dir` | `$XDG_CACHE_HOME/mif` | `models/`, the downloaded models |

To use one store wherever you are, name its file: `--db-path` for `mif-cli`, or
`db_path` in a call to `mif-mcp`.

Unless set, `$XDG_CONFIG_HOME` is `~/.config`, `$XDG_DATA_HOME` is
`~/.local/share`, and `$XDG_CACHE_HOME` is `~/.cache`. A relative path in
`config.toml` is relative to its folder, and `~` is the home folder. Any other
setting in the file is an error, so a misspelled one is not missed. For `mif-cli`,
the project is the current directory; `mif-mcp` can be
[given one](crates/mif-mcp/README.md#the-project-folder).
Files that belong to a project are not affected.

## Development

[`just`](https://github.com/casey/just) is the local task runner. Run `just` to list all recipes.
Run `lefthook install` once after cloning to set up local git hooks. They check
the formatting when you commit, and run the main checks when you push.

```bash
just check            # The main checks (fmt + clippy + test + doc + deny)
just build            # Debug build (workspace)
just test             # All tests
```

<details>
<summary>Raw cargo equivalents</summary>

```bash
cargo build --workspace
cargo test --workspace --all-features
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
cargo doc --workspace --no-deps --all-features
cargo deny check
```

</details>

## CI/CD and releases

A pull request runs formatting, lint, the tests on Linux, and the supply-chain
checks (`pipeline.yml`). The pull request of a release runs the full checks and
builds the images. The org's SAST/SCA/Trivy scans and Scorecard run every week
(`quality-gates.yml`), and a release runs its own scans.
Releases are tag-triggered (`release.yml`, `publish.yml`) and produce SLSA-attested, multi-platform binaries
for `mif-cli`, `mif-mcp`, and `mif-retrieval`, plus crates.io publication via Trusted
Publishing. See [`docs/runbooks/RELEASING.md`](docs/runbooks/RELEASING.md)
for the full procedure and [`SECURITY.md`](SECURITY.md#verifying-release-artifacts)
for artifact verification commands.

See [`AGENTS.md`](AGENTS.md) for the development conventions (linting, error
handling, testing).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for development setup and coding
standards. Please also review [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md),
[SECURITY.md](SECURITY.md), and [GOVERNANCE.md](GOVERNANCE.md).

## MSRV policy

The Minimum Supported Rust Version (MSRV) is **1.95**. Raising the MSRV is a
minor breaking change.

## License

MIT — see [LICENSE](LICENSE).
