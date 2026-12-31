---
id: c5eeeda9-a97f-4dd9-a169-986595647011
type: semantic
created: '2026-12-16T18:50:46Z'
modified: '2026-12-17T00:00:00Z'
namespace: spec/kiro/requirements/graph-rag
title: 'Requirements: Graph Retrieval for MIF'
tags:
  - kiro
  - requirements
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
  - type: realized-by
    target: /docs/retrieval/specs/graph-rag/design.md
  - type: realized-by
    target: /docs/retrieval/specs/graph-rag/tasks.md
  - type: relates-to
    target: /docs/retrieval/specs/graph-rag-scale/requirements.md
ontology:
  '@type': OntologyReference
  id: mif-docs
  version: 1.1.0
  uri: https://mif-spec.dev/ontologies/mif-docs
entity:
  name: Graph Retrieval for MIF
  entity_type: requirements-set
---

# Requirements: Graph Retrieval for MIF

## Introduction

`mif-retrieval` builds one derived retrieval index from Modeled Information
Format (MIF) documents and answers queries through one retrieval pipeline:
hybrid lexical and dense retrieval, an optional graph stage over the
relationships the documents author, reranking, and context assembly with
claim checks. The Markdown documents stay the only source of truth: every
index is derived and rebuilds from them.

This spec set is the **working concept**: the whole use case running locally
on one machine. A bundle, or a mif-release release of it, is indexed; the index
is served to an agent over the Model Context Protocol (MCP) on standard input
and output; and the evaluation harness shows, on the owner's own documents,
where the graph stages beat the hybrid baseline. Serving teams and
enterprises (shared servers, replication, snapshots, audit, purge, hosted
models) and corpus-wide community summaries are specified separately in the
[scale spec set](../graph-rag-scale/requirements.md), whose work starts only
after the concept's acceptance (Requirement 21) passes.

The graph stages are adopted per question type only where they beat the hybrid
baseline on an in-house gold set built from the documents' own typed edges.
The design is in [design.md](design.md) and the ordered work is in
[tasks.md](tasks.md). Requirement numbers below are cited by both.

Terms used throughout:

| Term | Meaning |
| --- | --- |
| Index | The SQLite database `mif-retrieval` builds and reads |
| Principal | The caller a query is asked as; locally, the one implicit local principal |
| Scope | An access-control partition: a tenant plus an access list |
| Arm 4 | The baseline: hybrid retrieval with reciprocal rank fusion (RRF) plus the reranker, when one is configured |
| Gold set | The evaluation questions generated from authored typed paths |
| Plugin | The MIF Obsidian plugin, whose `mif_vault_*` tools hold today's graph retrieval |

## Requirements

### 1. Build the index from MIF documents

**User Story:** As a bundle maintainer, I want one command to build a retrieval
index from my MIF documents, so that agents can query everything the
documents declare, not only their text.

**Acceptance Criteria:**

1. WHEN the indexer reads a MIF document at Level 1 or above, the indexer SHALL
   store one `doc_meta` row holding its identifier, namespace, concept type,
   entity type, ontology identifier and resolved ontology version, `created`,
   `modified`, every `temporal` field, every `decay` field, trust level,
   confidence, source type, and the access scope its scope rules assign.
2. WHEN a document declares `relationships[]`, the indexer SHALL store one edge
   per relationship with its type, strength, metadata, and origin
   `relationship`.
3. WHEN a document declares `entities[]`, `citations[]` whose URL names an
   indexed document, `provenance.wasDerivedFrom` or `wasGeneratedBy`, or Level
   1 links under `## Relationships`, the indexer SHALL store one edge per item
   with origin `entity-reference`, `citation`, `lineage`, or `body-link`, and
   with the citation role in `role` for a citation edge.
4. WHEN an edge target is a bundle-relative path, a document-relative path, or
   a `urn:mif:` identifier, the indexer SHALL resolve it to the target
   document's identifier before storing the edge.
