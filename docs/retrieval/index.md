---
id: 46e00c59-aa1b-48e1-bcab-7512092ad5b7
type: semantic
created: '2026-12-28T23:00:00-05:00'
diataxis_type: reference
title: Retrieval
description: Index of the documentation of mif-retrieval, the program that searches MIF documents and answers questions from the graph they form.
---

`mif-retrieval` reads [MIF](https://mif-spec.dev/) documents and builds one
SQLite index from what they declare: text, typed relationships, entities,
validity, provenance, and citations. It answers a question by words and by
meaning, follows the relationships that the authors wrote, and checks the figures
and dates of a draft answer against the documents it cites. A person asks through
the `mif-retrieval` command. An agent asks through its Model Context Protocol
(MCP) server.

## Tutorials

| Tutorial | Summary |
| --- | --- |
| [Index a folder and ask it](tutorials/first-index-and-question.md) | Build the program, index the invented seed library in this repository, and ask it as two readers and at two dates |
| [Run the concept](tutorials/run-the-concept.md) | From a folder of Markdown to a release, an index, and answers, as a person and as an agent asks |

## How-to guides

| Guide | Summary |
| --- | --- |
| [Connect an agent](how-to/connect-an-agent.md) | Serve an index to an agent over the Model Context Protocol |
| [Build mif-cli with retrieval](how-to/build-mif-cli-with-retrieval.md) | Have the same commands in `mif-cli`, in place of a second program |

## Reference

| Reference | Summary |
| --- | --- |
| [Command line](reference/cli.md) | Every command and option, as the program's own `--help` prints them |
| [MCP server](reference/mcp-server.md) | The eleven tools with every argument, the prompts, and the resources, as the server lists them |
| [Parity with the Obsidian plugin](reference/plugin-parity.md) | How the graph answers are checked against the plugin's, and every intended difference |

## Explanation

| Explanation | Summary |
| --- | --- |
| [Architecture](explanation/architecture.md) | Why the index is derived, what each crate does, and how a question becomes an answer |

## Specifications

The working concept runs the whole use case on one machine. The scale set starts
only after the concept is accepted, which has not happened yet.

| Document | Summary |
| --- | --- |
| [Concept requirements](specs/graph-rag/requirements.md) | What the concept must do, as numbered acceptance criteria |
| [Concept design](specs/graph-rag/design.md) | How it is built, with the owner's decision log |
| [Concept tasks](specs/graph-rag/tasks.md) | The ordered plan, ending in the acceptance |
| [Scale requirements](specs/graph-rag-scale/requirements.md) | Serving teams and enterprises, audit, purge, hosted models |
| [Scale design](specs/graph-rag-scale/design.md) | Scope files, OAuth, snapshots, audit keys, purge |
| [Scale tasks](specs/graph-rag-scale/tasks.md) | Phases S0 to S3, after the concept |

These were written while `mif-retrieval` had a repository of its own, and paths in
them may be those of that repository.
[ADR-027](../adr/ADR-027-merge-mif-retrieval-into-mif-rs.md) replaces decision D1
and part of Requirement 20.2, and limits decision D18.

## Records

- Proposals to the MIF specification: [ADR-023](proposals/adr-023-relationship-inverse-and-weight.md),
  [ADR-024](proposals/adr-024-ontology-discovery-strategies.md),
  [ADR-025](proposals/adr-025-conformance-level-of-every-field.md),
  [ADR-026](proposals/adr-026-one-decay-formula.md), and
  [ADR-027](proposals/adr-027-relationship-validity-window.md). The numbers are
  those of the `MIF` repository, not of this one.
- [Audit of the concept's tasks](audits/2026-12-18-task-audit.md), 2026-12-18.
