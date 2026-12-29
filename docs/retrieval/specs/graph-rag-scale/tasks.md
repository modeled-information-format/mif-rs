---
id: 443f25bd-84f0-4fa2-91fe-8ddea37a1fd1
type: procedural
created: '2026-12-17T00:00:00Z'
modified: '2026-12-17T00:00:00Z'
namespace: spec/kiro/tasks/graph-rag-scale
title: 'Tasks: Graph Retrieval for MIF at Team and Enterprise Scale'
tags:
  - kiro
  - tasks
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
    target: /docs/retrieval/specs/graph-rag-scale/design.md
  - type: derived-from
    target: /docs/retrieval/specs/graph-rag-scale/requirements.md
  - type: depends-on
    target: /docs/retrieval/specs/graph-rag/tasks.md
ontology:
  '@type': OntologyReference
  id: mif-docs
  version: 1.1.0
  uri: https://mif-spec.dev/ontologies/mif-docs
entity:
  name: Graph Retrieval for MIF at Team and Enterprise Scale
  entity_type: task-plan
---

# Tasks: Graph Retrieval for MIF at Team and Enterprise Scale

Execute top to bottom, and only after the concept's acceptance (concept task
4.5) has passed and the owner has recorded it. Each phase ends in a gate task;
a phase whose gate fails does not start the next one, and the failure is
reported to the owner with the gate report. Every task runs on a branch in a
worktree under `worktrees/mif-retrieval-<purpose>/`, passes `just check`, and
lands through a pull request reviewed with `/code-review:code-review`. Design
items are named as they appear in [design.md](design.md); requirement numbers
are from [requirements.md](requirements.md). Tasks marked **(owner)** need the
owner.

## Phase S0: Entry and publishing

- [ ] S0.1 Confirm the concept acceptance report is recorded **(owner)**
  - _Requirements: 9.1; Design: Overview_

- [ ] S0.2 Take the project public
  - [ ] S0.2.1 Create `modeled-information-format/mif-retrieval` on GitHub, push `main`, and apply
        the organization's branch protection and hardening **(owner approves the create and
        push)**
        _Audit 2026-12-18: the repository is created, public, and `main` is pushed (D67).
        Vulnerability alerts, security updates, secret scanning and push protection are on.
        `main` has no branch protection, so this stays open._
  - [ ] S0.2.2 Run the `attested-delivery-onboard` workflow for a Rust workspace and wire `rust.yml`
        like `mif-release`'s, every action pinned to a full SHA; the release workflow builds and
        attests the binary and publishes nothing without the owner's go-ahead; CI runs
        `just check`
  - [ ] S0.2.3 Install the organization's `ci` GitHub App on `design-patterns-for-ai` and the
        plugin repository with contents read access **(owner, organization admin)**; add a
        scheduled workflow running `just eval-full` and `just acceptance` on the `macos-15` runner
        with both repositories checked out at their pinned commits by a token minted from that App
  - [ ] S0.2.4 Open one MIF issue per proposal and push the ADR branch as a pull request (U2), and
        push the `mif-release` release graph branch as a pull request (U3) **(owner approves each
        push)**; after the ADRs are accepted, follow the MIF release process and the `mif-rs`
        schema vendoring release
  - _Requirements: 9.5, 9.6; Design: Publishing, the loader, and the knowledge base_

- [ ] S0.3 Publish the crates and propose the loader
  - [ ] S0.3.1 Configure crates.io Trusted Publishing with attestation for every `mif-retrieval`
        crate, as `mif-rs` does, and publish the first version **(owner approves the publish)**
  - [ ] S0.3.2 Rebase the `retrieval-index` loader branch onto the merged U3 change, switch it to
        the published crates, keep `mif-rs` in lockstep with `mif-release`, pass its `just check`
        and `scan` gate, and open its pull request on `mif-release`
  - _Requirements: 9.1, 9.2; Design: Publishing, the loader, and the knowledge base_

## Phase S1: The team tier

