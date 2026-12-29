---
id: c54b8427-6b4c-4cac-a96a-a3b58cd13f02
type: semantic
created: '2026-12-17T00:00:00Z'
modified: '2026-12-17T00:00:00Z'
namespace: spec/kiro/requirements/graph-rag-scale
title: 'Requirements: Graph Retrieval for MIF at Team and Enterprise Scale'
tags:
  - kiro
  - requirements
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
  - type: realized-by
    target: /docs/retrieval/specs/graph-rag-scale/design.md
  - type: realized-by
    target: /docs/retrieval/specs/graph-rag-scale/tasks.md
  - type: depends-on
    target: /docs/retrieval/specs/graph-rag/requirements.md
ontology:
  '@type': OntologyReference
  id: mif-docs
  version: 1.1.0
  uri: https://mif-spec.dev/ontologies/mif-docs
entity:
  name: Graph Retrieval for MIF at Team and Enterprise Scale
  entity_type: requirements-set
---

# Requirements: Graph Retrieval for MIF at Team and Enterprise Scale

## Introduction

This spec set takes the working concept of the
[graph retrieval spec set](../graph-rag/requirements.md) to a team on a shared
server and to an enterprise: one index file per scope, MCP over streamable HTTP
with OAuth, replication with Litestream, attested index snapshots, an audit
trail, purge, hosted Amazon Bedrock models, community summaries for
corpus-wide questions, and publishing of the crates and the `mif-release`
loader.

Its work starts only after the concept's acceptance (concept Requirement 21)
passes and the owner records the result. Every index schema, pipeline stage,
tool, and gate of the concept applies here unchanged unless a requirement
below says otherwise. Requirement numbers below are local to this set; the
concept's are written "concept Requirement N".

| Term | Meaning |
| --- | --- |
| Scope file | The index file holding one scope's documents |
| Indexer identity | The cloud identity that alone writes one scope's files and prefixes |
| Reader | A server process answering queries from local copies of scope files |
| Copy age | Time since a reader last confirmed that the copy it serves is the newest replica or snapshot; a copy of an index that has not changed does not age while the checks succeed |
| Quarter | A calendar quarter in UTC, the period an audit key covers |

## Requirements

### 1. Serve teams and enterprises over HTTP

**User Story:** As a platform owner, I want many principals served from shared
servers, so that a team or an enterprise uses one index service.

**Acceptance Criteria:**

1. WHEN the server runs on the team or enterprise tier, the server SHALL serve
   over streamable HTTP and SHALL accept only OAuth 2.1 bearer tokens whose
   issuer, audience, expiry, not-before time, and signature it verifies.
2. The server SHALL take the tenant from the verified token and SHALL reject
   a request whose token carries no tenant.
3. IF the principal's identity cannot be established, THEN the server SHALL
   reject the request before opening any index file.
4. The deployment SHALL store each scope in its own index file.
5. WHEN a principal holds more than one scope, the pipeline SHALL rank across
   all of those scope files as one corpus, with lexical scores computed from
   the files' combined statistics and dense scores compared directly.
6. WHEN a document links to a document in another scope, the pipeline SHALL
   resolve and follow that edge only when the principal holds both scopes.
7. WHEN a client asks for protocol revision 2025-06-18, 2025-11-25, or
   2026-07-28, the server SHALL serve that revision.

### 2. Record an audit trail

**User Story:** As a compliance reviewer, I want every answer traceable, so
that any answer can be reproduced and examined.

**Acceptance Criteria:**

1. WHEN the team or enterprise server answers a query, the server SHALL write
   an audit record holding the query, the principal, the scope, the retrieved
   document identifiers and content hashes, the traversal path, the index
   version, the model versions, the request hash, and the returned citations,
   and SHALL hold no retrieved document text.
2. WHERE the enterprise tier is configured, the server SHALL deliver audit
   records as JSON Lines objects to an Amazon Simple Storage Service (S3)
   bucket with Object Lock in compliance mode.
3. IF the audit record cannot be written to durable local storage before the
   response is returned, THEN the server SHALL fail the request.
4. WHERE the enterprise tier is configured, the server SHALL store the query
   text encrypted under the tenant's audit encryption key for the current
   quarter from AWS Key Management Service (KMS), beside a keyed hash (HMAC)
   of it made with the tenant's audit HMAC key for that quarter, and SHALL NOT
   store an unkeyed hash of it.

### 3. Keep data in place and purge it completely

**User Story:** As a data owner, I want derived data held where its source is
held and removable everywhere, so that residency and retention rules carry
over.

**Acceptance Criteria:**

1. The deployment SHALL store each scope's index file, replicas, snapshots,
   and audit records in the AWS Region configured for that scope, and a
   reader SHALL refuse a bucket in another Region.
2. WHEN a purge of a source document is ordered, the indexer SHALL delete every
   row derived from it, including aliases, entity rows, merge evidence that
   quotes it, and community summaries that include it, and SHALL leave no copy
   of its text in free pages or full-text segments of the index file.
