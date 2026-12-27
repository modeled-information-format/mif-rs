---
# Diátaxis: Explanation
title: "Retire the mif-rh Crates"
description: "Delete mif-rh, mif-rh-cli and mif-rh-mcp from the workspace, because the research harness they served is archived, and leave their published versions and error pages as they are."
type: adr
conceptType: semantic
x-ontology:
  id: mif-docs
  version: "1.0.0"
  entity_type: decision-record
category: architecture
tags:
  - adr
  - packaging
  - workspace
  - mif-rh
status: accepted
created: 2026-12-26
updated: 2026-12-26
author: zircote
project: mif-rs
audience:
  - developers
  - architects
related:
  - ADR-017-rfc9457-error-uri-hosted-on-pages.md
  - ADR-019-mif-rh-crates-in-mif-rs-workspace.md
  - ADR-020-mif-rh-mcp-stdio-only-transport.md
relationships:
  - type: supersedes
    target: ADR-019-mif-rh-crates-in-mif-rs-workspace.md
---

# ADR-026: Retire the mif-rh Crates

## Status

Accepted

## Context

### Background and Problem Statement

ADR-019 put the compiled engine of `research-harness-template` in this
workspace as three crates: `mif-rh`, `mif-rh-cli` and `mif-rh-mcp`. The
template is now archived and read-only, so the engine has nothing left to
serve.

### Current Limitations

1. Every pull request ran a parity job against the archived template.
2. Every release built and published two binaries, two container images and
   three crates that nobody maintains a use for.
3. The engine was about 27,000 lines to lint, test, audit and review.

## Decision Drivers

- Do not build, test or release what has no use.
- Do not break anyone who has a released version.
- Keep the code recoverable.

## Considered Options

### Option 1: Delete the source, leave what is published (chosen)

**Risk: low.** The code stays in the Git history and at the tag `v0.19.1`.
On crates.io, only the three crates depend on each other; no other crate
depends on them.

### Option 2: Keep the source outside the workspace

**Risk: medium.** Nothing would build it, so it would stop compiling as the
shared libraries change, and a reader could not tell that it had.

### Option 3: Delete the source and yank every version

**Risk: medium.** A new install would fail for a person who still uses the
tools with an archived corpus, and it would protect nobody.

### Option 4: Publish a last version that says it is retired

**Risk: low.** crates.io shows a notice only through a new version. It would
need one more release of code that is being removed.

## Decision

- The three crates, their CI job, their container images, the review
  benchmark and the dependencies that only they declared are deleted.
- Version 0.19.1 is the last release of the three. The published versions
  are not yanked. They get no more fixes, security fixes included.
- The pages under `docs/references/errors/` for their problem types stay.
  Released versions link to those addresses, and ADR-017 promises that they
  resolve.
- The confidence model in `mif-ontology` stays. It is public API of a library
  that is still published, and MIF ADR-020 defines it.

## Consequences

### Positive

- CI, releases, audits and reviews cover only what is in use.
- The workspace has nine crates and two binaries, and four fewer direct
  dependencies: `fancy-regex`, `regex`, `sysinfo` and `ureq`.

### Negative

- A fix to the engine would have to start from the tag `v0.19.1`.
- crates.io does not say that the crates are retired. Only this repository
  does.

### Neutral

- `mif-ontology`'s confidence model has no user in this workspace now. Its
  own tests cover it.
- The error reference has pages that no current crate can emit.

## Decision Outcome

Met when `cargo metadata` lists no `mif-rh` crate, no workflow names one,
the full gate passes, and the error pages are still published.

## Related Decisions

- [ADR-019: Ship the Research-Harness Ontology Engine as mif-rh Crates Inside the mif-rs Workspace](https://modeled-information-format.github.io/mif-rs/adr/adr-019-mif-rh-crates-in-mif-rs-workspace/) — superseded by this record.
- [ADR-020: mif-rh-mcp Speaks stdio-Only MCP Transport](https://modeled-information-format.github.io/mif-rs/adr/adr-020-mif-rh-mcp-stdio-only-transport/) — deprecated with the server it describes.
- [ADR-017: RFC 9457 Error-Type URIs Hosted on This Repository's Own GitHub Pages Site](https://modeled-information-format.github.io/mif-rs/adr/adr-017-rfc9457-error-uri-hosted-on-pages/) — why the error pages stay.

## Links

- [`mif-rh` 0.19.1 on crates.io](https://crates.io/crates/mif-rh/0.19.1)
- [The source at `v0.19.1`](https://github.com/modeled-information-format/mif-rs/tree/v0.19.1/crates/mif-rh)

## Audit

### 2026-12-26

**Status:** Compliant

**Findings:**

| Finding | Files | Lines | Assessment |
| --- | --- | --- | --- |
| Nine workspace members, none of them mif-rh | Cargo.toml | members list | compliant |
| No parity job and no mif-rh image | .github/workflows/ci-checks.yml, .github/workflows/release-docker.yml | jobs | compliant |
| The error pages stay, marked as retired | docs/references/errors/index.md | last section | compliant |

**Summary:** The crates are gone from the workspace and the workflows.

**Action Required:** None.