- [ ] S1.1 Split scopes into files and rank them as one corpus
  - [ ] S1.1.1 Index one file per scope under `<data>/<tenant>/<acl>.db`; reader pool of at most 256
        files with least-recently-used closing
  - [ ] S1.1.2 Schema version 2 with `passage_vocab`; union BM25 from summed statistics; union dense
        ranking; tests against single-file BM25
  - [ ] S1.1.3 Union graph across held scope files, dangling-edge resolution among held scopes only,
        both directions from every held file, PPR over the union; tests for every combination of
        held and unheld scopes
  - _Requirements: 1.4, 1.5, 1.6; Design: Scope files, Communities, Decision log D22_

- [ ] S1.2 Serve over streamable HTTP with OAuth 2.1
  - [ ] S1.2.1 rmcp `transport-streamable-http-server` behind `axum`, revision negotiation,
        protected-resource metadata
  - [ ] S1.2.2 Token validation with `jsonwebtoken` against the issuer's key set; `tenant_claim`;
        `entitlements.toml` mapping tenant and group to access lists; 401 and 403 before any file
        opens
  - [ ] S1.2.3 Tests with an in-process test issuer for expired, wrong-audience, wrong-issuer,
        unsigned, no-tenant, and cross-tenant-group tokens
  - _Requirements: 1.1, 1.2, 1.3, 1.7; Design: HTTP server and OAuth_

- [ ] S1.3 Write the audit spool
  - [ ] S1.3.1 `AuditRecord` with no document text, appended and fsync'd before each response;
        failure returns HTTP 503
  - [ ] S1.3.2 Segments closing at 5 seconds or 1,000 records; the shipper with delete after
        confirmed upload; start-up shipping; the 10-minute backlog warning where the S3
        sink is configured, tested against MinIO
  - [ ] S1.3.3 Crash test between the append and the response
  - _Requirements: 2.1, 2.3; Design: Audit, Decision log D21_

- [ ] S1.4 Replicate with Litestream 0.5
  - [ ] S1.4.1 Pin the latest Litestream 0.5.x release with its checksum; write
        `deploy/litestream.yml` with one `dbs` entry per scope, a singular `replica`, and
        `sync-interval: 1s`, from its configuration reference
  - [ ] S1.4.2 The WAL-size warning at 256 MB; the `replicator` policy with delete only under its
        replica prefix
  - _Requirements: 4.1, 10.1; Design: Team tier: Litestream, Infrastructure files, Decision log D4_

- [ ] S1.5 Restore and swap on readers
  - [ ] S1.5.1 60-second LIST of the newest LTX file, restore only on a higher TXID, integrity
        check, atomic rename, `immutable=1` open, connection hand-over; last good copy on failure;
        stale marking after 10 minutes; `/status` with the served TXID
  - [ ] S1.5.2 Nightly integration test with Litestream and MinIO in containers, measuring restore
        traffic
  - _Requirements: 4.2, 4.3, 4.4, 10.3; Design: Team tier: Litestream, Testing strategy, Decision
    log D31_

- [ ] S1.6 Package the server
  - [ ] S1.6.1 A container image with the `mif-retrieval` binary and the pinned Litestream binary,
        built and attested by the release pipeline
  - _Requirements: 9.4; Design: Publishing, the loader, and the knowledge base_

- [ ] S1.7 Add telemetry, health checks, and example alert rules
  - [ ] S1.7.1 The `otel` feature, off until `server.toml` switches it on: spans for stages and for
        calls to S3 and the token issuer, `traceparent`, the sampling ratio, the team tier's
        metrics, the bounded queue with its drop count, and the Region check; lift the
        `opentelemetry` ban in `deny.toml`; build the server image with the feature, and test an
        export from that image
  - [ ] S1.7.2 The `/metrics` endpoint on its own address, for the server and the indexer, off until
        switched on; the Region check for it; tests with two processes on one host; and
        `docs/how-to/monitor.md`, which says to read it from within the Region
  - [ ] S1.7.3 `trace_id` in logs and the audit record; the `readiness`, `limit`,
        `refresh_failed`, and `telemetry_dropped` events; the canary, hanging-endpoint, and
        telemetry-off tests
  - [ ] S1.7.4 `/livez` and `/readyz`, with a test for each team-tier reason to be not ready
  - [ ] S1.7.5 `deploy/alerts.example.yml` with the team tier's rules and default targets, one
        runbook per rule under `docs/runbooks/`, the CI checks, and the rule test with Prometheus
        and MinIO in containers
  - _Requirements: 11.1 to 11.6, 11.8, 11.9, 12.1 to 12.5; Design: Telemetry, Health and alerts, Decision
    log D36, D37, D38_