3. WHEN the purged index is ready, the purge SHALL publish a replacement
   snapshot or re-seed the replica, and the purge identity SHALL delete every
   version of every earlier snapshot and replica object that holds the
   document.
4. WHEN a purge finishes, the purge SHALL list every reader that has not
   confirmed it serves the purged copy.
5. WHEN a purge order covers a tenant's audit query text for a quarter, the
   purge identity SHALL disable that quarter's audit keys for the tenant and
   SHALL schedule them for deletion.
6. WHEN a quarter is about to begin, the deployment SHALL create each tenant's
   audit keys for that quarter before it begins.

### 4. Replicate the team tier's index

**User Story:** As a team, I want a shared index that every reader holds
locally, so that queries stay fast and the index survives a lost host.

**Acceptance Criteria:**

1. WHILE the team indexer runs, Litestream SHALL replicate the index to the
   scope's S3 prefix.
2. WHEN a reader starts, or its poll interval elapses and the replica has
   advanced past the reader's copy, the reader SHALL restore the latest
   replica to a new local file and SHALL swap to it atomically.
3. IF a restore fails, THEN the reader SHALL keep serving the last good copy
   and SHALL report its age.
4. WHILE a reader's copy age exceeds the staleness limit, the reader SHALL
   mark every response stale.

### 5. Publish enterprise index snapshots

**User Story:** As an enterprise platform owner, I want each index published as
an immutable, attested artifact, so that readers serve only verified indexes.

**Acceptance Criteria:**

1. WHEN the enterprise indexer builds an index from a verified mif-release
   release, the indexer SHALL write the index file in rollback-journal mode
   and a manifest holding its SHA-256 digest, schema version, models,
   ontology versions, release version, and scope.
2. WHEN a snapshot is built in CI, the build SHALL attest the index file and
   the manifest with build provenance.
3. WHEN a promotion job verifies a snapshot's attestations against the
   expected signer workflow and source repository and verifies its digests,
   the job SHALL write the scope's `current.json` pointer holding the index
   and manifest digests.
4. WHEN a reader sees a new `current.json`, the reader SHALL download the
   snapshot, verify both digests against `current.json`, and swap to it
   atomically.
5. IF digest verification fails, THEN the reader SHALL keep the previous
   snapshot and SHALL report the failure.
6. The snapshot store SHALL refuse to overwrite an existing snapshot object.
7. The enterprise tier SHALL require that the repository building snapshots
   can produce GitHub artifact attestations: a public repository, or a
   private one on GitHub Enterprise Cloud.

### 6. Offer hosted models

**User Story:** As a platform owner, I want hosted embedding and rerank models
as an option, so that readers need no local model weights.

**Acceptance Criteria:**

1. WHERE the hosted model option is configured for an index, the indexer and
   the pipeline SHALL use the Amazon Bedrock models configured for it, and
   the pipeline SHALL embed queries with the same hosted model that built the
   index.
2. WHERE an index's `pii.send_to_hosted` setting is off, the indexer SHALL NOT
   send the text of a document with a personal-data finding to a hosted model.
   The setting SHALL be on unless the index's creator turns it off.
3. IF a hosted model is configured, `pii.send_to_hosted` is off, and
   `pii.check` is `off`, THEN the indexer SHALL refuse the configuration with a
   problem naming both settings, because without the check it cannot tell
   which documents to hold back.

### 7. Stay within the team and enterprise budgets

**User Story:** As the owner, I want latency and cost measured on a defined
deployment, so that each tier's budget is testable.

**Acceptance Criteria:**

1. IF team p95 retrieval latency exceeds 1.2 s in the nightly replication
   harness or the phase S1 gate, THEN that gate SHALL fail.
2. IF enterprise p95 retrieval latency exceeds 1.5 s at 10 queries per second
   on the reference deployment, THEN the phase S2 gate SHALL fail.
3. IF an enterprise run costs more than 1.00 US dollar per 1,000 queries
   excluding generation tokens, THEN the phase S2 gate SHALL fail.
4. WHEN phase S2 starts, the owner SHALL name the reference deployment
   (instance types, count, and Region) before any enterprise measurement, and
   the report SHALL state it.
5. WHEN the harness reports cost, the report SHALL itemize each cost line and
   SHALL report index cost per 1,000 documents.

### 8. Offer summaries for corpus-wide questions

**User Story:** As an agent, I want summaries of document groups, so that
corpus-wide questions can be answered.

**Acceptance Criteria:**

1. WHERE communities are switched on, the indexer SHALL group documents by
   namespace and by ontology metapath, never by an inferred clustering written
   silently.
2. WHEN a community summary is built, the indexer SHALL build it within one
   scope only.
3. The pipeline SHALL NOT serve a summary derived from documents in more than
   one scope to a principal who cannot read every source scope.