5. IF an edge target resolves to no indexed document, THEN the indexer SHALL
   store the edge as dangling with its raw target and SHALL list it in the
   build report.
6. WHEN the indexer stores an edge whose type has a declared inverse or is
   symmetric, the indexer SHALL also store the inverse edge marked
   `derived = 1`, and SHALL record the authoring document on both edges.
7. WHEN the indexer finishes a build, the indexer SHALL record in `index_meta`
   the schema version, the embedding model identifier and revision, the
   reranker identifier and revision, every resolved ontology version, the
   source commit when the corpus is a git checkout, and the mif-release
   version when the corpus is a release.
8. IF a document fails MIF validation, THEN the indexer SHALL skip it, SHALL
   leave any earlier rows for it unchanged, and SHALL report the problem
   details.
9. WHEN a document's `ontology.version` is `latest`, the indexer SHALL record
   the resolved version and SHALL NOT report a version mismatch.
10. IF no scope rule matches a document and no default scope is configured,
    or if two rules contradict each other because they spell its namespace in
    two ways, THEN the indexer SHALL skip the document and SHALL report it.

### 2. Keep the index current incrementally

**User Story:** As a bundle maintainer, I want changes re-indexed without a full
rebuild, so that the index stays current at low cost.

**Acceptance Criteria:**

1. WHEN a document's content hash changes, the indexer SHALL replace only that
   document's `doc_meta` row, passages, sections, outgoing edges, derived
   inverse edges, and entity mentions, and the passage headers that criterion
   7 names.
2. WHEN a document is removed from the corpus, the indexer SHALL delete every
   row derived from it and SHALL mark edges that targeted it as dangling.
3. WHEN a removed document is later restored, the indexer SHALL resolve the
   dangling edges that target it.
4. WHILE a document's content hash is unchanged, the indexer SHALL NOT
   re-embed it, except as criterion 7 requires.
5. IF an incremental update fails partway, THEN the indexer SHALL roll back the
   whole document's update in one transaction.
6. WHEN the indexer replaces or removes a document's rows, the indexer SHALL
   remove that document's text from the full-text indexes in the same
   transaction.
7. WHEN a document's title or access scope changes, or the document is removed
   or restored, the indexer SHALL, in the same transaction, rebuild and
   re-embed the passages of every document whose headers would change, so that
   no header names a document that is gone or that its reader may not see.
8. WHEN the indexer runs, it SHALL assign every document's access scope again
   from the current scope rules, whether or not the document's content
   changed.
9. WHERE updates are `start` or `watch`, WHEN the server starts, it SHALL
   update the index in the background and answer from the last whole build
   until then.
10. WHERE updates are `watch`, WHEN the files have been the same in two looks
    after a change, or have gone on changing for 30 seconds, the server SHALL
    update the index.
11. The server SHALL update an index only in the way that the last run of the
    command `index` made it, and only from the same folder and with the same
    embedding model.
12. WHILE one process updates an index, the others SHALL NOT, and SHALL use its
    build when that began after their look at the files.
13. IF an update fails or may not be done, THEN every answer SHALL say so, and
    the index SHALL stay as it was.

### 3. Evolve the store schema without breaking readers

**User Story:** As a maintainer, I want schema upgrades applied in place, so
that older releases still read the index.

**Acceptance Criteria:**

1. WHEN the indexer opens an index whose `PRAGMA user_version` is below the
   current schema version, the indexer SHALL apply each pending migration in
   order inside one immediate transaction.
2. IF the index file is read-only, THEN the reader SHALL open it without
   migrating it and SHALL serve it with the queries the design defines for
   its stored schema version.
3. IF the index's schema version is newer than the reader supports, THEN the
   reader SHALL refuse to open it and SHALL return a problem naming both
   versions.
4. IF the index's embedding model differs from the configured query model,
   THEN the reader SHALL refuse dense retrieval and SHALL return a problem
   naming both models.

### 4. Retrieve with a hybrid baseline

