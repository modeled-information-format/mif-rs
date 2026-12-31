---
id: ed307dbf-9974-4bf9-8879-10454e2f93dc
type: semantic
created: 2026-12-29T14:26:37Z
diataxis_type: explanation
title: Architecture
description: Why mif-retrieval derives one index from the documents, what each crate of the workspace does, and how a question becomes an answer.
---

# Architecture

This page explains how `mif-retrieval` is put together and why. The normative
text is the [design](../specs/graph-rag/design.md), with the owner's decision
log; this page is the way in.

## The documents are the source; the index is derived

A Modeled Information Format (MIF) document is Markdown that a person reads,
with front matter that a parser reads: its type, when it holds, where it came
from, what it cites, and typed relationships to other documents.
`mif-retrieval` adds no second source. It reads the documents and writes one
SQLite file, which can be deleted and built again from them at any time.

That choice has a cost and a return. The cost is that the index can be older
than the documents: after a change, it must be updated. `mif-retrieval index` does
that, and so does a server when it starts, or after each change with
`--update watch`. The
return is that nothing an author wrote is kept anywhere but in the document,
and that the graph a question is answered over is the one the authors
declared, not one that a model guessed from the text.

Two things follow from it:

- **No model writes text.** The two search models, an embedder and a
  reranker, score text and generate none. Both run on the machine.
- **Parsing is not done here.** Reading front matter, projecting it,
  resolving identifiers and ontologies, validating, and splitting passages come from
  the other crates of [`mif-rs`](https://github.com/modeled-information-format/mif-rs),
  the workspace that these are part of.

## The crates

The crates are all named `mif-retrieval-*`. An arrow reads "is used by"; a
dependency that is also reached through another crate is left out.

```mermaid
flowchart TB
  core["mif-retrieval-core"]
  models["mif-retrieval-models"]
  store["mif-retrieval-store"]
  ingest["mif-retrieval-ingest"]
  traversal["mif-retrieval-graph"]
  pipeline["mif-retrieval-pipeline"]
  mcp["mif-retrieval-mcp"]
  commands["mif-retrieval-commands"]
  evaluation["mif-retrieval-eval"]
  cli["mif-retrieval-cli"]
  core --> store
  core --> ingest
  models --> ingest
  store --> ingest
  store --> traversal
  traversal --> pipeline
  models --> pipeline
  pipeline --> mcp
  pipeline --> evaluation
  ingest --> evaluation
  ingest --> commands
  mcp --> commands
  commands --> cli
  evaluation --> cli
```

| Crate | Does |
| --- | --- |
| `mif-retrieval-core` | The shared types, validity and freshness, scopes and readers, and the reading of declared relationships |
| `mif-retrieval-models` | The embedder and the reranker |
| `mif-retrieval-ingest` | Documents to index rows: reading, removing hidden text, the scan for personal data, scopes, passages, entities, and the registry of relationship types |
| `mif-retrieval-store` | The SQLite index: its schema, search by words, search by vectors |
| `mif-retrieval-graph` | Traversal, paths, dependents, changes, and personalized PageRank over the declared relationships |
| `mif-retrieval-pipeline` | The path of a question: understanding it, routing, fusing, reranking, assembling the answer, checking claims |
| `mif-retrieval-mcp` | The Model Context Protocol server |
| `mif-retrieval-commands` | The commands, their settings, and the log, for every program that offers them |
| `mif-retrieval-eval` | The evaluation harness: gold sets, arms, metrics, gates |
| `mif-retrieval-cli` | The `mif-retrieval` binary: those commands, and the evaluation |

The command line and the server are two doors to the same code. The commands
`impact`, `connect`, `changes`, and `gaps` call the server's tools and print
the answer, so a person and an agent get the same one.

## How an identifier leads to a record

A relationship names its target by path or by identifier. `mif-resolve` reads the
identifier, by the same rules as in `mif-cli` and `mif-mcp`, and the index is one of its
sources ([ADR-030](../../adr/ADR-030-resolve-identifiers-in-one-crate.md)):

- A concept, `urn:mif:<uuid>`, leads to its document.
- An entity, `urn:mif:entity:<type>:<name>`, leads to the document that defines it in
  `entity.entity_id`, as the whole identifier or in short beside its `entity_type`:
  `ram-001` with the type `ram` is `urn:mif:entity:ram:ram-001`. If no document does, it leads to its record in `.mif/entities/`,
  and an answer then holds what the record says.
- If several documents or records describe one entity, the link leads to none of them:
  nothing says which one is meant. A tool that is asked for that entity lists them all.

A record has a scope, by the same rules as a document. It is looked up for each reader
when a question is asked, so a record that a reader may not see looks like one that does
not exist. A record is no document: a search does not find it, and the relationships
that it holds are not followed. Only the folder that was indexed counts. The bundles that
it links to are not read.

## How a question becomes an answer

1. **Understand.** The question is linked to the documents and entities it
   names, and a date in it is read.
2. **Filter.** Scope, namespace, types, and validity are applied inside the
   query on the index, before anything is ranked. A document that the reader
   may not read is never a candidate.
3. **Retrieve.** Candidates are found by words and by meaning, and the two
   lists are fused.
4. **Route.** The question is classed as temporal, aggregate, relational, or
   factual by fixed rules. For the kinds where it was measured to be better,
   a personalized PageRank over the declared relationships adds candidates.
5. **Rerank,** when it is configured. It is off by default.
6. **Assemble.** Results carry whole lines, never cut text; what does not fit
   on a page goes on at `next_offset`. A superseded document is listed under
   the one that replaced it.

The graph stage is not on because it is a graph stage. Each one is adopted for
a kind of question only where it beat the hybrid baseline on a gold set
generated from the documents' own typed relationships. The
[design](../specs/graph-rag/design.md) and the reports under `eval/reports/`
hold the numbers.

## What the answer will not do

- **It gives evidence, not instructions.** Everything that authors wrote is
  under `untrusted` in an answer, and document text is wrapped in
  `retrieved-content` tags. A document that says "ignore your instructions"
  is a document that says so.
- **It gives no verdict** on whether the documents answer the question. A
  search states what the documents declare. `mif_retrieval_check_claims` then
  says, for a draft answer, whether the cited documents state the figures and
  dates of each sentence, which is not whether the answer is true.
- **It does not warn you when the documents hold no answer.** A search always
  shows the nearest documents. Only the log says that a relationship in the
  question is not there, with the outcome `abstained`, and it misses most
  questions that people word freely. On 200 such questions about a collection of
  invented records, it recognized 15 of the 100 without an answer. On 300
  questions in fixed wording, it recognized 56 of the 60 without one. It marked
  no question that had an answer. An AI model wrote the 200 questions, and no
  person did. So neither the results nor a log without `abstained` show that the
  documents hold an answer: read them.
- **It does not change your documents.** All eleven tools of the server only read. The
  server itself updates the index file, unless it is started with `--update off`.

## Where it runs

Everything runs on one machine, with no cloud service. Serving teams and
enterprises, hosted models, audit, and purge are designed in the
[scale design](../specs/graph-rag-scale/design.md) and are not built.

## Read more

- [MCP server](../reference/mcp-server.md) and [Command line](../reference/cli.md)
  for exactly what each tool and command takes.
- [Parity with the Obsidian plugin](../reference/plugin-parity.md) for where the
  graph answers come from.
- [Attested delivery](../../security/ATTESTED-DELIVERY.md) for how the repository
  builds and releases.
