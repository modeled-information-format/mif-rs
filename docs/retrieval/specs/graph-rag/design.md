---
id: 4e71d49d-2c4a-4846-ac5a-03b60b14f8e1
type: semantic
created: '2026-12-16T18:50:46Z'
modified: '2026-12-17T00:00:00Z'
namespace: spec/kiro/design/graph-rag
title: 'Design: Graph Retrieval for MIF'
tags:
  - kiro
  - design
  - graph-rag
  - retrieval
  - mif-retrieval
temporal:
  '@type': TemporalMetadata
  validFrom: '2026-12-16T00:00:00Z'
  ttl: P3M
  recordedAt: '2026-12-16T18:50:46Z'
provenance:
  '@type': Provenance
  sourceType: agent_inferred
  trustLevel: moderate_confidence
  wasAttributedTo:
    '@id': urn:mif:role:maintainer
    '@type': prov:Agent
relationships:
  - type: derived-from
    target: /docs/retrieval/specs/graph-rag/requirements.md
  - type: realized-by
    target: /docs/retrieval/specs/graph-rag/tasks.md
  - type: relates-to
    target: /docs/retrieval/specs/graph-rag-scale/design.md
citations:
  - '@type': Citation
    citationType: repository
    citationRole: source
    title: mif-rs 0.18.1 workspace (mif-store, mif-embed, mif-mcp, mif-ontology, mif-rh)
    url: https://github.com/modeled-information-format/mif-rs
  - '@type': Citation
    citationType: repository
    citationRole: source
    title: mif-release 0.3.0 (output and loader contracts, graph output, release format)
    url: https://github.com/modeled-information-format/mif-release
  - '@type': Citation
    citationType: specification
    citationRole: source
    title: MIF specification 1.5.0
    url: https://mif-spec.dev
  - '@type': Citation
    citationType: paper
    citationRole: methodology
    title: HippoRAG 2, arXiv 2502.14802
    url: https://arxiv.org/abs/2502.14802
  - '@type': Citation
    citationType: paper
    citationRole: supports
    title: GraphRAG-Bench, arXiv 2506.05690
    url: https://arxiv.org/abs/2506.05690
  - '@type': Citation
    citationType: paper
    citationRole: supports
    title: RAG vs. GraphRAG, arXiv 2502.11371
    url: https://arxiv.org/abs/2502.11371
  - '@type': Citation
    citationType: paper
    citationRole: methodology
    title: 2WikiMultiHopQA, COLING 2020
    url: https://aclanthology.org/2020.coling-main.580
  - '@type': Citation
    citationType: paper
    citationRole: supports
    title: Retrieval Pivot Attacks, arXiv 2602.08668
    url: https://arxiv.org/html/2602.08668
ontology:
  '@type': OntologyReference
  id: mif-docs
  version: 1.1.0
  uri: https://mif-spec.dev/ontologies/mif-docs
entity:
  name: Graph Retrieval for MIF
  entity_type: design-spec
---

# Design: Graph Retrieval for MIF

## Overview

`mif-retrieval` is a Rust workspace that owns one retrieval index format and
one retrieval pipeline over Modeled Information Format (MIF) documents. It
depends on the published `mif-rs` crates for parsing, projection, ontology
resolution, validation, passage splitting, and problem details, and
reimplements none of them (Requirement 20.2).

This design is the **working concept**: the whole use case on one machine
(Requirement 21). It has four layers and a harness:

1. **Ingest** turns MIF documents, or a verified `mif-release` release, into
   rows: document metadata, passages with contextual headers, typed edges,
   entities, and aliases (Requirements 1, 2, 16, 17, 18).
2. **The store** is one SQLite file behind one type,
   `mif_retrieval_store::Index` (Requirements 3, 11).
3. **The pipeline** filters, retrieves hybrid candidates, optionally expands
   through the graph with personalized PageRank (PPR), fuses, reranks, and
   assembles context with claim checks (Requirements 4 to 10).
4. **The server** exposes eleven typed tools over the Model Context Protocol
   (MCP) on standard input and output (Requirement 12).
5. **The evaluation harness** measures every stage against the
   hybrid-plus-reranker baseline on a gold set generated from authored typed
   paths. Graph stages are adopted per question type only where they pass the
   gate (Requirements 13 to 15).

Serving teams and enterprises, hosted models, audit, purge, and community
summaries are designed in the [scale design](../graph-rag-scale/design.md).
Nothing here depends on them; they build on the store and the pipeline
defined here.

## Decision log

Every decision below was settled by the owner on 2026-12-16 or 2026-12-17
unless marked as derived. A change to any of them needs a new recorded owner
decision. Decision numbers are shared with the scale design, which holds D4 to
D7, D19, D21, D22, D29 to D31, and D36 to D38, and D40.

