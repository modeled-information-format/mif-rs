---
id: 92c05fc3-e584-5b6b-8a00-18c8b913ef88
type: semantic
created: '2026-07-02T00:00:00Z'
modified: '2026-12-27T00:00:00Z'
namespace: reference/documentation
title: mif-rs Documentation Index
tags:
  - reference
  - documentation
  - index
temporal:
  '@type': TemporalMetadata
  validFrom: '2026-07-02T00:00:00Z'
  recordedAt: '2026-07-02T00:00:00Z'
  ttl: P1Y
provenance:
  '@type': Provenance
  sourceType: user_explicit
  trustLevel: verified
  wasDerivedFrom:
    '@id': urn:mif:tree:mif-rs/docs
    '@type': prov:Entity
citations:
  - '@type': Citation
    citationType: specification
    citationRole: methodology
    title: Diátaxis — Reference
    url: https://diataxis.fr/reference/
    accessed: '2026-07-02'
relationships:
  - type: relates-to
    target: adr/ADR-002-documentation-directory-structure.md
ontology:
  '@type': OntologyReference
  id: mif-docs
  version: 1.0.0
  uri: https://mif-spec.dev/ontologies/mif-docs
entity:
  name: mif-rs Documentation Index
  entity_type: documentation-index
---

# mif-rs Documentation Index

Catalog of every document under `docs/` in the `mif-rs` repository, organized
by topic subdirectory.

## Synopsis

```text
docs/
├── README.md            (this document)
├── DEPLOYMENT.md
├── adr/
├── distribution/
├── references/
├── retrieval/
├── runbooks/
├── security/
├── spec/
├── testing/
├── tutorials/
├── ux/
└── workflows/
```

## Tutorials

Lessons under `docs/tutorials/`.

| Document | Diátaxis mode | Description |
| --- | --- | --- |
| [Resolve identifiers and check records](tutorials/resolve-and-check-a-bundle.md) | tutorial | Following `urn:mif:` identifiers and checking documents against an ontology with `mif-cli`, on an invented bundle. |

## Runbooks

Operational procedures under `docs/runbooks/`.

| Document | Diátaxis mode | Description |
| --- | --- | --- |
| [CI Troubleshooting](runbooks/CI-TROUBLESHOOTING.md) | how-to | Common CI failure patterns and fixes for mif-rs. |
| [Dependency Updates](runbooks/DEPENDENCY-UPDATES.md) | how-to | Managing Cargo and GitHub Actions dependencies. |
| [Releasing](runbooks/RELEASING.md) | how-to | End-to-end procedure for creating, monitoring, and rolling back releases. |
| [Security Incident Response](runbooks/SECURITY-RESPONSE.md) | how-to | Handling reported security vulnerabilities. |

## Security

Security architecture documents under `docs/security/`.

| Document | Diátaxis mode | Description |
| --- | --- | --- |
| [Attested Delivery, End to End](security/ATTESTED-DELIVERY.md) | explanation | How a change travels from a pull request to a signed, independently verifiable release, and which gate signs what. |
| [Signed Releases & SLSA Provenance](security/SIGNED-RELEASES.md) | explanation | Release artifact cryptographic attestations and the fail-closed verification gate. |

## Distribution

Publishing-channel documents under `docs/distribution/`.

| Document | Diátaxis mode | Description |
| --- | --- | --- |
| [Install and Distribute mif-rs](distribution/PACKAGE-MANAGERS.md) | how-to | Installing from crates.io or a GitHub Release, and what to do when a publish fails. |
| [Container Images](distribution/DOCKER-REGISTRIES.md) | reference | The images on GitHub Container Registry: names, tags, platforms, and how to run them. |
| [Alternative Cargo Registries](distribution/ALTERNATIVE-REGISTRIES.md) | how-to | Publishing a crate to a registry other than crates.io. |

## Testing

Test-methodology documents under `docs/testing/`.

| Document | Diátaxis mode | Description |
| --- | --- | --- |
| [Property-Based Testing Guide](testing/PROPERTY-BASED-TESTING.md) | how-to | Adding `proptest` and a property-based test to a crate. |

## UX

CLI user-experience documents under `docs/ux/`.

| Document | Diátaxis mode | Description |
| --- | --- | --- |
| [Shell Completions](ux/SHELL-COMPLETIONS.md) | how-to | How to add shell completions to `mif-cli`, which has none today. |
| [Man Pages Generation](ux/MAN-PAGES.md) | how-to | How to add man pages to `mif-cli`, which has none today. |

## Workflows

CI workflow documents under `docs/workflows/`.

| Document | Diátaxis mode | Description |
| --- | --- | --- |
| [Code Coverage Tracking](workflows/COVERAGE.md) | reference | Coverage measurement with cargo-llvm-cov, with optional Codecov reporting. |
| [Code Quality Metrics](workflows/CODE-QUALITY.md) | reference | Binary size and documentation coverage. The unsafe-code section is empty today. |
| [Secrets Scanning with Gitleaks](workflows/SECRETS-SCAN.md) | reference | Secret detection; fails its job when a secret is confirmed to be live. |
| [Container Vulnerability Scanning with Trivy](workflows/CONTAINER-SCAN.md) | reference | Docker image scanning, with findings in the GitHub Security tab. |
| [Software Bill of Materials (SBOM)](workflows/SBOM.md) | reference | CycloneDX SBOM generation for supply-chain transparency. |
| [Spell Checking with typos](workflows/SPELL-CHECK.md) | reference | Spell checking of docs, code comments, and string literals; warns but does not fail CI. |

## Retrieval

The documentation of `mif-retrieval` under `docs/retrieval/`: tutorials, how-to
guides, reference, explanation, and its specification.

| Document | Diátaxis mode | Description |
| --- | --- | --- |
| [Retrieval](retrieval/index.md) | reference | Index of every page about `mif-retrieval`. |

## Error reference

The RFC 9457 problem catalog under `docs/references/errors/`. The site serves
it, and each problem's `type` URI resolves to its page there.

| Document | Diátaxis mode | Description |
| --- | --- | --- |
| [Error reference](references/errors/index.md) | reference | Every problem type the workspace emits, one page per type and version. |

## Deployment

| Document | Diátaxis mode | Description |
| --- | --- | --- |
| [Deployment Guide](DEPLOYMENT.md) | how-to | Comprehensive deployment instructions for mif-rs. |

## Architectural Decision Records

Decision records under `docs/adr/`. See
[docs/adr/README.md](adr/README.md) for the full ADR lifecycle process.
The [ADR index](adr/README.md#adr-index) there lists every record.
