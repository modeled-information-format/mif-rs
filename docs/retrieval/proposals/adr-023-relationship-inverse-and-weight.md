---
id: 383556ed-0ea1-4207-8168-ce5f4d55eb57
type: semantic
created: '2026-12-29T09:26:37-05:00'
title: 'Proposal: inverse and weight on Relationship Definitions'
description: 'A proposal to the MIF specification: let a relationship definition in an ontology name its inverse and its weight.'
---

# Proposal: `inverse` and `weight` on Relationship Definitions

Target: `modeled-information-format/MIF`, as a feature request. Proposed record:
`docs/adr/ADR-023-relationship-inverse-and-weight.md`.

## Problem

A bundle's `.mif/config.yaml` can name the inverse of a relationship type
(`SPECIFICATION.md` §8.1). An ontology cannot: its relationship definitions
hold `description`, `from`, `to`, and `symmetric`. An ontology that defines
`realized-by` has no way to say that the same edge, read from the other end, is
`realizes`.

A tool that walks relationships in both directions needs that name to label
what it shows. It also needs to know which types are worth following. A
replacement (`supersedes`) says much about a concept; a general link
(`relates-to`) says little. Today each tool makes up its own numbers, so two
tools rank the same bundle differently.

## Proposal

An ontology relationship definition MAY have:

| Field | Type | Meaning |
| --- | --- | --- |
| `inverse` | String | The type of the same relationship read from its target. Written as the definition's own key is written, kebab-case |
| `weight` | Number, 0 to 1 | How much following a relationship of this type is worth by default, against other types. Absent: no statement |

A declaration in a bundle's `.mif/config.yaml` keeps its `inverse` and MAY have
the same `weight`.

- `symmetric: true` and an `inverse` other than the type itself contradict each
  other. A validator SHOULD report it, and a consumer MUST follow `symmetric`.
- Where both declare a type, the bundle's declaration holds, field by field.
- `weight` is about the type and `strength` about one relationship. A consumer
  that uses both SHOULD multiply them. `weight` MUST NOT be read as confidence.
- A consumer MUST NOT write an inverse relationship into a concept. It is
  derived from the one that is authored.

## Example

```yaml
# An ontology
relationships:
  realized-by:
    description: "A decision is realized by a downstream artifact"
    from: [decision-record]
    to: [design-spec]
    inverse: realizes
    weight: 0.9
```

```yaml
# .mif/config.yaml
relationship_types:
  - name: BreedsWith
    namespace: farm
    symmetric: true
    weight: 0.6
```

In JSON-LD:

```json
"relationships": {
  "realized-by": {
    "@id": "mif:relationship/realized-by",
    "@type": "mif:Relationship",
    "name": "realized-by",
    "inverse": "realizes",
    "weight": 0.9
  }
}
```

The ontology context gains `inverse` (`mif:inverseType`) and `weight`
(`mif:defaultWeight`, `xsd:decimal`).

## Compatibility

Additive and optional. Every document, ontology, and configuration that is
valid today stays valid.

## What would change

- `schema/ontology/ontology.schema.json`: `$defs.relationship.properties`
- `schema/ontology/ontology.context.jsonld`: two terms
- `schema/relationship-types-config.schema.json`:
  `$defs.RelationshipTypeDeclaration.properties.weight`
- `SPECIFICATION.md` §8.1 and §10.8