**User Story:** As an agent, I want strong lexical and dense retrieval with
filters, so that fact lookups succeed without any graph stage.

**Acceptance Criteria:**

1. WHEN a query arrives, the pipeline SHALL apply the namespace, entity-type,
   concept-type, validity, and access-scope filters before any candidate is
   ranked.
2. WHEN the pipeline ranks candidates, the pipeline SHALL fuse a full-text
   BM25 ranking and a dense cosine ranking over passages with RRF at
   constant 60 and SHALL keep the top 50 documents.
3. WHEN the indexer writes a passage, the indexer SHALL prefix it with a
   contextual header built from frontmatter: title, entity type, namespace,
   section heading, and up to six relationship lines naming the type and the
   target's title.

### 5. Rerank candidates

**User Story:** As an agent, I want the best candidates first, so that a small
context holds the answer.

**Acceptance Criteria:**

1. WHERE `rerank_candidates` is 10 or 20, WHEN the hybrid or fused list is ready, the
   pipeline SHALL rerank its top `rerank_candidates` documents' best passages
   with the configured reranker.
2. WHERE freshness weighting is switched on, the pipeline SHALL multiply each
   score by the freshness factor defined in the design.
3. WHERE trust weighting is switched on, the pipeline SHALL multiply each
   score by the trust factor defined in the design.
4. IF the reranker fails to load or times out, THEN the pipeline SHALL return
   the fused order and SHALL mark the response `reranked: false`.

### 6. Understand the query

**User Story:** As an agent, I want my query's entities, dates, and scope
recognized, so that retrieval starts from the right places.

**Acceptance Criteria:**

1. WHEN a query mentions an alias of an indexed entity or document, the
   pipeline SHALL propose that entity as a seed with its confidence tier.
2. WHEN entity linking uses embedding similarity, the pipeline SHALL classify
   each candidate with the `mif-ontology` confidence tiers and SHALL never
   write a link into a document or the index.
3. WHEN a query carries an `as_of` parameter or a date expression in the
   grammar the design defines, the pipeline SHALL evaluate validity at that
   instant.
4. IF an `as_of` value has no time zone, THEN the pipeline SHALL read it as
   Coordinated Universal Time (UTC).

### 7. Traverse the authored graph deterministically

**User Story:** As an agent, I want exact neighborhood, path, dependents, and
relationship queries, so that I can follow what documents declare.

**Acceptance Criteria:**

1. WHEN asked for a neighborhood, the pipeline SHALL return nodes and edges
   within the requested depth (1 or 2) under the node and edge caps, in the
   order the design defines.
2. WHEN asked for paths between two documents, the pipeline SHALL return only
   shortest paths up to `max_hops` (1 to 6), at most `limit` (1 to 5), in the
   order the design defines.
3. WHEN asked for dependents of a changed document, the pipeline SHALL return
   the lines in other documents that rest on the old lines it was given.
4. WHILE a node is expired or not yet valid at the query instant and
   `include_expired` is false, the pipeline SHALL NOT expand through it.
5. WHEN the plugin and `mif-retrieval` answer the same graph query over the
   same corpus with zoned instants, `mif-retrieval` SHALL return the same node
   set, edge set, and path set, and the same orders where the design marks an
   order as normative.

### 8. Expand through the graph and route by question type

**User Story:** As an agent, I want multi-hop, relational, and temporal
questions to use the graph, so that answers that span documents are found.

**Acceptance Criteria:**

1. WHEN a query is routed to the graph stage, the pipeline SHALL run
   personalized PageRank (PPR) over the typed-edge graph seeded from the
   hybrid hits and the linked entities.
2. WHILE computing PPR, the pipeline SHALL weight each edge by its strength
   and its type weight, and by the trust factor of its source document where
   the trust switch is adopted for the question type, and SHALL mask every
   edge or node invalid at the query instant.
3. WHEN PPR finishes, the pipeline SHALL fuse the lexical, dense, and PPR
   rankings with RRF before reranking.
