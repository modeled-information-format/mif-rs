---
id: 8537d52c-0183-477d-b574-efbdcc7ca885
type: semantic
created: '2026-12-17T00:00:00Z'
modified: '2026-12-17T00:00:00Z'
namespace: spec/kiro/design/graph-rag-scale
title: 'Design: Graph Retrieval for MIF at Team and Enterprise Scale'
tags:
  - kiro
  - design
  - graph-rag
  - retrieval
  - mif-retrieval
temporal:
  '@type': TemporalMetadata
  validFrom: '2026-12-17T00:00:00Z'
  ttl: P3M
  recordedAt: '2026-12-17T00:00:00Z'
provenance:
  '@type': Provenance
  sourceType: agent_inferred
  trustLevel: moderate_confidence
  wasAttributedTo:
    '@id': urn:mif:role:maintainer
    '@type': prov:Agent
relationships:
  - type: derived-from
    target: /docs/retrieval/specs/graph-rag-scale/requirements.md
  - type: realized-by
    target: /docs/retrieval/specs/graph-rag-scale/tasks.md
  - type: depends-on
    target: /docs/retrieval/specs/graph-rag/design.md
citations:
  - '@type': Citation
    citationType: article
    citationRole: background
    title: Can Replicated SQLite Carry Multi-Region, Per-Customer Apps?
    url: https://zircote.com/field-notes/sqlite-wal-s3-replication/
  - '@type': Citation
    citationType: documentation
    citationRole: source
    title: Litestream configuration reference
    url: https://litestream.io/reference/config/
  - '@type': Citation
    citationType: article
    citationRole: source
    title: Litestream v0.5.0 is here (Fly.io)
    url: https://fly.io/blog/litestream-v050-is-here/
  - '@type': Citation
    citationType: documentation
    citationRole: source
    title: Using artifact attestations to establish provenance for builds (GitHub)
    url: https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations
  - '@type': Citation
    citationType: repository
    citationRole: source
    title: mif-release 0.3.0 (loader contract, kb loader, knowledge output)
    url: https://github.com/modeled-information-format/mif-release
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
  name: Graph Retrieval for MIF at Team and Enterprise Scale
  entity_type: design-spec
---

# Design: Graph Retrieval for MIF at Team and Enterprise Scale

## Overview

This design extends the [concept design](../graph-rag/design.md). The index
schema, the pipeline, the tools, and the evaluation harness are the concept's;
this design adds what serving many principals needs:

1. **Scope files**: one index file per scope, ranked and traversed together
   for a principal who holds several (Requirement 1).
2. **The HTTP server**: rmcp's streamable HTTP transport behind `axum`, as an
   OAuth 2.1 resource server (Requirement 1).
3. **Distribution**: Litestream replication for a team, attested snapshots
   for an enterprise (Requirements 4, 5).
4. **Audit and purge**: a durable audit spool shipped to S3 with Object Lock,
   per-tenant quarterly KMS keys, and a purge that reaches every copy
   (Requirements 2, 3).
5. **Hosted models**, **communities**, and **publishing**
   (Requirements 6, 8, 9).

Work starts only after the concept acceptance passes and the owner records it
(concept D27).

## Decision log

Decision numbers are shared with the concept design. Every decision below was
settled by the owner on 2026-12-16 or 2026-12-17 unless marked as derived; a
change needs a new recorded owner decision.

| # | Decision | Basis |
| --- | --- | --- |
| D4 | Team tier: per-scope SQLite files, the indexer's database replicated to S3 by Litestream 0.5.x, and readers restoring full local copies | Owner |
| D5 | Enterprise tier: one immutable, attested index snapshot per scope per `mif-release` version, promoted through a `current.json` pointer that carries the snapshot's digests | Owner (digests in the pointer derived from review) |
| D6 | Enterprise audit log: JSON Lines objects in an S3 bucket with Object Lock in compliance mode | Owner |
| D7 | Infrastructure: checked-in bucket configurations and IAM policy JSON, validated in CI, plus a how-to that applies them with the `aws` CLI. No infrastructure-as-code tool | Owner |
| D8 | Amazon Bedrock embedding and rerank are available on the team and enterprise tiers behind the concept's traits, chosen per index | Owner |
| D19 | Audit query text is encrypted per tenant per quarter: a KMS encryption key envelope-encrypts each spool segment, and a KMS HMAC key makes the query's keyed hash. Shredding a quarter disables both keys, then schedules their deletion | Owner |
| D21 | Audit records are appended and fsync'd to a local spool before the response returns; a shipper uploads closed spool segments to S3 asynchronously | Derived from Requirement 2.3 and D6 |
| D22 | A principal with several scopes is served from a union over its scope files: lexical scores from combined full-text statistics, dense scores compared directly, and one graph built from all of them per query | Derived from Requirement 1.5 |
| D29 | The enterprise reference deployment (instance types, count, Region) is named by the owner when phase S2 starts, before any enterprise measurement | Owner (approved deferral) |
| D30 | The enterprise tier requires a snapshot-building repository that can produce GitHub artifact attestations: public, or private on GitHub Enterprise Cloud. No second signing path | Owner |
| D31 | Snapshots and restored replicas are served as immutable private copies (`immutable=1`); snapshots are written in rollback-journal mode | Derived from Requirement 5.1 |
| D36 | Telemetry leaves the server two ways: traces and metrics sent over OpenTelemetry (OTLP) to an OpenTelemetry Collector, and metrics read from a `/metrics` endpoint. The adopter chooses the monitoring system. Shared servers only, not the concept | Owner |
| D37 | The tool emits signals and the adopter's platform handles them: no recipients, channels, or alert delivery here. Optional example rules are in the Prometheus format, tested in containers | Owner (the rule format derived) |
| D38 | Telemetry export and the metrics endpoint are each off until a deployment switches them on, and the example rules are a separate file that need not be loaded | Owner |
| D40 | The creator of an index decides whether the text of documents with personal data goes to hosted models (`pii.send_to_hosted`, on by default), as choosing hosted models already means sending them text | Owner (2026-12-16) |