4. WHERE the community arm does not beat arm 4 on aggregate questions under the
   gate, the pipeline SHALL NOT route aggregate questions to it.

### 9. Publish and connect to the managed knowledge base

**User Story:** As a release owner, I want the crates, the loader, and the
managed knowledge base path working from published artifacts, so that
adopters do not build from a local checkout.

**Acceptance Criteria:**

1. WHEN the scale work begins, the project SHALL publish the `mif-retrieval`
   crates through crates.io Trusted Publishing with attestation, as `mif-rs`
   does.
2. WHEN the crates are published, the `retrieval-index` loader SHALL depend on
   them by crates.io version and SHALL be proposed to `mif-release` by pull
   request.
3. WHEN phase S2 runs, the existing `kb` loader SHALL run against a real Amazon
   Bedrock managed knowledge base in the AWS account the owner names, and the
   run SHALL record the observed create, update, unchanged, and retire
   actions and the metadata attribute count, access-control attributes
   included.
4. The release pipeline SHALL publish the server's container image only through
   the template's attested release pipeline.
5. WHEN the scale work begins, and only with the owner's approval of each
   step, the project SHALL create the GitHub repository, push its branches,
   apply the organization's branch protection, pin every GitHub Action to a
   full commit SHA, build the binary through the template's attested release
   pipeline, run `just check` in CI, and run `just eval-full` and
   `just acceptance` on a schedule with the gold corpus and the plugin checked
   out by the organization's `ci` GitHub App.
6. WHEN the repository is on GitHub, the project SHALL open the concept's
   local upstream changes (the MIF proposals and the `mif-release` release
   graph change) as issues and pull requests on their repositories.

### 10. Operate securely

**User Story:** As a security architect, I want write access confined and the
deployment attacked on a schedule, so that weaknesses are found before
attackers find them.

**Acceptance Criteria:**

1. The deployment SHALL grant write access to a scope's index file, replica
   prefix, and snapshot prefix only to that scope's indexer identity, and
   delete access only to the replication identity on its own replica prefix
   and to the purge identity.
2. WHEN phase S1 has passed, the project SHALL run a red-team exercise against
   the team and enterprise tiers each quarter and SHALL record its findings.
3. IF a test would call a cloud service, THEN the test SHALL use an in-memory
   stand-in or MinIO instead, except the phase S2 acceptance runs.

### 11. Monitor the service

**User Story:** As an operator, I want traces and metrics in the monitoring
system I already use, so that I can find the stage that makes a request slow
or fail.

**Acceptance Criteria:**

1. WHERE telemetry export is switched on, the server SHALL send traces and
   metrics over the OpenTelemetry protocol (OTLP) to a configured endpoint,
   with one span for each pipeline stage and each call to an outside service.
2. WHEN a request carries W3C trace context, the server SHALL continue that
   trace, and SHALL write the trace identifier to its logs and the audit
   record.
3. WHERE telemetry export or the metrics endpoint is switched on, the server
   SHALL provide request rate, errors, latency, fallbacks, index age, audit
   backlog, and hosted-model usage as metrics.
4. The server SHALL apply concept Requirement 22.4 to traces and metrics, and
   SHALL NOT use a principal or document identifier as a metric label.
5. IF the telemetry endpoint is slow or unreachable, THEN the server SHALL
   drop telemetry and count what it dropped, and SHALL NOT delay or fail a
   request.
6. The deployment SHALL keep each scope's telemetry in the AWS Region
   configured for that scope.
7. WHEN the harness reports cost, the report SHALL include the cost of
   telemetry.
8. The server SHALL leave telemetry export and the metrics endpoint switched
   off until the deployment switches each on, and WHILE both are off SHALL
   export and expose no telemetry and SHALL serve every request, write its logs, and record its audit trail as it does when
   telemetry is on.
9. WHERE the metrics endpoint is switched on, the server SHALL serve its
   metrics in the Prometheus text format at `/metrics`, on an address separate
   from the one that serves MCP, for a monitoring system to read.

### 12. Know when the service is unhealthy

**User Story:** As an operator, I want health checks and signals my platform
can act on, so that I learn of a failure before the people who use the service
do.

**Acceptance Criteria:**

1. The server SHALL offer separate liveness and readiness checks, and SHALL
   report that it is not ready until it holds a verified index and can write
   audit records.
2. The project SHALL supply optional example alert rules for latency over
   budget, error rate, a server that is not ready, a stale index, a failed
   restore or verification, audit backlog, replication log size, and missing
   audit keys.
3. Each example rule SHALL name a runbook and SHALL NOT name a recipient or a
   channel; the server SHALL NOT send an alert or open an issue itself, since
   the adopter's platform decides how a signal is handled.
4. WHEN a tier's gate runs, a test SHALL cause the condition of every example
   rule of that tier, and the gate SHALL fail unless each rule fires.
5. The example rules SHALL use the design's default targets, and the
   deployment SHALL be able to change each one.
