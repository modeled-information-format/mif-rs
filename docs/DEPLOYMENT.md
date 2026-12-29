---
id: d0b79f2d-ebc0-53bf-9b9d-8cb2522dfa26
type: procedural
created: '2026-07-02T00:00:00Z'
modified: '2026-12-27T00:00:00Z'
namespace: how-to/deployment
title: How to Deploy a mif-rs Release
tags:
  - how-to
  - deployment
  - release
temporal:
  '@type': TemporalMetadata
  validFrom: '2026-07-02T00:00:00Z'
  recordedAt: '2026-07-02T00:00:00Z'
  ttl: P1Y
relationships:
  - type: relates-to
    target: runbooks/RELEASING.md
  - type: relates-to
    target: security/SIGNED-RELEASES.md
  - type: relates-to
    target: security/ATTESTED-DELIVERY.md
ontology:
  '@type': OntologyReference
  id: mif-docs
  version: 1.0.0
  uri: https://mif-spec.dev/ontologies/mif-docs
entity:
  name: Deploy a mif-rs Release
  entity_type: how-to-guide
---

# How to Deploy a mif-rs Release

Cut a tagged release of `mif-rs` and confirm it landed on every
distribution channel: GitHub Releases (multi-platform binaries for
`mif-cli`, `mif-mcp`, and `mif-retrieval`), crates.io (every workspace crate
without `publish = false`, which only `mif-retrieval-eval` and `mif-retrieval-cli` carry), and
the container images on GHCR. For the full
pre-release checklist, monitoring detail, rollback, and hotfix procedures,
see [`RELEASING.md`](https://modeled-information-format.github.io/mif-rs/runbooks/releasing/); this guide covers the direct
path from a version bump to a verified, live release.

## Prerequisites

- Permission to push branches and tags, and to merge pull requests into `main`.
  `main` requires one approving review and two passing checks.
- `gh` CLI, authenticated.
- crates.io Trusted Publishing configured once, per crate you intend to
  publish: on crates.io, crate **Settings → Trusted Publishing → Add**,
  repository `modeled-information-format/mif-rs`, workflow `publish.yml`,
  environment `release`. Publishing uses OIDC — no `CARGO_REGISTRY_TOKEN`
  secret exists.

## Step 1 — Bump the version

Start a branch, because `main` accepts changes only through a pull request:

```bash
git fetch origin
git switch -c release/vX.Y.Z origin/main
```

Edit every version field in the root `Cargo.toml`: the workspace version, and
the pin in each `[workspace.dependencies.mif-*]` table. If a pin keeps the old number, a new
minor version does not build, and a patch version ships crates that accept the
older ones.

```toml
[workspace.package]
version = "X.Y.Z"

# And the same in every other [workspace.dependencies.mif-*] table:
[workspace.dependencies.mif-core]
path = "crates/mif-core"
version = "X.Y.Z"
```

Check that every pin has the new version:

```bash
just check-versions
```

In `CHANGELOG.md`, move the `## [Unreleased]` entries under a new
`## [X.Y.Z] - <date>` heading. In `README.md`, add the version to the table
under "MIF specification compatibility".

## Step 2 — Run the local check suite

```bash
just check
```

<details>
<summary>Raw cargo equivalent</summary>

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo doc --workspace --no-deps --all-features
cargo deny check
```

</details>

Run `cargo deny check` once more just before you tag. A crate that was yanked after the
last check stops crates.io publishing, but not the GitHub Release or the images.

## Step 3 — Merge the version bump, then tag

```bash
just docs-reference   # the reference pages of mif-retrieval hold the version
git add Cargo.toml Cargo.lock CHANGELOG.md README.md docs/retrieval/reference
git commit -m "chore(release): vX.Y.Z"
git push -u origin release/vX.Y.Z
gh pr create --title "chore(release): vX.Y.Z" --body "<what the release contains>"
```

When the pull request is approved and its checks pass, merge it and tag the
merged commit. **Pushing the tag publishes at once, and nobody is asked to
approve.** A version on crates.io can never be replaced.

```bash
gh pr merge <number> --squash
git switch main
git pull --ff-only
just check-publishable   # stop here if it fails
git tag -a vX.Y.Z -m "Release vX.Y.Z"
git push origin vX.Y.Z
```

The tag push triggers `release.yml` (binaries + SBOM + attestations + the
GitHub Release), `publish.yml` (crates.io, for all 17 publishable workspace
members), and — on a non-PR push — `pipeline.yml`'s container chain.
There is no Homebrew release today: that workflow is turned off. See
[`ATTESTED-DELIVERY.md`](https://modeled-information-format.github.io/mif-rs/security/attested-delivery/) for why the pipeline
is shaped this way, and [`SIGNED-RELEASES.md`](https://modeled-information-format.github.io/mif-rs/security/signed-releases/)
for what each attestation proves.

## Step 4 — Watch the run

```bash
gh run watch "$(gh run list --workflow=release.yml --limit=1 --json databaseId -q '.[0].databaseId')"
```

A green `Verify Attestations` job is the signal the release will actually be
created — that job runs fail-closed, before the GitHub Release exists. It does
not cover crates.io or the container images, which have their own runs:

```bash
gh run list --branch vX.Y.Z
```

The container images take the longest: about 90 minutes.

## Step 5 — Verify each channel

**GitHub Release** — download and verify a binary:

```bash
gh release download vX.Y.Z --repo modeled-information-format/mif-rs \
  --pattern 'mif-cli-X.Y.Z-linux-amd64'
gh attestation verify mif-cli-X.Y.Z-linux-amd64 \
  --repo modeled-information-format/mif-rs
```

**crates.io**:

```bash
cargo search mif-cli
```

**Docker/GHCR**:

```bash
docker run --rm ghcr.io/modeled-information-format/mif-rs/mif-cli:X.Y.Z --version
docker run --rm ghcr.io/modeled-information-format/mif-rs/mif-mcp:X.Y.Z --version
docker run --rm ghcr.io/modeled-information-format/mif-rs/mif-retrieval:X.Y.Z --version
```

Image tags have no `v`.

Full verification commands for every artifact type (provenance, SBOM,
checksums, container images, the published crate) are in
`SECURITY.md` § Verifying Release Artifacts.

## Done

The tag is pushed, its workflows passed, and the release is
live on every channel you checked in Step 5. For rollback, hotfixes, and the
full post-release checklist, continue with
[`RELEASING.md`](https://modeled-information-format.github.io/mif-rs/runbooks/releasing/).
