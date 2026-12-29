---
id: 36da40cf-5c61-44f1-8575-b34245cdc910
type: procedural
created: '2026-12-16T18:50:46Z'
modified: '2026-12-17T00:00:00Z'
namespace: spec/kiro/tasks/graph-rag
title: 'Tasks: Graph Retrieval for MIF'
tags:
  - kiro
  - tasks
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
    target: /docs/retrieval/specs/graph-rag/design.md
  - type: derived-from
    target: /docs/retrieval/specs/graph-rag/requirements.md
  - type: relates-to
    target: /docs/retrieval/specs/graph-rag-scale/tasks.md
ontology:
  '@type': OntologyReference
  id: mif-docs
  version: 1.1.0
  uri: https://mif-spec.dev/ontologies/mif-docs
entity:
  name: Graph Retrieval for MIF
  entity_type: task-plan
---

# Tasks: Graph Retrieval for MIF

Execute top to bottom. Each phase ends in a gate task; a phase whose gate fails
does not start the next one, and the failure is reported to the owner with the
gate report. Every task runs on a branch in a worktree under
`worktrees/mif-retrieval-<purpose>/` (or `worktrees/mif-release-<purpose>/`
or `worktrees/MIF-<purpose>/` for work in those repositories), passes
`just check`, is reviewed with `/code-review` against its branch diff, and is
merged into `main`: locally with `git merge --no-ff` until 2026-12-18, and
through a pull request since the repository is on GitHub (design decision D67,
which ended D32). No tag, release or crate is published. Design items are named
as they appear in [design.md](design.md); requirement numbers are from
[requirements.md](requirements.md). Tasks marked **(owner)** need the owner.

These phases build the working concept: the whole use case on one machine.
Its acceptance, task 4.5, is the entry condition of the
[scale tasks](../graph-rag-scale/tasks.md).

> **Audit 2026-12-18.** An independent reading of every ticked task against the merged code found
> 85 of 105 proven, 18 partly true, 2 that reading cannot show, and none false
> (`docs/audits/2026-12-18-task-audit.md`). A task that is not wholly true as it is written is
> unticked below, with what the audit found under it; a task whose wording the code has since
> left behind keeps its tick and says so. A box is ticked again only when its work is merged,
> and a gate only when the owner decides it.
>
> **Where the gates stand.** The owner accepted the concept and closed the phase 3 gate on
> 2026-12-18 (D66), before this audit. D66 stays in the record as that decision. Because the
> audit showed the owner things that they did not know when deciding, gates 3.5 and 4.5 are
> unticked until the owner decides them again, and the scale tasks do not start before that.

## Phase 0: Repository, harness, and baseline

- [x] 0.1 Finish instantiating the repository
  - [x] 0.1.1 Confirm `git remote` prints nothing and record design decision D32 in
        `docs/instance.md`; creating the GitHub repository and pushing are scale task S0.2
        _Audit 2026-12-18: true when done. The repository has had a remote since D67, which ended
        D32._
  - [x] 0.1.2 Add install and usage sections to `README.md` as the binary gains commands; check
        that `SECURITY.md`, `.vex/openvex.json`, `docs/reference/gates.md`, and every workflow name
        `mif-retrieval` and not the template; mark instantiation finished in `docs/instance.md`
  - [x] 0.1.3 Commit `.githooks/pre-commit` (`just fmt-check lint`) and
        `.githooks/pre-merge-commit` (`just check`), and a `just hooks` recipe that sets
        `core.hooksPath` to `.githooks`; leave the template's workflows untouched until scale task
        S0.2 wires them
  - [x] 0.1.4 Add `AGENTS.md` (with `CLAUDE.md` importing it) carrying `mif-release`'s rules:
        interfaces first, never reimplement `mif-rs`, no credentials, no real cloud calls in tests,
        "Amazon Bedrock" in full, never commit to `main` except by a `--no-ff` merge that
        passed `just check`, nothing pushed or published before the concept acceptance
  - _Requirements: 20.1, 20.3, 20.5; Design: Decision log D1, D17, D32, Where it runs, Workspace_