4. WHEN a query is classified as a factual lookup, the pipeline SHALL skip the
   graph stage.
5. WHERE a question type's graph arm did not pass its adoption gate, the
   pipeline SHALL route that type to the hybrid baseline.

### 9. Answer as of a time, with freshness and supersession

**User Story:** As an agent, I want answers that hold at a given time, so that
superseded and expired records do not mislead.

**Acceptance Criteria:**

1. WHEN a query specifies `as_of`, the pipeline SHALL return only documents and
   edges valid at that instant.
2. WHEN a returned document is superseded by a document in force, the pipeline
   SHALL fold it under its current version and SHALL report it as superseded.
3. WHILE a returned document is past its `ttl` or `validUntil`, the pipeline
   SHALL mark it stale or expired in the response.
4. WHEN the pipeline computes freshness strength for an `exponential` decay
   model, the pipeline SHALL use `2^(-t/halfLife)`.
5. WHEN a document is retired in a mif-release release, the index SHALL set its
   `valid_until` to the release's `release.date` and SHALL keep it for
   point-in-time queries.

### 10. Return context with citations and claim checks

**User Story:** As an agent, I want sections, citations, and a claim check, so
that I can write a supported answer and withhold an unsupported one.

**Acceptance Criteria:**

1. WHEN the pipeline assembles context, the pipeline SHALL return whole
   sections with relationship lines and with `conflicts-with` neighbors
   surfaced.
2. WHEN the pipeline returns a document, the pipeline SHALL include its
   authored citations with their roles.
3. WHEN an agent submits a draft answer with the identifiers it cites, the
   pipeline SHALL check the figures and dates in each sentence, SHALL return
   for each such sentence the cited identifiers that state them, SHALL mark a
   sentence with no figure or date as not checked, and SHALL report every
   sentence whose figures or dates no cited document states and every cited
   identifier that does not resolve to a document the principal can read.
4. IF the claim check finds an unsupported sentence, THEN the pipeline SHALL
   return `supported: false` with the sentences, so the agent withholds them.
5. WHEN the pipeline returns retrieved text, the pipeline SHALL wrap it in
   delimiters that mark it as untrusted data, apart from any instruction, and
   SHALL neutralize any occurrence of those delimiters inside the text.

### 11. Enforce access at every step

**User Story:** As a security architect, I want permission checks before
ranking and at every hop, so that no principal sees content they cannot read.

**Acceptance Criteria:**

1. WHEN a query arrives, the pipeline SHALL resolve the principal's scopes
   before any candidate document, passage, node, or edge enters ranking.
2. WHILE traversing the graph, the pipeline SHALL check the principal's scopes
   at every hop and SHALL NOT expand through a node or edge outside them.
3. The server SHALL act for one implicit local principal holding the scopes
   the local configuration lists.
4. WHEN the principal holds more than one scope, the pipeline SHALL rank the
   documents of all those scopes as one corpus and SHALL follow an edge into
   another scope only when the principal holds that scope.

### 12. Serve one tool surface over MCP

**User Story:** As an agent developer, I want a small set of typed tools, so
that any Model Context Protocol (MCP) client can use the index.

**Acceptance Criteria:**

1. The server SHALL expose the tools `search`, `get_concept`,
   `list_relationships`, `expand_neighborhood`, `find_path`,
   `list_dependents`, `check_claims`, and `list_changes`, each prefixed
   `mif_retrieval_`. Every tool except `check_claims` and `list_changes`
   SHALL accept `as_of`; `list_changes` SHALL accept `since` and `until`.
2. The server SHALL serve over standard input and output.
3. The server SHALL list its tools in a fixed order.
4. IF a tool call carries an unknown argument, THEN the server SHALL refuse it
   with a problem naming the argument.
5. WHEN a client asks for protocol revision 2025-06-18, 2025-11-25, or
   2026-07-28, the server SHALL serve that revision.

### 13. Measure against the baseline with a gold set

**User Story:** As the owner, I want graph value proven on my own documents, so
that the graph is adopted only where it helps.