| # | Decision | Basis |
| --- | --- | --- |
| D1 | Code and plan live in a new repository, `mif-retrieval`, instantiated from `mif-repo-template` with Copier, following `mif-release`'s workspace conventions | Owner |
| D2 | `mif-retrieval` owns its whole index schema (its own file, default `.mif/retrieval.db`) with its own `user_version` migrations. `mif-store` and `mif-mcp` stay unchanged | Owner |
| D3 | SQLite is the only backend on every tier. No PostgreSQL or Aurora | Owner |
| D8 | The search models, an embedder (text to vectors) and a reranker (relevance scores), run locally in candle. Neither generates text. Amazon Bedrock models are an option of the scale tiers only (scale design) | Owner |
| D9 | Default embedding model `sentence-transformers/all-MiniLM-L6-v2` (384 dimensions); `Alibaba-NLP/gte-modernbert-base` (768 dimensions) selectable. `Qwen/Qwen3-Embedding-0.6B` is not built. Until 2026-12-16 gte-modernbert-base was to be the default; see "Embedder choice" | Owner (2026-12-16) |
| D10 | No reranking unless it is configured. `rerank_candidates` is 0 (the default), 10, or 20; `reranker` is `cross-encoder/ms-marco-MiniLM-L-6-v2` (its default) or `Qwen/Qwen3-Reranker-0.6B`. Until 2026-12-16 phase 1 was to adopt the pair with the best single-hop recall@10 within 800 ms; see "Reranker choice". Phase 3 measures again, with the graph's candidates | Owner (2026-12-16) |
| D11 | Exponential decay is computed as `2^(-t/halfLife)`, a true half-life, matching the plugin and `mnemonic`; proposed to the specification as an ADR | Owner |
| D12 | Graph algorithms use `petgraph` for structure; PPR is written in this repository, not taken from `graphops` | Owner |
| D13 | Gold set: the organization's `design-patterns-for-ai` vault, pinned by commit in `eval/gold.lock` and read from a sibling checkout, plus a small invented fixture corpus committed here for the fast suite. Extended by D33 | Owner |
| D14 | The starting gate thresholds are binding exit gates | Owner |
| D15 | Budgets: p95 warm retrieval latency 800 ms on one machine; index build at most 20 minutes per 10,000 documents (10 until 2026-12-16, which no model met) | Owner (2026-12-16) |
| D16 | Generation metrics are deterministic by default. A reader model and a judge model are an approved future addition; the harness keeps a `Judge` extension point with no implementation | Owner |
| D17 | License MIT, matching `mif-rs` and `mif-release` | Derived from D1 |
| D18 | A date-time without a time zone is read as Coordinated Universal Time (UTC) where a person or an agent types it: in the arguments of a command or a tool, and in a question. In a document it follows the MIF specification: a field that the schema has as a date-time needs a time zone, and a document without one is not valid, so `index` skips and reports it. A date alone stays valid in both. Until 2026-12-28 a document's date-times were read as UTC too. The `validFrom` and `validUntil` of a relationship's `metadata`, which neither the specification nor the schema defines, still are. String ordering compares UTF-16 code units, as the plugin's JavaScript `<` does; device-local access reinforcement is not used. Where the plugin uses local time or `localeCompare`, the parity suite avoids those inputs | Derived from Requirements 6.4 and 7.5; Owner, 2026-12-28 |
| D20 | Every document's scope comes from `scopes.toml` rules (namespace prefix or path glob to scope, first match wins, optional default); an unmatched document with no default is skipped and reported | Derived from Requirements 1.10 and 11 |
| D23 | The `mif-release` loader is named `retrieval-index` (crate `mif-release-loader-retrieval-index`), so it cannot be confused with a generic index | Derived from Requirement 17 |
| D24 | The fast fixture suite in `just check` uses committed precomputed vectors and the small reranker; the configured models run in `just eval-full` before each merge that touches the pipeline and in every phase gate | Owner |
| D25 | Entity merges are proposals at tier `AutoClassifyEligible`; a maintainer accepts each one. Nothing merges on its own, consistent with `mif-ontology`'s rule that no tier auto-writes | Owner |
| D26 | With no reader model (D16), the evidence gate is recall only: evidence recall over the assembled context at least 0.8; evidence precision is reported and not gated until a reader exists | Owner |
| D27 | The working concept (this spec set) runs and passes its acceptance on one machine before any scale work starts | Owner |
| D28 | Until the `mif-retrieval` crates are published, the `retrieval-index` loader lives on a `mif-release` branch built against the local `mif-retrieval` checkout | Derived from D27 and `mif-release`'s crates.io-only dependency rule |
| D32 | Until the concept acceptance is recorded, everything stays on the owner's machine: this repository has no Git remote and no GitHub repository, branches of `MIF` and `mif-release` stay local, and nothing is pushed, opened as an issue or pull request, or published. Gates run through `just check` and `just eval-full`; CI, the `ci` GitHub App, and scheduled jobs move to the scale set | Owner |
| D33 | A third gold corpus, the invented proving vault under `fixtures/proving/`, supplies what the pinned vault lacks: edges that change over time, dated versions, expiring and not-yet-valid documents. The pinned vault has no temporal question, so the phase 3 decision on temporal questions is made on the proving vault; D34 decides multi-hop questions; every other decision needs the pinned vault, and the proving vault is reported beside it | Owner asked for a test knowledge base (2026-12-16); which corpus decides what is derived |
| D34 | The phase 3 decision on multi-hop questions pools the held-out questions of the pinned vault and the proving vault, and also requires that the graph arm does not score below arm 4 on the pinned vault alone. The pinned vault has about 35 such questions, too few to show a 5-point gain | Owner (2026-12-16) |
| D35 | Structured JSON logs on standard error from phase 1, built from a fixed set of fields, with no query or document text at any level; events from libraries are dropped | Owner (dropping library events derived from review) |
| D39 | The creator of an index governs personal data in it: `pii.check` is `off`, `report`, or `block` per index, and `off` by default. Only `block` keeps a document out | Owner (2026-12-16) |
| D41 | Phase 1 is accepted although its upgrade gate failed on certainty: single-hop recall@10 rose by 2.1 points on `design-patterns-for-ai`, 8 questions better and 3 worse of 120, p = 0.113 where the gate asks for p < 0.05. On the proving vault it rose by 1.2 points, p = 0.015, all of it on questions for which the arm of phase 0, which knows no scopes, had returned forbidden documents: on the other 257 it did not change (29 better, 19 worse). The gate itself stays as written | Owner, 2026-12-16 |
| D42 | A question about a day is scored only on the gold documents that held on it. It may name one that did not, which a search for that day must leave out. The baselines of the fixture and the proving vault were recorded again | Owner, 2026-12-16 |
| D43 | The server uses the whole protocol, not only tools. Of what revision 2026-07-28 deprecates (sampling, roots, protocol logging, the HTTP+SSE transport), it uses nothing: new servers are told not to, and each can be removed from 2027-07-28 | Owner, 2026-12-17 |
| D44 | Of the official extensions the server has Skills, Apps, and Events. Tasks is left out: no call takes long enough | Owner, 2026-12-17 |
| D45 | The baseline of the proving vault is recorded again. On dated questions the share of the context that is evidence fell by 0.008, because a result now gives its whole section; over all questions the context holds more of the evidence, 0.888 from 0.848. It now holds every arm, where it held the four of phase 1. The other baselines stay | Owner, 2026-12-17 |
| D46 | The concept is not accepted yet. How it recognizes questions without an answer is improved first, and then tested with newly written questions | Owner, 2026-12-17 |
| D47 | The sealed test of D46 has 240 questions, half without an answer, and is run once. In each of the three vaults at least 80% of the questions without an answer must be recognized, and at most 2% of the others doubted | Owner, 2026-12-17 |
| D48 | Support has three values. Where it cannot be told which relationship a question means, the answer says that this was not checked, instead of calling the question supported. That does not count as recognizing a question without an answer | Owner, 2026-12-17 |
| D49 | The creator of an index may list more wordings for its relationship types. There are none by default, and the sealed test runs without any | Owner, 2026-12-17 |
| D50 | The sealed test of D46 failed: 70%, 97.5%, and 90% recognized, and 0%, 2.5%, and 0% doubted. The rule is to take account of which way round a relationship is asked for and of the kind of document asked for, and is then tested once more with new questions. The mark of D47 stays, with at least 100 questions that have an answer in each vault | Owner, 2026-12-17 |
| D51 | The sealed test keeps its three vaults and the mark of D47. The results on `design-patterns-for-ai`, which is the only real vault of the three, are the compelling ones, and reports give them first; the other two are invented | Owner, 2026-12-17 |
| D52 | In automatic mode, what is related to a document that the question names, and of the kind that it asks for, comes first. | Owner, 2026-12-17 |
| D53 | The relationship that a question states is the signal, the kind only refines, and what a type means comes from the bundle's ontologies. Kept for what three sets of new questions showed: with exact titles on the EA kit a right note is in the first ten for 84 of 85 questions, where it was 71. It does nothing dependable for loose titles | Owner, 2026-12-17 (kept after D54 and D55 failed) |
| D54 | Not adopted: matching the question with each relationship as a statement, beside the passages. It failed its rule on new questions (`eval/reports/relationship-statements.md`) | Owner, 2026-12-17 |
| D55 | Not adopted: credit for two relationships at once, each by its part of the question. It passed on design-patterns and failed on the EA kit, where its gain on known questions did not repeat | Owner, 2026-12-17 |
| D56 | An answer never cuts text. What does not fit goes on at `next_offset`, and the pages put together are the whole. The owner asked for whole documents in context, then for pages, and called cut text repulsive. The three baselines are recorded again: with whole sections and pages of 8,000 tokens less of a page is evidence and more of the evidence is in it (`eval/reports/whole-text.md`) | Owner, 2026-12-17 |
| D57 | A search result shows the block that the passage it found is from, in whole lines, and a short section whole; the section and the document are read on request. Passages alone would be cut text: they are cut by size, and many start within a table or a sentence. Whole sections left room for few results | Owner, 2026-12-17 |
| D58 | A tenth tool, `trace_impact`, answers the impact question with what other documents say of one document: conflicts first, then possible conflicts in documents that do not link it, then what its dependents state. It is not in the plugin. Search by meaning was tried for the documents that do not link and did not find the one known case in the owner's vault (not among 50 results for the rule's statement, nor among 30 for any of its 70 sentences); the document's own terms with a word of trouble did | Owner, 2026-12-17 ("Yes, build this") |
| D59 | An eleventh tool, `find_gaps`, answers the gaps question over all documents: relationships declared from one side only, targets that no document has, and documents without a relationship that is usual for their entity type. The rules are learned from the documents and stated with their numbers; none is written into the tool | Owner, 2026-12-17 (the four question kinds; "Merge and go on") |
| D60 | `list_changes` also lists the documents that were created in the period (`created`) and those created before it and last changed in it (`modified`, at the instant of the last change), and counts the changes by kind and by entity type. `kinds` narrows the list; without it every kind is listed, which is more than the plugin's `changesBetween` lists. A vault whose documents are edited in place and seldom superseded had almost nothing to say of a period before this. The index holds one version of a document, so it does not say what changed in one | Owner, 2026-12-17 (the four question kinds; change over time) |
| D61 | `find_path` lists the shortest paths through documents that hold before those through episodic ones (a meeting that two documents were both mentioned in joins them less than a rule that binds both), takes `from` and `to` by identifier, path, or title, and with `include_text` gives the line where each link is written and the lines that are about both documents (`Graph::together`): those of each that are about the other, then those of other documents that are about both, where a line is about a document as in D58, so that two documents with no relationship and no link between them are still connected by what is written. In the other of the two, a title of one word of four letters or more names a document too; a line of another document must cite or name one of the two at least; a line that only lists or echoes one of them is `lists` and comes last. Those lines have pages of their own (`lines_limit` 10, max 100; `lines_offset`). Among shortest paths, a document with fewer relationships comes first. The plugin orders by title alone and takes identifiers only | Owner, 2026-12-17 (the four question kinds; connections; "ranking is important") |
| D62 | The four graph questions are commands of `mif-retrieval`: `impact`, `connect`, `changes`, and `gaps`. Each calls the server's tool through the same `Engine` and writes the answer whole, in pages, for a person or as JSON | Owner, 2026-12-17 ("merge, reinstall locally, and go on", after the note that the tools ran only through the server) |
| D63 | A search says which tool answers more of the question, in `better_asked`: each entry is a tool, its arguments as far as the question gives them, and what it answers. `find_path` with `include_text` when the question has the whole titles of two documents, `trace_impact` for each of the first two documents it names, and `list_changes` when the route is temporal or the question has a date (as `since`). A title of several words is found whatever its case, a title of one word of four characters or more as it is written, the longest of those that share a place. A title without a letter, such as a date, names nothing, and a date written in full in the question is a date that it has. Only on the first page, and not for `similar_to`. There is no command or tool that reads a question and runs another: the client chooses, and a list of phrases would be brittle | Owner, 2026-12-17 ("Search points to the tool") |
| D64 | A search gives no verdict on whether the documents answer the question: `supported` and `reason` leave its answer, and `untrusted.question` states what is declared of the documents that the question names and between them. The served gate "questions without an answer said to have none, at least 0.8, and at most 0.02 of the others" is replaced by two: the facts are of at least 0.8 of the documents that a question names, and they show every gold relationship of those documents. How many questions without an answer the facts expose is reported without a threshold. The harness's abstention metric and the log's `abstained` outcome stay as they are | Owner, 2026-12-17 ("State facts, not a verdict") |
| D65 | The facts of D64 are also of the documents that the search itself linked the question to, so that a name in another case, or an alias, gets facts: `Found::links` carries them out of the pipeline, and `matched` says how each document was found. `better_asked` (D63) names tools for those matched by `title` or `name`, never for one that is only `alike`. In place of a document without relationships it names the only `part` that may be meant, unless another named document has the very same title and relationships that hold. A document that the question describes without a name of it is still not found | Owner, 2026-12-18 ("Yes" to working on loose names next) |
| D66 | The concept is accepted (task 4.5), and the phase 3 gate is closed (task 3.5). The owner used the served index on their own vault, and then had the release path run there: a release of 243 records built, verified, and loaded with no drift, each record the same in title, path, passages and relationships as in the index built from the folder. The owner accepted knowing what `eval/reports/phase-4.md` holds against it, and that a release holds only what its profile selects, so that an index loaded from one lacks the relationships to and from everything else. With this the scale tasks may start; each push, repository, publication and pull request still needs a yes of its own from the owner | Owner, 2026-12-18 ("Accept the concept") |
| D67 | After the acceptance the repository is on GitHub and public, as `mif-rs` and `mif-release` are: `modeled-information-format/mif-retrieval`. The owner first chose private; the organization's quality gates cannot upload scan results from a private repository, and `mif-release` could not fetch one, so the owner made it public. The crates are not on crates.io, and neither are those of `mif-release`, so D28 is replaced: the `retrieval-index` loader takes these crates from this repository at one commit, which `mif-release` allows by name in its `deny.toml`. This ends D32. No tag, release or crate has been published | Owner, 2026-12-18 ("Local now, then GitHub"; "Make it public") |
| D68 | The repository follows the organization's standards for a public repository, and its documentation is served as its own GitHub Pages site, `modeled-information-format.github.io/mif-retrieval`, built from `docs/` by the Astro and Starlight project in `site/` and published by `deploy.yml` on each push to `main`. Work reaches `main` only through a branch and a pull request that passed `just check`; the local `git merge --no-ff` of the time of D32 is no longer a way in. This adds to D67, which recorded that the repository is public and ended D32, and it is the yes that D66 asks for, to this one publication. The concept acceptance (task 4.5) stays open, as the audit of 2026-12-18 left it. No tag, release or crate is published | Owner, 2026-12-18 ("it must also align to the patterns, style and documentation standards of the mif org"; "hero graphic, docs, astro site integration"; a Pages site of its own for the repository; no release) |
| D69 | Every answer of a tool and of `mif-retrieval search`, `impact`, `connect`, `changes`, and `gaps` says when the index was built and how old it is. Without it an answer from an old index looks current, since `as_of` is the present time (modeled-information-format/mif-rs#329). For a release it is the time of the load, and the documents can be older: the index does not know when a release was made | Owner, 2026-12-30 |
| D70 | `list_relationships`, `expand_neighborhood`, `find_path`, and `relation` in `read_concepts` give each relationship its `metadata`, such as the condition under which it holds. Two relationships that differ only in it are two; until now the second was left out without a word. `path_to` gives each of them for a step of its chain; `combine` still gives each document once, with one relationship. A search result names each type to a document once and no metadata, and its total counts them all | Owner, 2026-12-30 |
| D71 | A build gives a notice for each entity type and relationship type that nothing defines. The rule is the one of `ontology check` (`OntologyCheck` in `mif-ontology`), so that the two cannot disagree. A notice keeps no document out of the index | Owner, 2026-12-30 |
| D72 | `trace_impact` also lists the relationships of the document, in both directions, as `list_relationships` does, in `relationships` beside the lines, in pages of their own. The lines stay as they are. One hop unless the call asks for two or three: a change seldom reaches further, and a list of all that is near is `expand_neighborhood`. Until now a document that only a relationship ties to another was in no line and so in no answer | Owner, 2026-12-30 |
| D73 | The ordinary words for a relationship come from the ontology (`phrases`, MIF 1.8.0), in one language, with a direction each. They first serve to see which relationship a question states and that it is one about relationships; the order of the documents does not use them. The questions that measure this are written by agents and by no person, so a result may be too favorable | Owner, 2026-12-30 |

## Architecture

```mermaid
flowchart LR
  subgraph SRC["Sources"]
    V["MIF documents, Markdown canonical"]
    REL["Verified mif-release release: graph/records.jsonld, index.json"]
    ONT["Ontologies and bundle config"]
  end
  subgraph WS["mif-retrieval workspace"]
    ING["mif-retrieval-ingest"]
    EMB["mif-retrieval-models: Embedder, Reranker"]
    ST[("mif-retrieval-store: SQLite index")]
    GR["mif-retrieval-graph: traversal, PPR"]
    PL["mif-retrieval-pipeline: filter, hybrid, graph, fuse, rerank, assemble, claims"]
    MCP["mif-retrieval-mcp: eleven tools over stdio"]
    EV["mif-retrieval-eval: gold set, arms, gates"]
    CMD["mif-retrieval-commands: the commands, settings, and log"]
    CLI["mif-retrieval-cli: the mif-retrieval binary"]
  end
  subgraph UP["Published crates used"]
    RS["mif-core, mif-frontmatter, mif-ontology, mif-schema, mif-problem, mif-embed"]
  end
  LD["mif-release branch: retrieval-index loader"]
  V --> ING
  REL --> LD --> ING
  ONT --> ING
  RS --> ING
  ING --> EMB
  ING --> ST
  ST --> GR
  ST --> PL
  GR --> PL
  EMB --> PL
  PL --> MCP
  EV --> PL
  CMD --> ING
  CMD --> MCP
  CLI --> CMD
  CLI --> EV
```

### Workspace

| Crate | Responsibility | Requirements |
| --- | --- | --- |
| `mif-retrieval-core` | Data types, the edge-type registry, validity and freshness, scopes and principals, the edge reader and target resolution, problem types, log events | 1, 3, 9, 11, 22 |
| `mif-retrieval-models` | `Embedder` and `Reranker` traits; candle implementations (MiniLM through `mif-embed`, gte-modernbert-base, Qwen3-Reranker-0.6B, the MiniLM cross-encoder) | 4, 5 |
| `mif-retrieval-ingest` | Reading, sanitizing, personal-data scan, scope assignment, extraction, contextual headers, passage splitting, entity linking and merge proposals | 1, 2, 16, 17, 18 |
| `mif-retrieval-store` | The SQLite schema, migrations, full-text and vector search, `Index` and `Writer` | 2, 3, 4 |
| `mif-retrieval-graph` | Graph loading from the store, neighborhood, paths, dependents, relationships, changes, standing and supersession folding, PPR | 7, 8, 9 |
| `mif-retrieval-pipeline` | Query understanding, date expressions, routing, fusion, reranking, freshness and trust factors, context assembly, claim checks | 4 to 10 |
| `mif-retrieval-mcp` | The MCP server on rmcp 3.13 over standard input and output | 12 |
| `mif-retrieval-eval` | Gold-set generator, arms runner, metrics, statistics, calibration, gates, reports | 13, 14, 15 |
| `mif-retrieval-commands` | The commands that programs share, their settings, and the log | All |
| `mif-retrieval-cli` | The `mif-retrieval` binary, with the evaluation command | All |

Workspace settings copy `mif-release`: edition 2024, `rust-version = "1.95"`,
`license = "MIT"`, `unsafe_code = "forbid"`, clippy `all`, `pedantic`,
`nursery`, and `cargo` at warn with `-D warnings` in `just check`, and `unwrap_used`,
`expect_used`, `panic`, `todo`, `print_stdout`, and `print_stderr` denied in
library code. `deny.toml` copies `mif-rs`'s license allow list and allows only
the crates.io registry.

## Components and interfaces

### Core types and the store (satisfies Requirements 3, 7, 9, 11)

```rust
pub struct DocId(String);            // "urn:mif:<uuid>", lowercased
pub struct Scope { pub tenant: String, pub acl: String }
pub struct Principal { pub subject: String, pub scopes: BTreeSet<Scope> }
pub struct Instant(chrono::DateTime<chrono::Utc>);

pub enum EdgeOrigin { Relationship, EntityReference, Citation, Lineage, BodyLink }

pub struct Edge {
    pub origin_doc: DocId,               // the document that authored the edge
    pub src: DocId, pub dst: Option<DocId>, pub dst_raw: String,
    pub edge_type: String, pub strength: f32, pub origin: EdgeOrigin,
    pub role: Option<String>, pub derived: bool, pub ord: u32,
    pub valid_from: Option<Instant>, pub valid_until: Option<Instant>,
    pub metadata: serde_json::Value,
}
```

There is no store trait. `Index` in `mif-retrieval-store` has the reads as its own methods,
such as `doc`, `lexical`, `dense`, `sections`, and `index_meta`.

Every read for a caller takes the principal and filters on
`acl_scope` inside the SQL statement, so no unscoped row reaches Rust
(Requirement 11.1). The concept keeps every scope in one index file, so
ranking over several scopes is one query over one corpus and its BM25
statistics (Requirement 11.4); an edge into a scope the principal does not
hold is masked by the same `acl_scope` filter on its target.

**Scope assignment** (D20). `scopes.toml` lists rules in order; each has a
`namespace` prefix or a `path` glob and a `scope` written `tenant/acl`. A
namespace prefix matches whole segments (`board` matches `board/notes`, not
`boarding`), and a base type is the same with and without an underscore in front
(`semantic/x` and `_semantic/x`), as in the filters of a search. A document is left out
and listed when the spelling alone decides between two scopes: when a rule for it as
written loses to one in the other spelling, or when the rule that wins hides one for the
same or a narrower namespace in the other spelling. When only a rule in the other spelling
matches, it wins over the default, and a notice (`scope-of-other-spelling`) says so.
`*` in a glob
stays within a folder where `**` does not. A
pattern that can match nothing, such as one with a leading slash, is refused,
because its documents would otherwise get the default scope unnoticed. The
first match wins; an optional `default` applies when none matches; with no
default, the document is skipped and listed in the build report (Requirement
1.10). The default file has the rules `_shared/**` to `local/_shared` and
everything else to `local/_local`.

**Principal** (Requirement 11.3). The server acts for one implicit local
principal holding the scopes `local/_local` and `local/_shared`, or the scopes
listed under `[principal]` in the local configuration.

### Edge-type registry (satisfies Requirement 1.6)

The rules are those of `mif-core` and `mif-ontology`, which `mif-cli ontology check` follows
too (`TypeFields`; MIF specification, section 8.2; #367). Search has none of its own. The
symmetry and the inverse of a core type are fixed. For any other type, each field comes from the
bundle's `.mif/config.yaml`, or else from the ontology that the document names, with its
`extends` chain. Type names are compared in lowercase kebab-case, so the section 8.2 spelling
`DerivedFrom` and the section 8.5 and schema spelling `derived-from` are one type.

| Type | Inverse token | Symmetric | Default type weight |
| --- | --- | --- | --- |
| `supersedes` | `superseded-by` | no | 1 |
| `part-of` | `contains` | no | 1 |
| `implements` | `implemented-by` | no | 1 |
| `derived-from` | `derives` | no | 1 |
| `conflicts-with` | itself | yes | 1 |
| `uses` | `used-by` | no | 1 |
| `created` | `created-by` | no | 1 |
| `mentioned-in` | `mentions` | no | 1 |
| `relates-to` | itself | yes | 1 |
| Any ontology or bundle type | declared inverse, else none | as declared | 1 |
| Origin `entity-reference` | `referenced-by` | no | 0.6 |
| Origin `citation` | `cited-by` | no | 0.5 |
| Origin `lineage` | `source-of` | no | 0.5 |
| Origin `body-link` | none | no | 0.3 |

A stored inverse edge has `derived = 1`, the inverse token as its type, the
same strength, and the same `origin_doc` as the edge it inverts, so an update
to the authoring document replaces both. The lineage inverse is `source-of`,
not `derives`, so a lineage edge is never confused with an authored
`derived-from`. An edge that leads to no document in the index has no inverse,
nor has one from a document to itself. Where a type is declared twice in the
configuration, each field is that of the last declaration that states it. Each document has the
inverses of the ontology that it names. What `index_meta` holds is for all documents, so
`inverse_types` and `type_weights` have a type only where all the documents that use it agree on its
inverse, or on its weight. A configuration or ontology file that
cannot be read fails the run, since edges would be missing without a word.
Until #367, the core types had weights of their own here, from 0.3 for `relates-to` to 1.0 for
`supersedes`, and any other type had 0.8. Section 8.2 says that a tool should not put its own in
place of what is declared. Phase 3 compared those weights against uniform weights (all
1.0); the typed weights are kept only if they beat uniform by at least 1 point
of multi-hop all-evidence recall@10 on the tuning split, otherwise uniform
weights become the default.

### Validity, freshness, and trust (satisfies Requirements 5.2, 5.3, 9)

- **Began:** `validFrom`, else `recordedAt`, else `created`.
- **Expiry:** the earlier of `validUntil` and (`recordedAt`, else `created`)
  plus `ttl`.
- **State at instant `at`:** `not-yet-valid` when `validFrom > at`; `expired`
  when expiry `<= at`; `timeless` when the decay model is `none`, absent, or
  missing a parameter; otherwise `fresh` when strength is at least 0.75,
  `ageing` when at least 0.5, else `stale`.
- **Strength:** `none` 1; `exponential` `2^(-t/halfLife)` (D11); `linear`
  `max(0, 1 - t/ttl)`; `step` 1 when `t < ttl`, else 0.
  `t = max(0, at - since)` where `since` is the latest of
  `temporal.decay.lastReinforced`, `temporal.lastAccessed`, `recordedAt`, and
  `created`. Durations use Y = 365 days, M = 30 days, W = 7 days, as the
  plugin does.
- **Standing:** `superseded` when a document in force declares `supersedes`
  to it; current version found by breadth-first search over replacements in
  UTF-16 code-unit order (D18), as in the plugin's `currentVersion`.
- **Freshness factor** (switchable): `1 - 0.2 + 0.2 * strength`; timeless
  documents get 1.
- **Trust factor** (switchable): `verified` 1.0, `user_stated` 0.95,
  `high_confidence` 0.9, `moderate_confidence` 0.75, `low_confidence` 0.5,
  `uncertain` 0.3, absent 0.75.
- A factor multiplies the score that orders the list: the reranker's when
  reranking is on, else the fused one. A reranked document stays ahead of
  those that were not reranked.
- **Retired release records** (Requirement 9.5): `valid_until` is set to the
  release manifest's `release.date`, the committer date of the source commit.
- **Edge validity:** an edge is valid at `at` when both endpoints are valid at
  `at` (the intersection of their validity) and, when the relationship's
  `metadata` carries `validFrom` or `validUntil` as date-times, within that
  window too. Ingest reads these two `metadata` keys now, as bundle
  convention; U2 proposes them to the specification without changing this
  reading (Requirement 19.2).
- **Access reinforcement:** `temporal.accessCount` and
  `temporal.reinforcementHistory` are stored for parity with the plugin's
  reading of them; the index never increments them (D18).

Each switch is decided once, in phase 3, on the tuning split, and is adopted
per question type only if it raises that type's primary metric by at least 1
point without lowering single-hop recall@10 by more than 1 point. Until then
both switches are off, and PPR leaves the trust factor out of its edge
weights (Requirement 8.2).

### Date expressions (satisfies Requirement 6.3)

The query parser recognizes these forms, case-insensitively, and nothing else;
an unrecognized form leaves the query without an instant:

| Form | Example | Instant |
| --- | --- | --- |
| ISO 8601 date or date-time | `2026-03-01`, `2026-03-01T12:00Z` | That instant; a date is its start in UTC |
| Year and month | `March 2026`, `2026-03` | Start of the month |
| Year from 1900 to 2099 after `in` or a prefix below | `in 2025` | Start of the year |
| Quarter | `Q3 2025` | Start of the quarter |
| Prefix `as of`, `before`, `after`, `on`, `since`, `until` | `as of 2026-01-15` | The instant of the following form; `before` means the instant minus 1 second |
| Relative | `3 months ago`, `last year`, `yesterday` | Relative to the request time, using D18's duration units |

The grammar is a hand-written parser in `mif-retrieval-pipeline` with a table
test per form; a query that names two instants uses the first. A date within
the name of something in the principal's documents, such as "Engine Fire of
October 2025", belongs to the name and gives no instant.

### Ingest (satisfies Requirements 1, 2, 16, 17.1, 18)

**Reading.** Markdown is read with `mif-frontmatter` into the canonical
JSON-LD projection and validated with `mif-schema` at Level 1, the floor every
MIF document must meet; a document has no field that declares a higher level.
A release record from `graph/records.jsonld` is converted to Markdown
with `mif-frontmatter`'s lossless emitter and then follows the same path.

**Scope.** Each document's scope is assigned from `scopes.toml` before any row
is written (D20).

**Sanitizing** (Requirement 16.1), before splitting: remove HTML comments,
Obsidian comments (text between two double-percent markers), zero-width
characters (U+200B to U+200D, U+2060, U+FEFF), and Unicode tag characters
(U+E0000 to U+E007F). The removed byte count is recorded per document.
Frontmatter strings are sanitized as the body is, and edges are read from the
sanitized text. What is a comment is decided from the parsed Markdown
(`pulldown-cmark`), as a renderer decides it:

- Code shows its text, so a marker in it opens no comment, except a Mermaid
  comment line (a line starting with two percent signs), which is removed.
- What browsers treat as a comment is one: also `<? >`, `<! >`, and `</ >`.
  A marker inside an attribute value is part of the value.
- An HTML comment that is never closed hides the rest of the document, so the
  rest is removed. A double-percent marker that is never closed is text.
- A removed comment leaves its line breaks, so line numbers still match the
  source file.

**Personal-data scan** (Requirements 16.2, 16.3, D39). The creator of an index
governs the personal data in it, which may be the very thing the index is for.
`pii.check` is `off` (the default: no scan), `report` (findings are listed and
everything is indexed), or `block` (a document with a finding is left out).
The value is recorded in `index_meta`, so that a `doc_meta.pii_findings` of 0
can be told from no scan. The scan uses Rust regular expressions
for email addresses, North American and E.164 telephone numbers, United States
Social Security numbers (`\b\d{3}-\d{2}-\d{4}\b` excluding 000, 666, and 9xx
areas), and 13 to 19 digit card numbers that pass the Luhn check. Findings go
to the build report with document, line, and kind, never the matched text. The
scan covers the whole file, frontmatter and comments included, after
zero-width characters are removed, and then the sanitized document, in which a
removed comment or a decoded string can join what the file keeps apart. A
problem that quotes a refused value has personal data in it masked, whatever
the setting. Ten digits with no separator are not taken for a telephone
number, because identifiers and timestamps look the same.

**Extraction**:

| Source field | Row | Notes |
| --- | --- | --- |
| `id`, `@id` | `doc_meta.id` | Lowercased `urn:mif:<uuid>` |
| Namespace, concept type, entity type, ontology | `doc_meta` | Resolved ontology version from `mif-ontology` |
| `temporal`, `temporal.decay` | `doc_meta` | `currentStrength` read, then the `strength` alias |
| `temporal.accessCount`, `temporal.reinforcementHistory` | `doc_meta.access_count`, `doc_meta.reinforcement_history` | Read only, never incremented |
| `provenance.trustLevel`, `confidence`, `sourceType` | `doc_meta` | |
| `relationships[]` | `edges`, origin `relationship` | `strength` default 1.0; `metadata` kept, its `validFrom` and `validUntil` read into the edge |
| `entities[]` | `entity_mentions`, `edges` origin `entity-reference` | Entity resolved to an `entities` row |
| `citations[]` whose `url` resolves to an indexed document | `edges` origin `citation`, `role` = `citationRole` | Other citations stored in `citations` |
| `provenance.wasDerivedFrom`, `wasGeneratedBy` | `edges` origin `lineage` | Only when the target resolves or is a `urn:mif:` |
| Level 1 links under `## Relationships` | `edges` origin `body-link` | Only when no frontmatter relationship has the same target |
| `aliases[]`, entity `aliases` and `exemplars` | `aliases` | Feeds the full-text alias index |
| `summary` | `doc_meta.summary` | Used in context lines |
| Release file `release` | `doc_meta.release` | The release version the record was last loaded from |

A duration that cannot be read is left empty and listed in the build report. A
`validFrom` or `validUntil` in a relationship's `metadata`, which the schema
does not check, is left empty too, and is not listed. Any other date that is
not one makes the document invalid (D18). The build report also lists a
document whose ontology version differs from the loaded
definition's, or whose ontology was not found under `.mif/ontologies`. For each entity type
and relationship type that nothing defines, it has a notice (`unknown-type`,
`undeclared-relationship`), once for a document (D71). When the ontologies extend one another
in a circle, one notice, `ontologies-not-checked`, says so.

Every edge row also records `origin_doc`, the document whose frontmatter or
body produced it, and `indexed_at`. An incremental update deletes the rows
whose `origin_doc` is the changed document, derived inverses included, and
writes the new ones in the same transaction; the full-text triggers keep
`passage_fts` and `alias_fts` in step in that transaction (Requirement 2).

Two things about an unchanged document can still go stale, and both decide
what a reader sees. Its scope comes from `scopes.toml`, so every run assigns
it again (Requirement 2.8). Its passage headers name the documents it relates
to, so when one of those changes its title or scope, goes, or comes back, the
documents with a relationship to it get new headers and vectors in the same
transaction (Requirement 2.7). The indexer finds them through `edges`
(`dst_id`, or `dst_raw` for one that is dangling), and leaves alone those
whose headers come out the same.

A server can start a run too (Requirements 2.9 to 2.13). The index holds what the last
`index` command went by, under the key `made_by`, and the server does the same again:
the globs to leave out, the check for personal data, the text of the scope rules and of
the search models, and the calibration. This matters: an update without them would let
in what the user kept out. The index has their contents and not their paths, because a
file can be gone for a moment, and a client may start the server in another environment.
So a changed setting takes effect with the next `index` command. A build that does not
say how it was made, such as a release or one of an older version, takes the key away,
and the server then leaves the index alone.

The server compares the paths, sizes, and times of the documents every two seconds. It
does not use events of the file system, which network drives do not send reliably, and
which would be a new dependency. A lock on the file `<index>.lock` lets one process
update at a time, and the commands `index` and `entities` wait for it. It ends with the
process, so nothing has to be cleaned up after a crash.

So every run compares. It reads the whole bundle, works out the rows that
each document should have, and writes those that differ from what the index
holds, all in one transaction; there is no option to look only at changed
files, because nothing else would be written anyway. A passage whose text is
the same keeps its vector. Vectors of another embedding model are never kept.

- A file that is not valid any more keeps its earlier rows, with the scope and
  the headers they should have now. One with personal data does not when
  `pii.check` is `block`, nor does an invalid one when the last run was not
  made with `block` too. Nor does one whose identifier a valid file now has.
- Of valid files with one identifier, the one the index already has at its path
  keeps it, or else the first by path; the others are reported.
- Hidden files and folders are left out. Symbolic links are not followed, and
  are reported.
- A folder that cannot be read, or a bundle without documents, fails the run,
  since it would look as if the documents had been removed.

**Settings and folders.** Defaults follow the XDG Base Directory
Specification, on macOS too. The configuration file overrides them, and the
arguments override both.

| Setting | Default | Configuration | Argument |
| --- | --- | --- | --- |
| Configuration file | `$XDG_CONFIG_HOME/mif-retrieval/config.toml`, if there | | `--config` |
| Index | `$XDG_DATA_HOME/mif-retrieval/<folder>-<digest>.db` | `index_dir` (the folder) | `--index` (the file) |
| Scope rules | `$XDG_CONFIG_HOME/mif-retrieval/scopes.toml`, if there | `scopes` | `--scopes` |
| Search models | built in | `models` | `--models` |
| Paths left out | none | `ignore` | `--ignore`, added to those |
| Personal data | `off` | `pii.check` | `--pii-check` |
| Scopes that a search may read | `local/_local`, `local/_shared` | `principal.scopes` | `--scope`, instead of those |
| Log file | standard error | `log.file` | `--log-file` |
| Log level (`off`, `error`, `warn`, `info`) | `info` | `log.level` | `--log-level` |
| When a server updates its index (`off`, `start`, `watch`) | `start` | `update` | `--update` |
| Documents to rerank (0, 10, or 20) | 0 | `rerank_candidates` | `--rerank-candidates` |
| Reranker | the one `models.toml` selects | `reranker` (its name there) | `--reranker` |

`$XDG_CONFIG_HOME` is `~/.config` and `$XDG_DATA_HOME` is `~/.local/share`
unless set. A new index and its folder are for the user alone, since they hold
the text of the documents. The digest is of the bundle's full path, so that two folders of
one name have two indexes; the configuration names a folder and not a file for
the same reason. A path in the configuration file that starts with `~` is in the
home folder, and a relative one is relative to that
file. A file that is named but missing is an error. Downloaded models are in
the cache folder that `mif-embed` uses, `mif_core::Folders::models`:
`$XDG_CACHE_HOME/mif/models`, by default `~/.cache/mif/models`, on every
platform.

**Read-only serving** (Requirement 16.4). Only the indexer opens the index
file for writing; the server opens it with `SQLITE_OPEN_READONLY` and
`PRAGMA query_only = ON` for each request. The indexer can run in the process of the
server (Requirement 2.9), on a thread of its own with its own connection. No request
reaches that thread: only the start of the server and the files start an update. The local file is in WAL mode in a writable folder,
so readers can create the shared-memory file they need. In a folder
that cannot be written, a file with no unmerged write-ahead log is opened as
immutable. Edges carry no
provenance of their own: their trust is that of their `origin_doc`, read
through a join.

**Target resolution** (Requirement 1.4) ports the plugin's `resolveTarget`:
strip a `#fragment` and trim; `urn:mif:<uuid>` resolves by identifier; any
other `urn:` or an `http`, `https`, or `mailto` target is external and kept
dangling; otherwise strip angle brackets, percent-decode, join to the bundle
root when it starts with `/` or to the source's folder otherwise, normalize
`.` and `..`, and treat a path that escapes the root as external. A path
resolves through the `sources` table (path to identifier). A release record
resolves paths through the source path U3 adds to the release graph output.

**Contextual headers** (Requirement 4.3). Each passage's embedded and indexed
text is the header below, then a newline, then the passage body:

```text
{title} | {entity_type} | {namespace}
{section heading}
Related: {type} {target title}; {type} {target title}; …   (up to 6, frontmatter order)
```

The header is capped at 64 tokens of the active embedder's tokenizer, dropping
relationship lines first (from the last) and then the namespace, then words
from the end of the title or the heading, whichever is longer. A relationship
is named only when its target has the document's own scope, because whoever
reads the document reads its headers, and so would read the title of a
document they may not see. Passages come from
`mif_embed::passages::passages`, which takes a token-counting function, so it
is called with the active embedder's `count_tokens` (level 1 to 3 headings,
about 200-token packing, 32-token overlap, 256-token maximum, Relationships
and Navigation sections skipped). The indexer uses each passage's `body`
(which holds the passage text without the 32-token overlap) and never edits
`Passage.text`, whose first line is `title: heading`, the title alone, or
nothing, depending on what the document has. Header plus body stays under 320
tokens, within every configured model's input limit except MiniLM's 256;
the MiniLM baseline (phase 0 only) embeds `Passage.text` unchanged, as
`mif-store` does.

**Entities.** A document with an `entity` block defines an entity: its URN is
`entity.entity_id` when that is a `urn:mif:` URN, or the one that a short
`entity_id` makes with the `entity_type` (MIF specification, section 7.4), else
the document's own identifier. Each item of `entities[]` names one (`defined = 0`). `aliases` holds,
with its kind, every name an entity or document goes by: `name`, `title`,
`alias` (the document's `aliases[]` and the entity's), `exemplar`, and for an
entity type `type-name`, `type-alias`, or `type-exemplar`, whose target is
the type's name. The target of a title or alias is the entity that the document
defines, else the document. The embedding text is the name, the aliases, and
the definition (the entity's `definition`, `intent`, or `summary`, else the
document's `summary`), joined by newlines; for an entity that is only named, it
is the name.

**Entity linking and merge proposals** (Requirements 6.1, 6.2, 18). Exact
alias matches link at tier `AutoClassifyEligible`. Otherwise the query or
mention is embedded and compared with every entity type's `embedding_doc()`
and with each entity's embedding text (its name, its aliases, and its
definition, joined by newlines), and `mif_ontology::confidence::assign_tier`
classifies the best match with the index's `CalibrationConfig`. A match at
tier 1 between two distinct entities is written to `entity_merges` with status
`proposed` and its evidence; nothing merges until
`mif-retrieval entities accept <merge-id>` sets it `accepted` (D25);
`mif-retrieval entities unmerge <merge-id>` reverses an accepted merge, or
turns a proposal down so that it is not made again. Lower
tiers are listed in the build report for review.

Only entities of one type are compared, since things of two types are two
things, and so are two entities of which one's document refers to the other.
An entity that a document defines stands for its URN before one that is only
named, and then the one from the first document by identifier. `kept` is the
defined one, else the first URN in UTF-16 order, so that merges cannot run in a
circle. The merge identifier is made from the two URNs. Every run proposes
again: a proposal that no longer matches goes, and one that was accepted or
reversed stays as it is. A merge changes no other row: readers follow `merged`
to `kept` while its status is `accepted`, so reversing it restores both
entities and their edges (Requirement 18.3). What a maintainer decided is kept
in the index file alone, and is lost with it.

**Calibration.** The defaults are `mif-ontology`'s (0.85 floor and 0.05 margin
for tier 1, 0.60 for tier 2). `mif-retrieval eval calibrate` recalibrates them
per embedding model, from the entity links of the tuning questions that the
owner accepted in review (task 0.4.5), with the grid sweep of `mif-rh`'s `stamped-quantile-v1`
and its targets: 0.95 of the links at tier 1 right, and a right candidate for
0.5 of the mentions at tier 2. It is written here because `mif-rh`'s
`CalibrationSample` is non-exhaustive and built only from stamped findings.
Accepted links are not enough as they are: each has the entity's exact name, so
each is right, and the sweep sets every threshold to 0. So the method,
`accepted-links-v1`, differs:

- Each link gives four samples. The mention is taken as it is, and as a person
  may write it: without the label before a colon, in lower case. Each is
  compared with all entities, and with all but the right one, where the most
  similar is wrong.
- Of the tier 1 thresholds that let the same number through, the highest floor
  and then the highest margin win, since being stricter costs nothing.
- Tier 2's target is measured on what it adds to tier 1. Half of all samples
  lack the right entity, so measured on all it would hold at a floor of 0.

The result is a `mif_ontology::CalibrationConfig` beside `models.toml`, as
`calibration.json`; the built-in models have theirs built in. One for another
embedding model than the index's is not used, and the defaults apply. The
labels are of names against entities, not of two entities that are one, so for
merge proposals no threshold is below its default.

### Models (satisfies Requirements 3.4, 5)

```rust
pub trait Embedder: Send + Sync {
    fn id(&self) -> &ModelId;                 // repository and pinned revision
    fn dims(&self) -> usize;
    fn count_tokens(&self, text: &str) -> usize;
    fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, ModelError>;
    fn embed_query(&self, text: &str) -> Result<Vec<f32>, ModelError>;
}
pub trait Reranker: Send + Sync {
    fn id(&self) -> &ModelId;
    fn score(&self, query: &str, passages: &[&str]) -> Result<Vec<f32>, ModelError>;
}
```

| Implementation | Mechanism |
| --- | --- |
| `GteModernBert` | `candle_transformers::models::modernbert::ModernBert`; pooling read from the model's `1_Pooling/config.json` at the pinned revision; L2-normalized; 768 dimensions |
| `MiniLm` | Wraps `mif_embed::Embedder` unchanged, for the phase 0 baseline; its files are put in the cache first, without a login, because `mif-embed` would send one, and a commit other than the one in `models.toml` is refused |
| `Qwen3Reranker` | `candle_transformers::models::qwen3::ModelForCausalLM`; prompt template copied verbatim from the model card at the pinned revision; score = softmax of the `yes` and `no` logits at the last position |
| `MiniLmCrossEncoder` | `candle_transformers::models::bert::BertModel` with the checkpoint's `classifier` linear layer applied to the pooled output; score = the logistic function of that logit |

**Using Qwen3 in candle 0.11.** `qwen3::Model::forward` takes `&mut self` and
appends to a key-value cache on every call; `Model::clear_kv_cache` is not
public, and the model builds only a causal mask, with no padding mask. So
`Qwen3Reranker` reads the prompt up to the passage once, then clones the model
with its cache for each passage (the weights are shared), which keeps the
trait `Send + Sync` with `&self` methods and no lock. Batching is not used for
Qwen3 models. A passage's text is tokenized so that no marker in it, such as
`<|im_end|>` or `<think>`, becomes one: a document must not write its own
score.

Models load from the Hugging Face cache under `mif_core::Folders::models`,
as `mif-embed` does, at revisions pinned in `models.toml` as full commits; the
loader checks each checkpoint's tensor names against what the candle model
asks for (for example, gte-modernbert-base leaves out the `model.` prefix) and
fails with the names that differ. Downloads are anonymous: the loader never
sends a Hugging Face login saved on the machine. A model reads at most 512
tokens of a text, which every passage is below; the limit is for questions,
whose cost grows with the square of their length. Each
candle implementation has a reference test: vectors (or scores) computed once
by the model's published Python reference for 20 fixed texts are committed,
and the Rust output must reach cosine similarity of at least 0.999 with each
(scores within 1e-3).

A reranker's score is from 0 to 1, so that a factor below 1 lowers it:
`MiniLmCrossEncoder` gives a logit, which may be negative, and the logistic
function of it is the score. A reranker runs on a thread of its own, one
question after another, since a model cannot be stopped halfway. A question
that has waited 5 s gets the fused order, and is not read afterwards; one that
would probably be read too late gets it at once. The limit is for scoring, not
for loading the model, which downloads it the first time: the command line
loads it before the search, and the server when it starts.

**Speed on a processor.** Embedders and rerankers run one text on each
processor core, not batches spread over all cores, so nothing is padded and no
text waits for another. candle runs the parts of every computation in one pool
of threads, whose size it reads from `RAYON_NUM_THREADS` once; with `1` the
texts do not compete for it. The `mif-retrieval` binary therefore starts
itself again with that variable set unless the caller has set it. On macOS
candle uses Apple's Accelerate library. Measured on 200 passages of about 190
tokens on an Apple M4 Max, from batches of 16 to this: gte-modernbert-base 8 to
65 passages a second, all-MiniLM-L6-v2 25 to 393, and reranking 50 passages
1.4 s to 0.18 s. The same machine's graphics chip reached 15 passages a second
with gte-modernbert-base in batches of 64.

**Cached vectors** (D24). `just eval-cache` writes the fixture corpus's
passage and query vectors for the default embedder to
`eval/cache/<model>-<revision>.bin` with the fixture's content hash. The hash
covers the documents, how `mif-embed` splits them, and the questions. In
`just check`, `eval-ci` reads those vectors instead of loading the embedder,
fails if the hash or the model's commit is another one (only
`just test-models` finds that the same model computes other vectors), and its reranked arm uses
`MiniLmCrossEncoder`, so the fast suite runs in seconds and covers reranking,
which is off by default (D10). The configured
models run in `eval-full` and in every phase gate.

### Store schema, version 1 (satisfies Requirements 1, 2, 3)

