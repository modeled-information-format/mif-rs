---
# Diátaxis: Explanation
title: "Publish the mif-retrieval Program on crates.io"
description: "Publish mif-retrieval-cli, the crate of the program mif-retrieval, and mif-retrieval-eval, which it needs, on crates.io with the other eight retrieval crates, so that cargo install mif-retrieval-cli works."
type: adr
conceptType: semantic
x-ontology:
  id: mif-docs
  version: "1.0.0"
  entity_type: decision-record
category: architecture
tags:
  - adr
  - architecture
  - retrieval
  - packaging
status: accepted
created: 2026-12-29
updated: 2026-12-29
author: zircote
project: mif-rs
audience:
  - developers
  - architects
related:
  - ADR-004-libraries-never-depend-on-binaries.md
  - ADR-027-merge-mif-retrieval-into-mif-rs.md
---

# ADR-028: Publish the mif-retrieval Program on crates.io

## Status

Accepted

Amends [ADR-027: Merge mif-retrieval into the mif-rs
Workspace](https://modeled-information-format.github.io/mif-rs/adr/adr-027-merge-mif-retrieval-into-mif-rs/)
on one point: `mif-retrieval-cli` and `mif-retrieval-eval` are published too, so all
ten retrieval crates are. The rest of that record stands.

## Context

### Background and Problem Statement

ADR-027 publishes eight of the ten retrieval crates, because `mif-cli` needs them on
crates.io. It keeps the crate of the program, `mif-retrieval-cli`, and the evaluation
that only the program uses, `mif-retrieval-eval`, off crates.io. On 2026-12-29, before
any of the ten was published, the owner decided to publish these two as well.

### Current Limitations

1. `cargo install mif-cli` and `cargo install mif-mcp` work, and the same command for the
   third program does not. A person with Rust has to build it from the repository.
2. `mif-retrieval-cli` cannot be published alone. Its command `eval` needs
   `mif-retrieval-eval`, and crates.io refuses a crate that depends on one it does not
   have.

## Decision Drivers

- The three programs are installed in the same way.
- The program from crates.io is the same as the one in a GitHub Release.
- A published version can never be removed, so nothing is published without a use.

## Considered Options

### Option 1: Publish both crates (chosen)

`cargo install mif-retrieval-cli` gives the whole program. **Risk: low.** The cost is one
more library on crates.io that nobody is meant to build on.

### Option 2: Keep both off crates.io

This is what ADR-027 says. People install from the repository with `cargo install --git`,
or take a binary or an image. **Risk: low.** The program is harder to find, and is
installed in another way than the other two.

### Option 3: Publish the program alone, with `eval` behind a feature or in a program of its own

**Risk: medium.** A feature does not help, because crates.io refuses an optional
dependency on an unpublished crate as well. A program of its own would be a fourth one to
build, sign, and describe, for a command that only the developers of `mif-retrieval` use.

## Decision

- **Ten crates.** `mif-retrieval-eval` and `mif-retrieval-cli` lose `publish = false`. A
  release publishes every crate of the workspace.
- **Install.** `cargo install mif-retrieval-cli` installs the program `mif-retrieval`. The
  GitHub Release, the container image, and the Homebrew formula stay as ADR-027 says.
- **Who may depend on them.** Still only `mif-retrieval-cli` may depend on
  `mif-retrieval-eval`, and no crate depends on `mif-retrieval-cli`. The rule of ADR-004
  for the seven libraries does not change.
- **The order of the first publish.** The steps are those of ADR-027, for ten crates:
  `mif-retrieval-core`, `-models`, `-store`, `-graph`, `-ingest`, `-pipeline`, `-mcp`,
  `-commands`, `-eval`, `-cli`. Each depends only on crates before it. crates.io by
  default takes five new crates at once and then one every ten minutes, so the last five
  have to wait. Where ADR-027 names conditions for the eight, they hold for the ten.
- **`publish = false` stays possible.** The workflows and the release check still leave
  out a crate that has it.

## Consequences

### Positive

- All three programs are installed with `cargo install`.
- The rule that no published crate depends on an unpublished one is met by every crate,
  because none is unpublished.

### Negative

- Two more public crates to maintain. A published version can be yanked, but not removed.
- The first publish by hand takes about 20 minutes longer, and Trusted Publishing has to be
  set up for ten crates. The first versions have no attestation.
- The program from crates.io has a command, `eval`, that needs data from the repository.
  Without the folder `eval/`, each of its commands stops with a message that says so.
- A step of the first publish can be forgotten. If it is the publishing, the three tag
  workflows stop before they publish anything. If it is only Trusted Publishing, the tag
  publishes some crates and fails on the rest.

### Neutral

- The interface of `mif-retrieval-eval` can change in any release before 1.0. Its README
  says that it is made for the program alone.

## Decision Outcome

Met when:

- `cargo metadata` shows no crate with `publish = false`, and a test holds the list of the
  crates that a release publishes;
- the packaged `mif-retrieval-cli` installs, and the program indexes a folder and searches
  it;
- `mif-retrieval eval` without its data ends with a message and exit code 2, which a test
  shows;
- the ten crates exist on crates.io, each with Trusted Publishing, before the first tag
  that publishes them.

## Related Decisions

- [ADR-004: Library Crates Never Depend on the Binary Crates](https://modeled-information-format.github.io/mif-rs/adr/adr-004-libraries-never-depend-on-binaries/) — the rule that stands.
- [ADR-027: Merge mif-retrieval into the mif-rs Workspace](https://modeled-information-format.github.io/mif-rs/adr/adr-027-merge-mif-retrieval-into-mif-rs/) — amended by this record.

## Links

- [How to Release mif-rs](https://modeled-information-format.github.io/mif-rs/runbooks/releasing/) — the commands for the first publish.

## More Information

- **Date**: 2026-12-29

## Audit

### 2026-12-29

**Status:** Partial

**Findings:**

| Finding | Files | Lines | Assessment |
| --- | --- | --- | --- |
| Every crate is publishable, and a test holds the list | crates/mif-retrieval-commands/tests/dependencies.rs | `PUBLISHED` | compliant |
| Only `mif-retrieval-cli` depends on `mif-retrieval-eval`, and a test keeps it so | crates/mif-retrieval-commands/tests/dependencies.rs | `RULES` | compliant |
| `eval` without its data says where the data is | crates/mif-retrieval-cli/tests/eval.rs | `refused_in` | compliant |
| The packaged program installs, indexes, and searches | - | - | compliant |
| The ten crates are not on crates.io | - | "Decision", the order of the first publish | pending |

**Summary:** The crates are ready to publish. Until they are published, no version tag may be
pushed.

**Action Required:** The owner publishes the ten before the next tag, with the commands in
[RELEASING.md](../runbooks/RELEASING.md).

### 2026-12-29, for the release of 0.21.0

**Status:** Compliant

**Findings:**

| Finding | Files | Lines | Assessment |
| --- | --- | --- | --- |
| The ten crates are on crates.io at 0.20.0, each with Trusted Publishing | - | - | compliant |

**Summary:** The first publish by hand is done, so a version tag can publish every crate.

**Action Required:** None.