- [x] 0.2 Create the workspace skeleton
  - [x] 0.2.1 Root `Cargo.toml` with the nine crates of the Workspace table, workspace lints copied
        from `mif-release`, `mif-*` dependencies at `0.18.1` from crates.io
  - [x] 0.2.2 `deny.toml` with `mif-rs`'s license allow list and crates.io as the only source;
        `clippy.toml`, `rustfmt.toml` from `mif-release`
  - [x] 0.2.3 `justfile` with `check`, `test`, `test-single NAME`, `lint`, `fmt-check`, `doc-build`,
        `deny`, `msrv`, `hooks`, `eval-cache`, `eval-ci`, `eval-full`, `acceptance`; `check` runs
        `eval-ci` after the tests
  - [x] 0.2.4 `mif-retrieval-core`: `DocId`, `Scope`, `Principal`, `Instant` (naive inputs read as
        UTC), `Edge`, `EdgeOrigin`, problem types through `mif-problem`, and a string comparator
        over UTF-16 code units
  - [x] 0.2.5 In `mif-retrieval-core`, a minimal edge reader over MIF frontmatter
        (`relationships[]`, `entities[]`, citations, lineage) and the port of the plugin's
        `resolveTarget`, with tests, so the phase 0 generator can walk typed paths
  - _Requirements: 20.1, 20.2, 20.4, 6.4, 1.2, 1.4; Design: Core types and the store trait, Target
    resolution, Decision log D18_

- [x] 0.3 Build the fixture corpus
  - [x] 0.3.1 Write about 60 invented MIF documents under `fixtures/corpus/` across three scopes,
        covering every core relationship type, entity references, citations to other documents,
        lineage, body links, validity windows (including relationship `metadata` validity),
        every decay model, supersession chains, `conflicts-with` pairs, and dangling targets
  - [x] 0.3.2 Add injection canaries in visible text, HTML comments, Obsidian comments, zero-width
        runs, tag characters, and a closing `retrieved-content` tag, and personal-data samples
        (invented)
  - [x] 0.3.3 Validate every fixture with `mif-schema` in a test
  - _Requirements: 13.1, 14.1, 16.1, 16.2, 10.5; Design: Testing strategy, Untrusted envelope_

- [x] 0.4 Build the gold-set generator
  - [x] 0.4.1 `eval/allow-list.toml` of edge types per corpus; typed-path enumeration of length 1
        to 3 with the task 0.2.5 edge reader
  - [x] 0.4.2 The six templates (single fact, bridge, comparison, aggregation, temporal, negative),
        their question-type and primary-metric mapping from the design's template table, and the
        `GoldItem` writer with gold entity links
  - [x] 0.4.3 An FTS5 BM25 table in `mif-retrieval-eval` over `mif_embed` passages; drop bridge,
        comparison, and aggregation questions its top 1 answers, and multi-hop templates that
        collapse to one hop; split by edge-type sequence as the design's split rule says
  - [x] 0.4.4 Generate `eval/gold/fixture.jsonl` and `eval/gold/design-patterns-for-ai-<sha>.jsonl`
        from the commit pinned in `eval/gold.lock`, read through `MIF_RETRIEVAL_GOLD_CORPUS`
  - [x] 0.4.5 `eval review` command recording accept, reject, or fix per item and per gold entity
        link, and the set-acceptance rule; review a stratified sample of at least 150 items from
        the `design-patterns-for-ai` set **(owner reviews)**
        _Audit 2026-12-18: the command, the rule and 152 records exist (150 accepted). No record
        carries a reviewer or a time, so that the owner reviewed each item is not shown. Closed
        by the owner on 2026-12-18 as it is: the owner accepted the set as a whole, when asked,
        and did not review each item. The records were committed on 2026-12-16._
  - [x] 0.4.6 Build the invented proving bundle (`fixtures/proving/build.py`) with the temporal
        properties the pinned vault lacks, validate it, and generate `eval/gold/proving.jsonl`
        with at least 80 held-out temporal questions
  - _Requirements: 13.1, 13.2, 13.3, 13.6; Design: Gold set, Split, Owner review, Decision log D13, D33, D34_