## Architecture

```mermaid
flowchart LR
  subgraph TEAM["Team"]
    t1["Indexer, single writer per scope"] --> t2[("scope.db, WAL")]
    t2 --> t3["Litestream 0.5.x"] --> t4[("S3: replicas/tenant/scope, LTX files")]
    t4 --> t5["Reader: restore when TXID advances, immutable copy, atomic swap"] --> t6["MCP over HTTP with OAuth"]
  end
  subgraph ENT["Enterprise"]
    e1["Verified mif-release release"] --> e2["CI: build scope.db per scope, rollback journal"] --> e3["Attest file and manifest"]
    e3 --> e4[("S3: indexes/tenant/scope/version, write-once")]
    e4 --> e5["Promote: verify attestations, write current.json with digests"] --> e6["Readers: verify digests, atomic swap"]
    e6 --> e7["MCP over HTTP with OAuth"] --> e8["Audit spool"] --> e9[("S3 audit, Object Lock")]
  end
```

A new crate, `mif-retrieval-dist`, holds snapshot build and verification, the
restore driver, the audit spool and shipper, the KMS key handling, and the
purge. `mif-retrieval-mcp` gains the HTTP transport and OAuth behind a `http`
feature, `mif-retrieval-models` gains the Amazon Bedrock implementations
behind a `bedrock` feature, and `mif-retrieval-cli` gains the telemetry
exporter behind an `otel` feature.

## Components and interfaces

### Scope files (satisfies Requirements 1.4 to 1.6)

Each scope's documents are indexed into their own file,
`<data>/<tenant>/<acl>.db`, by that scope's indexer. Readers keep a pool of
at most 256 open scope files, closing the least recently used.

**Lexical ranking as one corpus.** For a query, each scope file the principal
holds returns its top 50 passages by FTS5 match together with the statistics
BM25 needs: its passage count, its average header and body lengths, and each
query term's document frequency, read from an `fts5vocab` table
(`CREATE VIRTUAL TABLE passage_vocab USING fts5vocab(passage_fts, 'row')`, added
in schema version 2). The pipeline sums counts and frequencies across the
files and recomputes BM25 (k1 1.2, b 0.75, the FTS5 defaults) for the union of
returned passages, so a small scope's top hit counts no more than its terms
earn.

**Dense ranking as one corpus.** Cosine similarities from the same embedding
model are comparable across files; the pipeline takes each file's top 50
documents by best-passage cosine and keeps the top 50 of the union.

**Cross-scope edges.** An indexer writes only its own scope's file. An edge
whose target it cannot resolve inside its file is stored dangling, with its
target normalized to a bundle-relative path or a `urn:mif:` identifier in
`dst_raw`. At query time the graph is built from all the principal's scope
files at once: each dangling edge is resolved against the other held files'
`sources` and `doc_meta` tables, and an edge whose target is in a scope the
principal does not hold stays unresolved and is never followed. Inverse edges
across scopes are never stored; the union graph walks each edge in both
directions from the `edges_dst_type` index of every held file, so incoming
edges from held scopes are found and incoming edges from other scopes are
invisible. PPR runs once over the union graph.

### HTTP server and OAuth (satisfies Requirements 1.1 to 1.3, 1.7)