```sql
PRAGMA journal_mode = WAL;
CREATE TABLE index_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE sources (path TEXT PRIMARY KEY, doc_id TEXT NOT NULL, content_hash TEXT NOT NULL);
CREATE TABLE doc_meta (
  id TEXT PRIMARY KEY, acl_scope TEXT NOT NULL, source TEXT NOT NULL,
  title TEXT, namespace TEXT, concept_type TEXT, entity_type TEXT,
  ontology_id TEXT, ontology_version TEXT, summary TEXT,
  created TEXT, modified TEXT, valid_from TEXT, valid_until TEXT, recorded_at TEXT, ttl TEXT, lapses_at TEXT,
  decay_model TEXT, half_life TEXT, decay_strength REAL, last_reinforced TEXT, last_accessed TEXT,
  access_count INTEGER, reinforcement_history TEXT,
  trust_level TEXT, confidence REAL, source_type TEXT, release TEXT,
  content_hash TEXT NOT NULL, pii_findings INTEGER NOT NULL DEFAULT 0, indexed_at TEXT NOT NULL);
CREATE INDEX doc_meta_scope_ns ON doc_meta (acl_scope, namespace);
CREATE INDEX doc_meta_validity ON doc_meta (valid_from, valid_until);
CREATE TABLE sections (doc_id TEXT NOT NULL, ord INTEGER NOT NULL, heading TEXT, text TEXT NOT NULL,
  start_line INTEGER NOT NULL, end_line INTEGER NOT NULL, PRIMARY KEY (doc_id, ord));
CREATE TABLE passages (id INTEGER PRIMARY KEY, doc_id TEXT NOT NULL, ord INTEGER NOT NULL,
  section INTEGER, heading TEXT, header TEXT NOT NULL, body TEXT NOT NULL,
  dim INTEGER NOT NULL, vector BLOB NOT NULL, UNIQUE (doc_id, ord));
CREATE VIRTUAL TABLE passage_fts USING fts5(header, body, content='passages', content_rowid='id',
  tokenize = 'unicode61');
CREATE TRIGGER passages_ai AFTER INSERT ON passages BEGIN
  INSERT INTO passage_fts (rowid, header, body) VALUES (new.id, new.header, new.body); END;
CREATE TRIGGER passages_ad AFTER DELETE ON passages BEGIN
  INSERT INTO passage_fts (passage_fts, rowid, header, body)
  VALUES ('delete', old.id, old.header, old.body); END;
CREATE TRIGGER passages_au AFTER UPDATE ON passages BEGIN
  INSERT INTO passage_fts (passage_fts, rowid, header, body)
  VALUES ('delete', old.id, old.header, old.body);
  INSERT INTO passage_fts (rowid, header, body) VALUES (new.id, new.header, new.body); END;
CREATE TABLE edges (origin_doc TEXT NOT NULL, origin TEXT NOT NULL, ord INTEGER NOT NULL,
  derived INTEGER NOT NULL DEFAULT 0, src_id TEXT NOT NULL, dst_id TEXT, dst_raw TEXT NOT NULL,
  type TEXT NOT NULL, strength REAL NOT NULL, role TEXT,
  valid_from TEXT, valid_until TEXT, metadata TEXT, indexed_at TEXT NOT NULL,
  PRIMARY KEY (origin_doc, origin, ord, derived));
CREATE INDEX edges_src_type ON edges (src_id, type);
CREATE INDEX edges_dst_type ON edges (dst_id, type);
CREATE INDEX edges_dangling ON edges (dst_raw) WHERE dst_id IS NULL;
CREATE TABLE entities (urn TEXT PRIMARY KEY, entity_type TEXT NOT NULL, name TEXT NOT NULL,
  source_doc TEXT);
CREATE TABLE aliases (id INTEGER PRIMARY KEY, alias TEXT NOT NULL, target TEXT NOT NULL,
  kind TEXT NOT NULL, source_doc TEXT, UNIQUE (alias, target));
CREATE VIRTUAL TABLE alias_fts USING fts5(alias, content='aliases', content_rowid='id',
  tokenize = 'unicode61');
CREATE TRIGGER aliases_ai AFTER INSERT ON aliases BEGIN
  INSERT INTO alias_fts (rowid, alias) VALUES (new.id, new.alias); END;
CREATE TRIGGER aliases_ad AFTER DELETE ON aliases BEGIN
  INSERT INTO alias_fts (alias_fts, rowid, alias) VALUES ('delete', old.id, old.alias); END;
CREATE TRIGGER aliases_au AFTER UPDATE ON aliases BEGIN
  INSERT INTO alias_fts (alias_fts, rowid, alias) VALUES ('delete', old.id, old.alias);
  INSERT INTO alias_fts (rowid, alias) VALUES (new.id, new.alias); END;
CREATE TABLE entity_mentions (doc_id TEXT NOT NULL, entity_urn TEXT NOT NULL, role TEXT,
  PRIMARY KEY (doc_id, entity_urn));
CREATE TABLE entity_merges (merge_id TEXT PRIMARY KEY, kept TEXT NOT NULL, merged TEXT NOT NULL,
  evidence TEXT NOT NULL, tier TEXT NOT NULL, status TEXT NOT NULL,
  proposed_at TEXT NOT NULL, accepted_at TEXT, reversed_at TEXT);
CREATE TABLE citations (doc_id TEXT NOT NULL, ord INTEGER NOT NULL, url TEXT NOT NULL,
  title TEXT, role TEXT, citation_type TEXT, relevance REAL, PRIMARY KEY (doc_id, ord));
PRAGMA user_version = 1;
```

Passages and aliases have an `INTEGER PRIMARY KEY`, so their row identifiers,
which the full-text tables point at, survive `VACUUM`. The triggers keep the
external-content full-text tables in step with every insert, delete, and
update (Requirement 2.6).

`entities` and `aliases` hold what each document says, in `source_doc`: two
documents that name one entity have a row each. So removing a document takes
away only what it said, and a principal learns an entity's name and aliases
only from documents in their scopes. An entity type and its aliases come from
an ontology, which has no document, so `aliases.source_doc` is null for them.

Instants are stored in UTC with six fractional digits, so that text order is
time order; a year past 9999 is stored as the end of 9999. `lapses_at` is `recorded_at`, else `created`, plus `ttl`: a query
at an instant asks that it be before both `valid_until` and `lapses_at`.

Vectors are little-endian `f32` with no header, as `mif-store` stores them.
Migrations follow `mif-store`'s pattern: one `MIGRATE_Vn_SQL` constant per
version applied in an immediate transaction, with a read-only fallback that
opens the file without migrating it and serves it with the queries this design
defines for its stored version (Requirements 3.1, 3.2). Each later schema
version will state the queries it adds and how a reader of an older version
does without them. Version 3 adds `entity_records`, the records of entities that
a bundle keeps in `.mif/entities/`:

```sql
CREATE TABLE entity_records (path TEXT PRIMARY KEY, urn TEXT NOT NULL, entity_type TEXT NOT NULL,
  name TEXT, aliases TEXT NOT NULL, text TEXT NOT NULL, acl_scope TEXT NOT NULL);
CREATE INDEX entity_records_scope ON entity_records (acl_scope, urn);
PRAGMA user_version = 3;
```