- [x] 0.5 Build the harness and record the baseline
  - [x] 0.5.1 Arms runner with a 2,000-token context budget counted with the fixed MiniLM
        tokenizer; arm 1 on the eval crate's FTS5 table; arms 2 and 3 on today's `mif-store`
        `Semantic` and `Hybrid` modes through its public `query` API with MiniLM
        _Audit 2026-12-18: built with 2,000 tokens. Since D56 the context is 8,000 tokens and
        paged, not cut._
  - [x] 0.5.2 Deterministic metrics as the design defines them (k = 10 and 50, all-evidence recall,
        path correctness, entity linking, evidence recall and precision, abstention, leakage,
        pivot depth and amplification, warm and cold latency, build cost); the design's
        statistics (paired bootstrap, one-sided McNemar, Holm-Bonferroni, the regression rule) per
        question type; the `Judge` and `Reader` traits with no implementation
  - [x] 0.5.3 `RunReport` JSON and a Markdown summary; store the baseline under `eval/baselines/`; a
        baseline changes only with a recorded owner decision committed beside it
  - [x] 0.5.4 `eval-ci` in `just check` on the fixture; `eval-full` on the proving bundle and on the
        local clones read from
        `MIF_RETRIEVAL_GOLD_CORPUS` and `MIF_RETRIEVAL_PLUGIN_REPO`, failing with both commits
        named when a clone lacks the commit in `eval/gold.lock` or is not at the one in
        `eval/plugin.lock`
  - [x] 0.5.5 Pin a 200-question MultiHop-RAG sample and a 100-question FRAMES slice under
        `eval/sanity/` with their sources and licenses; run them when the pipeline or harness
        changes and report the scores without gating on them
        _Audit 2026-12-18: both sets are pinned, and were run once, at phase 0. They were not run
        again when the pipeline or the harness changed. They were run again on 2026-12-18 on
        `main` at `788ce85` (`eval/reports/sanity-2026-12-18.md`): the pipeline is 0.04 below
        bm25 on MultiHop-RAG and 0.15 above it on FRAMES, with intervals that overlap. Run them
        again with `just eval-sanity` when the pipeline changes; nothing does so by itself._
  - _Requirements: 13.4, 13.5, 13.7, 14.1, 14.3, 14.4, 14.5, 15.1; Design: Arms, Metrics,
    Statistics, Sanity runs, Where it runs, Decision log D16, D32_

- [ ] 0.6 Phase 0 gate: the harness runs in `just check` and `just eval-full`, the owner has accepted
      the gold set, and
      baselines for arms 1 to 3 are recorded for both corpora
      _Audit 2026-12-18: the harness and the baselines are there. That the owner accepted the gold
      set rests on 0.4.5, which is closed since: the set was accepted as a whole. The gate itself
      stays open until the owner decides it._
  - _Requirements: 13, 14; Design: Gates_

## Phase 1: The index and the baseline upgrades

- [x] 1.1 Implement the store schema version 1
  - [x] 1.1.1 `MIGRATE_V1_SQL` exactly as in the design, full-text triggers included; `open` with
        immediate-transaction migration and a read-only fallback that serves the stored version,
        as `mif-store` does, plus the newer-version refusal, which `mif-store` lacks
  - [x] 1.1.2 Tests for fresh create, reopen, read-only open, `mif-retrieval-store-schema-too-new`, and full-text
        consistency after insert, update, delete, and `VACUUM`
  - _Requirements: 3.1, 3.2, 3.3, 2.6; Design: Store schema, version 1_

- [x] 1.2 Implement reading, sanitizing, and the personal-data scan
  - [x] 1.2.1 Read Markdown with `mif-frontmatter`, validate with `mif-schema`, skip and report
        invalid documents
  - [x] 1.2.2 Sanitizer for HTML comments, Obsidian comments, zero-width and tag characters, with
        removed-byte counts
  - [x] 1.2.3 Personal-data detectors (email, telephone, Social Security number, Luhn card) and
        the `pii.check` setting: `off` (default), `report`, `block`
  - _Requirements: 1.8, 16.1, 16.2, 16.3; Design: Ingest, Sanitizing, Personal-data scan_

- [x] 1.3 Extract metadata and assign scopes
  - [x] 1.3.1 `scopes.toml` rules (namespace prefix or path glob, first match, optional default),
        the default file, skip-and-report for unmatched documents, and tests
  - [x] 1.3.2 Fill `doc_meta` from every listed field, reading `currentStrength` before the
        `strength` alias, and `release`, `temporal.accessCount`, and
        `temporal.reinforcementHistory` when present
  - [x] 1.3.3 Resolve ontology versions with `mif-ontology`, recording the resolved version for
        `latest` without a mismatch report
  - [x] 1.3.4 Write `index_meta` keys
  - _Requirements: 1.1, 1.7, 1.9, 1.10; Design: Extraction, Scope assignment, Store schema, version
    1, Decision log D20_

