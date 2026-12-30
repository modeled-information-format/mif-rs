---
id: 757531e8-f239-5b9f-b2f7-0b61f0849004
type: procedural
created: '2026-07-02T00:00:00Z'
modified: '2026-12-27T00:00:00Z'
namespace: how-to/distribution
title: How to Install and Distribute mif-rs
tags:
  - how-to
  - distribution
  - package-managers
temporal:
  '@type': TemporalMetadata
  validFrom: '2026-07-02T00:00:00Z'
  recordedAt: '2026-07-02T00:00:00Z'
  ttl: P1Y
relationships:
  - type: relates-to
    target: DOCKER-REGISTRIES.md
  - type: relates-to
    target: ../runbooks/RELEASING.md
ontology:
  '@type': OntologyReference
  id: mif-docs
  version: 1.0.0
  uri: https://mif-spec.dev/ontologies/mif-docs
entity:
  name: Install and Distribute mif-rs
  entity_type: how-to-guide
---

# How to Install and Distribute mif-rs

Install `mif-rs`'s libraries or binaries from crates.io, a GitHub Release, or a
container image. Homebrew is not available yet.

## Prerequisites

- For crates.io installs: Rust 1.95 or later. The binaries, `mif-embed`, and
  `mif-store` also need a C compiler.
- For GitHub Release installs: the `gh` CLI, signed in.
- For understanding the distribution pipeline: familiarity with
  [RELEASING.md](../runbooks/RELEASING.md).

## Install the libraries

```bash
cargo add mif-core mif-schema mif-ontology mif-resolve mif-problem mif-frontmatter mif-embed mif-store
```

## Install the binaries

### Via cargo

```bash
cargo install mif-cli --locked
cargo install mif-mcp --locked
cargo install mif-retrieval-cli --locked
```

The crate `mif-retrieval-cli` installs the program `mif-retrieval`.

### From a GitHub Release

```bash
VERSION=0.21.0
PLATFORM=linux-amd64

gh release download "v${VERSION}" --repo modeled-information-format/mif-rs \
  --pattern "mif-cli-${VERSION}-${PLATFORM}"
gh attestation verify "mif-cli-${VERSION}-${PLATFORM}" \
  --repo modeled-information-format/mif-rs
chmod +x "mif-cli-${VERSION}-${PLATFORM}"
mkdir -p ~/.local/bin
mv "mif-cli-${VERSION}-${PLATFORM}" ~/.local/bin/mif-cli
mif-cli --version
```

If `mif-cli` is not found, add `~/.local/bin` to your `PATH`. The newest version
is on the [releases page](https://github.com/modeled-information-format/mif-rs/releases/latest).

Every release attaches attested binaries named `{bin}-{version}-{platform}`
for each of the binaries (`mif-cli`, `mif-mcp`, and from 0.21.0 on
`mif-retrieval`), across `linux-amd64`, `linux-arm64`,
`macos-amd64`, `macos-arm64`, `windows-amd64` (with `.exe`) — plus one combined CycloneDX
SBOM and one `mif-rs-{version}-checksums.txt`. See
[SECURITY.md](../../SECURITY.md#verifying-release-artifacts) for the full
verification reference.

### As a container image

See [mif-rs Container Images](DOCKER-REGISTRIES.md).

### Homebrew

Not available: there is no tap yet, and the workflow that would fill it,
`package-homebrew.yml`, is turned off.

## Rehearse a publish

```bash
# Rehearse the publish chain. A run started by hand publishes nothing.
# Never do this on v0.21.0 or an older tag: their workflow files still publish
gh workflow run publish.yml
```

To repeat a publish that failed, re-run the run that the tag started. See
[If a Workflow Fails](../runbooks/RELEASING.md#4-if-a-workflow-fails).

## Troubleshooting

### crates.io publish fails with "No Trusted Publishing config found"

Complete the one-time setup per crate: crates.io crate Settings > Trusted
Publishing > add this repo, workflow `publish.yml`, environment `release`
(not `copilot` — that was the upstream template's environment name before
this repo renamed it). Each crate needs this linkage
independently.

### crates.io publish fails with "crate already exists"

Versions are immutable; a duplicate attempt after a successful publish is
benign. `publish.yml`'s guard step already checks each crate against the
registry before attempting to publish it, so a re-run only publishes
crates that are genuinely still missing.
