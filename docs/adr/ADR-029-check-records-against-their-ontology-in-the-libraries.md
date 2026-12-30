---
# Diátaxis: Explanation
title: "Check Records Against Their Ontology in the Libraries"
description: "The rules for a MIF record and its ontology are in mif-ontology, and the check of a set of records is in mif-resolve, which finds what their links lead to. The shared cases of the MIF repository say what the check reports."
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
  - ontology
  - validation
status: accepted
created: 2026-12-29
updated: 2026-12-30
author: zircote
project: mif-rs
audience:
  - developers
  - architects
related:
  - ADR-004-libraries-never-depend-on-binaries.md
  - ADR-030-resolve-identifiers-in-one-crate.md
---

# ADR-029: Check Records Against Their Ontology in the Libraries

## Status

Accepted

On 2026-12-30, the owner decided that all commands follow one set of rules for links:
`validate --resolve`, and `check_document_set` with `resolve_links: true`, use the same rules as
`ontology check`. These two only warn, and use the ontologies of the document's bundle. This
record says where the rules are and how a set of records is checked.

## Context

### Background and Problem Statement

A MIF record can name an ontology, which says what its entity may hold and what its
relationships may connect. The MIF specification now says how a tool checks that (sections
4.3 and 10.8). No program of this workspace did: `validate` and `ingest` look at the MIF
schema only, so a wrong value, an unknown type, or a forbidden link was stored without a
word.

### Current Limitations

1. `mif-ontology` knows ontologies, and does not know where a record is. `mif-resolve` finds
   records, and had a rule of its own for the two ends of a relationship.
2. The target of a relationship can be in another file or in a linked bundle, so a record
   cannot be judged alone.
3. The MIF repository has a check of its own, in Python. Two checks of one rule drift apart.

## Decision Drivers

- WHEN a command, a server, and a library check the same records, THE check SHALL report the
  same problems.
- WHEN the same records are given in another order, THE check SHALL give the same report.
- The libraries keep their dependencies: `mif-resolve` uses `mif-ontology`, and not the
  reverse.

## Considered Options

### Option 1: The rules in `mif-ontology`, and the check of a set in `mif-resolve` (chosen)

**Risk: low.** The programs share all rules and one way to find a record. Each of them has to
pass a function that reads a file as JSON-LD.

### Option 2: The check in `mif-cli`, and again in `mif-mcp`

**Risk: high.** Neither program can use the other, so the rules would exist twice.

### Option 3: Everything in `mif-ontology`, with a lookup of its own

**Risk: high.** This is how the check was first built. A link could then lead to one record in
the check and to another one in `mif-cli resolve` (ADR-030).

## Decision

- **Place.** `OntologyCheck` in `mif-ontology` checks one record, and
  `ResolvedOntology::check_relationship` is the only rule for a relationship and its ends.
  `RecordSetCheck` in `mif-resolve` checks a set, and finds what each relationship leads to.
- **Input.** Records come as JSON-LD, the form that the programs already make to validate a
  document. `RecordSetCheck` reads the documents that it was given with the function that its
  caller gives.
- **Lookup.** An identifier is looked up with `Resolver`, as everywhere (ADR-030). A path
  follows section 5.3 of the MIF specification, in `follow_path`.
- **Places.** A document is where its name is: in its resolved folder, under its file name.
  How a path is written, or in which order paths are given, changes nothing. A document with
  two places, as with a symbolic link, is checked at both and counts as one.
- **Symbolic links.** The specification says nothing of them. When a folder is read, no link to
  a folder is followed, so that no folder is left by accident. A link to a file is taken when
  the folder was given to be checked, and not when a bundle is read to find targets. A link that the caller names, or
  that a path in a document leads to, is followed if the file behind it may be read. The
  limit is asked first, for the link and for the file behind it.
- **Bundles stay apart.** An identifier leads to a record of the same bundle, and a concept
  also to one of a bundle that this one links to, as section 5.3.1 of the specification says.
  A folder with a configuration of its own is another bundle, wherever it lies.
- **What is a record.** `index.md` and `log.md` are never the target of a relationship. They
  are there, so they are not missing either (section 3.3).
- **No configuration.** Nothing then says where a bundle starts, and the whole set is taken as
  one bundle, with the entity records of each `.mif/entities` in it. Folders of the set that
  have a configuration are not part of it. A path with a `/` in front starts at the folder that holds the whole set, or at
  one above it, never at one inside.
- **Shared cases.** `fixtures/ontology-check/` is a copy of the cases of the MIF repository.
  `SOURCE.json` there holds the commit and a digest. A change of a rule starts in the MIF
  repository.
- **Limit.** A server gives `RecordSetCheck` a folder with `within`, and it reads no bundle or
  target outside. The documents in what the caller gives are read wherever it is.
- **Definitions that cannot be used.** An attribute whose definition is no usable JSON Schema is
  not judged, and the report says so in a note. Everything else is still checked.

## Consequences

### Positive

- A rule is written once, and every program gets it.
- The shared cases show that this check and the one of the MIF repository agree.

### Negative

- Somebody has to renew the copy of the cases, with
  `.github/scripts/copy-ontology-cases.sh`, when the MIF repository changes them.
- A value can go unchecked because of a fault in the ontology. Only the note says so.
- To find targets, the check reads every document of a bundle once, also for one record.

### Neutral

- A program decides itself what an error does, such as an exit code or a document that is not
  stored.

## Decision Outcome

Met when:

- every shared case passes, and `ontology-check-pending.txt` is empty;
- a test shows that the order of the records does not change the report;
- a test shows that nothing outside the limit is read.

## Related Decisions

- [ADR-030: Resolve Identifiers in One Crate](https://modeled-information-format.github.io/mif-rs/adr/adr-030-resolve-identifiers-in-one-crate/) — how a record is found.
- [ADR-004: Library Crates Never Depend on the Binary Crates](https://modeled-information-format.github.io/mif-rs/adr/adr-004-libraries-never-depend-on-binaries/) — why the check is not in a program.

## Links

- [Records do not fit their ontology](https://modeled-information-format.github.io/mif-rs/references/errors/ontology-check-failed/v1/) — what each code means.

## More Information

- **Date**: 2026-12-29
- The owner decided the rules, codes, and severities in the MIF repository. Where the check
  is and how it reads files was derived during the work.

## Audit

### 2026-12-29

**Status:** Compliant

**Findings:**

| Finding | Files | Lines | Assessment |
| --- | --- | --- | --- |
| Every shared case passes, and none is pending | crates/mif-resolve/tests/shared_cases.rs | `every_case_that_is_not_pending_passes_and_no_pending_one_does` | compliant |
| The order of the records does not change the report | crates/mif-resolve/tests/record_set.rs | `the_order_of_the_records_does_not_change_the_report` | compliant |
| Nothing outside the limit is read | crates/mif-resolve/tests/record_set.rs | `a_limit_keeps_the_check_from_reading_outside_it` | compliant |

**Summary:** The libraries do what this record says.

**Action Required:** The owner accepts or changes this record.

### 2026-12-30

**Status:** Compliant

**Findings:**

| Finding | Files | Lines | Assessment |
| --- | --- | --- | --- |
| `validate --resolve` judges the links of every shared case as each case expects | crates/mif-cli/tests/resolve_cases.rs | `every_link_of_a_shared_case_is_judged_as_the_case_expects` | compliant |
| `check_document_set` judges a link by the record of the document's own bundle | crates/mif-mcp/src/docset.rs | `a_link_is_judged_by_the_record_of_its_own_bundle` | compliant |

**Summary:** The commands follow one set of rules, as the owner decided.

**Action Required:** None
