---
# Diátaxis: Explanation
title: "mif-mcp Serves the mif-docs Skills and Runs Batch Jobs as Tasks"
description: "Deliver the mif-docs document-genre skills from mif-mcp over the MCP skills extension, embedded from one pinned mif-docs-plugin release, and run whole-directory validation and ingestion as MCP tasks for clients that support them."
type: adr
conceptType: semantic
x-ontology:
  id: mif-docs
  version: "1.0.0"
  entity_type: decision-record
category: architecture
tags:
  - adr
  - mcp
  - skills
  - tasks
  - architecture
status: accepted
created: 2026-12-17
updated: 2026-12-27
author: zircote
project: mif-rs
audience:
  - developers
  - architects
related:
  - ADR-006-vendor-json-schema-at-compile-time.md
  - ADR-020-mif-rh-mcp-stdio-only-transport.md
  - ADR-023-xdg-folders-for-user-files.md
---

# ADR-024: mif-mcp Serves the mif-docs Skills and Runs Batch Jobs as Tasks

## Status

Accepted

Amended by [ADR-025: mif-mcp Serves Interactive Views as MCP
Apps](https://modeled-information-format.github.io/mif-rs/adr/adr-025-mif-mcp-serves-interactive-views/):
`--no-skills` alone no longer stops the server from declaring `resources`.

## Context

### Background and Problem Statement

The mif-docs skills (one skill per document genre, over a MIF Level-1 floor)
reach a model only through the `mif-docs` plugin. A client that does not
load that plugin has `mif-mcp`'s tools to validate and search MIF documents
and nothing that says how to write one.

Two MCP extensions now cover the gap. Skills over MCP
(`io.modelcontextprotocol/skills`, SEP-2640) lets a server list skills and
serve their files as resources, each with a sha256 digest. Tasks
(`io.modelcontextprotocol/tasks`, SEP-2663) lets a `tools/call` answer with a
task the client polls and may cancel. `rmcp` 3.13 implements both: a
`SkillCatalog` that serves a directory tree, and a `TaskManager`.

`mif-mcp` also had no way to work through a directory: validating or
ingesting a corpus took one tool call per document, and each ingest loaded
the embedding model again.

### Current Limitations

1. **The skills are tied to one client.** Nothing delivers them over MCP.
2. **A corpus is one call per file.** A long ingest is a long series of
   blocking calls, with no progress and no way to stop it.
3. **The server has no model.** It cannot write a document, so a document
   set cannot be orchestrated on the server: the client's model writes each
   member.

## Decision Drivers

- One server for a client to install: the tools that check a document sit
  beside the skills that say how to write it.
- What is served is reproducible: a release serves the same bytes everywhere.
- A client without either extension loses nothing it has today.
- No network at run time, as [ADR-006](https://modeled-information-format.github.io/mif-rs/adr/adr-006-vendor-json-schema-at-compile-time/) holds for the schemas.

## Considered Options

### Option 1: Extend mif-mcp, embedding a pinned release of the skills (chosen)

The skills of one `mif-docs-plugin` tag are vendored under
`crates/mif-mcp/skills/` with a lock file, embedded by a build script, and
served by `rmcp`'s catalog. `--skills-dir` serves a directory in their place.
Risk: the served skills lag the plugin until the pin moves.

### Option 2: A TypeScript server inside mif-docs-plugin

Keeps the skills and their server in one repository. Risk: a second MCP
server to install and release, apart from the tools the skills need, on an
SDK with no skills helper found at the time of writing.

### Option 3: Serve whatever directory the server is pointed at, with nothing embedded

No coupling between the two repositories' releases. Risk: the server
delivers nothing unless the plugin is already installed, which is the case
the extension exists to remove.

## Decision

`mif-mcp` declares the skills extension, with directory reads, and the tasks
extension.

**Skills.** `just vendor-skills <tag>` copies a `mif-docs-plugin` release's
`skills/` into `crates/mif-mcp/skills/` and writes `VENDOR.json`: the tag,
its commit, and every file's sha256. Each skill's `evals/` folder is left
out, as it tests the skill and is no part of using it. Four skills are left
out because they run the plugin's node scripts and have no equivalent here:
`audit-docs`, `mif-provenance`, `mif-to-pdf`, `svg-charts`. `build.rs` embeds
exactly the files the lock file names. At startup the embedded files are
written to a temporary folder, loaded into the catalog, which keeps their
bytes, and the folder is removed. `--skills-dir DIR` serves `DIR` instead;
`--no-skills` declares neither the extension nor `resources`.

The pin moves with every `mif-docs-plugin` release: that release opens the
pull request here, and a release of this workspace follows it.

**Tasks.** `validate_mif_corpus` and `ingest_mif_corpus` walk a directory as
`mif-cli ingest` does. A client that declares the tasks extension gets a
task: its status message reports progress, `tasks/cancel` stops it before
the next document, and its result is the report. Any other client gets the
same report from the call itself. Tasks are held in memory and do not
outlive the server. A report is at most 25,000 characters: failures past
that are counted, not listed.

**Writes.** `ingest_mif_corpus` writes the store by default, as
`ingest_mif_document` does, and appends one line per document to
`audit.log` in the data folder: the time, the client, the action, the
document, the store, and the outcome. A document that `changed_only` leaves
alone gets no line.

**Document sets.** `check_document_set` is a plain tool: it says whether
every `relationships[]` target of a set is a member of it. A document-set
run is not a task, because the server cannot write the members.

**Transport** stays stdio only.

## Consequences

### Positive

- A client that supports the skills extension gets 43 skills from the server
  it already runs for validation and search.
- A corpus is one call, the model is loaded once, and a client that supports
  tasks sees progress and can stop the job.
- Clients that support neither extension see three more tools and no other
  change.

### Negative

- The crate and the binary grow by about 1 MB of markdown.
- `rmcp`'s `skills-fs` feature adds `cap-std`, `cap-fs-ext` and `yaml_serde`
  to the dependency graph.
- Nothing enforces that a document written from a served skill is valid: the
  plugin's fail-closed guard is a Claude Code hook with no MCP equivalent.
  The server's instructions tell the model to call `validate_mif_document`.
- A task is lost if the server stops; the job is run again.

### Neutral

- At the time of writing no Claude client is listed as supporting either
  extension; the first clients listed for skills are ChatGPT, Cherry Studio,
  fast-agent and Microsoft Agent Framework.
- The plugin stays the source of the skills and the route for a client that loads plugins.

## Decision Outcome

Met when `crates/mif-mcp/tests/skills_and_tasks.rs` holds, over the protocol,
that the built-in skills are listed and read, that `--no-skills` and
`--skills-dir` do what they say, and that a batch tool answers with a task
only for a client that declares tasks; and when the `vendored_skills` tests
in `crates/mif-mcp/src/skills.rs` hold the lock file's digests.

## Related Decisions

- [ADR-006: Vendor JSON Schema at Compile Time](https://modeled-information-format.github.io/mif-rs/adr/adr-006-vendor-json-schema-at-compile-time/) — the same vendor-and-pin pattern.
- [ADR-020: mif-rh-mcp Speaks stdio-Only MCP Transport](https://modeled-information-format.github.io/mif-rs/adr/adr-020-mif-rh-mcp-stdio-only-transport/) — the transport both servers keep.
- [ADR-023: XDG Folders for a User's Files](https://modeled-information-format.github.io/mif-rs/adr/adr-023-xdg-folders-for-user-files/) — where the audit log is kept.

## Links

- [Skills over MCP](https://modelcontextprotocol.io/extensions/skills/overview)
- [MCP Tasks](https://modelcontextprotocol.io/extensions/tasks/overview)
- [mif-docs-plugin](https://github.com/modeled-information-format/mif-docs-plugin)

## Audit

### 2026-12-17

**Status:** Compliant

**Findings:**

| Finding | Files | Lines | Assessment |
| --- | --- | --- | --- |
| The lock file pins what is embedded | crates/mif-mcp/skills/VENDOR.json, crates/mif-mcp/build.rs | `files` | compliant |
| Skills are served by the SDK's catalog | crates/mif-mcp/src/skills.rs, crates/mif-mcp/src/server.rs | `load`, `Server` | compliant |
| A task is returned only to a client that declares tasks | crates/mif-mcp/src/server.rs | `call_tool` | compliant |
| Batch writes are logged | crates/mif-mcp/src/audit.rs, crates/mif-mcp/src/batch.rs | `AuditLog`, `ingest` | compliant |

**Action Required:** None.

### 2026-12-18

**Status:** Compliant

**Findings:**

| Finding | Files | Lines | Assessment |
| --- | --- | --- | --- |
| `audit-docs`, `mif-provenance` and `mif-to-pdf` are named as excluded and are not served | crates/mif-mcp/skills/VENDOR.json, crates/mif-mcp/vendor-skills.sh | `excluded` | accepted |

**Summary:** The owner decided on 2026-12-18 that these three skills stay
plugin-only, because they depend on the mif-docs plugin's Node scripts. Their
absence from `mif-mcp` is the decision, not work left to do. `svg-charts`
remains excluded for the reason this record gives.

### 2026-12-24

**Status:** Compliant

**Findings:**

| Finding | Files | Lines | Assessment |
| --- | --- | --- | --- |
| The Context and the Neutral consequences no longer present the mif-docs plugin as serving Claude Code alone | docs/adr/ADR-024-mif-mcp-serves-skills-and-tasks.md | Background and Problem Statement, Neutral | accepted |

**Summary:** The wording about which clients the mif-docs plugin serves changed on
2026-12-24 with the owner's approval: "the `mif-docs` Claude Code plugin"
became "the `mif-docs` plugin", and "the route for Claude Code" became "the
route for a client that loads plugins". The decision did not change.

**Action Required:** None.

### 2026-12-26

**Status:** Compliant

**Findings:**

| Finding | Files | Lines | Assessment |
| --- | --- | --- | --- |
| Each line of the audit log names the store | crates/mif-mcp/src/audit.rs, docs/adr/ADR-024-mif-mcp-serves-skills-and-tasks.md | `AuditLog`, Writes | compliant |
| A document that `changed_only` leaves alone gets no line, since nothing is written | crates/mif-mcp/src/batch.rs, docs/adr/ADR-024-mif-mcp-serves-skills-and-tasks.md | Writes | compliant |

**Summary:** The list of what a line of `audit.log` holds now has "the
store", because one log is kept for every project. The decision did not
change.

**Action Required:** None.

### 2026-12-27

**Status:** Compliant

**Findings:**

| Finding | Files | Lines | Assessment |
| --- | --- | --- | --- |
| With `--no-skills`, the server still declares `resources` while views are on | crates/mif-mcp/src/server.rs | - | accepted, by ADR-025 |
| A scheduled workflow looks for a new release of the skills every Tuesday | .github/workflows/vendor-skills.yml | `schedule` | accepted |

**Summary:** The Status section now names the record that amends this one. A release of
the `mif-docs` plugin does not start the update here: the workflow looks for one
every Tuesday, or at once when it is started by hand.

**Action Required:** None.