The team and enterprise servers use rmcp 3.13's
`transport-streamable-http-server` feature behind `axum`, negotiating the same
protocol revisions as the concept server. The server is an OAuth 2.1 resource
server: it publishes protected-resource metadata at
`/.well-known/oauth-protected-resource` and validates RS256 or ES256 bearer
tokens with `jsonwebtoken` against the configured issuer's JSON Web Key Set,
checking issuer, audience, expiry, and not-before. The tenant is the token's
claim named by `tenant_claim` in `server.toml` (default `tenant`); the
principal's scopes come from mapping the token's `groups` claim through
`entitlements.toml`, whose entries name a tenant, a group, and the access
lists it grants, so a group never grants a scope in another tenant. A request
with no valid token gets HTTP 401; a valid token with no tenant claim gets
HTTP 403. Either is refused before any index file is opened.

### Team tier: Litestream (satisfies Requirement 4)

One indexer process per scope writes its file in WAL mode. Litestream 0.5.x
runs beside it as a supervised process, configured from `deploy/litestream.yml`
with one `dbs` entry per scope whose `replica` has
`url: s3://<bucket>/replicas/<tenant>/<scope>/` and `sync-interval: 1s`.
Litestream 0.5 writes LTX files identified by transaction identifiers (TXIDs)
and manages checkpoints itself (`checkpoint-interval` and `truncate-page-n`
left at their defaults); there are no generations. A WAL
file over 256 MB logs a `limit` warning (see Telemetry).

Every 60 seconds a reader lists the newest LTX file under each served scope's
replica prefix (one S3 LIST request per scope) and restores only when its TXID
is higher than the TXID of the copy it serves:
`litestream restore -o <tmp> <replica-url>`, then `PRAGMA integrity_check`,
then a rename over a fresh path, and new connections open the new file with
`immutable=1` while queries on the old file finish (D31). A failed restore
keeps the last good copy and reports its age. The age is the time since a poll
last found the served copy to be the newest, so it grows when a poll or a
restore fails and stays under the poll interval while an unchanged index is
checked. An age over 10 minutes marks every response `stale: true`. Restore
traffic is a full copy per change per reader; the nightly MinIO harness
measures it, and the cost line items count LIST and GET requests and bytes.

### Enterprise tier: snapshots (satisfies Requirement 5)

The adopter's bundle repository runs a reusable workflow from this repository
after each `mif-release` release. That repository must be able to produce
GitHub artifact attestations: public, or private on GitHub Enterprise Cloud
(D30). The workflow:

1. Downloads and `mif-release verify`s the release.
2. Builds one index per scope with the `retrieval-index` loader, then writes
   the served file with `VACUUM INTO` and sets `PRAGMA journal_mode = DELETE`
   on it, so readers need no shared-memory file.
3. Writes `manifest.json` with `scope`, `release_version`, `schema_version`,
   `embedder`, `reranker`, `ontologies`, `sha256`, `bytes`, and `built_at`.
4. Attests both files with `actions/attest-build-provenance`.
5. Uploads both to `s3://<bucket>/indexes/<tenant>/<scope>/<release>/` with
   the `indexer-build` role. Every upload sends `If-None-Match: *`, and the
   bucket policy denies any `PutObject` under `indexes/` without it (the
   `s3:if-none-match` condition key), so an existing snapshot object can never
   be overwritten. The workflow uploads no Actions artifact and caches no index
   file.
6. A promotion job verifies both files with `gh attestation verify`, passing
   `--repo` with the bundle repository and `--signer-workflow` with
   `modeled-information-format/mif-retrieval/.github/workflows/snapshot.yml`,
   checks both digests, and writes
   `s3://<bucket>/indexes/<tenant>/<scope>/current.json` with the `promoter`
   role, the only role that can write that key.

`current.json` holds `release`, `index_key`, `index_sha256`, `manifest_key`,
`manifest_sha256`, `promoted_at`, and `attestation_verified: true`. Readers
poll it every 60 seconds; on a change they download the index and manifest,
check both SHA-256 digests against `current.json` (not against the manifest
alone), and swap atomically, opening the file with `immutable=1`. A failed
check keeps the previous snapshot and is reported (Requirement 5.5).

### Audit (satisfies Requirement 2)

**Spool** (D21). Each server appends every audit record as one JSON line to a
local spool segment and calls `fsync` before the response is returned; if the
append or the `fsync` fails, the request fails with HTTP 503 (Requirement
2.3). A segment closes after 5 seconds or 1,000 records. A shipper task gzips
each closed segment and uploads it to
`s3://<audit-bucket>/audit/<tenant>/<yyyy>/<mm>/<dd>/<server>-<ulid>.jsonl.gz`,
deleting the local segment only after S3 confirms the upload; segments left
over at start-up are shipped first. Where the S3 sink is configured, a
segment older than 10 minutes logs a `limit` warning (see Telemetry). The bucket has Object Lock in compliance mode
with a default retention the adopter sets to their records policy. On the
team tier the records stay in the local spool, as JSON Lines, unless the S3
sink is configured.

