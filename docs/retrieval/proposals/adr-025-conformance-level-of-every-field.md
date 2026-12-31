---
id: 448a190e-4665-4d0a-af23-08b2deba9281
type: semantic
created: '2026-12-29T09:26:37-05:00'
title: 'Proposal: A Conformance Level for Every Concept Field'
description: 'A proposal to the MIF specification: state the conformance level of every concept field.'
---

# Proposal: A Conformance Level for Every Concept Field

Target: `modeled-information-format/MIF`, as a feature request. Proposed record:
`docs/adr/ADR-025-conformance-level-of-every-field.md`.

## Problem

The conformance levels (`SPECIFICATION.md` §13) tell an implementation what it
must support to call itself Level 1, 2, or 3. They name entity references,
relationship types, timestamps, citations, and more. Six parts of a concept are
named at no level: `ontology`, `entity`, the core of `provenance`, document
references, `tags`, and `aliases`.

A Level 2 tool may thus drop a concept's `ontology` and still be right, though
§4.1 calls the field RECOMMENDED. An author cannot tell which tools will keep
it.

## Proposal

| Part | Level | Why |
| --- | --- | --- |
| `tags` | 2 | Classification, as `namespace` is |
| `aliases` | 2 | Names that references resolve by |
| `ontology` | 2 | RECOMMENDED in §4.1; gives relationship and entity types their meaning |
| `entity` | 2 | What an entity reference, already at Level 2, points at |
| `provenance` core: `sourceType`, `trustLevel`, and the source | 2 | The optional layer at Level 3 builds on it |
| Document references | 3 | With citations, what points outside the bundle |

To support a field at a level means to read it, to keep it unchanged through a
conversion, and to write it. It does not mean to act on it.

An implementation at a lower level MUST keep, or report, a field that it does
not support. It MUST NOT drop one silently. The fields stay optional in a
concept, and no level requires an author to write them.

## Example

```yaml
# Level 2: a tool that claims it keeps all of these
tags: [seeds, policy]
aliases: ["Purity Rule"]
ontology: {id: mif-docs, version: latest}
entity: {name: Seed Purity Standard, entity_type: policy}
provenance: {sourceType: user_explicit, trustLevel: verified}
```

In JSON-LD:

```json
{
  "tags": ["seeds", "policy"],
  "aliases": ["Purity Rule"],
  "ontology": { "@type": "OntologyReference", "id": "mif-docs", "version": "latest" },
  "entity": { "name": "Seed Purity Standard", "entity_type": "policy" },
  "provenance": { "@type": "Provenance", "sourceType": "user_explicit", "trustLevel": "verified" }
}
```

Neither form changes. The decision is about what an implementation does with
them.

## Compatibility

Additive and optional. Every document, ontology, and configuration that is
valid today stays valid.

## What would change

- `SPECIFICATION.md` §13.2 and §13.3, with a column for the level in the table
  of §4.1
- The specification pages that are generated from it