**Acceptance Criteria:**

1. WHEN the gold-set generator runs over a pinned corpus commit, the generator
   SHALL enumerate typed paths of length 1 to 3 over an allow-list of edge
   types and SHALL fill the single-fact (length 1), bridge, comparison,
   aggregation, temporal, and negative templates.
2. WHEN the generator emits a question, the generator SHALL store the gold
   documents per hop, the gold path, the expected answer, the abstain flag,
   the `as_of` instant, and the principal.
3. IF BM25 top-1 alone answers a question from a bridge, comparison, or
   aggregation template, THEN the generator SHALL drop it.
4. WHEN the harness runs, the harness SHALL run arms 1 to 7 on the same token
   budget against the same index version.
5. WHEN the harness reports, the harness SHALL report recall@k, normalized
   discounted cumulative gain (nDCG), mean reciprocal rank, all-evidence
   recall@10, path correctness, entity-linking accuracy, evidence recall and
   precision, abstention accuracy, leakage@k per principal, pivot depth and
   amplification factor, and latency, by question type, with paired bootstrap
   95% intervals and McNemar tests.
6. The harness SHALL hold out 30% of the gold set, assigning every item whose
   path has the same sequence of edge types to the same split, and SHALL
   never use the held-out split for tuning.
7. WHEN the pipeline or harness changes, the harness SHALL run a pinned
   MultiHop-RAG sample and a pinned FRAMES slice as a check that the pipeline
   runs end to end, and SHALL NOT use their scores for adoption.

### 14. Gate every change on deterministic metrics

**User Story:** As the owner, I want regressions blocked automatically, so that
quality and security never slip silently.

**Acceptance Criteria:**

1. WHEN a change touches the index, the chunker, the embedding model, the
   reranker, or the pipeline, `just check` SHALL run the deterministic
   gold-set suite on the fixture corpus before the change is merged into the
   local `main`.
2. IF any access-control test returns a forbidden document or any injection
   canary escapes its untrusted delimiters, THEN `just check` SHALL fail.
3. IF any deterministic metric falls below its gate, or its paired bootstrap
   95% interval against the stored baseline lies wholly below zero, THEN
   `just check` SHALL fail.
4. The gates SHALL be the thresholds listed in the design; a change to a
   threshold or to a stored baseline SHALL require a recorded owner decision.
5. WHILE `just check` runs the fixture suite, the suite SHALL use committed
   precomputed vectors and the small reranker; the configured models SHALL run
   in the full suite (`just eval-full`) before every merge that touches the
   index, the chunker, a model, or the pipeline, and in every phase gate.

### 15. Report latency and build cost

**User Story:** As the owner, I want latency and build cost reported per
release, so that the concept stays usable on one machine.

**Acceptance Criteria:**

1. WHEN a release is cut, the harness SHALL report index build time and size
   per 1,000 documents, incremental re-index time per changed document, p50
   and p95 retrieval latency warm and cold, and tokens returned per query.
2. IF p95 warm retrieval latency exceeds 800 ms, or exceeds 1.5 times arm 4's
   p95 in the same run, THEN the release gate SHALL fail.
3. IF an index build exceeds 20 minutes per 10,000 documents on one machine,
   THEN the release gate SHALL fail.

### 16. Protect the index's content

**User Story:** As a security architect, I want hostile and personal content
handled before indexing, so that retrieval cannot be used to inject or leak.

**Acceptance Criteria:**

1. WHEN the indexer reads a document, the indexer SHALL strip HTML comments,
   Obsidian comments (text between two double-percent markers), zero-width
   characters, and Unicode tag characters before splitting it.
2. WHERE an index's `pii.check` setting is `report` or `block`, the indexer
   SHALL scan each document for personal data (email addresses, telephone
   numbers, United States Social Security numbers, and payment card numbers
   that pass the Luhn check) and SHALL record each finding in the build
   report. The setting SHALL be `off` unless the index's creator sets it, and
   WHILE it is `off` or `report` the indexer SHALL index personal data like
   any other text.