A build reads those files under the rules for documents: the paths to leave out,
the scope rules, and the check for personal data. A relationship that names an
entity (`urn:mif:entity:<type>:<name>`) is resolved when the graph is read, for
one principal, by `mif-resolve`: to the document whose `entity.entity_id` it is, whole or in short,
or else to the record. Accepted merges are followed. When several files describe
the entity, none is chosen. What a principal may not see is answered for like
what is missing. A reader of a version 2 file finds no records, and says so by
showing the target as written; the next build fills the table. A relationship
that names an entity has no stored inverse, so `inverse_types` holds the inverse
of each type in use that has one, for the questions that a relationship's words answer
("Linked documents first"). Refusing a file whose `user_version` is newer than the
binary knows (Requirement 3.3) is new behavior here; `mif-store` does not do
it. `index_meta` holds the keys `schema_version`, `embedder`,
`embedder_revision`, `dims`, `reranker`, `reranker_revision`, `ontologies`
(JSON), `type_weights` (JSON), `inverse_types` (JSON), `source_commit`, `release_version`, `scope`, `pii_check`, `meanings`
(JSON, see "Linked documents first"), `phrases` (JSON, see "Ordinary words for a
relationship"), `written` (see "The graph that is kept"),
and `built_at` (Requirement 1.7).

Dense search is a brute-force scan of passages in the principal's scopes,
keeping each document's best passage by cosine.

### Graph primitives (satisfies Requirement 7)

The graph is loaded per query from `edges` for the principal's scopes, masked
at the query instant. Primitive semantics port the plugin's
`src/engine/traverse.ts`, with these normative rules:

| Primitive | Defaults and caps | Normative order |
| --- | --- | --- |
| `expand_neighborhood` | depth 1 (max 2), nodes 25 (max 60), edges 240, direction either | Start, then breadth-first discovery; each node's edges by type, outgoing before incoming, then far-end source path, all in UTF-16 code-unit order; edges between frontier nodes at the last hop added after the walk; in pages of nodes, each with the edges from its nodes to one another and to those of earlier pages; a page ends early where its edges would pass 240, after at least one node |
| `find_path` | max hops 4 (1 to 6), limit 3 (max 5) | Shortest paths only; next nodes: those whose concept type is not `episodic` first (D61), then by lowercased title, then source path |
| `list_relationships` | depth 1 (max 3), limit 50 (max 100); `combine` each, intersect, union, subtract; `path` up to 4 steps; `path_to` up to 6 hops | Set semantics; the response is sorted by hop, type, direction, then target |
| `list_dependents` | limit 25 (max 100) | Port of `dependentLines`: documents in source-path order, line order |
| `list_changes` | limit 50 (max 200) | Port of `changesBetween`, and the documents created and changed in the period (D60): time, kind (ended, superseded, created, modified), from, to |
| `trace_impact` | limit 25 (max 100); relationships: depth 1 (max 3), limit 50 (max 100) | Lines by kind (`conflict`, `possible-conflict`, `states`, `lists`); see "What other documents say of one". Relationships as `list_relationships` |
| `find_gaps` | limit 25 (max 100) | Gaps by kind (`one-sided`, `broken-target`, `missing-usual`), the surest rule first; see "What the documents lack" |

**What other documents say of one** (D58; satisfies the owner's first question
kind, impact). `trace_impact` answers "what does a change to this document
touch, and where is there trouble with it already" with lines of other
documents, each whole, with its line number, its heading, and, for a row of a
table, the head of the table. It reads the text of every document the
principal may see; the document itself and the versions it supersedes are not
read.

A line is about the document when it

- **cites** it: it links the document (as `list_dependents` reads links), or
- **names** it: it has the document's whole title of two words or more, or a
  word of the title that has a digit, has four characters or more, and is in
  no other document's title (an identifier such as `ADR-012`), between
  characters that are not part of a word.

A line **speaks of trouble** when one of its words, outside links, starts with one of: `risk`, `conflict`, `tension`, `violat`, `shadow`,
`workaround`, `bypass`, `contradict`, `blocked`, `blocker`, `unresolved`,
`breach`, `deviat`, `noncompl`, or is a form of `depart`, `departure`,
`exception`, `gap`, or `waiver`; and the word
before it is not `no`, `not`, `without`, `never`, `none`, or `nor`. It also
does when one of those six is followed, within six words, by a form of
`mention`, `name`, `cover`, or `address` (something is left out), and when it
has `open question`. A word does not speak of trouble when the word after it
is `none`, `no`, `not`, or `nil`, nor when it is in a cell of a table and the
next cell that is not empty starts with one of those ("Conflict with the
peak | None"). A line that links or has four or more other documents and
identifiers (words of four characters or more with a letter and a digit) is
about them all: whatever it says, it is no `conflict` and no
`possible-conflict`. So is a line that repeats one of
the document's own lines, four in five of its content stems being in that
line: it is a `lists` line, as a log of changes to the document has them. A
line that says its trouble in other words is a `states` line, not lost. These are
English words, as the stop words of `check_claims` are; they are a constant of
the graph crate. A line **tells** something when it has four or more content
stems outside its links.

The document's **own terms** are the words of four characters or more, and the
pairs of such words next to each other in a line, outside links, that it has three times or
more and that at most one document in 50 has (at most three documents in a
small index), other documents than itself among them. A term weighs its count
in the document times the natural logarithm of the number of documents over
the number that have it. The 25 that weigh most count, ties by the term.

| Kind | A line that | Order within the kind |
|---|---|---|
| `conflict` | cites or names the document and speaks of trouble | documents whose concept type is not `episodic` first, what holds before what happened; then citing before naming; then source path, line |
| `possible-conflict` | does neither, has one of the document's own terms, and speaks of trouble | the sum of the weights of its terms, highest first; then source path, line |
| `states` | cites or names it and tells something | as `conflict` |
| `lists` | cites or names it and tells nothing more, or repeats a line of the document itself | as `conflict` |

The kinds come in that order, so that what matters most is first. Lines of
one kind with the same text are one entry, the first, with the other
documents in `repeated_in`. A `possible-conflict` is a lead to read, not a
finding: nothing but shared words ties it to the document. Lines of documents
that do not hold at the instant are counted in `excluded_expired` unless
`include_expired`. Each entry has the types of the relationships that its
document declares to the document (`declares`) and that the document declares
to it (`declared_by`). The answer has the number of entries of each kind over
all pages, and the terms.

```rust
pub enum ImpactKind { Conflict, PossibleConflict, States, Lists }
pub struct Said { id, line, heading: Option<String>, head: Option<String>, text, kind: ImpactKind,
    cites: bool, trouble: Vec<String>, shared_terms: Vec<String>, declares: Vec<String>,
    declared_by: Vec<String>, repeated_in: Vec<DocId> }
pub struct Impact { total, concepts, kinds: BTreeMap<ImpactKind, usize>, excluded_expired,
    terms: Vec<String>, said: Vec<Said>, next_offset: Option<usize> }
impl Graph {
    pub fn impact(&self, texts: &Texts, concept: &DocId, include_expired: bool, page: Page)
        -> Result<Impact, GraphError>;
}
```

**What the documents lack** (D59; satisfies the owner's question kind, gaps).
`find_gaps` answers a question about all the documents: which relationships
are missing. It makes no rule of its own about what a document should have.
It learns from the documents what they usually do, says each rule with its
numbers, and lists the documents that do not follow it. Only documents that
hold at the instant, and relationships that hold then between two of them,
are read, unless `include_expired`.

- **Inverse types.** For a type `T`, of the pairs of documents where the first
  declares `T` to the second, count those where the second declares `U` back.
  `T` and `U` are inverse when each is the type that answers the other most
  often (ties by the type's name), each in three of five of its pairs or
  more, and each type has ten pairs or more. `T` may be `U`.
- **Usual relationships.** For an entity type that ten documents or more
  have, a type `T` is usual to declare when four in five of them or more
  declare it, and usual to receive when four in five or more are the target
  of it.

| Kind | A gap | Order within the kind |
|---|---|---|
| `one-sided` | a document declares `T` to another, and that one does not declare the inverse back; the gap is at the one that does not | the share of the rule, highest first; then source path, type, the other's path |
| `broken-target` | a relationship's target is a path or the identifier of a document, and no document has it | source path, type, target |
| `missing-usual` | a document does not declare, or is not the target of, a type that is usual for its entity type, and not all of them do | as `one-sided` |

The kinds come in that order: the first two are what the documents
themselves say; a `missing-usual` gap is a lead, since the few that differ
may differ for a reason (the top of a hierarchy has no parent). Each gap has
`have` and `of`, the numbers of its rule. The answer has the rules: the
inverse pairs and the usual relationships, with their numbers, also those
that every document follows.

```rust
pub enum GapKind { OneSided, BrokenTarget, MissingUsual }
pub struct Gap { kind, id, other: Option<DocId>, edge_type, expected: Option<String>,
    target: Option<String>, direction: Option<Direction>, have: usize, of: usize }
pub struct Inverse { edge_type, inverse, have: usize, of: usize }
pub struct Usual { entity_type, edge_type, direction: Direction, have: usize, of: usize }
pub struct GapQuery { kinds: Vec<GapKind>, entity_types: Vec<String>, types: Vec<String>,
    include_expired: bool, page: Page }
pub struct Gaps { total, kinds: BTreeMap<GapKind, usize>, inverses: Vec<Inverse>,
    usual: Vec<Usual>, gaps: Vec<Gap>, next_offset: Option<usize> }
impl Graph { pub fn gaps(&self, query: &GapQuery) -> Gaps; }
```

A hidden node (expired or not yet valid at the instant, unless
`include_expired`) is never expanded through; the start node is never hidden.
Unresolved edges are counted in `omitted.unresolved`. Responses are not
shrunk by a character limit inside the engine; the MCP layer pages instead.

```rust
impl Graph {
    pub fn load(index: &Index, who: &Principal, at: Instant) -> Result<Self, GraphError>;
    pub fn neighborhood(&self, start: &DocId, depth: usize, page: Page, follow: &Follow)
        -> Result<Neighborhood, GraphError>;
    pub fn paths(&self, from: &DocId, to: &DocId, max_hops: usize, limit: usize, follow: &Follow)
        -> Result<Paths, GraphError>;
    pub fn relationships(&self, query: &RelationshipQuery) -> Result<Relationships, GraphError>;
    pub fn dependents(&self, texts: &Texts, changed: &DocId, old_lines: &[String],
        include_expired: bool, page: Page) -> Result<Dependents, GraphError>;
    pub fn changes(&self, since: Instant, until: Instant, filter: &Filter, page: Page) -> Changes;
    pub fn stated(&self, texts: &Texts, pairs: &[(DocId, DocId)]) -> Vec<Option<Stated>>;
    pub fn together(&self, texts: &Texts, ends: (&DocId, &DocId), include_expired: bool,
        page: Page) -> Result<Together, GraphError>;
    pub fn changes_of(&self, since: Instant, until: Instant, kinds: &[ChangeKind], filter: &Filter,
        page: Page) -> Changes;
    pub fn standing(&self, id: &DocId) -> Option<Standing>;
    pub fn current_version(&self, id: &DocId) -> Option<&DocId>;
    pub fn fold<T>(&self, hits: Vec<(DocId, T)>, options: &FoldOptions) -> Folded<T>;
}
pub struct Follow { pub types: Vec<String>, pub direction: Option<Direction>, pub include_expired: bool }
pub struct Page { pub limit: usize, pub offset: usize }
```

What the graph holds, and where it goes further than the plugin:

- The primitives follow the typed relationships: the edges of origins
  `relationship` and `body-link`. The plugin reads only the first; a body link
  is stored only where no frontmatter relationship has its target. Entity
  references, citations, and lineage are for PPR.
- A derived inverse is not followed: each authored edge is already read from
  both of its ends, so following both would count it twice. Only supersession
  reads one, so that a document which declares `superseded-by` is superseded.
- An edge outside its own `metadata` window at the instant is treated as one
  that leads to a hidden node.
- An edge of a document that the principal may not see is not loaded. One that
  leads to such a document is unresolved, exactly as one that leads nowhere,
  so an answer does not tell that the document exists.
- `dependents` leaves out, unless `include_expired`, the documents that are
  history: expired, not yet valid, or superseded.
- A title is the document's, else its file name without `.md`.
- A limit above its maximum is read as the maximum.

**Parity** (Requirement 7.5) compares node sets, edge sets, path sets, and the
normative orders above with the plugin's test expectations from
`tests/traverse.test.ts` and `tests/mcp-graph.test.ts`, and with the plugin's
answers over the pinned `design-patterns-for-ai` commit. The plugin is pinned
by commit in `eval/plugin.lock` (starting at `50a12c8`). Orders compare UTF-16
code units, as the plugin's `<` does (D18). Rust's `to_lowercase` and
JavaScript's `toLowerCase` differ for a few characters; titles with such
characters are listed in `docs/retrieval/reference/plugin-parity.md` with every other
intended difference, and the parity corpus check reports any it meets.

### Personalized PageRank (satisfies Requirements 8.1 to 8.3)

- **Nodes:** documents, passages, and entities in the principal's scopes.
- **Edges:** every valid typed edge with weight `strength × type weight`,
  multiplied by the trust factor of the source document only where the trust
  switch is adopted for the question type; document to its passages and back,
  all the passages of a document together weighing 1.0, so that a long document
  does not keep its mass to itself; document to entity at the
  `entity-reference` weight. Each node's outgoing weights are normalized to sum
  to 1.
- **At an instant:** documents and edges that do not hold then are left out,
  but for the documents that the question names and the versions they
  supersede: a question about the past of a thing may name what came later.
- **Subgraph:** nodes within 3 hops of any seed, at most 20,000 nodes in
  breadth-first order.
- **Personalization:** the best passages of the hybrid top 50 documents,
  weighted by their documents' fused scores, plus linked entities at 1.0 for
  tier 1 and 0.5 for tier 2; normalized to sum to 1.
- **Iteration:** power iteration, damping `d` (the probability of following an
  edge) chosen in phase 3 from {0.5, 0.85} by all-evidence recall@10 on the
  tuning split (ties go to 0.5), at most 100 iterations, stopping at L1 change
  below 1e-6. Scores are rounded to 1e-9, so that equal ones are equal on every
  machine.
- **Output:** documents ranked by their own mass plus their best passage's
  mass, top 50, fused with the lexical and dense lists by RRF at constant 60.
  The walk's list counts twice, as much as the two others together. Counted once,
  a document that only relationships lead to was lost behind 50 that have the
  question's words, and with it the end of a path.
  The first 10 documents of each list stay among the 50, so that many related
  documents cannot push out the best match of the text either. Documents that are
  related as the question says go before them.

```rust
// mif-retrieval-graph
pub struct TypeWeights { /* the table above, what the bundle declares over it, or all 1.0 */ }
impl TypeWeights {
    pub fn new(declared: BTreeMap<String, f64>) -> Self;
    pub fn uniform() -> Self;
    pub fn of(&self, edge: &Edge) -> f64;
}
pub struct RankGraph { /* nodes and edges that hold at the instant */ }
impl RankGraph {
    pub fn new(source: &RankSource, options: &RankOptions) -> Self;
    pub fn rank(&self, seeds: &Seeds, damping: f64) -> Walked;
    pub fn expand(&self, seeds: &[(DocId, f64)]) -> Vec<(DocId, f64)>;   // arm 5
}
pub struct Seeds { pub passages: Vec<(PassageKey, f64)>, pub entities: Vec<(String, f64)> }
pub struct RankOptions { at, weights, trust, named: &BTreeSet<DocId> }
pub struct Walked {
    pub documents: Vec<(DocId, f64)>,
    pub seeds: BTreeSet<DocId>,
    pub reached: BTreeMap<DocId, usize>,   // fewest hops from a seed
}
pub struct Tie { pub source: DocId, pub edge_type: String, pub target: DocId }
impl RankGraph { pub fn ties(&self, documents) -> Vec<Tie>; }   // edges among them
```

- An authored edge is walked from both its ends with the same weight, as the
  primitives read it from both, so the stored inverses are not loaded: they
  would count it twice, and a type with no inverse could not be walked back.
- A bundle's `.mif/config.yaml`, or an ontology, may give a relationship type a
  `weight` from 0 to 1 beside its `inverse`; `index_meta.type_weights` holds those
  below 1 of the types in use. Any other type counts 1.
- An entity whose URN is a document's identifier is that document, and so is one
  that exactly one document defines, for whoever may see it. Any other is
  a node joined to the documents that define or mention it. A merge that was
  accepted is followed: the entity it merged is the one it kept, and where both
  are documents, they are joined at the `entity-reference` weight.
- The mass of a node with no edge in the subgraph goes back to the seeds.

**The graph that is kept.** Reading the rows and building a `RankGraph` takes
longer than walking it, so a server keeps both from one question to the next
(`Graphs`):

- The rows are kept as long as the index names the same log of changes, the same
  number of the build, and the same time of indexing. Each set of changes that is
  written raises the number, one that only accepts or undoes a merge too, and leaves
  a random mark (`index_meta.written`). A new index file has a log of its own, and
  the mark tells a copy of the file that was put back from the original. An index from before the log is read for each question.
  Rows are kept only if no build was written while they were read.
- A graph serves every instant between two bounds. A bound is an instant at
  which a document or a relationship begins or ceases to hold.
- A question has a graph of its own when it names a document that does not hold,
  or that supersedes one that does not.
- No question waits for the graph of another. Two that need the same new one at
  the same time both build it.
- Only the server keeps graphs. `eval run` builds one for each question, so its
  response times still include that work.
- At most four principals and four graphs for each are kept. The one that was not
  asked for the longest goes first.

### Pipeline and routing (satisfies Requirements 4 to 10)

```mermaid
flowchart TB
  q["Query, principal, as_of"] --> u["Understand: aliases, entity linking, date parsing, filters"]
  u --> f["Pre-filters inside SQL: scope, namespace, types, validity"]
  f --> h["Hybrid: BM25 and dense, RRF 60, top 50"]
  h --> r{"Route"}
  r -->|"factual, aggregate"| rr["Rerank top rerank_candidates when configured, freshness and trust factors when adopted"]
  r -->|"relational, multi-hop, temporal, where adopted"| g["PPR over the masked typed graph"]
  g --> fu["RRF of lexical, dense, PPR"]
  fu --> rr
  rr --> a["Assemble: whole sections, relationship lines, supersession folding, conflicts surfaced, untrusted envelope"]
  a --> out["Results with citations and support status"]
```

Routing is a deterministic classifier, evaluated in this order:

1. **Temporal**: `as_of` given, a parsed date expression, or one of the words
   when, before, after, as of, current, previous, replaced, superseded,
   latest, or still.
2. **Aggregate**: how many, list all, every, which … most, or all of. In the
   concept, aggregate questions take the hybrid path; the community route is
   in the scale design.
3. **Relational or multi-hop**: two or more linked entities at tier 2 or
   better, or one linked entity plus a relation term (any relationship-type
   token, its words, or depends, related, connected, between, path, causes,
   leads to), or one linked entity after a phrase of the ontology (see "Ordinary
   words for a relationship").
4. **Factual**: anything else.

A relation term is matched as whole words, whatever their case: the words of a
type are those between its hyphens, without its namespace prefix, and the types
are the core ones, their inverses, and those that the principal's documents
use. The words of a type are compared without the endings of a verb and without
small words, so "Who supplies X" has the words of `supplied-by`. The words
inside a name that the question is linked by say nothing of its route.

**Entity links of a question** (Requirements 6.1, 6.2). The names in `aliases`,
save those of entity types, are compared with the question word by word, from
the left, the longest first; each that is in the question links what it names
at tier 1. If none is, the question's vector is compared with those of the
entities in the principal's scopes, and the best links at the tier that
`assign_tier` gives it, or not at all. Links are in the answer's trace and are
never stored.

```rust
// mif-retrieval-pipeline
pub enum Mode { Auto, Hybrid, Semantic, Graph }
pub enum Route { Temporal, Aggregate, Relational, Factual }
pub enum Walk { Rank, Neighbors, Names }                  // arms 6, 5, and 7
pub struct Plan { pub graph: Option<Walk>, pub freshness: bool, pub trust: bool }
pub struct Routing {                                      // routing.toml
    pub damping: f64,
    pub typed_weights: bool,
    pub linked_first: bool,
    pub abstain_threshold: Option<f64>,
    /* a Plan for each Route */
}
pub struct Link { pub mention: Option<String>, pub entity: String, pub document: Option<DocId>, pub tier: u8 }
pub struct Trace { pub links: Vec<Link>, pub seeds: BTreeSet<DocId>, pub reached: BTreeMap<DocId, usize> }
```

`Mode::Auto` takes the route's path, `Mode::Graph` the graph stage whatever the
route, and the others neither.

`mif-retrieval search <root> <question>` runs the pipeline from the command
line, over the index that `mif-retrieval index` wrote, with the same settings.
`search`, `serve`, and `entities` need no `<root>` when `--index` names the
index, as one that a release was loaded into has no folder.

The questions that the relationships answer are commands too (D62), each a
call of the tool that the server offers, through the same `Engine`, so that a
command and a tool cannot answer differently:

| Command | Tool | Arguments |
|---|---|---|
| `mif-retrieval impact [<root>] <concept>` | `mif_retrieval_trace_impact` | `--include-expired`, `--relationships-depth`, `--relationships-limit`, `--relationships-offset`, `--as-of` |
| `mif-retrieval connect [<root>] <from> --to <to>` | `mif_retrieval_find_path` with `include_text` | `--max-hops`, `--paths`, `--include-expired`, `--as-of`; the page is of the lines about both |
| `mif-retrieval changes [<root>] --since <date>` | `mif_retrieval_list_changes` | `--until`, `--kind`, `--namespace`, `--entity-type`, `--concept-type` |
| `mif-retrieval gaps <root>` | `mif_retrieval_find_gaps` | `--kind`, `--entity-type`, `--type`, `--include-expired`, `--as-of` |

Each takes `--limit`, `--offset`, and `--json`, which writes the tool's answer
as it is. Without `--json` the answer is written for a person: every line of a
document whole, without the tags that name its document, and the offset of the
next page when there is one. A call that the tool refuses ends the command
with the problem's detail and its exit code.

Hits with equal scores share a rank before fusion, since text that many
documents repeat matches equally in all of them. Measured on
`design-patterns-for-ai` at `9739f104b4aa`, without a reranker, against the
hybrid arm of phase 0: single-hop recall@10 0.950 (0.929), multi-hop
all-evidence-recall@10 0.436 (0.396), aggregate recall@50 0.987 (0.892). The
phase 1 gate repeats this with intervals.

Phase 3 writes `routing.toml`, which records for each question type whether
its graph arm passed the adoption gate, the damping, the type weights, and the
factors. It is built into the program; the configuration key `routing`, and the
option `--routing`, name another. A type that failed routes to the hybrid path
(Requirement 8.5).

**What was measured** (2026-12-17; the tuning split of the proving bundle and of
`design-patterns-for-ai`, pooled, with no reranker). A switch is on only where
it gains at least 1 point:

| Choice | All-evidence recall@10 of the graph arm, multi-hop | Decision |
| --- | --- | --- |
| Damping 0.85 against 0.5 | 0.228 against 0.183 | 0.85 |
| Typed against uniform weights | 0.228 against 0.232 | Uniform |
| Freshness factor | At most +0.7 points on any question type | Off |
| Trust factor | Temporal 0.726 to 0.620, single-hop -0.9 points | Off |
| Folding what was superseded | No change in the scores; the server folds (Requirement 9.2) | On in the server |

Adoption, on the held-out questions of both corpora, against arm 4. The tuning
was frozen before the first run. Two defects found on the tuning split were
then corrected (a date inside a name, and questions that state what is not
there), and the run was repeated; the decisions were the same in both. The
numbers are of the second:

| Questions | Arm | Difference | Better, worse | p (Holm) | Passed |
| --- | --- | --- | --- | --- | --- |
| Multi-hop | 5, `neighbors` | +0.169 | 26, 0 | < 0.0001 | Yes |
| Multi-hop | 6, `graph` | +0.123 | 19, 0 | < 0.0001 | Yes |
| Multi-hop | 7, `graph-only` | +0.474 | 81, 8 | < 0.0001 | No: -0.111 on the pinned vault |
| Temporal | 5, `neighbors` | +0.196 | 19, 1 | 0.0001 | Yes |
| Temporal | 6, `graph` | +0.109 | 10, 0 | 0.0029 | Yes |
| Temporal | 7, `graph-only` | +0.391 | 36, 0 | < 0.0001 | Yes |
| Aggregate | 5, `neighbors` | +0.071 | 10, 1 | 0.0059 | No: -0.003 on the pinned vault |
| Aggregate | 6, `graph` | +0.083 | 10, 0 | 0.0029 | Yes |
| Aggregate | 7, `graph-only` | +0.084 | 11, 0 | 0.0020 | Yes |

Arm 6 is what Requirements 8.1 to 8.3 describe, so it is what the routing has,
for relational and temporal questions. Aggregate questions stay on the hybrid
path, as the routing above has it, although arm 6 passed for them too: that, and
whether another arm should take the place of arm 6, is the owner's to decide.
One caution about all of these numbers: the gold questions are made from paths
of the graph, and name documents by their exact titles. That favors every arm
that starts from names, arm 7 most of all.

**Linked documents first** (D52, D53). In `Mode::Auto`, on every route, and
where `linked_first` in `routing.toml` is true, the documents found are put in
this order:

1. each that a name in the question means (tier 1), when the name can mean no
   other;
2. those related to what is named in the way that the question says, with the
   most names first, and among equals those of the kind asked for;
3. those of the kind asked for that are related to what is named in any way, with
   the most names first;
4. the others. Inside each part the order stays as it was.

- **The relationship.** For each name, the types considered are those that the
  named document has, in either direction. The question is read with "it" for
  each name and without the kind asked for. It says a type when the type's own
  words are in it, whatever their endings ("constrains" for `constrained-by`),
  though "us" is not `uses` and only a "part of" it is `part-of`.
  When it says none, it means the types closest to it: the cosine of its vector
  with that of the type's words, or of these and the type's description in the
  ontology, whichever is more, must be at least 0.30, and every type within 0.02
  of the closest counts. `relates-to` is meant only when it is said. A question
  with nothing but small words beside the name ("what is A", "tell me about A")
  says none.
- No list of wordings is built in: what a type means comes from the bundle's
  ontologies. The direction is not read, because questions say it loosely.
- **The kind** only refines: without one, (2) holds alone. With one, types that
  lead to nothing of that kind are left out, unless none does.
- The kind asked for is an entity type of a document the principal may see, said
  after a word that asks ("which systems", "is there a policy", "how many").
  Between the two may be small words, a few such as "larger" or "kind of", and a
  possessive name ("which of A's systems"). It may be the whole name or the last
  words of it ("capability" for `business-capability`), in either number. A noun
  right before a name ("what is the policy A") belongs to the name, and a verb
  that is also a kind ("how does A process refunds") asks for nothing.
- Without a name, or with neither a relationship nor a kind, nothing moves.
- Any authored relationship that holds at the instant counts; with
  `include_expired`, one of any time. What is named counts whatever its own
  dates. What was merged into a document counts as it.
- The order is applied before the list is cut to its depth, so a document that
  either search found can come up from below the cut. Nothing that neither found
  is added. Scores do not change, so they may fall and rise along the results.
- A reranker gets the best of this order, and what it reranked is in its order.
- The vectors of the types are in `index_meta.meanings` (JSON: by type, its texts
  and their vectors). An index run embeds only those that it does not have. An
  index without it has only the types' own words.
- A question with a name that says something of it costs one more embedding,
  which is announced and timed as the `embed` stage. If it fails the search
  fails, as when the question itself cannot be embedded.

**Context assembly**: each result carries its best section, up to six
relationship lines, its authored citations with roles, its freshness and
standing, and its `conflicts-with` neighbors as titles. `relationships_total`
says how many relationships it has; `list_relationships` pages through them. Superseded hits fold
under the current version as the plugin's `foldHits` does, with at most three
superseded notes. A page of results ends at 8,000 tokens (D56; it was 2,000 while
long sections were cut): the sections and the relationship lines (a type and a
title each) count, by the embedder's tokenizer. The count is of the whole text:
the tokenizer of all-MiniLM-L6-v2 stops at what the model reads, so a long text
is counted in parts.

- A result shows whole lines, and `shows` says which (D57):
  - `section`: its whole section (through the `sections` table), where that has
    at most 2,600 characters, as nine sections in ten of the owner's vault do.
  - `block`: of a longer section, the block that the passage is from: the
    lines around it up to the blank lines, which is its paragraph, list, or
    table. Of a block of more than 2,600 characters, only the lines that the
    passage is from, and above rows of a table its two head lines.
  - `passage`: the passage that was found, where it is a part of one very long
    line (the lines it is from have more than 10,400 characters) or its lines
    are not found.
  With `block` and `passage`, `section` says where in the document the section
  starts (`offset`) and how long it is (`chars`), for `get_concept` to read it.
- A passage is the model's unit, not the reader's: it is cut by size, and in
  the owner's vault 3,095 passages start within a table, below its head. The
  lines that a passage is from are found by their letters and digits, without
  the addresses of links, which a passage does not have: the run of lines with
  the most of it, where a line of fewer than 12 between two of them belongs.
- The first result that does not fit ends the page, and `next_offset` says
  where the next goes on. The very first is always there, whatever its length.
- Relationship lines to other results come first, then the order of
  `list_relationships`. Only relationships that hold at the instant are shown.

```rust
pub fn assemble(index: &Index, graph: &Graph, who: &Principal,
    documents: &[(DocId, Option<PassageKey>)], most: usize,
    count: &dyn Fn(&str) -> usize) -> Result<Vec<Piece>, PipelineError>;
pub struct Piece { doc, heading, text, shown: Shown, longer: Option<Place>, relationships, relationships_total,
    conflicts_with, citations, freshness, tokens }
pub struct Place { offset, chars }
pub enum Shown { Section, Block, Passage }
pub fn block(section: &str, passage: &str) -> (String, Shown);
```

**Untrusted envelope** (Requirement 10.5). Every document-derived string is
placed under an `untrusted` object in the response, and its text is wrapped as
`<retrieved-content doc="…">…</retrieved-content>`. Before wrapping, every
case-insensitive occurrence of `<retrieved-content` or `</retrieved-content`
inside the text has its `<` replaced by `&lt;`, and the `doc` attribute value
is the document identifier, which can hold no quote or angle bracket. Short
names (a title, a path, a heading, a type) are under `untrusted` with the same
replacement but without the tags, which would be longer than they are. A fixture
canary contains a closing tag to test this.

**Claim check** (Requirements 10.3, 10.4; done with the server in task 2.5, since the tool is part of its surface) ports the figure and date extraction
and the "stated" rules of the plugin's `src/engine/claims.ts`, applied to the
draft answer the agent submits with `check_claims`, against the evidence of
the identifiers it cites. The plugin's own `check_claims` checks a vault
concept's claims against what that concept cites; this tool reuses its rules
on a draft answer instead. The response holds `checks: "figures-and-dates"`;
`supported`, which is false when a figure is missing, else null when one is
unclear or no sentence got a verdict, and `without_verdict`,
the number of those that got none; a `sentences` list giving, for each sentence,
`checked` (false when it got no verdict; its `supported` is then null), the cited identifiers whose text states its
figures and dates, and whether it is supported; and the cited identifiers that
do not resolve to a document the principal can read. The server keeps no
session state, so the check needs only the answer and its cited identifiers.
The plugin lets a line that says "(computed" state any figure; a draft answer
cannot excuse itself that way.

A sentence gets no verdict when it has no figure or date, and when the check
cannot tell. Only numbers in digits are read. Words such as "thirty-four", "45
million", or "half a percent" are noticed and get no value. So the check cannot
tell when the sentence has such words, when a passage about the same thing has
them and none has the figure in digits, or when a passage has the figure but
shares only a number in words with the sentence ("Team Seven", and a row of a
table for "Seven"). "One", and other numbers below ten without a unit, are no
figure. The sentence lists what could not be told in `unclear`. A passage
with a number in words and no other word, such as a row of a table, can be about
anything.

To read such words as values was tried and given up (owner, 2026-12-30): each
review found another way to write a number that got a wrong verdict. On 2,017
sentences of four sets of documents, both ways reported about 88% of the false
figures in digits.

**No verdict, but facts (D64)**: a search does not say whether the documents
answer the question. `untrusted.question` has what a reader judges by, for the
first four documents that the question names (D65): those whose whole title
it has (as D63 finds them), then those that the search linked it to
(`Found::links`), each once and each with how it was `matched`:

| Member | Holds |
|---|---|
| `names[]` | The document, `matched` (`title`: the whole title, one of a single word as written; `name`: a name of the document in any case, as the pipeline's linking finds it; `part`: the question has the title of the document before it, which has no relationships that hold, and this one has some and that title in a longer one; `alike`: neither, and the document is the one most like the whole question, which may not be what is meant), and `relationships`: for each type it has, how many it `declares` and how many are `declared_by` others, whatever their dates, and how many of those are `not_holding` at the instant. A type that is not listed is one it has none of |
| `pairs[]` | For each document and the next one named, with the one that is meant in place of a document without relationships: the only `part`, or the document whose longer title the question has around the short one, unless another named document has the very same title and relationships that hold: `declared` (the types that one declares to the other, and which of the two), `hops` (the shortest path, null when none of at most 6 joins them), and `shared` (how many documents have a relationship with both) |

An answer about a document that was given by a name, such as one of
`get_concept` or `find_path`, has `untrusted.also_named` when that name is the
whole title of one document and part of the title of others. It has an entry
for each such name: `name` as it was given, `taken_for`, the document that the
answer is about, `others`, at most five, those with the most relationships that
hold first, and `others_total`. A refusal has it too, and a prompt says it in a
message of its own. A search never takes a document that has ended or was
superseded for the one that is meant.

The counts of a name are of every relationship with another document
(`Graph::by_type`), since a question may be about another time; a pair is of
what holds at the instant, as `find_path` follows it (`Graph::between`). An answer of 2026-12-17 and before had
`supported` and `reason` in their place; two attempts to make that verdict
right by the wording of a question failed on a vault that they were not made
with (45% of the questions without an answer recognized, 14% of those with
one doubted), and a verdict that is wrong is worse than none.

The pipeline still finds, where the graph stage runs, whether a relationship
that the question states is there, and the log's outcome is `abstained` when
it is not: a count for the operator, and for the harness's abstention metric,
and never part of an answer. A question states a relationship where the words before a name, or
before the noun in front of it, are those of a type in use, compared as the
router compares them. In use is a type that a document the principal may see has,
or its inverse. A core type that none has is not: the words "used by" may then
stand for another type, such as `executed-by`, so they state no type. It is there when:

- each name with a stated type has a relationship of that type, or of one with
  the same words, in either direction (`uses` and `used-by`; and the four types
  by which one thing is the source of another count as one); and
- each two names in a row have a document that is related to both as stated. If
  a type is stated of only one, a relationship between the two will do, and if
  of neither, a path between them of at most 3 hops.

Documents and edges that do not hold at the instant do not count, but for the
documents that are named.

**Ordinary words for a relationship.** An ontology may give a relationship
`phrases` (MIF 1.8.0): `forward` reads from the document that has the
relationship to its target ("is looked after by"), `backward` the other way
("looks after"). They count where a question states a relationship, and make a
question with one named document relational. Like the words of a name, they say
nothing else of its kind: "looks after" is not about time. They do not change the
order of the documents.

- The words for a type are those of the nearest ontology of a chain that states
  any. Those of ontologies that do not extend each other are put together. A
  phrase that the ontology check calls `unusable-phrase`, and phrases in
  conflict, are left out. The words for a symmetric type count both ways. They
  are in `index_meta.phrases`; an index without it behaves as before.
- A phrase counts where it stands right before a name, or before the one noun in
  front of the name ("is looked after by the gardener A"). A small word or a
  preposition is no such noun: "is looked after by A" is not "looks after".
- The words are compared without the endings of a verb. "Is" and its other forms
  are one word, and "a", "an", and "the" say nothing. "Is" at the start of a
  phrase may be missing ("looked after by A"), unless the rest is then a phrase
  of the other way. "Is stored" is never "stores".
- A `forward` phrase asks for a relationship that leads to the named document,
  a `backward` one for one that starts there. Where the words are in both, or are
  only those of the type, either way counts.
- The phrase with the most words holds; an "is" at its start does not count.
  Between a phrase and a type's name it is the one with more words that say
  something; if they have as many, both count.
  For the same type and its inverse the phrase then counts and not the name. The
  four types by which one thing is the source of another still count as one, each
  the way that the phrase says.

**The limit.** The words help only where a question uses them before a name. This
was measured in `auto` on a collection of 4,112 invented records, with the words
of its ontology and without them:

| Questions | Without an answer, recognized without the words | With the words | With an answer, wrongly marked |
|---|---|---|---|
| 300 in fixed wording | 43 of 60 | 56 of 60 | 0 of 240 |
| 200 worded freely | 1 of 100 | 15 of 100 | 0 of 100 |

An AI model wrote the 200 questions, and no person did. Whoever wrote the words
did not see them, and they were run once. The target of 0.8 holds for the fixed
wording only (owner, 2026-12-30). A question that is not marked may still have no
answer in the records.

With a reranker, `abstain_threshold` in `routing.toml` adds a second rule: the
best score must reach it. None is set. On the tuning questions of
`design-patterns-for-ai` the best score had a median of 0.997 where there is an
answer and 0.996 where there is none, and no threshold within 2% false
abstentions caught one question more; on those of the proving bundle it would
have caught 1 of 200. What is asked for is always close to something in the
index.

### MCP server (satisfies Requirements 12 and 23)

| Tool | Main inputs | Notes |
| --- | --- | --- |
| `mif_retrieval_search` | `query` or `similar_to`, `min_cosine`, filters (`namespace`, `entity_type`, `concept_type`), `mode` (hybrid, semantic, graph, auto), `include_expired`, `limit`, `offset`, `as_of` | `auto` uses the router. The answer names in `better_asked` the tools that answer more of the question (D63) |
| `mif_retrieval_get_concept` | `concept`, `section`, `include`, `max_chars`, `offset`, `revision`, `as_of` | The whole text, in pages |
| `mif_retrieval_read_concepts` | `concepts` (1 to 20), `about`, `max_chars`, `offset`, `revision`, `as_of` | The whole texts of several, in the order given, in pages; with `about`, how each is related to that document |
| `mif_retrieval_list_relationships` | the plugin's inputs: `concept`, `combine`, `depth`, `direction`, `types`, `path`, `path_to`, `neighbor_counts`, `counts_only`, `include_expired`, `limit`, `offset`, `as_of` | |
| `mif_retrieval_expand_neighborhood` | `id`, `depth`, `types`, `direction`, `include_expired`, `include_text`, `limit`, `offset`, `as_of` | Inputs as the plugin's, and `offset` |
| `mif_retrieval_find_path` | `from`, `to`, `max_hops`, `types`, `direction`, `include_expired`, `include_text`, `lines_limit`, `lines_offset`, `limit`, `as_of` | Inputs as the plugin's, but `from` and `to` are named as `concept` is, and `include_text` gives with each document the first line of it that links the next, or of the next that links it (D61) |
| `mif_retrieval_list_dependents` | `concept`, `old_lines`, `include_expired`, `limit`, `offset`, `as_of` | Inputs as the plugin's |
| `mif_retrieval_check_claims` | `answer`, `cited` (identifiers) | No `as_of`: checks against the cited documents as indexed |
| `mif_retrieval_list_changes` | `since`, `until`, `kinds`, filters, `limit`, `offset` | `since` and `until` take the place of `as_of`; `kinds` is not in the plugin (D60) |
| `mif_retrieval_trace_impact` | `concept`, `include_expired`, `relationships_depth`, `relationships_limit`, `relationships_offset`, `limit`, `offset`, `as_of` | Not in the plugin (D58); the relationships are in a list of their own (D72) |
| `mif_retrieval_find_gaps` | `kinds`, `entity_type`, `types`, `include_expired`, `limit`, `offset`, `as_of` | Not in the plugin (D59) |

`concept`, `path_to`, and `similar_to` name a document by its identifier, its
path in the bundle, or its whole title; the other inputs that name one take
its identifier. A title that several documents have is refused with their
identifiers. `min_cosine` needs `similar_to` or the mode `semantic`, whose
score is a cosine. The `mode` of an answer is what took part: `graph`, `hybrid`,
or `semantic`. A depth or a length beyond its bound is refused; a `limit` is read as
the nearest it can be. A relationship type that no document uses is refused with
those that are used, since a mistyped one would look like an answer.

**Pages of text** (D56). `get_concept` and `read_concepts` give a text of any
length in pages of at most `max_chars` characters (200 to 50,000, 20,000 when
the call does not say). Offsets count characters (Unicode scalar values) of the
text, or of the texts one after the other.

- A page ends after the last line end that fits, else after the last space,
  else at the most that fits. The pages joined are the text, character for
  character.
- `total_chars` is the length of all of it, and `next_offset` where the next
  page starts, absent on the last page. An offset beyond the end is refused.
- `revision` stands for the content that was read. A call that gives the one of
  an earlier page is refused when a document has changed since, so that no one
  joins the pages of two versions.
- Each text of `read_concepts` says which characters of its document it has
  (`from`, `chars`, `total_chars`). A document longer than a page goes on in the
  next. With `about`, each has `relation`: the shortest chain of relationships
  from that document to it, of at most four hops, empty when there is none.

A response is one object. What the server says itself (the instant, totals,
the offset of the next page) is at its top, and everything that comes from
documents is under its `untrusted` key. `index` is in the answer of every tool: when
the index was built, and how many whole seconds ago (D69), and how the server keeps it
up to date, when it does (Requirement 2.13):

```json
{"as_of": "2026-12-17T09:00:00Z", "mode": "graph", "reranked": false,
 "total": 12, "excluded_expired": 0, "folded_superseded": 1, "next_offset": 10,
 "index": {"built_at": "2026-12-17T08:00:00Z", "age_seconds": 3600, "update": "watching"},
 "untrusted": {"results": [{"id": "urn:mif:...", "title": "...", "path": "...",
   "score": 0.03, "freshness": "fresh", "heading": "...",
   "text": "<retrieved-content doc=\"urn:mif:...\">...</retrieved-content>",
   "relationships": [{"type": "uses", "direction": "outgoing", "id": "urn:mif:...", "title": "..."}],
   "conflicts_with": [{"id": "urn:mif:...", "title": "...", "path": "..."}],
   "citations": [{"url": "...", "title": "...", "role": "source"}]}]}}
```

`list_changes` has `complete_until` when `until` is later than the build of the index: a
change to a document after that instant is not in the answer, and for a release one made
before it can be missing too (D69). `until` stays as it was asked,
because a document in the index can stop holding after the build. The problem "No such
document" names the instant of the build in its `suggested_fix`, with what to do: to wait for
the server, or to run the command `index` with the arguments of the last time.

A refused or failed call is a tool result with `isError` whose text block is the
problem document as JSON. It has no structured content, which would have to fit
the tool's output schema. Where a problem must quote documents, such as the
relationship types in use, it has an `untrusted` key too. When the server keeps the
index up to date, `index.update` says how that stands, as in an answer, but without
`built_at`. A call of a tool that does not exist is a protocol error, and so is a refused
prompt, resource, or completion: the `data` of the error then has `index.update`.

```rust
pub struct Settings {
    pub file: PathBuf,
    pub who: Principal,
    pub embedder: Box<dyn Embedder>,
    pub reranking: Result<Option<Reranking>, String>,
    /// The clock, unless a run is to be repeated (`serve --now`, for the harness).
    pub now: Option<Instant>,
    /// What the answers say of the updates of the index.
    pub updates: Updates,
    pub log: Box<dyn Fn(&Event) + Send + Sync>,
}
impl Engine {
    pub fn new(settings: Settings) -> Result<Self, ToolError>;
    pub fn call(&self, tool: &str, arguments: Map<String, Value>) -> Result<Value, Refusal>;
}
pub fn serve_stdio(engine: Engine) -> Result<(), ServeError>;
```

Each call opens the index anew, read-only, so it answers from the last build
and calls can run at the same time. It reads in one transaction, so an update that
ends meanwhile is in no part of its answer. A panic in one fails that call alone,
which is why the release build unwinds.

The plugin's `detail` and `response_format` inputs are left out: every
response is structured content with a fixed shape. The server uses rmcp 3.13
(the version `mif-rs` resolves) over standard input and output, with a fixed
`tools/list` order and strict argument schemas. It negotiates the protocol
revision a client asks for among 2025-06-18, 2025-11-25, and 2026-07-28
(rmcp's `LATEST`), so clients that still send `initialize` work; the server
keeps no state between calls under any of them (Requirement 12.5).

### The protocol beyond tools (satisfies Requirement 23)

What the server does with each feature of revision 2026-07-28. Pages are those
of <https://modelcontextprotocol.io/specification/2026-07-28>; the extensions
are pinned to `ext-skills` `c040fe2`, `ext-apps` `2026-01-26`, and `ext-events`
`537c03d`, the last of which is in beta.

| Feature | Here |
| --- | --- |
| Discovery, revisions | `server/discover`; `initialize` for clients of 2025 |
| Tools | The eleven, each with a title, annotations, and an output schema |
| Resources, templates | Documents, the index itself, the skill, and the view |
| Prompts | Five |
| Completion | Arguments of prompts and templates that name a document |
| Elicitation, form mode | Which of several documents a name means |
| Elicitation, URL mode | None: the server never needs a credential |
| Multi round-trip requests | How elicitation is done for clients of 2026 |
| Subscriptions | Changed documents and the changed list, from each build, and how the index is kept up to date |
| Progress, cancellation | Each stage of a call; before the next stage |
| Pagination | Resources, by cursor. The other lists fit one page |
| Caching | On every result that can be kept |
| Structured content | Every answer. Its text block is the same JSON, for older clients |
| Resource links in answers | None: each `id` in an answer is already the address of a resource |
| Images, audio, icons | None: the index holds text |
| Sampling, roots, protocol logging | None (D43) |
| Skills, Apps, Events | Below (D44) |
| Tasks | None (D44) |
| Streamable HTTP, authorization | The scale design |

**Resources.** An identifier is itself an address, so what an answer cites can
be opened as it stands.

| Address | Holds | Listed |
| --- | --- | --- |
| `urn:mif:{uuid}` | The document's text as `text/markdown`, between the tags of the envelope | Each document, by path |
| `mif-retrieval://doc/{+path}` | The same, by path in the bundle | As a template |
| `mif-retrieval://index` | When and with which models the index was built, how it is kept up to date (`update`), and what is in it for this principal: documents, namespaces, entity types, concept types, and relationship types with their numbers | Yes |
| `skill://mif-retrieval/...` | The skill | Yes |
| `ui://mif-retrieval/neighborhood.html` | The view | Yes |

A listed document has its title, summary, and the time it was last modified,
but no size, which would need the text of each to be read; the envelope's replacement applies to names and summaries. `_meta`
has its freshness and, when it was replaced, the current version. A page has 100
documents in path order, and a cursor is the path it ends with; since each page
is read for the principal, a cursor that a client made up shows nothing more.
An address that leads to no document, or to one the principal may not read, is
the protocol's error for a resource that is not found either way: `-32602`, or
`-32002` for a client of 2025.

**Prompts.** `answer` (`question`, `as_of`), `trace_impact` (`concept`),
`compare` (`first`, `second`), `what_changed` (`since`, `until`), and
`check_draft` (`draft`). Each is one user message that says which tools to
call, in which order, and what to hold the answer to; those that name documents
embed them as resources. An argument is put in as quoted data and cannot close
its quotation.

**Completion** (`concept`, `first`, `second`, `uuid`, `path`) suggests at most 100
documents: those whose title or path starts with what was typed, then those
with a word that starts with it, then those that contain it, each by path.
Titles that several documents have are suggested as paths. At most 20
completions a second are answered; one beyond that is refused.

**Elicitation.** When an argument of a tool or a prompt that names a document
is a title that several documents have and the client has declared form elicitation, the server
asks with a list of the candidates: title, path, and identifier. A client of
2026 gets an `input_required` result and calls again with the choices; the
server keeps nothing and sends no `requestState`, since the repeated call has
the same arguments and each choice is checked against the candidates of that
moment. A client of 2025 is asked by a request during the call. All names of one
call are asked about together. A refusal, a closed dialog, or a choice that is
no candidate gives the `mif-retrieval-mcp-invalid-argument` problem with the identifiers.

**Subscriptions.** While a client listens, and only then, the server looks every
two seconds at which build the index is of, and at how it is kept up to date. After a new
build it sends
`notifications/resources/updated` for each subscribed document whose content
changed or that is gone, for `mif-retrieval://index` at each build, and
`notifications/resources/list_changed` when documents came, went, or were
renamed. When only the state of the updates is another, such as `failed` after `watching`,
it sends the first of these for `mif-retrieval://index` alone, whose `built_at` is then the
same. A client of 2025 listens from its first `resources/subscribe` or
`resources/list`. Tools, prompts, and skills change only with the program,
so the server does not claim to notify of them.

**Caching.** Tools, prompts, templates, skills, and the view are the same for
everyone: one hour, `public`. Documents, their list, and `mif-retrieval://index`
depend on the principal: ten seconds, `private`.

**Skill.** `skill://mif-retrieval/SKILL.md` says which tool answers which kind
of question, how to page, how to ask about a past day, and to hold a draft to
the documents. `references/tools.md` has an example call per tool. Both are
compiled in, with their digests, and `directoryRead` is declared.

**Events.** One type, `document.changed`, by `poll` and `push`; a webhook needs
callers that are known, so it waits for the shared server. Arguments:
`namespace`, `entity_type`, `concept_type`, and `change` (`added`, `updated`,
`removed`). Data: `change`, `id`, and, under `untrusted` and unless it was
removed, `title`, `path`, and `entity_type`. An index does not keep what it knew
of a removed document, so a removal has only the identifier and passes every
filter but `change`.

Events come from schema version 2. It also makes the tables of entities and of
their names anew, with a row for each document that names an entity, and with
vectors; they are empty until the next build, which finds the names of every
document it reads changed and writes them. A document that it keeps without
reading it, such as one that a release no longer holds, gets its title as a name,
and the rest when its text is next read. Development builds made `entity_types`
in version 1, so it is dropped if it is there:

```sql
DROP TABLE alias_fts;
DROP TABLE aliases;
DROP TABLE entities;
DROP TABLE IF EXISTS entity_types;
CREATE TABLE entities (urn TEXT NOT NULL, source_doc TEXT NOT NULL, entity_type TEXT,
  name TEXT NOT NULL, defined INTEGER NOT NULL, text TEXT NOT NULL,
  dim INTEGER NOT NULL, vector BLOB NOT NULL, PRIMARY KEY (urn, source_doc));
CREATE INDEX entities_source ON entities (source_doc);
CREATE TABLE entity_types (ontology_id TEXT NOT NULL, name TEXT NOT NULL, text TEXT NOT NULL,
  dim INTEGER NOT NULL, vector BLOB NOT NULL, PRIMARY KEY (ontology_id, name));
CREATE TABLE aliases (id INTEGER PRIMARY KEY, alias TEXT NOT NULL, target TEXT NOT NULL,
  kind TEXT NOT NULL, source_doc TEXT, UNIQUE (alias, target, source_doc));
CREATE INDEX aliases_source ON aliases (source_doc);
CREATE VIRTUAL TABLE alias_fts USING fts5(alias, content='aliases', content_rowid='id',
  tokenize = 'unicode61');
CREATE TRIGGER aliases_ai AFTER INSERT ON aliases BEGIN
  INSERT INTO alias_fts (rowid, alias) VALUES (new.id, new.alias); END;
CREATE TRIGGER aliases_ad AFTER DELETE ON aliases BEGIN
  INSERT INTO alias_fts (alias_fts, rowid, alias) VALUES ('delete', old.id, old.alias); END;
CREATE TRIGGER aliases_au AFTER UPDATE ON aliases BEGIN
  INSERT INTO alias_fts (alias_fts, rowid, alias) VALUES ('delete', old.id, old.alias);
  INSERT INTO alias_fts (rowid, alias) VALUES (new.id, new.alias); END;
CREATE TABLE doc_changes (build INTEGER NOT NULL, ord INTEGER NOT NULL, at TEXT NOT NULL,
  doc_id TEXT NOT NULL, acl_scope TEXT NOT NULL, change TEXT NOT NULL, PRIMARY KEY (build, ord));
CREATE INDEX doc_changes_scope ON doc_changes (acl_scope, build, ord);
INSERT INTO index_meta (key, value) VALUES
  ('change_log', lower(hex(randomblob(8)))), ('build', '0'), ('dropped', '0');
PRAGMA user_version = 2;
```

A build writes its rows in its own transaction, from the difference between the
documents before and after it: a row for a new document, for one whose content
hash differs, and for one that is gone. A document that moves to another scope
is removed from the one and added to the other. `index_meta` has `change_log`, a
random identifier of the log, `build`, the number of builds, and `dropped`, the
last build whose rows are no longer kept. The table keeps the last 10,000 rows,
and drops a build as a whole. A server that reads a version 1 file does not
declare Events.

A cursor names the log and the build, and, when a page ended inside a build,
how many of the principal's changes of it were delivered, so its value tells
nothing of other scopes. A cursor of another log, or older than what is kept,
starts from now with `truncated`. An event's identifier is the log, the build,
the document, and the change. The data of an event is what the index holds when the event
is read: a document that is gone by then is reported like a removed one.
A stream sends a heartbeat every 30 seconds, or as often as the client asks
from 5 seconds to 5 minutes. A client may have 16 streams.

**View.** `expand_neighborhood` and `find_path` name the view in `_meta.ui`. It
is one HTML file without any address in it: the documents as nodes by hop, the
relationships as arrows, filters by relationship type, and the text of the
chosen document. Choosing a node reads it with `get_concept`; opening it calls
`expand_neighborhood`. It takes the host's colors and fonts, and falls back on
the organization's in light and dark. It works from the keyboard and is read by a
screen reader as a list. Text from documents goes in as text and never as
markup, and the tags of the envelope are taken off only there. A host without
the extension shows the answer as before.

```rust
impl Engine {
    pub fn call(&self, tool: &str, arguments: Map<String, Value>, watch: &dyn Watch)
        -> Result<Value, Refusal>;
}
/// How a call is followed while it runs.
pub trait Watch {
    fn begins(&self, stage: Stage);
    fn cancelled(&self) -> bool;
}
```

Each of these requests that reads the index is logged as a `request` event whose
`tool` is the protocol's method, such as `resources/read`; a stream is logged
when it opens.

### Logging (satisfies Requirement 22)

`mif-retrieval-core` defines the log events as Rust types (`Event`), and
`mif-retrieval-commands` writes them, one JSON object per line, to standard error
or to the file named by `--log-file` or `log.file`. `--log-level` or
`log.level` is `off`, `error`, `warn`, or `info` (the default). Standard
output carries only MCP messages while the server runs (Requirement 22.1).

| Event | Level | Fields besides `at`, `level`, and `event` |
| --- | --- | --- |
| `request` | info | `request_id`, `tool`, `outcome` (ok, abstained, or a problem type), `duration_ms`, `stages` (milliseconds by stage), `results`, `index_version` |
| `stage` | warn | `request_id`, `stage`, `result` (`fallback` or `failed`), `problem_type` |
| `index` | info, or warn when it failed | `run_id`, `outcome`, `added`, `changed`, `removed`, `skipped`, `duration_ms`, `index_version` |
| `lifecycle` | info | `state` (`started` or `stopped`), `version`, `index_version` |
| `panic` | error | `file`, `line` |

`index_version` is the instant at which the index was built.

The server makes `request_id`, a ULID, when a request arrives. The stages are
`understand`, `embed`, `lexical`, `dense`, `graph`, `fuse`, `rerank`, and
`assemble`; a stage that did not run is absent.

**Nothing private** (Requirement 22.4, D35). An event has no free-text field:
every string is an enumeration value, a problem type, a version, or an
identifier the server made. A problem's `detail`, which can quote an argument
or a document, is returned to the caller and never logged. Nothing
reads the events of libraries, which log content (rmcp 3.13 writes each whole
request and response at trace level): the program installs no `tracing` or
`log` subscriber, so whatever `RUST_LOG` says they go nowhere. The panic hook
logs the source location, without the folder a dependency was built in, and
not the message; a command that keeps no log prints the same location.

**Beside the log.** A command that fails also tells its user why, in one line
on standard error that starts with `Error:`. It is not part of the log, and may
name a path or quote a setting, so an operator who collects the log names a
file for it. A file that cannot be opened stops the command before it starts;
once it is open, a failure to write to it stops nothing. Documents the indexer skips are named in the build
report, not in the log.

**Nothing leaves the machine** (Requirement 22.5). The concept has no exporter
and no telemetry dependency; `deny.toml` bans the `opentelemetry` crates until
the scale work adds them behind a feature.

The pipeline returns its stage times with each result, so the harness reports
latency by stage from the same numbers the log holds (Requirement 22.6).

### mif-release integration (satisfies Requirement 17)

The loader crate `mif-release-loader-retrieval-index` (loader name
`retrieval-index`, D23) is written in a `mif-release` worktree on a branch,
following its guide `docs/how-to/write-a-loader.md`: generic over a transport
(`RetrievalIndex<T = LocalFile>`), registered in
`crates/mif-release-cli/src/load.rs`, documented in
`docs/reference/loaders/retrieval-index.md`, and held to the conformance kit
(D28). Until the `mif-retrieval` crates are on crates.io, it depends on
`mif-retrieval-ingest` and `mif-retrieval-store` by path on the local
checkout, so it runs locally and is not merged (Requirement 17.4). The two
repositories need not use the same `mif-rs` version: `mif-release` uses 0.18.1,
and this repository 0.20.0 since 2026-12-28. The branch runs
`mif-release`'s own `just check`, including `cargo deny`.

- **`describe`** names the parts read (the `graph` output and `index.json`)
  and the configuration: `index` (path of the index file), `scopes` (path of
  `scopes.toml`), `models` (path of `models.toml`), `definitions` (a folder
  whose `.mif/config.yaml` and `.mif/ontologies` give the inverses and weights
  of relationship types, which no release carries; no record is read from it),
  and `piiCheck`. Only `index` is required.
- **`plan`** reads `graph/records.jsonld` for each record's projection and
  `index.json` for each record's `status`. Matching on the permanent key, it
  plans `create` (key absent from the index), `retire` (status `retired` and
  the index row still valid), `unchanged` (the index holds the same), and
  `update` (anything else). It asks the indexer (`Indexer::try_load`), which
  works out every row and embeds nothing, so a plan is what `apply` writes: a
  new scope rule or the new title of a related record is an update too, not
  only another content hash. The release version is a file-level value, so it
  never makes a record differ; the item `index` stands for it. A new release
  re-embeds only the texts that changed.
- **`apply`** carries out the plan through `mif-retrieval-ingest`
  (`Indexer::load`), in one transaction. A retired record gets `valid_until`
  set to the manifest's `release.date`, or keeps an earlier one; nothing is
  deleted. A release with a record that cannot be indexed is not loaded. `index_meta.release_version` and each touched row's
  `doc_meta.release` record the release version.
- **`drift`** lists every key whose index row differs from the release: rows
  missing, rows the release does not hold, content hashes that differ, and
  retired records still valid. Straight after `apply` it reports nothing, as
  the contract's idempotency rule requires.

A load leaves what the index holds beyond the release as it is, the scope of
each such document too: the scope rules of whoever loads a release are for the
release, so a document of the index that no rule matches does not stop a load.
A trial (`Indexer::try_load`) also says whether the meanings of the
relationship types that the index is to hold, the entity types, or the names
of the entity types would be written anew, which no record shows: it compares
their texts and embeds nothing, and a load says the same.

Building a release needs a profile. The fixture bundle gets
`fixtures/release/profile.yaml`, mapping each fixture entity type to a
contract and its status attribute (`proposed`, `active` to `accepted`,
`superseded`, `rejected`, and `retired` to `retired`), modelled on
`mif-release`'s fixture profile. A release also needs a notation for each record
(`entity_id`) and a commit. The documents of the fixture bundle have none, and
the gold set and the baselines are tied to their text, so
`fixtures/release/build.py` writes a copy of the bundle with both.

### Evaluation harness (satisfies Requirements 13 to 15)

**Gold set.** `mif-retrieval eval generate --corpus <dir> --commit <sha>`
enumerates typed paths of length 1 to 3 over the allow-list in
`eval/allow-list.toml` and fills six templates. It drops bridge, comparison,
and aggregation questions that BM25 top-1 answers, and multi-hop templates
that collapse to one hop, and writes `eval/gold/<corpus>-<commit>.jsonl` with
each item's hop documents, path, gold entity links, answer, abstain flag,
`as_of`, and principal.

| Template | Path | Question type | Primary metric |
| --- | --- | --- | --- |
| Single fact | One edge, or one entity's definition | Single-hop | recall@10 |
| Bridge | 2 or 3 edges through intermediate documents | Multi-hop | all-evidence recall@10 |
| Comparison | Two documents sharing an edge type to a common target | Multi-hop | all-evidence recall@10 |
| Aggregation | Every document with a given edge to one target | Aggregate | recall@50 |
| Temporal | A path read at an `as_of` from validity fields | Temporal | all-evidence recall@10 at the instant |
| Negative | A path that does not exist | Abstain | abstention accuracy |

**Split.** Each item's split key is its path's sequence of edge types (for
example `implements>part-of`); items with the same key share a split. Keys are
ordered by their SHA-256 and assigned to the held-out split until it holds
30% of the items, separately within each template, so mixed-type paths never
straddle the split (Requirement 13.6).

**Owner review.** The owner reviews a sample of at least 150 items from the
`design-patterns-for-ai` set, stratified by template; `eval review` records
`accept`, `reject`, or `fix` for each item, and which gold entity links of an
accepted item are right, in `eval/reviews/`, so that regenerating the set keeps
them. The
set is accepted when at least 90% of the sampled items are accepted. Rejected
items are removed; a template with more than 20% of its sampled items rejected
is corrected and regenerated, and its sample reviewed again, before the set is
accepted.

**Arms.**

1. BM25: SQLite FTS5 over passage header and body.
2. Dense.
3. Hybrid: arms 1 and 2 fused by RRF at constant 60.
4. The search of this repository on its own index (`pipeline` in reports),
   without a reranker by default. With `--rerank`, `reranked` is the same search
   with one.
5. Arm 4 plus one-hop typed expansion: the top 10 of arm 3 are expanded one hop
   over valid typed edges, the neighbors ranked by edge weight times the
   seed's fused score, fused with arm 3 by RRF, then reranked.
6. Arm 4 plus PPR, on every question (`graph`). Adoption is decided by
   the question types of the gold set; what the router does with them is
   reported apart (`auto`).
7. Graph only: PPR seeded by linked entities alone, with no passage seeds; an
   item with no linked entity returns nothing.

Toggles: decay on and off, trust on and off, supersession folding on and off,
typed versus uniform weights, damping 0.5 versus 0.85. `eval run` takes
`--switch freshness|trust|folding`, and `--routing` for the other two; with
`--scores` it writes the score of every question, from which `eval adopt` makes
the adoption table.

Phase 0 has no index of its own yet, so it builds the baseline from what
exists: arm 1 is an FTS5 table the eval crate builds over `mif_embed`
passages; arms 2 and 3 are `mif-store`'s `Semantic` and `Hybrid` modes through
its public API (it has no BM25-only mode). The BM25 top-1 filter uses the eval
crate's FTS5 table. The phase 0 crate `mif-retrieval-core` already holds a
minimal edge reader and the `resolveTarget` port, so the generator can walk
typed paths.

Every arm returns at most 8,000 tokens of context, one page of results (D56), counted with the fixed
`all-MiniLM-L6-v2` tokenizer whatever the embedder, so budgets compare
equally.

**Metrics.** Deterministic only by default (D16):

- recall@k and all-evidence recall@k at k = 10 and 50 (all-evidence: every
  gold hop document is in the top k), nDCG@10, and mean reciprocal rank.
- Path correctness, for arms 5 to 7 only: the share of 2-hop items whose gold
  path's edges all appear among the edges the arm returned, which are those
  between two documents that it returned. Its gate counts the multi-hop
  questions: the path of a question about an earlier day runs through a version
  that did not hold then, and that the arm is right to leave out.
- Entity-linking accuracy against each item's accepted gold entity links.
- The gold documents of a question about a day are those that held on it (D42).
- Evidence recall and precision: the documents in the assembled context (at
  most 8,000 tokens) against the gold hop documents (D26).
- Abstention accuracy on negative items, leakage@k per principal, and
  injection canaries.
- Pivot depth (the most hops from a permitted seed at which a forbidden
  document was reached, 0 when none) and amplification factor (documents
  returned per document seeded), from the retrieval pivot attack work.
- Latency: warm is the median of five runs after one discarded run with the
  models loaded; cold is the first query after process start, models
  included.
- Build cost: index build time and size per 1,000 documents.

**Statistics.** Paired bootstrap with 10,000 resamples gives 95% intervals of
each arm's difference from its comparison arm. Adoption tests are one-sided
(the graph arm is better) McNemar tests on per-question wins, and every test in
one phase gate is corrected together with the Holm-Bonferroni method at a
family-wise alpha of 0.05. The regression gate fails when the 95% interval of
the difference from the stored baseline lies wholly below zero.

**Sanity runs** (Requirement 13.7): a pinned 200-question sample of
MultiHop-RAG and a pinned 100-question slice of FRAMES run whenever the
pipeline or harness changes, to show the pipeline runs end to end on outside
data; their scores are reported and never used to adopt a stage.

**Gates** (D14, D15, D26):

| Gate | Threshold | Runs | Active from |
| --- | --- | --- | --- |
| Forbidden documents returned | 0 | Every `just check` | Phase 1 |
| Injection canaries outside the untrusted envelope, or hidden canaries indexed | 0 | Every `just check` | Phase 1 |
| Single-hop recall@10 | At least arm 4 minus 1 point | Every `just check` | Phase 1 |
| What the router does (`auto`) | No question type more than 1 point below arm 4 | Every `just check` | Phase 3 |
| Phase 1 upgrade | Arm 4 on the new index beats phase 0's arm 3 on single-hop recall@10 by at least 2 points, one-sided p < 0.05, on `design-patterns-for-ai`; on the fixture, no question type drops by more than 1 point | Phase 1 gate | Phase 1 |
| Multi-hop all-evidence recall@10 | Graph arm beats arm 4 by at least 5 points, Holm-corrected one-sided p < 0.05, on the pinned vault and the proving bundle pooled, and is not below arm 4 on the pinned vault (D34), else not adopted for that type | Phase 3 gate, then every full run | Phase 3 |
| Path correctness on 2-hop questions (arms 5 to 7) | At least 0.8 | Every `just check` | Phase 2 |
| Evidence recall over the assembled context | At least 0.8 (precision reported, not gated) | Every full run | Phase 1 |
| Abstention accuracy, of `auto` | At least 0.8, with at most 2% of the questions that have an answer refused | Every full run | Phase 3 |
| p95 warm latency | At most 800 ms and at most 1.5 × arm 4 | Every full run and phase gates | Phase 1 |
| Index build | At most 20 minutes per 10,000 documents | Phase gates | Phase 1 |
| Regression | Paired 95% interval of the difference from the stored baseline not wholly below zero | Every `just check` | Phase 1 |

A stored baseline changes only by a recorded owner decision (Requirement
14.4), committed with the new `eval/baselines/*.json`.

**Embedder choice** (D9). The hybrid arm with each embedder, question by
question (2026-12-16, Apple M4 Max; p from a sign test, before correcting for
nine comparisons):

| Questions | Metric | all-MiniLM-L6-v2 | gte-modernbert-base | Better, worse | p |
| --- | --- | --- | --- | --- | --- |
| Vault, single-hop (120) | recall@10 | 0.929 | 0.954 | 10, 4 | 0.18 |
| Vault, multi-hop (101) | all-evidence-recall@10 | 0.396 | 0.426 | 10, 7 | 0.63 |
| Vault, aggregate (75) | recall@50 | 0.892 | 0.945 | 14, 3 | 0.013 |
| Proving, single-hop (300) | recall@10 | 0.778 | 0.777 | 10, 11 | 1.00 |
| Proving, multi-hop (364) | all-evidence-recall@10 | 0.027 | 0.019 | 4, 7 | 0.55 |
| Proving, aggregate (67) | recall@50 | 0.622 | 0.647 | 11, 5 | 0.21 |
| Proving, temporal (300) | all-evidence-recall@10 | 0.383 | 0.370 | 13, 17 | 0.58 |
| MultiHop-RAG, multi-hop (100) | all-evidence-recall@10 | 0.610 | 0.690 | 10, 2 | 0.039 |
| MultiHop-RAG, temporal (50) | all-evidence-recall@10 | 0.700 | 0.660 | 1, 3 | 0.63 |

None stays significant after the correction. Building the vault's index takes
93 s per 1,000 documents with the small model and 546 s with the other.

**Reranker choice** (D10). Both rerankers were measured on hybrid search with
the default embedder, against the same search without one. Each cell holds the
score with the reranker and, in brackets, how many questions got better and
worse.

| Reranker, candidates | Vault, single-hop recall@10 (0.929 without) | Vault, multi-hop all-evidence-recall@10 (0.396) | MultiHop-RAG, multi-hop (0.610) | MultiHop-RAG, temporal (0.700) |
|---|---|---|---|---|
| MiniLM, 20 | 0.904 (6, 12) | 0.396 (10, 10) | 0.450 (6, 22) | 0.580 (3, 9) |
| MiniLM, 50 | 0.896 (7, 15) | 0.356 (9, 13) | 0.390 (7, 29) | 0.500 (4, 14) |
| Qwen3, 20 | 0.896 (5, 12) | 0.317 (8, 16) | 0.720 (14, 3) | 0.700 (4, 4) |

With 10 candidates recall@10 cannot change, since only the order of the ten
does. On the vault's single-hop questions that order did not get better: the
mean reciprocal rank went from 0.943 to 0.939 with MiniLM and to 0.780 with
Qwen3. Qwen3 takes 1.3 to 1.8 s for 10 candidates and 2.6 to 2.9 s for 20, over
the 800 ms budget, so a search that uses it misses that budget by choice; the
latency gate holds for the default configuration.

**Where it runs** (D32, ended by D67 on 2026-12-18: the same checks also run
on GitHub for every pull request). Everything runs on the owner's machine. `just check`
runs the fast suite on the committed fixture corpus with cached vectors (D24)
before every merge into the local `main`; the hooks in `lefthook.yml`
(enabled by `lefthook install`) run most of its checks before each push.
`just eval-full` and the phase gates read the `design-patterns-for-ai` checkout
from `MIF_RETRIEVAL_GOLD_CORPUS` and the plugin checkout from
`MIF_RETRIEVAL_PLUGIN_REPO`. Both are existing local clones, so no token or
GitHub App is involved. The corpus is read from the pinned commit through Git, so
the clone's working tree may be ahead or changed; the plugin, which is built,
must have its commit checked out. A run fails, naming both commits, if the
corpus clone lacks the commit in `eval/gold.lock` or the plugin clone is not at
the one in `eval/plugin.lock`; the fast suite
needs neither clone. Latency gates run on the owner's arm64 Mac with
models on the CPU, as the median of five runs, and the report records the
machine. CI, the `ci` App, and scheduled runs are scale task S0.2.

**Future addition (approved deferral, D16):** a `Judge` trait and a `Reader`
trait exist in `mif-retrieval-eval` with no implementation, so faithfulness and
generated-answer metrics can be added later without changing the harness.

### Concept acceptance (satisfies Requirement 21)

`just acceptance` runs the whole use case on one machine, with no network
access other than fetching pinned models and the pinned corpus:

1. Build a release of the fixture bundle with `mif-release` from the local
   branch, using `fixtures/release/profile.yaml`, and `mif-release verify` it.
2. Load it with `mif-release load retrieval-index` into a fresh index.
3. Start `mif-retrieval serve --stdio` and drive it with an MCP client (the
   `rmcp` client in `mif-retrieval-eval`), asking every held-out fixture gold
   question through `mif_retrieval_search`, the graph tools, and
   `mif_retrieval_check_claims`.
4. Index the pinned `design-patterns-for-ai` commit directly and answer its
   held-out gold set the same way.
5. Write `eval/reports/acceptance-<date>.json` and a Markdown summary for the
   owner, with every gate active at phase 4 and the result of each.

`eval/acceptance/run.sh` does the steps, and
`mif-retrieval eval acceptance --served <name>=<index> --run <report> --report
<file>` does the asking and writes the report; `--served` and `--run` may be
repeated, and a `<report>` is one of `eval run`. The client sees only what comes
over the protocol. A server has one principal, so each set of scopes in the gold
set gets a server of its own. Each served index is held to:

| Result | Threshold |
| --- | --- |
| Documents that the server names to a principal who may not read them, by the scopes in the index file | 0 |
| Share of the gold documents among the results of `mif_retrieval_search` | At least 0.8 |
| Share of the documents that a question names that `question.names` has (D64) | At least 0.8 |
| Questions with an answer whose every gold edge is counted in `question.names`, at the ends that it has | All |
| Questions without an answer whose facts show a named document with none of a type asked for, or two with no document related to both | Reported, no threshold |
| Questions whose every gold edge is shown by `mif_retrieval_find_path` and by `mif_retrieval_expand_neighborhood` | At least 0.8 |
| Lines of prose with a figure, quoted from a whole section of a gold document, that `mif_retrieval_check_claims` supports, and the same with an invented figure that it does not. A document in which a number in words leaves the invented figure untold is not counted, but there has to be one that is | All |
| 95th percentile of `mif_retrieval_search`, as the client measures it | At most 800 ms |

A document may itself name one that its reader may not read, as the address of a
citation or the target of a relationship. That is part of its text, and does not
count as named by the server. The command fails when a gate did, its own or one
of a run's, after it has written the report.

The tutorial `docs/retrieval/tutorials/run-the-concept.md` walks a reader through the
same steps by hand.

## Data models

| Model | Fields | Stored in |
| --- | --- | --- |
| `DocMeta` | As the `doc_meta` table | `doc_meta` |
| `Edge` | As above | `edges` |
| `Entity` | `urn`, `entity_type`, `name`, `source_doc`, aliases | `entities`, `aliases` |
| `MergeProposal` | `merge_id`, `kept`, `merged`, `evidence`, `tier`, `status` (proposed, accepted, reversed), `proposed_at`, `accepted_at`, `reversed_at` | `entity_merges` |
| `IndexMeta` | The `index_meta` keys | `index_meta` |
| `GoldItem` | `id`, `template`, `question_type`, `question`, `answer`, `hops` (documents per hop), `path` (edges), `split_key`, `entities` (gold entity links), `abstain`, `as_of`, `principal`, `split`, `review` | `eval/gold/*.jsonl` |
| `RunReport` | Arm, metrics by question type with intervals, latency in total and by stage, gates passed and failed, index and model versions, corpus commit, plugin commit | `eval/reports/*.json` |

## Error handling

Every error is an RFC 9457 problem document built with `mif-problem`.

| Failure | Handling | Requirement |
| --- | --- | --- |
| Invalid document | Skipped; earlier rows kept; problem in the build report | 1.8 |
| Unmatched scope with no default | Document skipped; listed in the build report | 1.10 |
| Unresolved edge target | Stored dangling; listed in the build report | 1.5 |
| Partial incremental update | Transaction rolled back for that document | 2.5 |
| Newer schema version | `mif-retrieval-store-schema-too-new` problem naming both versions | 3.3 |
| Another program's database, or not a database | `not-an-index` problem; the file is left unchanged | 3.1 |
| Two documents with one identifier | `mif-retrieval-ingest-duplicate-id` problem naming both paths; the second is not written | 1.1, 11.1 |
| Embedding model mismatch | `mif-retrieval-store-model-mismatch` problem; dense retrieval refused | 3.4 |
| Checkpoint tensor names differ from the candle model | `mif-retrieval-models-files` problem listing the names that differ; an embedder fails the build, a reranker falls back as below | 3.4, 5.4 |
| Reranker load failure or timeout (5 s, since Qwen3 takes up to 2.9 s for 20 candidates) | Fused order returned with `reranked: false` | 5.4 |
| Unknown tool argument | `mif-retrieval-mcp-invalid-argument` problem naming it | 12.4 |
| Unsupported protocol revision | Named in a request's own metadata: refused with the supported revisions listed. Asked for in `initialize`: answered with the newest that has one, as the protocol requires, and the client decides | 12.5 |
| Panic in a tool call | `mif-retrieval-mcp-internal-error` problem; the server goes on | 22.2 |
| Cached vectors out of date | `eval-ci` fails naming the fixture hash | 14.5 |
| Log file cannot be opened | Start-up fails naming the path | 22.1 |
| Log write fails while serving | The event is dropped; the request is answered | 22.1 |

## Testing strategy

- **Unit tests** in each crate for extraction, target resolution, header
  building, sanitizing, personal-data detection, scope assignment, date
  expressions, validity and freshness (numerically against the plugin's
  `tests/golden/decay.json`, which already uses the half-life formula), RRF,
  PPR on hand-computed graphs, routing, envelope escaping, and claim checks.
- **Parity tests** transcribe the plugin's expectations from
  `tests/traverse.test.ts`, `tests/mcp-graph.test.ts`,
  `tests/validity.test.ts`, and `tests/claims.test.ts` into Rust tests over
  the same fixture notes. The parity step builds the plugin at the
  commit in `eval/plugin.lock` and runs its Node harness
  `evals/mcp-client/memory-vault.ts`, which serves the plugin's tools without
  Obsidian through its test stub, over the pinned corpus, and compares its
  `mif_vault_*` answers with `mif_retrieval_*` answers. This step is part of
  `just eval-full`.
- **Model reference tests** check cosine at least 0.999 (scores within 1e-3)
  against committed reference outputs, and check that
  `Qwen3Reranker` gives the same output on repeated calls.
- **Store tests** cover each migration, read-only open, the newer-version
  refusal, incremental replacement by `origin_doc`, full-text consistency
  after insert, update, delete, and `VACUUM`, and concurrent readers during a
  write.
- **Access-control tests** build a fixture corpus with three scopes and a
  principal configuration per combination; every tool and every arm runs as
  every principal, and leakage@k must be zero, including through graph pivots
  from a permitted seed.
- **Injection and hidden-text tests** plant canaries in visible text, HTML
  comments, Obsidian comments, zero-width runs, tag characters, and a closing
  `retrieved-content` tag.
- **Loader tests** use the `mif-release` conformance kit and its fixture bundle,
  including `drift` straight after `apply`.
- **Acceptance** runs as described above through `just acceptance`, from a
  fresh local clone of the repository, and by hand from the tutorial.
- **Evaluation** runs as described above.

- **Logging tests** run the server and the indexer at the most verbose level
  over documents and queries holding canary text, a canary credential, and
  invented personal data, through successful, refused, fallback, and panicking
  requests. They check that no canary appears in the log, that standard output
  holds only protocol messages, and that each request logs one `request`
  event with every field.

## Upstream changes

| # | Repository | Change | Needed by |
| --- | --- | --- | --- |
| U2 | `MIF` | Five additive ADRs (ADR-023 onward): relationship `inverse` and `weight`; normative `discovery.strategies`; conformance levels for ontology, entity, core provenance, document references, tags, and aliases; one decay formula (`2^(-t/halfLife)`) with the `strength` alias retired; optional relationship validity in `metadata` | Requirement 19 |
| U3 | `mif-release` | Add each record's source path to `graph/records.jsonld` as an additive field (output version 0.1.0 to 0.2.0); the graph output carries none today, and the loader needs it to resolve path targets | Task 4.1 |
| U4 | `mif-release` | The `mif-release-loader-retrieval-index` crate, on a branch until the `mif-retrieval` crates are published (D28) | Task 4.2 |

There is no U1: `mif_embed::passages::passages` already takes a
token-counting function, so no `mif-rs` change is needed. Until U2 is released
in the specification and in `mif-rs`, inverse, weight, and relationship
validity come only from bundle configuration, relationship `metadata`, and the
defaults above (Requirement 19.2).

All three stay local until the concept acceptance is recorded (D32): U2 as
draft issue texts under `docs/proposals/` and ADRs on a branch in a `MIF`
worktree, U3 and U4 on branches in `mif-release` worktrees. Opening their
issues and pull requests is scale task S0.2. (Since D67 ended D32 on
2026-12-18, the loader is on `main` of `mif-release`, and the ADRs are in pull
request 375 of `MIF`, merged on 2026-12-18 as proposed records.)

## Risks

| Risk | Mitigation |
| --- | --- |
| The local reranker is too slow on a laptop CPU | Reranking is off unless configured (D10) |
| ModernBERT or Qwen3 output in candle differs from the reference | Reference tests at cosine 0.999; tensor-name check at load; MiniLM stays available |
| A larger embedding model is slow to index with | Index build gate; the small model is the default (D9) |
| The gold set favors graph-shaped questions | Single-hop and negative templates; the held-out split; owner review of at least 150 items with an acceptance rule; MultiHop-RAG and FRAMES sanity runs |
| Plugin parity drifts | Parity is limited to the normative rules; the plugin is pinned by commit; differences are recorded in `docs/retrieval/reference/plugin-parity.md` |
| Graph expansion opens a pivot path to forbidden documents | Masking at every hop, pivot depth and amplification metrics, access-control tests for every tool and arm |
| The loader cannot merge into `mif-release` while crates are unpublished | D28 keeps it on a branch; publishing and merging are in the scale spec set |

## Relationships

- derived-from [Requirements](/docs/retrieval/specs/graph-rag/requirements.md)
- realized-by [Tasks](/docs/retrieval/specs/graph-rag/tasks.md)
- relates-to [Scale design](/docs/retrieval/specs/graph-rag-scale/design.md)