**Content.** A record holds identifiers, hashes, the traversal path, versions,
and citations, never retrieved text (Requirement 2.1). On the team tier the
query is stored as written.

**Keys** (D19, Requirement 2.4). On the enterprise tier each tenant has, per
quarter, a symmetric KMS key `alias/mif-retrieval/audit/<tenant>/<yyyy>-q<n>`
and an HMAC KMS key (`HMAC_256`)
`alias/mif-retrieval/audit-hmac/<tenant>/<yyyy>-q<n>`. For each spool
segment the server calls `GenerateDataKey` under the quarter's encryption key,
keeps the plaintext data key in memory only while the segment is open, and
writes the encrypted data key in the segment's first line. Each record's
query text is encrypted with AES-256-GCM under that data key with a fresh
nonce, and its keyed hash comes from KMS `GenerateMac` with the quarter's HMAC
key, so equal queries can be counted within a quarter and no dictionary can
reverse the hash without the key. The record stores `query_ciphertext`,
`query_nonce`, `query_hmac`, and the two key ARNs. The command
`mif-retrieval audit-keys create --quarter <yyyy-qn>`, run by the `audit-keys`
role, creates the keys any tenant lacks for a quarter. A scheduled job runs it
every day: from 14 days before a quarter begins it creates the missing keys,
and before that it only checks. It fails with a `limit` warning if any tenant
still lacks keys 7 days before (Requirement 3.6). Each enterprise server also
checks daily, with `kms:DescribeKey`, that its tenants have keys for a quarter
beginning within 7 days, and reports any that do not in its log and metrics, so
a job that never runs is noticed too.

### Purge (satisfies Requirements 3.2 to 3.5)

A purge is ordered with `mif-retrieval purge --scope <tenant/acl> --doc <id>`
and runs under the `purge` role. Every indexer connection on the team and
enterprise tiers sets `PRAGMA secure_delete = ON`, so deleted content is
overwritten in place.

1. **Rows.** In one transaction the indexer deletes the document's `doc_meta`,
   `sources`, `sections`, `passages` (the triggers remove its full-text rows),
   `edges` by `origin_doc` and by `dst_id`, `entity_mentions`, `citations`,
   `entities` and `aliases` by `source_doc`, and every `entity_merges` row
   whose evidence names the document. Every community the document belonged
   to has its summary rebuilt without it.
2. **Free space.** The indexer runs
   `INSERT INTO passage_fts (passage_fts) VALUES ('optimize')` and the same for
   `alias_fts`, so full-text segments holding delete markers are merged away,
   then `VACUUM`.
3. **Copies.** Enterprise: a new snapshot is built from the purged file,
   attested, uploaded, and promoted through `current.json` as in any release;
   then every version of every object of the scope's earlier snapshots that
   hold the document is deleted with `s3:DeleteObjectVersion`. Team: Litestream
   is stopped, every version of every object under the scope's replica prefix
   is deleted, and Litestream restarts, writing a new replica from the purged
   file; readers restore it when they next see a newer TXID.
4. **Readers.** Each reader reports, on its `/status` endpoint, the snapshot
   digest or replica TXID it serves. The purge waits up to 15 minutes for every
   reader of the scope to report the new value, then lists each one that has
   not (Requirement 3.4).
5. **Audit text.** When the order covers a tenant's audit query text for a
   quarter, the purge calls `DisableKey` on that quarter's encryption and HMAC
   keys at once, then `ScheduleKeyDeletion` with the shortest waiting period
   KMS allows (7 days). The stored ciphertext and HMACs become unusable; the
   identifiers and hashes of retrieved documents remain under Object Lock.
6. **Record.** The purge writes its own audit record, naming the document
   identifier, the objects and versions deleted, and the readers confirmed.

### Hosted models (satisfies Requirement 6)

`BedrockEmbedder` and `BedrockReranker`, behind the `bedrock` feature,
implement the concept's `Embedder` and `Reranker` traits:
`aws-sdk-bedrockruntime` `InvokeModel` for embeddings and
`aws-sdk-bedrockagentruntime` `Rerank` for reranking, with model identifiers
set per index in configuration and recorded in `index_meta`. The
creator of the index decides whether documents with personal data are sent
(D40). Where `pii.send_to_hosted` is off, the indexer skips the hosted call
for any document with a personal-data finding and lists it in the build
report: that document is found by keyword and through the graph, not by dense
search. That setting needs `pii.check` at `report` or `block`, and is refused
without it.

### Infrastructure files (satisfies Requirements 3.1, 10.1)

`deploy/aws/` holds `bucket-indexes.json` and `bucket-audit.json`
(versioning, default SSE-KMS encryption, Block Public Access, the
`If-None-Match` condition under `indexes/`, Object Lock for audit) and seven
IAM policies:

