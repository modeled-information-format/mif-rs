---
# Diátaxis: Explanation
title: "Resolve MIF Identifiers in One Crate"
description: "One library, mif-resolve, reads every urn:mif: identifier and finds its record through sources that each tool provides. mif-cli, mif-mcp, and mif-retrieval have no resolver of their own."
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
  - identifiers
  - ontology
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

# ADR-030: Resolve MIF Identifiers in One Crate

## Status

Accepted

The owner asked for one crate for the resolution of identifiers, aware of ontologies, on
2026-12-28, and accepted this record on 2026-12-29. It describes how the crate was built.

## Context

### Background and Problem Statement

A MIF document names other things by identifier: a concept as `urn:mif:<uuid>`, an entity
as `urn:mif:entity:<type>:<name>`. In release 0.21.0, `mif-core` (for `mif-cli` and
`mif-mcp`), the document set check of `mif-mcp`, and `mif-retrieval` each read these with
code of their own.

### Current Limitations

1. The three gave different answers for the same text, such as `URN:MIF:<uuid>`.
2. None of them read `.mif/entities/`. In the bundle `design-patterns-for-ai`, none
   of the 565 relationships from a document to an entity led to anything.
3. Nothing compared a relationship with what the ontology allows at its ends.

## Decision Drivers

- The same text gets the same answer in every program.
- A caller who may not see a record learns nothing of it.
- A library that reads files stays free of databases, search models, and MCP.

## Considered Options

### Option 1: One new crate (chosen)

`mif-resolve` has the parser, the order of lookup, and the ontology checks. Each store of
records is a `Source`. **Risk: low.** There is one more crate to publish.

### Option 2: Extend mif-core

No new crate. **Risk: medium.** `mif-ontology` depends on `mif-core`, so the ontology
checks could not be there, and would be written again in each program.

### Option 3: Leave each tool its own code

**Risk: high.** Two parsers stay in one workspace, and entities stay unread.

## Decision

1. `Identifier::parse` is the only code that reads a `urn:mif:` identifier.
   `mif-core` keeps the form of a concept identifier, which `mif-resolve` uses.
2. A `Source` answers for one caller. Its errors are a few fixed kinds without free text,
   so a hidden record looks like a missing one.
3. A concept is looked for in the bundle and then in the bundles it links to, in the
   order declared. An entity is looked for in the bundle only.
4. An answer has one of five outcomes, and the trail of where it was looked for. The
   record that was asked for is returned, with what replaced it beside it.
5. What an ontology does not allow is a finding beside the answer. It never changes one.
6. A caller may name the root of a bundle, which then needs no `.mif/config.yaml`.
   `mif-retrieval` always gives the folder it indexes. What a bundle is does not change.
7. The files of a bundle are found by one walk, `mif_core::BundleFiles`.
8. `mif-retrieval` stores the records of entities in its index, version 3, each with a
   scope. It looks up an entity when a graph is read, for the principal who asks. So who
   may see a record, and which merges are accepted, count at that moment.

## Consequences

### Positive

- Links to entities resolve in all three programs, by the same rules.
- A new store needs only a `Source`.

### Negative

- `BundleLinks` and `Resolution` leave `mif-core`, which breaks a program that uses them.
- `mif-retrieval` 0.21.0 cannot read an index of version 3.
- The owner has to publish the first version of the crate by hand.

### Neutral

- `mif-retrieval` does not look in linked bundles: an index is of one folder.
- It does not check relationships against the ontology when it indexes.
- No program follows the relationships that a record in `.mif/entities/` itself holds.

## Decision Outcome

The three programs have no other resolver. The tests in
`crates/mif-resolve/tests/spellings.rs` list each form that is read in another way than in
0.21.0.

Where the specification leaves a question open, the crate does what the trial version did,
and the question is the owner's: whether an entity is looked for in linked bundles; whether
letter case counts in the type and the name of an entity; what holds when a record and a
concept both claim one entity (the answer is `ambiguous`); whether the type in the
identifier must be that of the record; which ontology holds for a record; how a record says
that its entity was merged; and whether a folder with `.mif/` and no `config.yaml` is a
bundle.

## Related Decisions

- [ADR-004: Libraries Never Depend on
  Binaries](https://modeled-information-format.github.io/mif-rs/adr/adr-004-libraries-never-depend-on-binaries/)
- [ADR-027: Merge mif-retrieval into the mif-rs
  Workspace](https://modeled-information-format.github.io/mif-rs/adr/adr-027-merge-mif-retrieval-into-mif-rs/)

## Links

- [MIF specification](https://mif-spec.dev/specification/), sections 5.3.1, 6.1, 7.4, and 7.6

## More Information

- **Date:** 2026-12-29
- **Source:** the trial version of the crate and its findings, 2026-12-28

## Audit

### 2026-12-29

**Status:** Compliant

**Findings:**

| Finding | Files | Lines | Assessment |
| --- | --- | --- | --- |
| One parser of identifiers | `crates/mif-resolve/src/identifier.rs` | - | compliant |
| `mif-cli` resolves through the crate | `crates/mif-cli/src/links.rs` | - | compliant |
| `mif-mcp` resolves through the crate | `crates/mif-mcp/src/docset.rs`, `crates/mif-mcp/src/identifier.rs` | - | compliant |
| The index is a source | `crates/mif-retrieval-store/src/identifiers.rs` | - | compliant |

**Summary:** The programs resolve identifiers through `mif-resolve`.

**Action Required:** None
