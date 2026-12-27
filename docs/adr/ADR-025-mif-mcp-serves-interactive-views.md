---
# Diátaxis: Explanation
title: "mif-mcp Serves Interactive Views as MCP Apps"
description: "Serve one self-contained page from mif-mcp as an MCP App that draws a tool's result, built from TypeScript to a committed file the binary embeds, with every tool still answering in text and no view able to call a tool that writes."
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
  - apps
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
  - ADR-024-mif-mcp-serves-skills-and-tasks.md
---

# ADR-025: mif-mcp Serves Interactive Views as MCP Apps

## Status

Accepted

Amends [ADR-024: mif-mcp Serves the mif-docs Skills and Runs Batch Jobs
as Tasks](https://modeled-information-format.github.io/mif-rs/adr/adr-024-mif-mcp-serves-skills-and-tasks/)
on one point: when `resources` is declared.

## Context

### Background and Problem Statement

`validate_mif_corpus` and `ingest_mif_corpus` answer with a report of up to
25,000 characters of JSON. A model reads that well. A person reading over
its shoulder does not: the failures that matter are in a long list, and
checking whether one is fixed means another turn of conversation.

The MCP Apps extension (`io.modelcontextprotocol/ui`) lets a server hand a
host an HTML page to show beside a tool's result. The page runs in a
sandbox, is told the tool's arguments and result, and may call the server's
tools through the host.

### Current Limitations

- A report can only be read as text, or as whatever the model says about it.
- `rmcp` 3.13 carries tool `_meta` and resources, and has no helper for
  Apps: the server side is written by hand.
- No Claude client is confirmed to show Apps, so a view can be an addition
  and never the only way to read a result.

## Decision Drivers

- A client without Apps must lose nothing.
- A click in a view must not change a file or the vector store.
- Building and installing the crate must not need Node.
- The page a user runs must be the page that was reviewed and tested.
- A view runs with text taken from documents, which is not trusted.

## Considered Options

### Option 1: One TypeScript page, bundled to a committed file the binary embeds (chosen)

The page is written in TypeScript with the official
`@modelcontextprotocol/ext-apps` package and bundled by Vite to a single
HTML file. The file is committed, and CI rebuilds it and fails on any
difference. **Risk: low.** The cost is a Node toolchain in one folder of a
Rust repository, used only to change the page.

### Option 2: Hand-written HTML and JavaScript, with no toolchain

One file speaking the `postMessage` protocol directly. **Risk: medium.** No
Node at all, at the price of owning the protocol's handshake, its version
negotiation, and every later change to it.

### Option 3: Build the page in `build.rs`

Run the bundler when the crate is built. **Risk: high.** `cargo install
mif-mcp` would need Node and network access, and what is embedded would
depend on the machine that built it.

## Decision

`mif-mcp` serves one page as the resource `ui://mif-mcp/app.html`, of type
`text/html;profile=mcp-app`.

- **One page, not one for each tool.** The page is about 290 KB, most of it
  the protocol package. It draws the result of whichever tool it was opened
  for, so more views add drawing code and not another copy of the package.
- **Built ahead, committed, embedded.** `crates/mif-mcp/ui/` holds the
  source and its lock file. `npm run build` writes `ui/dist/app.html`,
  `src/apps.rs` embeds it with `include_str!`, and the `views` job in CI
  rebuilds it and compares.
- **Text stays the answer.** A tool that has a view returns exactly what it
  returned before. The page parses that JSON text: no structured result is
  added, so the model and the view cannot be shown two versions.
- **Tools point at the view through `_meta`.** `validate_mif_corpus`,
  `ingest_mif_corpus`, `check_document_set`, `search_documents` and
  `find_similar_documents` carry `_meta.ui.resourceUri`, and the older
  `_meta["ui/resourceUri"]` key for hosts that read that.
- **A view may call only what reads.** Every tool that writes carries
  `_meta.ui.visibility: ["model"]`, which tells a host not to let a view
  call it. A test holds that this list is exactly the tools not annotated
  read-only. The page itself calls only tools that read:
  `validate_mif_document`, `get_job_progress`, `check_document_set`,
  `search_documents`, `find_similar_documents` and `get_passage`. The
  document-set picture is the one place a view shows more than the text
  the model was given: it reads the set again to get the links.
- **Progress through a tool of the view's own.** A view can call tools and
  nothing else, so it cannot poll a task. The server keeps each batch job's
  latest progress in memory, by tool, directory and store, and `get_job_progress`
  reads it. The tool carries `_meta.ui.visibility: ["app"]` and is listed
  only for a client that declares the extension: no model is offered it,
  and a client without Apps still sees fourteen tools.
- **The page asks for nothing.** It declares no network origins and no
  permissions, loads nothing from outside itself, and sets document text
  only as text.
- **The host's look.** The page takes the host's theme, style variables and
  fonts. MIF cyan and amber mark status and nothing else.
- **`--no-apps`** serves no view and leaves every tool's metadata as it was.
- **`resources` under `--no-skills`.** ADR-024 says `--no-skills` declares
  neither the skills extension nor `resources`. The view is a resource, so
  with views on `resources` is declared whether or not skills are served;
  `--no-skills --no-apps` declares neither, as before.
- **One job for a tool and directory.** Progress is kept by tool and
  directory. Two jobs running at once on the same directory with the same
  tool share one entry, and each view then shows the later of the two.

## Consequences

### Positive

- A person can read, filter and re-check a report without another turn.
- A client without Apps sees no difference.
- What ships is one reviewed file, byte for byte what CI built.

### Negative

- The binary grows by the size of the page.
- A change to the page needs Node, and a second commit of the built file.
- Keeping a view from the write tools depends on the host honoring
  `visibility`. The server does not know whether a call came from a view.

### Neutral

- The server does not declare the extension: a client does, and a host that
  supports Apps reads the tool metadata.
- The page is tested against a stand-in host. A real host is checked by
  hand, in VS Code Copilot.
- No host is known to support both Apps and Tasks, so progress in a view is
  tested only against the stand-in host.

## Decision Outcome

Met when `crates/mif-mcp/tests/skills_and_tasks.rs` holds, over the
protocol, that the view is listed and read with its type, that the batch
tools point at it, that the write tools are the model's alone, and that
`--no-apps` removes all of it; when the tests in `crates/mif-mcp/src/apps.rs`
hold that a view may call only tools that read; and when
`crates/mif-mcp/ui/tests/view.test.mjs` holds, in a browser, what the page
draws and which tools it calls.

## Related Decisions

- [ADR-006: Vendor JSON Schema at Compile Time](https://modeled-information-format.github.io/mif-rs/adr/adr-006-vendor-json-schema-at-compile-time/) — the same commit-and-compare pattern.
- [ADR-020: mif-rh-mcp Speaks stdio-Only MCP Transport](https://modeled-information-format.github.io/mif-rs/adr/adr-020-mif-rh-mcp-stdio-only-transport/) — the transport this keeps.
- [ADR-024: mif-mcp Serves the mif-docs Skills and Runs Batch Jobs as Tasks](https://modeled-information-format.github.io/mif-rs/adr/adr-024-mif-mcp-serves-skills-and-tasks/) — the tools the view draws.

## Links

- [MCP Apps](https://modelcontextprotocol.io/extensions/apps/overview)
- [@modelcontextprotocol/ext-apps](https://www.npmjs.com/package/@modelcontextprotocol/ext-apps)

## Audit

### 2026-12-17

**Status:** Compliant

**Findings:**

| Finding | Files | Lines | Assessment |
| --- | --- | --- | --- |
| The embedded page is the committed build | crates/mif-mcp/src/apps.rs, .github/workflows/ci-checks.yml | `PAGE`, `views` | compliant |
| A view may call only tools that read | crates/mif-mcp/src/apps.rs | `WRITES`, `describe` | compliant |
| Tools answer in text as before | crates/mif-mcp/tests/skills_and_tasks.rs | `the_view_is_served_and_the_batch_tools_point_at_it` | compliant |
| Document text is set only as text | crates/mif-mcp/ui/src/report.ts | `element` | compliant |
| The progress tool is offered only to a client that shows views | crates/mif-mcp/src/server.rs, crates/mif-mcp/src/apps.rs | `tools`, `progress_tool` | compliant |

### 2026-12-27

**Status:** Compliant

**Findings:**

| Finding | Files | Lines | Assessment |
| --- | --- | --- | --- |
| Two jobs share one progress entry only if the store is the same too | crates/mif-mcp/src/apps.rs | `key` | accepted |
| Pull request #291 changed two facts in this record without an entry here: the store as part of the key, and the size of the page | docs/adr/ADR-025-mif-mcp-serves-interactive-views.md | - | accepted |

**Summary:** Progress is kept by tool, directory, and store. The passage "One job for a
tool and directory" still leaves out the store. The Status section now says that
this record amends ADR-024. The decision did not change.

**Action Required:** None.