3. WHERE `pii.check` is `block`, the indexer SHALL exclude a document with a
   finding from the index.
4. The server SHALL answer every request from an index that it opened
   read-only, and no request SHALL start an update or change how one is made.
   The index SHALL record for every edge its authoring document, whose
   provenance and trust level it stores.

### 17. Connect to mif-release

**User Story:** As a release owner, I want a verified release to feed the
index, so that the index holds exactly what was released.

**Acceptance Criteria:**

1. WHEN `mif-release load` runs the `retrieval-index` loader on a verified
   release, the loader SHALL build or update the index from
   `graph/records.jsonld` and the record statuses in `index.json`, matching
   documents on the permanent key.
2. The loader SHALL never delete a document; it SHALL mark a retired record
   invalid from the release's `release.date`.
3. The loader SHALL implement the loader contract's `describe`, `plan`,
   `apply`, and `drift` verbs and SHALL pass its conformance kit, including
   the idempotency rule.
4. WHILE the `mif-retrieval` crates are not published to crates.io, the loader
   SHALL be built against the local `mif-retrieval` checkout on a
   `mif-release` branch and SHALL NOT be merged into `mif-release` or
   pushed.

### 18. Resolve entities reversibly

**User Story:** As a maintainer, I want entity merges proposed with evidence and
applied only when I accept them, so that a wrong merge never happens silently
and can be undone.

**Acceptance Criteria:**

1. WHEN entity resolution finds two entities that match at tier
   `AutoClassifyEligible`, the indexer SHALL record a merge proposal with the
   alias or similarity evidence and the tier, and SHALL NOT merge them.
2. WHEN a maintainer accepts a merge proposal, the indexer SHALL merge the two
   entities and SHALL record the merge with its evidence.
3. WHEN a merge is reversed, the indexer SHALL restore both entities and their
   edges.
4. The indexer SHALL list matches below tier `AutoClassifyEligible` for review
   and SHALL never propose or apply a merge for them.

### 19. Propose the specification changes the design needs

**User Story:** As a specification owner, I want the gaps the design found
proposed additively, so that the specification and the tools agree.

**Acceptance Criteria:**

1. The project SHALL draft proposals to the MIF specification, as separate
   additive changes: optional `inverse` and `weight` on ontology relationship
   definitions; a normative optional `discovery.strategies` in the ontology
   schema; an explicit conformance level for ontology, entity, core
   provenance, document references, tags, and aliases; one decay formula with
   the `strength` alias retired; and optional validity in a relationship's
   `metadata`.
2. WHILE a proposal is not released in the specification and in `mif-rs`, the
   project SHALL implement the behavior from bundle configuration or index
   defaults only, without writing new fields into documents.

### 20. Build and release like the organization's other tools

**User Story:** As an organization maintainer, I want this repository to follow
the conventions of `mif-rs` and `mif-release`, so that it is built, verified,
and released the same way.

**Acceptance Criteria:**

1. The repository SHALL be a Rust workspace with edition 2024, minimum
   supported Rust version 1.95, the MIT license, and the workspace lints of
   `mif-release`.
2. The repository SHALL depend on `mif-rs` crates only by crates.io version
   and SHALL NOT reimplement parsing, projection, ontology resolution,
   validation, or problem details.
3. WHILE the concept acceptance is not recorded, all work SHALL stay on the
   owner's machine: this repository SHALL have no Git remote and SHALL NOT be
   created on GitHub; changes to `MIF` and `mif-release` SHALL stay on local
   branches in worktrees; and nothing SHALL be pushed, opened as an issue or
   pull request, or published. (Ended on 2026-12-18 by design decision D67:
   the repository is on GitHub and public, and the changes to `mif-release`
   and `MIF` go through pull requests. No tag, release or crate is published.)
4. `just check` SHALL run formatting, clippy with warnings denied, tests, the
   documentation build, `cargo deny`, and the deterministic evaluation gates
   (`just eval-ci`).