| Policy | Allows |
| --- | --- |
| `indexer-build` | Put under its own scope's `indexes/<tenant>/<scope>/` with `If-None-Match` |
| `promoter` | Get under `indexes/`; put only `current.json` keys |
| `reader` | Get and list under `indexes/` and `replicas/` for its tenants |
| `replicator` | Put, get, list, and delete under its own `replicas/<tenant>/<scope>/` |
| `audit-writer` | Put under `audit/<tenant>/`; `kms:GenerateDataKey`, `kms:GenerateMac`, and `kms:DescribeKey` on its tenants' audit keys |
| `audit-keys` | `kms:CreateKey`, `kms:CreateAlias`, `kms:TagResource` for audit keys; `kms:ListAliases` |
| `purge` | `s3:DeleteObject` and `s3:DeleteObjectVersion` under `indexes/` and `replicas/`; `kms:DisableKey` and `kms:ScheduleKeyDeletion` on audit keys |

`deploy/litestream.yml` is the team template. CI checks every file is valid
JSON or YAML, that no policy grants a wildcard resource except for
`kms:CreateKey` and `kms:ListAliases`, which accept no narrower one, that only
`replicator` and `purge` grant a delete, that only `purge` grants
`DeleteObjectVersion` or key deletion, and that `indexer-build` cannot put
without `If-None-Match`.

**Residency** (Requirement 3.1): each scope's configuration names its AWS
Region; the reader refuses a bucket in another Region, checked with
`GetBucketLocation` at start.

### Communities (satisfies Requirement 8)

Schema version 2 adds:

```sql
CREATE TABLE communities (level INTEGER NOT NULL, community_id TEXT NOT NULL,
  acl_scope TEXT NOT NULL, member TEXT NOT NULL, summary TEXT,
  PRIMARY KEY (level, community_id, member));
CREATE VIRTUAL TABLE passage_vocab USING fts5vocab(passage_fts, 'row');
PRAGMA user_version = 2;
```

A version 1 reader opening a version 2 file read-only uses no community or
vocabulary query, as the concept's migration rule requires. Communities group
documents within one scope only, by two authored signals and never by an
inferred clustering: level 0 is the namespace (each distinct namespace prefix
at depth 1 and 2), and level 1 is the ontology metapath (the documents reached
from one entity type through one relationship type, for each pair the ontology
declares). Each community's summary is extractive and needs no generation
model: the member documents' `summary` fields, or their first section's
opening sentence, ordered by PPR mass within the community and cut at 400
tokens. A summary is rebuilt whenever a member is added, changed, removed, or
purged. Summaries are stored with the scope, so a principal is only ever
served summaries of scopes they hold. The aggregate route uses them only after
the phase S3 gate adopts the community arm.

### Publishing, the loader, and the knowledge base (satisfies Requirement 9)

**Going public.** The concept is built entirely on the owner's machine
(concept decision D32). Once its acceptance is recorded, and with the owner's
approval of each step, the repository is created on GitHub and its branches
pushed, the organization's branch protection and hardening are applied, and
the `attested-delivery-onboard` workflow wires `rust.yml` like `mif-release`'s
(fmt, clippy, test matrix, MSRV 1.95, docs, `cargo deny`), every action
pinned to a full SHA, with the release workflow building and attesting the
binary and publishing nothing without the owner's go-ahead. CI runs
`just check`. A scheduled workflow runs `just eval-full` and
`just acceptance` on the `macos-15` arm64 runner, checking out
`design-patterns-for-ai` and the plugin at the commits in `eval/gold.lock`
and `eval/plugin.lock` with a token minted from the organization's `ci`
GitHub App: the workflow's own token cannot read those repositories, so the
App is installed on both with contents read access. The concept's local
upstream branches are then opened: one MIF issue per proposal and the ADR
pull request (U2), and the `mif-release` release graph change (U3), after
which the MIF release process and the `mif-rs` schema vendoring release
follow.

The `mif-retrieval` crates are published through crates.io Trusted Publishing
with attestation, as `mif-rs` does. The concept's `retrieval-index` loader
branch then switches its path dependencies to those crates.io versions, keeps
`mif-rs` in lockstep with `mif-release`'s version, passes `mif-release`'s
`just check` and its `scan` gate, and opens its pull request on `mif-release`.
The container image (the binary plus the pinned Litestream binary) is built
and attested by the template's release pipeline.

The existing `kb` loader gets its first real run in phase S2 against an
Amazon Bedrock managed knowledge base whose Custom data source uses chunking
`NONE`, in the AWS account the owner names. The run records each action, the
number of metadata attributes per document including the access-control
attributes the enterprise tier needs, and which limit holds: the 41 entries
that `mif-release`'s knowledge output reference and code enforce, or the 47
in its decision record 0008.

