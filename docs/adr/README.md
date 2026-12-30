---
id: cbf66e8e-343d-4866-aa32-eac9fce7470c
type: procedural
created: '2026-07-02T00:00:00Z'
modified: '2026-12-27T00:00:00Z'
namespace: how-to/process
title: How to Propose, Accept, Supersede, or Deprecate an ADR
tags:
  - how-to
  - process
  - adr
temporal:
  '@type': TemporalMetadata
  validFrom: '2026-07-02T00:00:00Z'
  recordedAt: '2026-07-02T00:00:00Z'
  ttl: P1Y
relationships:
  - type: relates-to
    target: ADR-001-use-architectural-decision-records.md
ontology:
  '@type': OntologyReference
  id: mif-docs
  version: 1.0.0
  uri: https://mif-spec.dev/ontologies/mif-docs
entity:
  name: Manage the mif-rs ADR Lifecycle
  entity_type: how-to-guide
sidebar:
  hidden: true
---

# How to Propose, Accept, Supersede, or Deprecate an ADR

Manage an Architectural Decision Record's lifecycle in `mif-rs`, from first
draft through to acceptance or eventual supersession.

## Prerequisites

- A change with real, considered alternatives — not a task or a requirement
  (see [ADR-001](https://modeled-information-format.github.io/mif-rs/adr/adr-001-use-architectural-decision-records/)).
- Familiarity with the Structured MADR format this repository uses (via the
  `mif-docs:adr` skill), not plain MADR.

## Propose a new ADR

1. Create a new file in `docs/adr/` named `ADR-NNN-title-with-dashes.md`,
   using the next sequential three-digit number.
2. Author it with the `mif-docs:adr` skill so it carries the required
   Structured MADR sections and MIF frontmatter.
3. Set `status: proposed` in the frontmatter.
4. Open a pull request.

## Accept an ADR

1. After discussion and approval on the pull request, change `status` to
   `accepted`.
2. Merge the pull request.

## Amend an ADR

Use this when a new decision changes one part of an earlier one, and the rest
stands.

1. Create a new ADR (per "Propose a new ADR" above). In its `## Status`, write
   `Accepted. Amends`, with a link to the earlier ADR and what changes.
2. In the earlier ADR's `## Status`, add `Amended by`, with a link to the new
   one. Its `status` stays `accepted`.
3. Add a dated entry to the earlier ADR's `## Audit` section.
4. Say so in the index below.

## Supersede an ADR

1. Create a new ADR (per "Propose a new ADR" above) that documents the
   replacement decision.
2. In the old ADR's frontmatter, set `status: superseded` and add a
   `relationships` entry of type `superseded-by` pointing at the new ADR.
3. Set the new ADR's `status` to `accepted` once approved.

## Deprecate an ADR

1. If a decision is no longer relevant but has no direct replacement, set
   `status: deprecated` in its frontmatter.
2. Add a note in the ADR's `## Audit` section explaining why.

An accepted ADR's outcome is never edited in place — a changed decision gets
a new ADR that supersedes or amends it instead. When a fact in an ADR is out of
date, add a dated entry to its `## Audit` section, and leave the text as it is.

## Record names

A record is named `docs/adr/ADR-NNN-title-with-dashes.md`. `NNN` is three
digits, in sequence from `001`. The record's heading opens with the same
identifier: `# ADR-027: Title`. Write `ADR-027` when referring to it.

The records were renamed on 2026-12-24, from `NNNN-title.md` to
`ADR-NNN-title.md`, to follow the org
[style guide](https://github.com/modeled-information-format/.github/blob/main/STYLE-GUIDE.md).
Each record kept its number: `0015` became `ADR-015`. A dated entry in a
record's `## Audit` section was not rewritten. It names a record as it was
named on the day of the audit, so an entry dated before the rename cites
`ADR-0015` and `docs/adr/0015-local-embeddings-sqlite-vector-store.md`. Do
not rewrite those entries. An entry audited after the rename uses the new
names.

## ADR Index

A record without a note is accepted and in force.

- [ADR-001](https://modeled-information-format.github.io/mif-rs/adr/adr-001-use-architectural-decision-records/) — Use Architectural Decision Records
- [ADR-002](https://modeled-information-format.github.io/mif-rs/adr/adr-002-documentation-directory-structure/) — Documentation Directory Structure
- [ADR-003](https://modeled-information-format.github.io/mif-rs/adr/adr-003-virtual-cargo-workspace/) — Virtual Cargo Workspace, Not a Root Package
- [ADR-004](https://modeled-information-format.github.io/mif-rs/adr/adr-004-libraries-never-depend-on-binaries/) — Library Crates Never Depend on the Binary Crates (amended by ADR-027)
- [ADR-005](https://modeled-information-format.github.io/mif-rs/adr/adr-005-per-crate-thiserror-error-enums/) — Per-Crate thiserror Error Enums, No Shared Top-Level Error Type
- [ADR-006](https://modeled-information-format.github.io/mif-rs/adr/adr-006-vendor-json-schema-at-compile-time/) — Vendor the Canonical JSON Schema at Compile Time, Not Fetch at Validate Time
- [ADR-007](https://modeled-information-format.github.io/mif-rs/adr/adr-007-generic-frontmatter-passthrough/) — Generic Frontmatter Pass-Through, Not a Curated Field List
- [ADR-008](https://modeled-information-format.github.io/mif-rs/adr/adr-008-hand-written-core-types-not-codegen/) — Hand-Written Core Types, Not Schema-to-Rust Codegen
- [ADR-009](https://modeled-information-format.github.io/mif-rs/adr/adr-009-pedantic-clippy-lint-groups/) — Pedantic, Nursery, and Cargo Clippy Lint Groups, Workspace-Wide
- [ADR-010](https://modeled-information-format.github.io/mif-rs/adr/adr-010-release-profile-panic-abort/) — Release Profile: `panic = "abort"`, strip, and Thin LTO (release builds now unwind: amended by ADR-027)
- [ADR-011](https://modeled-information-format.github.io/mif-rs/adr/adr-011-ban-openssl-and-atty/) — Ban openssl and atty; Use rustls and std::io::IsTerminal
- [ADR-012](https://modeled-information-format.github.io/mif-rs/adr/adr-012-cargo-chef-docker-layer-caching/) — cargo-chef Multi-Stage Docker Build for Dependency-Layer Caching
- [ADR-013](https://modeled-information-format.github.io/mif-rs/adr/adr-013-chainguard-glibc-dynamic-container-base/) — Chainguard glibc-dynamic as the Container Runtime Base, Superseding distroless/cc-debian12
- [ADR-014](https://modeled-information-format.github.io/mif-rs/adr/adr-014-ghcr-package-visibility-manual-process/) — GHCR Package Visibility: Manual, Not Automated
- [ADR-015](https://modeled-information-format.github.io/mif-rs/adr/adr-015-local-embeddings-sqlite-vector-store/) — Local Embeddings and a SQLite Brute-Force Vector Store (amended by ADR-021 and ADR-023)
- [ADR-016](https://modeled-information-format.github.io/mif-rs/adr/adr-016-lefthook-ci-parity-git-hooks/) — Lefthook Git Hooks: Fast Pre-Commit, Full CI-Parity Pre-Push
- [ADR-017](https://modeled-information-format.github.io/mif-rs/adr/adr-017-rfc9457-error-uri-hosted-on-pages/) — RFC 9457 Error-Type URIs Hosted on This Repository's Own GitHub Pages Site (slugs are now unique in the workspace: see its audit of 2026-12-27)
- [ADR-018](https://modeled-information-format.github.io/mif-rs/adr/adr-018-rustdoc-and-starlight-unified-pages-deployment/) — Publish rustdoc Alongside the Starlight Site in One Pages Deployment
- [ADR-019](https://modeled-information-format.github.io/mif-rs/adr/adr-019-mif-rh-crates-in-mif-rs-workspace/) — Ship the Research-Harness Ontology Engine as mif-rh Crates Inside the mif-rs Workspace (**superseded** by ADR-026)
- [ADR-020](https://modeled-information-format.github.io/mif-rs/adr/adr-020-mif-rh-mcp-stdio-only-transport/) — mif-rh-mcp Speaks stdio-Only MCP Transport (**deprecated**: see ADR-026)
- [ADR-021](https://modeled-information-format.github.io/mif-rs/adr/adr-021-passage-level-embedding-and-search/) — Passage-Level Embedding and Best-Passage Search (amended by ADR-022)
- [ADR-022](https://modeled-information-format.github.io/mif-rs/adr/adr-022-hybrid-search-and-stored-passage-text/) — Hybrid Search and Stored Passage Text
- [ADR-023](https://modeled-information-format.github.io/mif-rs/adr/adr-023-xdg-folders-for-user-files/) — XDG Folders for a User's Files (amended by ADR-027)
- [ADR-024](https://modeled-information-format.github.io/mif-rs/adr/adr-024-mif-mcp-serves-skills-and-tasks/) — mif-mcp Serves the mif-docs Skills and Runs Batch Jobs as Tasks (amended by ADR-025)
- [ADR-025](https://modeled-information-format.github.io/mif-rs/adr/adr-025-mif-mcp-serves-interactive-views/) — mif-mcp Serves Interactive Views as MCP Apps
- [ADR-026](https://modeled-information-format.github.io/mif-rs/adr/adr-026-retire-the-mif-rh-crates/) — Retire the mif-rh Crates
- [ADR-027](https://modeled-information-format.github.io/mif-rs/adr/adr-027-merge-mif-retrieval-into-mif-rs/) — Merge mif-retrieval into the mif-rs Workspace (amended by ADR-028)
- [ADR-028](https://modeled-information-format.github.io/mif-rs/adr/adr-028-publish-the-mif-retrieval-program/) — Publish the mif-retrieval Program on crates.io
- [ADR-029](https://modeled-information-format.github.io/mif-rs/adr/adr-029-check-records-against-their-ontology-in-the-libraries/) — Check Records Against Their Ontology in the Libraries (proposed)
- [ADR-030](https://modeled-information-format.github.io/mif-rs/adr/adr-030-resolve-identifiers-in-one-crate/) — Resolve MIF Identifiers in One Crate