5. IF a test would call a cloud service, THEN the test SHALL use an in-memory
   stand-in instead.

### 21. Run the whole use case on one machine

**User Story:** As the owner, I want the full use case demonstrated locally
before anything is planned for teams or enterprises, so that later decisions
rest on something that runs.

**Acceptance Criteria:**

1. WHEN the concept acceptance runs on one machine, the run SHALL build and
   verify a mif-release release of the fixture bundle, load it with the
   `retrieval-index` loader, serve the index over MCP on standard input and
   output, answer the held-out gold set through an MCP client, and write the
   run report.
2. WHEN the concept acceptance runs against the pinned `design-patterns-for-ai`
   commit, the run SHALL index the vault directly, answer the held-out gold
   set through an MCP client, and pass every gate the design marks active.
3. The run SHALL need no network access other than downloading pinned models
   and the pinned corpus, and SHALL use no cloud service.
4. WHEN the acceptance passes, the project SHALL record the result for the
   owner, and the scale spec set's work SHALL NOT start before it.

### 22. Show what the server and the indexer are doing

**User Story:** As an operator, I want structured logs that hold no private
text, so that a slow or failed request can be explained without exposing what
was asked or found.

**Acceptance Criteria:**

1. The server and the indexer SHALL write structured JSON logs to standard
   error or a configured file, and SHALL write nothing to standard output
   except protocol messages while serving over it.
2. WHEN a request finishes, the server SHALL log its request identifier, tool,
   outcome, duration, time per pipeline stage, result count, and index
   version.
3. WHEN a stage falls back or fails, the server SHALL log a warning with the
   request identifier and the problem type.
4. The server and the indexer SHALL NOT write query text, document text,
   credentials, or personal-data values to a log at any level.
5. The concept SHALL send no telemetry off the machine.
6. WHEN the harness reports latency, the report SHALL break it down by
   pipeline stage.

### 23. Use the whole of the Model Context Protocol

**User Story:** As a user of an agent, I want documents, ready-made prompts,
questions back to me, and news of changes from the same server as its tools,
so that my client can offer all of them and not only tool calls.

**Acceptance Criteria:**

1. The server SHALL offer every feature of protocol revision 2026-07-28 that a
   server can offer and that the revision does not deprecate, or the design
   SHALL say why the server has no use for it.
2. The server SHALL serve each document the principal may read as a resource,
   under its identifier and under its path in the bundle, and SHALL list
   resources page by page.
3. WHEN a build changes a document that a client has subscribed to, the server
   SHALL notify that client, and WHEN the list of documents changes, the server
   SHALL notify the clients that asked for it.
4. The server SHALL offer prompts for answering a question from the documents,
   tracing what a change affects, comparing two documents, telling what
   changed, and checking a draft answer.
5. WHEN a client asks to complete an argument that names a document, the server
   SHALL suggest only documents the principal may read.
6. WHERE the client can put a question to its user, IF a name fits several
   documents, THEN the server SHALL ask which one is meant, and SHALL answer as
   without that ability when the user declines.
7. WHEN a client asks for progress, the server SHALL report each stage of a
   call as it starts, and WHEN a client cancels a call, the server SHALL stop
   it before its next stage.
8. Every tool SHALL declare the schema of its answer, and every answer SHALL
   fit it.
9. Every result that the protocol lets a client keep SHALL say for how long and
   for whom, and a result that depends on the principal SHALL be marked private.
10. The server SHALL serve, through the Skills extension, a skill that says how
    to use its tools.
11. The server SHALL offer, through the Events extension, the event that a
    document was added, updated, or removed, by poll and by push, from any point
    the index still remembers.
12. The server SHALL offer, through the Apps extension, an interactive view of
    the documents around one document, which loads nothing from the network.
13. Everything that comes from a document SHALL be marked or neutralized in
    each of these features as it is in a tool's answer, and a principal SHALL
    learn nothing through them of a document outside their scopes.