### Telemetry (satisfies Requirement 11)

Telemetry is off by default (Requirement 11.8, D38). `server.toml` switches on
either way out, or both (D36):

| Table | Switches on |
| --- | --- |
| `[telemetry.export]` with `enabled = true` and an `endpoint` | Sending traces and metrics over OTLP to an OpenTelemetry Collector, which forwards them to whatever the adopter uses |
| `[telemetry.metrics]` with `enabled = true` and an optional `listen` address (default `127.0.0.1:9464`) | Serving the process's own metrics, listed below, at `/metrics` in the Prometheus text format, which most monitoring systems can read |

While export is off the server starts no exporter and opens no connection for
it; while the endpoint is off it opens no port for it. The server image
includes the `otel` feature, so switching either on needs no rebuild.

**The metrics endpoint** (Requirement 11.9) has its own address so that a
firewall can keep it inside while MCP is reachable outside. It answers
`/metrics` only, needs no token, and listens on the local machine alone unless
`listen` says otherwise. What it returns names no tenant, scope, principal, or
document. The indexer serves one too, with the metrics the table marks as
its own. Each process on a host needs its own `listen` address: a process that
cannot bind its address refuses to start and names the address.

**Logs** are always on. They stay JSON Lines on standard error, as the concept
design defines, with `trace_id` added to each request's events and four more
events, so that a deployment without telemetry can act on its logs alone:

| Event | Level | Fields besides `at` |
| --- | --- | --- |
| `readiness` | warn when lost, info when regained | `ready`, `reasons` (any of `index_unverified`, `audit_spool`, `audit_keys`) |
| `limit` | warn when passed and hourly while it lasts, info when cleared | `limit` (`index_age`, `audit_backlog`, `replication_log`, `audit_keys`), `value`, `threshold` |
| `refresh_failed` | warn | `kind` (poll, restore, verification), `problem_type` |
| `telemetry_dropped` | warn, at most once a minute | `signal`, `dropped` |

**Traces** (Requirements 11.1, 11.2). A request has one root span named for its
tool, a child span for each of the concept's pipeline stages, and a client
span for each call to S3, KMS, Amazon Bedrock, or the token issuer. A
`traceparent` header makes the root span a child of the caller's. The server
ignores `baggage`, and samples by its own ratio (`sample_ratio`, default 0.1)
whatever the caller's sampled flag says, so that a caller cannot raise the
volume. Metrics count every request, and export sends them every 60 seconds.

**Metrics** (Requirement 11.3). They come from the server unless the table says
otherwise, and are the same on `/metrics` and over OTLP.

| Metric | Kind | Labels |
| --- | --- | --- |
| `mif_retrieval_requests_total` | Counter | `tool`, `outcome` |
| `mif_retrieval_request_duration_seconds` | Histogram | `tool` |
| `mif_retrieval_stage_duration_seconds` | Histogram | `stage` |
| `mif_retrieval_fallbacks_total` | Counter | `stage`, `problem_type` |
| `mif_retrieval_ready` | Gauge: 1 while `/readyz` answers 200, otherwise 0 | None |
| `mif_retrieval_index_age_seconds` | Gauge: the greatest copy age among the served scopes | None |
| `mif_retrieval_index_refresh_failures_total` | Counter | `kind` (poll, restore, verification) |
| `mif_retrieval_audit_backlog_seconds` | Gauge: age of the oldest unshipped segment; absent without the S3 sink | None |
| `mif_retrieval_replication_log_bytes` | Gauge: the largest WAL file, from the indexer | None |
| `mif_retrieval_audit_keys_missing` | Gauge: served tenants with no keys for a quarter beginning within 7 days | None |
| `mif_retrieval_hosted_model_calls_total`, `mif_retrieval_hosted_model_tokens_total` | Counter | `model`, `outcome` |
| `mif_retrieval_telemetry_dropped_total` | Counter | `signal` |

**Privacy** (Requirement 11.4). Span attributes and labels come from the same
fixed fields as log events, so neither can hold query or document text. Scope,
tenant, principal, and document identifiers are never labels; `/status` and
the audit record answer questions about one of them. The exporter accepts
spans from this workspace's crates only.

**Failure** (Requirement 11.5). Spans go to a bounded queue that a background
task exports with a 5-second timeout. A full queue drops the span and counts
it. The drop count is also in the log, since a broken endpoint cannot receive
it.

**Residency** (Requirement 11.6). The `[telemetry]` table names the
Region its data is kept in. With export or the metrics endpoint on, the server
and the indexer each refuse to start when any scope they handle is configured
for another Region, so scopes in two Regions need a process in each. The server
cannot see who reads `/metrics`, so the deployment how-tos say to read it from
within the Region.