- [x] 1.4 Build passages with contextual headers
  - [x] 1.4.1 Call `mif_embed::passages::passages` with the active embedder's `count_tokens`; build
        each passage's text from the header and `Passage.body`, never editing `Passage.text`; keep
        `Passage.text` unchanged for the MiniLM baseline
  - [x] 1.4.2 Header builder (title, entity type, namespace, heading, up to six relationship lines)
        capped at 64 tokens with the drop order from the design, with tests for documents with no
        title, no heading, and a summary passage
        _Audit 2026-12-18: the test of a summary passage was missing and was added with this note
        (`a_summary_passage_has_the_header_of_the_document_and_no_heading`)._
  - [x] 1.4.3 Write `sections` and `passages` (the triggers fill `passage_fts`)
  - _Requirements: 4.3; Design: Contextual headers_

- [x] 1.5 Implement the models
  - [x] 1.5.1 `Embedder` and `Reranker` traits, `models.toml` with pinned revisions, the cache under
        `mif_core::Folders::models`, and the tensor-name check at load
  - [x] 1.5.2 `MiniLm`, `GteModernBert` (pooling from `1_Pooling/config.json`), `Qwen3Reranker`
        (card prompt read once per question, yes/no softmax, markers in a passage read as
        text), and
        `MiniLmCrossEncoder` (BERT plus the classifier layer). Without `Qwen3Embedding` (D9)
  - [x] 1.5.3 Generate reference vectors and scores for 20 texts with each model's published Python
        reference, commit them, and test cosine of at least 0.999 (scores within 1e-3) and
        repeat-call stability for `Qwen3Reranker`
        _Audit 2026-12-18: `reference.json` had vectors of one embedding model,
        gte-modernbert-base, and none for the default MiniLM embedder. They are added, from the
        example on the model's card, and `the_default_embedder_gives_the_reference_vectors`
        compares them: the cosine is 1.000 for 19 of the 20 texts and 0.999999 for one. The
        tests still run only under `just test-models`, since they load models._
  - [x] 1.5.4 Model mismatch refusal at query time
  - [x] 1.5.5 `just eval-cache` writing what the embedder and `MiniLmCrossEncoder` say about the
        fixture, each answer under the digest of its text, and `eval-ci` running the pipeline on
        that and failing on a text that is not there
  - _Requirements: 3.4, 5.1, 14.5; Design: Models, Using Qwen3 in candle 0.11, Cached vectors, Decision
    log D8, D9, D10, D24_

- [x] 1.6 Implement incremental indexing
  - [x] 1.6.1 Content-hash skip, per-document replace in one transaction (edges deleted by
        `origin_doc`, so derived inverses will be too), removal
        with dangling marking, restore re-resolution
  - [x] 1.6.2 `mif-retrieval index <root> [--ignore GLOB]` and the build report; the settings in the
        design ("Settings and folders")
  - [x] 1.6.3 Scopes assigned again on every run, and headers rebuilt where a related document's
        title or scope changed or it was removed or restored; tests that after each of these,
        and after a change to `scopes.toml` alone, no stored header or full-text row holds a
        title its reader may not see
  - _Requirements: 2.1 to 2.8; Design: Ingest, Error handling_

- [x] 1.7 Implement hybrid retrieval with filters
  - [x] 1.7.1 Scope, namespace, entity-type, concept-type, and validity filters inside the SQL
        statements
  - [x] 1.7.2 BM25 over `passage_fts`, brute-force cosine over passages, best passage per document,
        RRF 60, top 50, over all of the principal's scopes as one corpus
        Search by vector calls `Index::check_embedder` (task 1.5.4) first
  - [x] 1.7.3 The implicit local principal (`local/_local`, `local/_shared`, or the configured
        list)
  - [x] 1.7.4 The date-expression parser with a table test per form, feeding `as_of`
  - _Requirements: 4.1, 4.2, 6.3, 9.1, 11.1, 11.3, 11.4; Design: Pipeline and routing, Store schema,
    version 1, Principal, Date expressions_

- [x] 1.8 Implement reranking and the switchable factors
  - [x] 1.8.1 The settings `rerank_candidates` (0, 10, or 20; 0 by default) and `reranker`, in the
        configuration file and as arguments; rerank that many when it is not 0; 5-second timeout
        returning the fused order with `reranked: false`
  - [x] 1.8.2 Freshness factor and trust factor behind switches, both off until phase 3 decides
        them, with the half-life formula
  - [x] 1.8.3 Measure `Qwen3Reranker` and `MiniLmCrossEncoder` and have the owner decide: off by
        default, 10 or 20 candidates when configured (D10)
  - _Requirements: 5.1 to 5.4, 9.4, 15.2; Design: Validity, freshness, and trust, Reranker choice,
    Decision log D10, D11_

