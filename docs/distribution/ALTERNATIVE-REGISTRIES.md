---
id: 536aefcf-194b-5367-bdbb-3d606daa1ba0
type: procedural
created: '2026-07-02T00:00:00Z'
modified: '2026-12-27T00:00:00Z'
namespace: how-to/distribution
title: How to Publish an mif-rs Crate to an Alternative Cargo Registry
tags:
  - how-to
  - distribution
  - cargo
  - registry
temporal:
  '@type': TemporalMetadata
  validFrom: '2026-07-02T00:00:00Z'
  recordedAt: '2026-07-02T00:00:00Z'
  ttl: P1Y
ontology:
  '@type': OntologyReference
  id: mif-docs
  version: 1.0.0
  uri: https://mif-spec.dev/ontologies/mif-docs
entity:
  name: Publish an mif-rs Crate to an Alternative Cargo Registry
  entity_type: how-to-guide
---

# How to Publish an mif-rs Crate to an Alternative Cargo Registry

Publish one of the workspace's library crates (`mif-core`, `mif-schema`,
`mif-ontology`, `mif-problem`, `mif-frontmatter`, `mif-embed`, or `mif-store`)
to a private or internal sparse-index registry instead of, or in addition to,
crates.io — for example, when running an internal fork. This guide uses `mif-core` and a registry named
`internal` as the concrete example; substitute your own crate and registry
name throughout.

## Prerequisites

- A running Cargo sparse-index registry (any implementation — the registry
  index URL and an auth token are all Cargo needs) and its sparse index URL.
- A publish token for that registry.
- Access to crates.io, or a mirror of it, for the third-party dependencies such
  as `serde`.
- Write access to the workspace's `Cargo.toml` and to `~/.cargo/config.toml` or
  the project's `.cargo/config.toml`.

## Step 1 — Register the alternative registry with Cargo

Add the registry's sparse index to `~/.cargo/config.toml` (or
`.cargo/config.toml` at the workspace root to scope it to this project):

```toml
[registries.internal]
index = "sparse+https://registry.example.com/index/"
```

## Step 2 — Authenticate to the registry

```bash
cargo login --registry internal
```

This stores the token from your registry's credential page in Cargo's
credential store; it is never checked into `Cargo.toml`.

## Step 3 — (Optional) Restrict which registries the crate may publish to

All but two crates of this workspace set no `publish` field in their
`[package]` table. Cargo's default (`publish = true`) then leaves a crate free to
publish to any registry, including `internal`, with no `Cargo.toml` change
required — skip straight to Step 4.

`mif-retrieval-eval` and `mif-retrieval-cli` set `publish = false`, so Cargo refuses to
publish them to any registry. To publish one to yours, set `publish = ["internal"]` in its
`Cargo.toml`. `mif-retrieval-cli` depends on `mif-retrieval-eval`, so it needs both.

Only add an explicit allow-list if you want to *restrict* a crate to a
specific set of registries (for example, to prevent an internal-only crate
from ever being published to crates.io). Note that naming an allow-list
excludes crates.io unless you include it explicitly — since this workspace's
releases publish these crates there, adding one here would need to
include `"crates-io"` to avoid blocking future public releases:

```toml
# crates/mif-core/Cargo.toml
[package]
publish = ["crates-io", "internal"]
```

To publish new code to crates.io itself, release a new version: see
[RELEASING.md](../runbooks/RELEASING.md).

## Step 4 — Point the workspace's own dependencies at the registry

The crates depend on each other. Without this step, a crate in your registry
still takes the other `mif-*` crates from crates.io. In the root `Cargo.toml`,
add `registry` to every `[workspace.dependencies.mif-*]` entry:

```toml
[workspace.dependencies.mif-problem]
path = "crates/mif-problem"
version = "X.Y.Z"
registry = "internal"
```

Keep this change in your fork.

## Step 5 — Publish

Publish the crate together with the workspace crates that it needs. From Cargo
1.90, one command publishes them in the right order:

```bash
cargo publish -p mif-problem -p mif-core --registry internal
```

| Crate | Also needs |
| --- | --- |
| `mif-problem` | nothing |
| `mif-core` | `mif-problem` |
| `mif-schema`, `mif-embed`, `mif-store` | `mif-problem`, `mif-core` |
| `mif-ontology`, `mif-frontmatter` | `mif-problem`, `mif-core`, `mif-schema` |

Cargo checks that each package builds by itself before it uploads it.

## Step 6 — Verify the crate is resolvable from the registry

From a separate project configured with the same `[registries.internal]`
entry:

```bash
cargo add mif-core --registry internal
```

`Cargo.lock` then names your registry as the source of both crates:

```bash
grep -A2 'name = "mif-' Cargo.lock
```