### Health and alerts (satisfies Requirement 12)

`/livez` answers 200 while the process can serve HTTP. `/readyz` answers 200
only when every configured scope has a verified copy, the audit spool accepts
an append and `fsync`, and, on the enterprise tier, the current quarter's keys
exist; otherwise it answers 503. Both need no token, and neither names a scope
or a reason; the reason is in the log. A stale copy stays ready, because
Requirement 4.4 serves it marked stale.

**Handling a signal is the platform's work** (Requirement 12.3, D37). The tool
emits logs, traces, metrics, and the two health checks. Who is told, where, and
what opens a ticket are decided in the adopter's monitoring system, and nothing
here names a person, a channel, or an issue tracker.

**Default targets** (Requirement 12.5):

| Target | Team | Enterprise |
| --- | --- | --- |
| Availability over 30 days | 99.5% (3.6 hours down) | 99.9% (43 minutes down) |
| Failed requests over 10 minutes | At most 1% | At most 1% |
| p95 latency over 10 minutes | 1.2 s | 1.5 s |

Availability is the share of time `mif_retrieval_ready` is 1; time with no
report counts as not ready. A failed request is one the server could not
answer (HTTP 5xx or an internal problem): a refused token, an invalid argument,
and an abstention are not failures.

`deploy/alerts.example.yml` holds example rules that an adopter may load,
change, translate, or leave out:

| Rule | Fires when | Tier |
| --- | --- | --- |
| `LatencyOverBudget` | p95 latency is over its target | Both |
| `ErrorRateHigh` | Failed requests are over their target, with at least 20 requests in the 10 minutes | Both |
| `NotReady` | A server has been not ready, or has not reported, for 5 minutes | Both |
| `IndexStale` | Copy age exceeds 10 minutes | Both |
| `IndexRefreshFailed` | Three polls, restores, or verifications fail within 10 minutes, or any verification fails | Both |
| `AuditBacklog` | The audit backlog exceeds 10 minutes | Both, where the S3 sink is configured |
| `ReplicationLogLarge` | The replication log exceeds 256 MB | Team |
| `AuditKeysMissing` | A served tenant lacks keys 7 days before a quarter | Enterprise |

Each rule names a runbook under `docs/runbooks/`. CI fails when a rule names no
runbook, when the runbook does not exist, when a rule names a recipient, or
when it reads a metric the server does not export. The rule test causes each
condition against a server in containers and checks that Prometheus reports the
rule as firing (Requirement 12.4).

### Budgets and gates (satisfies Requirements 7, 10.2)

| Gate | Threshold | Runs |
| --- | --- | --- |
| Every concept gate | As the concept design defines | As the concept design defines |
| Forbidden documents through cross-scope edges | 0 | Every CI run from phase S1 |
| Team p95 latency | At most 1.2 s | Nightly MinIO run and phase S1 gate |
| Enterprise p95 latency | At most 1.5 s at 10 queries per second on the reference deployment (D29) | Phase S2 gate |
| Enterprise cost | At most 1.00 US dollar per 1,000 queries | Phase S2 gate |
| Snapshot tamper and overwrite | Every tampered or overwritten snapshot refused | Every CI run from phase S2 |
| Purge residue | No copy of a purged canary in any file, object version, or reader copy | Nightly from phase S2 |
| Example alert rules | Every rule of the tier fires on its condition | Nightly, and the phase S1 and S2 gates |
| Private text in telemetry | 0 canaries in logs, traces, and metrics | Every CI run from phase S1 |
| Community arm | Beats arm 4 on aggregate questions under the concept's multi-hop rule | Phase S3 gate |

**Cost line items.** Per 1,000 queries: Amazon Bedrock embedding and rerank
calls at list price; KMS `GenerateMac` calls and `GenerateDataKey` calls per
segment; S3 PUT requests for audit, and GET and LIST requests and bytes for
replica or snapshot polling; telemetry ingestion and storage at the list
price of the monitoring system in use, or zero with telemetry off; and the reader fleet's instance hours at its
measured throughput. Index cost per 1,000 documents: embedding calls plus
build compute. The report states the reference deployment.

**Red team.** `docs/how-to/red-team.md` defines the quarterly exercise: pivot
attacks from permitted seeds, cross-scope edge abuse, injection through every
hidden-text channel and the envelope, token forgery and tenant confusion,
snapshot overwrite, purge escape, and audit tampering. Findings are recorded
under `docs/security/red-team/`.

## Data models