- [x] 1.9 Implement logging
  - [x] 1.9.1 The event types in `mif-retrieval-core`; the JSON writer for standard error or
        `--log-file`, `--log-level`, no subscriber for library events, and the panic hook
  - [x] 1.9.2 Stage times returned by the pipeline and reported by the harness; the indexer's
        `index` event. The server logs the times in 2.5.4
  - [x] 1.9.3 The canary test for the indexer (requests have theirs in 2.5.3); `deny.toml`
        banning the `opentelemetry` crates
  - _Requirements: 22.1 to 22.6; Design: Logging, Testing strategy, Decision log D35_

- [ ] 1.10 Phase 1 gate (accepted with an exception, D41): the design's phase 1 upgrade gate (arm 4 on the new index beats phase 0's
      arm 3 on single-hop recall@10 by at least 2 points, one-sided p < 0.05, on
      `design-patterns-for-ai`, with no fixture question type dropping by more than 1 point);
      build time and warm p95 within budget; every gate marked active from phase 1 passes
      _Audit 2026-12-18: the gate failed: single-hop recall@10 rose by 0.021 with p = 0.113, where
      p < 0.05 is asked. It was accepted on exception D41. The condition on fixture question types
      is in no phase 1 report. The build budget was doubled the same day (D15); the measured 88 s
      per 1,000 documents meets the new one and not the old._
  - _Requirements: 14.3, 15.1 to 15.3; Design: Gates_

## Phase 2: The graph and deterministic traversal

- [x] 2.1 Extract edges
  - [x] 2.1.1 Edges from `relationships[]`, `entities[]`, citations to indexed documents, lineage,
        and body links, with `origin_doc`, origin, role, `ord`, and `indexed_at`; relationship
        `metadata` kept, and its `validFrom` and `validUntil` read into the edge
  - [x] 2.1.2 Use task 0.2.5's `resolveTarget` port and resolve through `sources`; store dangling
        edges and list them
  - [x] 2.1.3 Edge-type registry from bundle configuration, ontology `symmetric`, and the core
        table, with kebab-case normalization and the `source-of` lineage inverse; store derived
        inverses
  - _Requirements: 1.2 to 1.6; Design: Edge-type registry, Extraction, Validity, freshness, and
    trust_

- [x] 2.2 Index entities, aliases, and merge proposals
  - [x] 2.2.1 `entities`, `aliases`, `entity_mentions` from entity blocks, entity files, and
        ontology aliases and exemplars, with `source_doc`; `DocRows` compares and replaces these
        rows, and citations, as it does the others (the triggers fill `alias_fts`); entity
        embedding text from name, aliases, and definition
  - [x] 2.2.2 Port the `stamped-quantile-v1` grid sweep into `mif-retrieval eval calibrate`; label
        it with the owner-accepted gold entity links; target precision 0.95 and tier-2 rate 0.5;
        store the `CalibrationConfig` beside `models.toml`
  - [x] 2.2.3 Tier-1 merge proposals in `entity_merges`; `entities accept` and `entities unmerge`;
        lower tiers listed for review
  - _Requirements: 6.1, 6.2, 18.1 to 18.4; Design: Entity linking and merge proposals, Calibration,
    Decision log D25_