- [ ] S1.8 Measure the team tier
  - [ ] S1.8.1 p95 at 10 queries per second on the pinned corpus split into 10 scopes, in the
        nightly MinIO job
  - [ ] S1.8.2 If S1.8.1's p95 exceeds 1.2 s and the profile shows dense search as the largest
        share, add a `usearch` sidecar per scope file, rebuilt at index time and checked against
        brute force for recall of at least 0.99; otherwise record the measurement and the profile
  - _Requirements: 7.1; Design: Budgets and gates_

- [ ] S1.9 Phase S1 gate: zero leakage across all access-control, pivot, and cross-scope tests; team
      p95 within 1.2 s; restore and stale-copy tests pass; every team example rule
      fires; no canary in telemetry
  - _Requirements: 1, 4, 7.1, 11.4, 12.4; Design: Budgets and gates_

- [ ] S1.10 Start the quarterly red-team exercise **(owner schedules)**
  - [ ] S1.10.1 Write `docs/how-to/red-team.md` with the design's attack list and the evidence to
        keep
  - [ ] S1.10.2 Run it against the team tier and record findings under `docs/security/red-team/`;
        repeat each quarter and against the enterprise tier once phase S2 passes
  - _Requirements: 10.2; Design: Budgets and gates_

## Phase S2: The enterprise tier

- [ ] S2.1 Name the AWS account, Region, and reference deployment, and confirm the adopter's
      snapshot repository can produce artifact attestations (public, or private on GitHub
      Enterprise Cloud) **(owner)**
  - _Requirements: 3.1, 5.7, 7.4, 9.3; Design: Enterprise tier: snapshots, Decision log D29, D30_

- [ ] S2.2 Add the hosted models
  - [ ] S2.2.1 `BedrockEmbedder` and `BedrockReranker` behind the `bedrock` feature, with model
        identifiers per index and the `pii.send_to_hosted` setting; tests against an in-memory stand-in for
        the SDK client
  - [ ] S2.2.2 Spans for Amazon Bedrock calls, the hosted-model call and token metrics, and their
        canary tests
  - _Requirements: 6.1, 6.2, 11.1, 11.3, 11.4; Design: Hosted models, Telemetry, Decision log D8_

- [ ] S2.3 Build and upload snapshots
  - [ ] S2.3.1 `mif-retrieval snapshot build`: `VACUUM INTO`, rollback-journal mode, and
        `manifest.json`
  - [ ] S2.3.2 The reusable workflow: verify the release, build per scope, attest, upload with
        `If-None-Match: *`, no Actions artifacts or caches of index files
  - _Requirements: 5.1, 5.2, 5.6; Design: Enterprise tier: snapshots, Decision log D5, D31_

- [ ] S2.4 Promote and serve snapshots
  - [ ] S2.4.1 The promotion job: `gh attestation verify` with `--signer-workflow`, digest checks,
        then `current.json` with both digests, written by the promoter role
  - [ ] S2.4.2 Reader polling, digest checks against `current.json`, atomic swap, `immutable=1`
        open, failure reporting; tampered- and overwritten-file tests
  - [ ] S2.4.3 Copy age and verification failures from snapshots in the metrics and example rules
  - _Requirements: 5.3, 5.4, 5.5, 11.3, 12.2; Design: Enterprise tier: snapshots, Telemetry, Health
    and alerts_

