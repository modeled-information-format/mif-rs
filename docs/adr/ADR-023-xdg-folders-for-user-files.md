---
# Diátaxis: Explanation
title: "XDG Folders for a User's Files"
description: "Keep a user's vector stores and downloaded models in the XDG base folders on every platform, overridden by a configuration file and then by the command line, in place of a store inside each project and the platform's cache folder."
type: adr
conceptType: semantic
x-ontology:
  id: mif-docs
  version: "1.0.0"
  entity_type: decision-record
category: architecture
tags:
  - adr
  - configuration
  - vector-store
  - architecture
status: accepted
created: 2026-12-16
updated: 2026-12-28
author: zircote
project: mif-rs
audience:
  - developers
  - architects
related:
  - ADR-015-local-embeddings-sqlite-vector-store.md
  - ADR-004-libraries-never-depend-on-binaries.md
---

# ADR-023: XDG Folders for a User's Files

## Status

Accepted. Amends [ADR-015](https://modeled-information-format.github.io/mif-rs/adr/adr-015-local-embeddings-sqlite-vector-store/) on
where the store and the model are kept.

Amended by [ADR-027: Merge mif-retrieval into the mif-rs
Workspace](https://modeled-information-format.github.io/mif-rs/adr/adr-027-merge-mif-retrieval-into-mif-rs/)
(proposed), which adds a second set of folders: retrieval keeps its index and its
configuration in its own `mif-retrieval` folders.

## Context

### Background and Problem Statement

The tools chose folders in two ways. `mif-cli` and `mif-mcp` kept a store in
the project, at `.mif/vectors.db`, where it had to be left out of version
control. `mif-embed` kept the model in the platform's cache folder, which is a
different place on each platform and could not be set on macOS.

## Decision Drivers

- One rule for every MIF tool, which a user can learn once and change.
- A derived file does not belong among a project's sources.

## Considered Options

### Option 1: Always the XDG folders (chosen)

One place, whatever a project holds. A store of an earlier release is no
longer found without `--db-path`.

### Option 2: Keep an existing `.mif/vectors.db`, and use XDG otherwise

Nothing to ingest again, but two places stay in use, and which one applies
depends on what is in the folder.

## Decision

`mif_core::Folders` is the only place that chooses a folder. Defaults follow
the XDG Base Directory Specification on every platform, macOS and Windows
included. `$XDG_CONFIG_HOME/mif/config.toml` overrides them, and the command
line overrides both. A project's default store is named after its folder and a
digest of its path. Files that belong to a project, such as a research
harness's `reports/`, stay in the project.

## Consequences

### Positive

- Every tool follows one rule, and nothing is written into a project.
- A new default store is in a folder that only its user can read. On Windows
  that rests on the permissions of the folder it is created in.

### Negative

- Documents have to be ingested again, or the old store named. Until the new
  store exists, a command that reads the store stops with a problem that names
  both. While the old one is there, ingesting and `corpus-stats` say that it is
  not used.
- A program started in the root of a file system has no default store.
- On macOS and Windows the model is downloaded once more.
- Moving a project's folder gives it a new, empty store.

### Neutral

- Nothing changes for a call that passes `--db-path`.

## Decision Outcome

Met when the tests in `crates/mif-core/src/folders.rs` hold the order of
precedence, and `the_default_store_is_in_the_data_folder` in
`crates/mif-cli/tests/exit_codes.rs` holds it for the program.

## Related Decisions

- [ADR-015: Local Embeddings and a SQLite Brute-Force Vector Store](https://modeled-information-format.github.io/mif-rs/adr/adr-015-local-embeddings-sqlite-vector-store/) — amended by this ADR.
- [ADR-004: Libraries Never Depend on Binaries](https://modeled-information-format.github.io/mif-rs/adr/adr-004-libraries-never-depend-on-binaries/) — why the rule is in `mif-core`.

## Links

- [XDG Base Directory Specification](https://specifications.freedesktop.org/basedir-spec/latest/)

## Audit

### 2026-12-16

**Status:** Compliant

**Findings:**

| Finding | Files | Lines | Assessment |
| --- | --- | --- | --- |
| One module chooses the folders | crates/mif-core/src/folders.rs | `Folders` | compliant |
| The programs set it from their arguments | crates/mif-cli/src/main.rs, crates/mif-mcp/src/main.rs, crates/mif-rh-cli/src/main.rs, crates/mif-rh-mcp/src/main.rs | `set_folder_arguments` | compliant |

**Action Required:** None.

### 2026-12-28

**Status:** Compliant

**Findings:**

| Finding | Files | Lines | Assessment |
| --- | --- | --- | --- |
| ADR-027 would add folders that `mif_core::Folders` does not choose | crates/mif-core/src/folders.rs | `Folders` | pending, by ADR-027 |

**Summary:** The record holds today. Retrieval follows the same XDG rules under its own name,
and keeps its downloaded models where `mif_core::Folders` says.

**Action Required:** None until ADR-027 is accepted.