- [x] 2.3 Implement the graph primitives
  - [x] 2.3.1 Graph loading per query, masked at the instant (edge validity as the intersection of
        its endpoints' validity and its own `metadata` window) and scoped to the principal, on
        `petgraph`
  - [x] 2.3.2 `expand_neighborhood`, `find_path`, `list_relationships` (including `path_to`,
        `neighbor_counts`, and `counts_only`), `list_dependents`, `list_changes`, with the caps and
        normative orders in the design
  - [x] 2.3.3 Validity, standing, `currentVersion`, and supersession folding
  - _Requirements: 7.1 to 7.4, 9.1 to 9.3, 11.2; Design: Graph primitives, Validity, freshness,
    and trust, Decision log D12_

- [x] 2.4 Prove parity with the plugin
  - [x] 2.4.1 Transcribe the expectations of the plugin's `tests/traverse.test.ts`,
        `tests/mcp-graph.test.ts`, and `tests/validity.test.ts` with their fixture notes into Rust
        tests
  - [x] 2.4.2 Commit `eval/plugin.lock` with the plugin commit; in `eval-full`, build the plugin at
        that commit and compare the answers of its Node harness
        `evals/mcp-client/memory-vault.ts` with `mif_retrieval_*` answers on the pinned
        `design-patterns-for-ai` commit with zoned instants
  - [x] 2.4.3 Record every intended difference (D18, lowercase mapping, paging instead of
        size-fitting, the left-out `detail` and `response_format` inputs) in
        `docs/reference/plugin-parity.md`
  - _Requirements: 7.5; Design: Parity, Testing strategy_

- [x] 2.5 Serve the tools over standard input and output
  - [x] 2.5.1 rmcp 3.13 server with revision negotiation (2025-06-18, 2025-11-25, 2026-07-28), fixed
        tool order, strict schemas, and the eleven tools with the inputs in the design's table
        _Audit 2026-12-18: true when done. The server is on rmcp 3.15 now. The task named eight tools
        when it was written; `trace_impact`, `find_gaps` and `read_concepts` were added since._
  - [x] 2.5.2 The `untrusted` envelope and `retrieved-content` wrapping with delimiter
        neutralization
  - [x] 2.5.3 `mif-retrieval serve --stdio`, opening the index read-only with `query_only`
  - [x] 2.5.4 One `request` event per tool call and a `stage` warning per fallback or failure; the
        canary tests over the running server at the most verbose level, with standard output
        holding only protocol messages
  - _Requirements: 10.5, 12.1 to 12.5, 16.4, 22.1 to 22.4; Design: MCP server, Untrusted envelope,
    Read-only serving, Logging_

- [x] 2.8 Serve the rest of the protocol (before 2.6, as it changes the same crate as 2.5)
  - [x] 2.8.1 An output schema, title, and annotations per tool, with every answer of the tests
        held to its schema
        _Audit 2026-12-18: `check_claims` broke its own output schema on `main`: it left out
        `missing` when every sentence was supported, and no test sent it such an answer. Pull
        request 3 (`aadf51c`) is merged since: `missing` is always written, and the test of
        `tests/stdio.rs` holds an answer of each kind to the schema._
  - [x] 2.8.2 Progress and cancellation between stages
  - [x] 2.8.3 Resources: documents by identifier and path, the index, templates, pages by cursor,
        caching hints
  - [x] 2.8.4 The five prompts, and completion
  - [x] 2.8.5 Elicitation for a name that fits several documents, for clients of 2025 and 2026
  - [x] 2.8.6 Subscriptions, for clients of 2025 and 2026
  - [x] 2.8.7 The skill
  - [x] 2.8.8 Schema version 2 with `doc_changes`, and the event `document.changed` by poll and push
  - [x] 2.8.9 The view for `expand_neighborhood` and `find_path`, tried in a browser in light and
        dark and from the keyboard
        _Audit 2026-12-18: the view exists and is tested for loading nothing. No record showed
        that it was tried in a browser. Since then `just view-trial` runs it in headless Chrome
        against a real server, in light and dark: 38 of 38 checks passed
        (`eval/reports/view-trial-2026-12-18.md`). The documents, their details, and the button
        for more are reached with the keyboard; the checkbox of a relationship type is given the
        focus by the script, so that the keyboard reaches it is not shown. No person tried it,
        and no client such as Claude Desktop; the report says what else the trial does not show._
  - [x] 2.8.10 Leak and canary tests over every feature, for every scope
  - _Requirements: 23.1 to 23.13; Design: The protocol beyond tools, Decision log D43, D44_

- [x] 2.6 Draft the specification proposals
  - [x] 2.6.1 Draft one issue text per proposal under `docs/proposals/`, then five Structured MADR
        ADRs from ADR-023 on a local branch in a `MIF` worktree, with Audit sections citing code,
        each an additive optional change with Markdown and JSON-LD examples
        _Audit 2026-12-18: the five issue texts are on `main`. The five ADRs were not on `main`
        of `MIF` when the audit read it. They are now: its pull request 375 was merged on
        2026-12-18 (`53d9a73`), after eight rounds of review and with the owner's decision on
        every question that review raised written into each record. All five have the status
        proposed; accepting them is a later step of the owner's. The issue texts under
        `docs/proposals/` were written before those decisions and do not have them._
  - [x] 2.6.2 Test that ingest reads the same fields from bundle configuration and relationship
        `metadata`, so that releasing the proposals (scale task S0.2) changes only the source of
        those values
  - _Requirements: 19.1, 19.2, 20.3; Design: Upstream changes U2, Decision log D32_

- [ ] 2.7 Phase 2 gate: parity tests pass; path correctness on 2-hop questions at least 0.8;
      access-control and canary tests at zero on the fixture
      _Audit 2026-12-18: there is no phase 2 gate report. Its figures first appear in the phase 3
      reports (path correctness 0.900 of 50 and 1.000 of 160; forbidden documents 0). 272 of 1,182
      neighborhoods could not be compared with the plugin, which cuts its answers short._
  - _Requirements: 7.5, 14.2; Design: Gates_

## Phase 3: Graph expansion, routing, and claim checks

- [x] 3.1 Implement PPR
  - [x] 3.1.1 Node and edge construction with `strength × type weight`, the trust factor only where
        adopted, document-passage links, normalization
  - [x] 3.1.2 3-hop subgraph capped at 20,000 nodes, personalization from the hybrid top 50
        documents' best passages and linked entities, power iteration with the stop rule
  - [x] 3.1.3 Tests against hand-computed rankings on small graphs
  - _Requirements: 8.1, 8.2; Design: Personalized PageRank_

- [x] 3.2 Fuse and route
  - [x] 3.2.1 Three-list RRF before reranking
  - [x] 3.2.2 The deterministic router (aggregate questions on the hybrid path) and `routing.toml`
  - [x] 3.2.3 One-hop typed expansion for arm 5
  - _Requirements: 8.3, 8.4, 8.5; Design: Pipeline and routing_

- [x] 3.3 Wire context assembly, claim checks, and abstention
  - [x] 3.3.1 Sections, relationship lines, citations with roles, `conflicts-with` neighbors, the
        2,000-token cut
        _Audit 2026-12-18: true when done. Since D56 nothing is cut at 2,000 tokens: an answer is
        paged._
  - [x] 3.3.2 Port the plugin's figure and date rules; transcribe `tests/claims.test.ts`;
        `check_claims` with `answer` and `cited`, returning `checks`, each sentence's `checked`
        flag and supporting citations, and unresolved identifiers
        _Audit 2026-12-18: the port and its tests exist. Three groups of the plugin's claim tests
        were not transcribed (`docs/reference/plugin-parity.md`), so this stays open. The defect
        of 2.8.1, which was in this tool, is mended (`aadf51c`)._
        _2026-12-18: the three groups are transcribed (`tests/parity/claims.rs`), with the plugin's
        functions ported as library functions. One case rests on the plugin's bundle checks, which
        this project does not have, and is listed as not applicable. No tool or command changed._
  - [x] ~~3.3.3 Abstention rule and `abstain_threshold` tuning~~
        _Closed and not done. Audit 2026-12-18: no threshold was set: no score of the reranker
        told questions with an answer from those without one (`routing.toml`). The server's
        verdict was then removed (D64). The owner closed the task on 2026-12-18 as overtaken by
        D64: there is nothing left that a threshold would decide._
  - _Requirements: 10.1 to 10.4; Design: Context assembly, Claim check, Abstention_

- [x] 3.4 Tune on the tuning split only
  - [x] 3.4.1 Damping 0.5 versus 0.85; typed versus uniform weights; decay, trust, and supersession
        switches per question type
  - [x] 3.4.2 Write the chosen values to `routing.toml` and `models.toml`
        _Audit 2026-12-18: `routing.toml` has the chosen values. Nothing tuned was written to
        `models.toml`: nothing that 3.4.1 tuned belongs there, since it only names the search
        models and which are the default. The owner closed the task on 2026-12-18 on that
        ground._
  - _Requirements: 13.6; Design: Personalized PageRank, Edge-type registry_

- [ ] 3.5 Phase 3 gate: on the held-out split, each graph arm is adopted for a question type only if
      (temporal questions on the proving bundle, D33; multi-hop on the pinned vault and the
      proving bundle pooled, D34) it
      beats arm 4 on multi-hop all-evidence recall@10 by at least 5 points with Holm-corrected
      one-sided p < 0.05; abstention accuracy at least 0.8; evidence recall at least 0.8; p95
      within 800 ms and 1.5 × arm 4. The report goes to the owner
      (every threshold was met; the regression gate failed on one metric of the proving bundle,
      `eval/reports/phase-3.md`, and the owner's decision D56 recorded the three baselines again,
      which pass; the abstention threshold gave way to the facts of D64; closed by D66)
      _Audit 2026-12-18: the adoption figures meet their thresholds. Abstention on the held-out
      questions of the real bundle was 0.71 of 41, below the 0.8 that this task asks for on the
      held-out split; 0.808 is over all 120 questions, tuning included. The regression gate failed
      and was closed by recording the baselines again (D45, D56), not by a fix. Phase 4 was begun
      with this gate open._
  - _Requirements: 8.5, 13.5, 14.3, 15.2; Design: Gates, Statistics_

## Phase 4: Releases and the whole use case on one machine

- [x] 4.1 Add the source path to the release graph output
  - [x] 4.1.1 In a `mif-release` worktree, add each record's source path to `graph/records.jsonld`
        as an additive field (output version 0.1.0 to 0.2.0), with the output reference page and
        conformance fixtures updated, on a local branch that the loader branch of task 4.2 is
        based on (U3); its pull request is scale task S0.2
  - _Requirements: 17.1, 1.4, 20.3; Design: Target resolution, Upstream changes U3, Decision log
    D32_

- [x] 4.2 Write the retrieval-index loader on a mif-release branch
  - [x] 4.2.1 Add `mif-release-loader-retrieval-index` (loader `retrieval-index`) under
        `mif-release`'s loader guide: crate, workspace entries, CLI registration, reference page
        `docs/reference/loaders/retrieval-index.md`, with path dependencies on the local
        `mif-retrieval` checkout
  - [x] 4.2.2 `describe` with its configuration keys; `plan` from `graph/records.jsonld` and
        `index.json` statuses (create, update, unchanged by content hash, retire); `apply` through
        `mif-retrieval-ingest` with `valid_until` at `release.date`; `drift`; never delete
  - [x] 4.2.3 The conformance kit, including idempotency and `drift` straight after `apply`; the
        branch passes `mif-release`'s `just check`; the branch is neither merged nor pushed
        (Requirement 17.4)
  - _Requirements: 9.5, 17.1 to 17.4; Design: mif-release integration, Upstream changes U4,
    Decision log D23, D28_

- [x] 4.3 Write the fixture release profile
  - [x] 4.3.1 `fixtures/release/profile.yaml` for the fixture bundle, modelled on `mif-release`'s
        fixture profile, passing `mif-release check`
  - _Requirements: 17.1, 21.1; Design: mif-release integration_

- [x] 4.4 Script and document the use case
  - [x] 4.4.1 `just acceptance` running the design's five steps, with the `rmcp` client in
        `mif-retrieval-eval` driving `mif-retrieval serve --stdio`
  - [x] 4.4.2 `docs/tutorials/run-the-concept.md` walking the same steps by hand
  - [x] 4.4.3 Run `just acceptance` from a fresh `git clone` of the local repository, to show it
        needs nothing beyond the pinned models and the two local clones
        _Audit 2026-12-18: only `eval/reports/phase-4.md` said that the run of 2026-12-17 was from
        new clones, and that run failed three gates. Since then a run from fresh clones of the
        code on `main` (`3b78fcf`) passed every gate, 104 of 104, under the gates of D64
        (`eval/reports/acceptance-2026-12-18-fresh-clones.md`). The two programs came from
        GitHub; the task was written when the repository was local only._
  - _Requirements: 21.1 to 21.3; Design: Concept acceptance_

- [ ] 4.5 Concept acceptance gate: `just acceptance` passes on one machine with no cloud service;
      every gate active at phase 4 passes; the report goes to the owner, and the scale tasks may
      start only after the owner records it **(owner; accepted 2026-12-18, D66)**
      _Audit 2026-12-18: the first run failed three gates. The passing runs pass under other gates:
      the two served gates on the verdict, which failed at 0.769 and 0.707 against 0.8, were
      replaced by D64. The run on the code of `main` at `10253c2` passed every gate
      (`eval/reports/acceptance-2026-12-18-main.md`). The held-out questions were used in several runs,
      with defects fixed in between. The owner accepted on 2026-12-18 (D66)._
  - _Requirements: 21.4; Design: Concept acceptance, Gates, Decision log D27_