- [ ] S2.5 Write the infrastructure files and the audit keys
  - [ ] S2.5.1 `deploy/aws/` bucket configurations and the seven IAM policies; the CI policy checks
  - [ ] S2.5.2 Quarterly per-tenant encryption and HMAC keys: `audit-keys create`, the scheduled job
        from 14 days ahead that fails at 7 days; envelope encryption per segment, `GenerateMac`
        hashes; tests against a KMS stub
  - [ ] S2.5.3 The S3 shipper target with Object Lock compliance mode; Region refusal
  - [ ] S2.5.4 `docs/how-to/deploy-enterprise.md` applying every file with the `aws` CLI,
        and reading `/metrics` from within the Region
  - [ ] S2.5.5 KMS spans, the server's daily key check and its metric and warning, the `audit_keys` readiness reason, the
        `AuditKeysMissing` example rule and its runbook, with their tests
  - [ ] S2.5.6 The enterprise default targets in the example rules, each changeable, with the rule
        test run against them
  - _Requirements: 2.2, 2.4, 3.1, 3.6, 10.1, 11.1, 11.3, 11.6, 11.9, 12.1 to 12.5; Design: Audit, Infrastructure
    files, Telemetry, Health and alerts, Decision log D6, D7, D19_

- [ ] S2.6 Implement the purge
  - [ ] S2.6.1 `mif-retrieval purge`: `secure_delete`, the full row list, community summary rebuild,
        full-text `optimize`, `VACUUM`
  - [ ] S2.6.2 Enterprise re-snapshot and promotion, then versioned deletion of earlier snapshots;
        team replica wipe and re-seed
  - [ ] S2.6.3 Reader confirmation through `/status` with the 15-minute wait; quarter-key disabling
        and deletion scheduling; the purge's own audit record
  - [ ] S2.6.4 `docs/how-to/purge.md`, and the nightly MinIO and KMS-stub residue test
  - _Requirements: 3.2 to 3.5; Design: Purge_

- [ ] S2.7 Run the enterprise acceptance
  - [ ] S2.7.1 Apply the infrastructure files in the named account; run a release through build,
        attest, promote, and serve on the reference deployment
  - [ ] S2.7.2 Run the `kb` loader against a real Amazon Bedrock managed knowledge base with a
        Custom data source at chunking `NONE`; record every action, the metadata attribute count
        with the access-control attributes, and which limit (41 or 47) holds
  - [ ] S2.7.3 Measure p95 at 10 queries per second, the cost per 1,000 queries, and the index cost
        per 1,000 documents, by the design's line items
  - [ ] S2.7.4 Run a purge end to end in the named account and keep its audit record
  - [ ] S2.7.5 Run with telemetry on, and include it in the cost report
  - _Requirements: 3.3, 7.2, 7.3, 7.5, 9.3, 11.7; Design: Budgets and gates, Publishing, the
    loader, and the knowledge base, Purge, Telemetry_

- [ ] S2.8 Phase S2 gate: enterprise p95 within 1.5 s; cost at most 1.00 US dollar per 1,000
      queries; the first real `kb` run confirms direct ingestion; snapshot verification refuses
      tampered and overwritten files; the purge leaves no copy; every enterprise example
      rule fires
  - _Requirements: 3, 5, 7, 9.3, 12.4; Design: Budgets and gates_

## Phase S3: Communities for corpus-wide questions

- [ ] S3.1 Build communities within each scope
  - [ ] S3.1.1 Groups by namespace and by ontology metapath in schema version 2's `communities`
        table; never an inferred clustering written silently
  - [ ] S3.1.2 Extractive summaries from member `summary` fields and section openings, built per
        scope only and rebuilt when a member changes or is purged
  - _Requirements: 8.1, 8.2, 8.3; Design: Communities_

- [ ] S3.2 Route aggregate questions
  - [ ] S3.2.1 The community arm in the harness and the aggregate route
  - _Requirements: 8.4; Design: Communities_

- [ ] S3.3 Phase S3 gate: the community arm is adopted for aggregate questions only if it beats arm
      4 under the concept's multi-hop gate rule; otherwise aggregate questions stay on the hybrid
      route
  - _Requirements: 8.4; Design: Budgets and gates_