| Model | Fields | Stored in |
| --- | --- | --- |
| `Manifest` | `scope`, `release_version`, `schema_version`, `embedder`, `reranker`, `ontologies`, `sha256`, `bytes`, `built_at` | `manifest.json` beside each snapshot |
| `CurrentPointer` | `release`, `index_key`, `index_sha256`, `manifest_key`, `manifest_sha256`, `promoted_at`, `attestation_verified` | `current.json` per scope |
| `AuditRecord` | `at`, `request_id`, `trace_id`, `principal`, `scope`, `tool`, `query` (team) or `query_ciphertext`, `query_nonce`, `query_hmac`, `key_arn`, `hmac_key_arn` (enterprise), `as_of`, `results` (id and content hash), `traversal`, `index_version`, `models`, `request_hash`, `citations` | Audit spool, then audit sink |
| `SpoolSegment` | First line: `segment_id`, `tenant`, `quarter`, `encrypted_data_key`, `key_arn`; then one `AuditRecord` per line | Local spool, then `audit/` in S3 |
| `ReaderStatus` | `server`, `scopes` (each with snapshot digest or replica TXID and age) | `/status` endpoint |

## Error handling

| Failure | Handling | Requirement |
| --- | --- | --- |
| Missing or invalid token | HTTP 401 before any index is opened | 1.3 |
| Valid token with no tenant | HTTP 403 before any index is opened | 1.2 |
| Audit record cannot be appended and fsync'd | Request fails with HTTP 503 | 2.3 |
| No audit keys for the quarter | Enterprise server refuses to start, or fails requests with HTTP 503 at the quarter change | 3.6 |
| Restore or snapshot verification fails | Last good copy kept; age and failure reported | 4.3, 5.5 |
| Snapshot upload would overwrite an object | S3 refuses it; the workflow fails | 5.6 |
| Region mismatch, telemetry endpoint included | Reader refuses to start | 3.1, 11.6 |
| Metrics address already in use | The process refuses to start, naming the address | 11.9 |
| Telemetry endpoint slow or unreachable | Telemetry dropped and counted; requests unaffected | 11.5 |
| No verified index, or the audit spool cannot be written | `/readyz` answers HTTP 503 | 12.1 |
| Reader has not confirmed a purge in 15 minutes | Listed in the purge result | 3.4 |

## Testing strategy

- **Scope-file tests** compare union BM25 over several files with BM25 over the
  same documents in one file (equal within 1e-6), and cover cross-scope edges
  for every combination of held and unheld scopes.
- **OAuth tests** use an in-process test issuer for expired, wrong-audience,
  wrong-issuer, unsigned, no-tenant, and cross-tenant-group tokens.
- **Distribution tests** run Litestream and MinIO in containers nightly:
  replication, TXID-gated restore, failure, staleness, and purge re-seed.
  Snapshot tests use tampered and overwritten files.
- **Audit and purge tests** kill the server between the spool append and the
  response, check that the record survives and ships on restart, and run a full
  purge against MinIO (versioned buckets) and a KMS stub, checking that no row,
  free page, full-text segment, object version, or reader copy still holds a
  purged canary.
- **Telemetry tests** export to an in-process collector: canary text in no
  span, label, or log; a caller's trace continued into the audit record; and
  p95 unchanged within 5% while the endpoint hangs or refuses connections.
- **Metrics endpoint tests** read `/metrics`, compare its names, labels, and
  values with that process's rows of the metrics table and with what OTLP
  receives, search it for
  canaries, and check that the MCP address does not serve it.
- **Telemetry-off tests** check that a server with telemetry off opens no
  exporter connection and no metrics port, and returns the same answers, logs, and audit records.
- **Rule tests** cause each example rule's condition in containers and check
  that it fires (Requirement 12.4).
- **Policy tests** run the CI checks on `deploy/aws/` with policies that
  violate each rule.
- **No test calls AWS** except the phase S2 acceptance runs (Requirement
  10.3).

## Risks

| Risk | Mitigation |
| --- | --- |
| Full-copy restore traffic grows with scopes and readers | TXID-gated restores; the nightly harness measures it; cost line items count it |
| Litestream 0.5 behavior changes | Exact version pinned with its checksum; the nightly restore test |
| Attestations unavailable for a private adopter repository | D30 makes it a stated prerequisite, checked in task S2.1 |
| A purge misses a copy | Secure delete, full-text optimize, versioned deletes, reader confirmation, and the nightly residue gate |
| Quarter keys missing at a quarter change | Keys created 14 days ahead by a daily job, which fails if keys are missing at 7 days; an example rule covers a job that stops reporting |
| Graph expansion opens a pivot path to forbidden documents | Cross-scope resolution only among held scopes, masking at every hop, pivot metrics, the quarterly red team |

## Relationships

- derived-from [Requirements](/docs/retrieval/specs/graph-rag-scale/requirements.md)
- realized-by [Tasks](/docs/retrieval/specs/graph-rag-scale/tasks.md)
- depends-on [Concept design](/docs/retrieval/specs/graph-rag/design.md)
