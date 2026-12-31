---
id: 83f37d70-2704-47f6-b7b8-b05e89b8ec55
type: semantic
created: '2026-12-29T09:26:37-05:00'
title: 'Proposal: Discovery Strategies in an Ontology'
description: 'A proposal to the MIF specification: let an ontology state the strategies an agent follows through its documents.'
---

# Proposal: Discovery Strategies in an Ontology

Target: `modeled-information-format/MIF`, as a feature request. Proposed record:
`docs/adr/ADR-024-ontology-discovery-strategies.md`.

## Problem

The `mif-docs` ontology tells an agent how to walk its documents: from a
decision, follow `realized-by` to what implements it. It says so under
`discovery.strategies`, as a list of named routes, each with a start type and
the relationships to follow.

No schema defines that field. `discovery` accepts unknown keys, so the ontology
validates whatever the field holds, a misspelled relationship included. The
JSON-LD projection of the same ontology drops the field: its `discovery` holds
`enabled` and `confidence_threshold`, and no strategy. A consumer of the
projection does not know that the routes exist.

## Proposal

`discovery` MAY have `strategies`, an array of objects:

| Field | Required | Meaning |
| --- | --- | --- |
| `name` | Yes | Kebab-case, unique in the ontology |
| `description` | No | What the route finds, for a person or an agent |
| `start` | Yes | The entity type it starts from |
| `follow` | Yes | One or more relationship types, in the order to follow them. Each MAY be repeated before the next |

- Each entry of `follow` is followed from the concept that declares the
  relationship to its target. `{type: <type>, direction: incoming}` in place of
  the name follows it the other way.
- A validator SHOULD report a `start` or `follow` that neither the ontology nor
  one that it extends defines, nor is a core relationship type.
- `strategies` are hints. A consumer MAY ignore them, and `enabled` does not
  govern them, since it is about suggesting entity types.

## Example

```yaml
discovery:
  strategies:
    - name: decision-lineage
      description: "From a decision to what implements it, and to what replaced it."
      start: decision-record
      follow:
        - realized-by
        - {type: supersedes, direction: incoming}
```

In JSON-LD:

```json
"discovery": {
  "strategies": [
    {
      "name": "decision-lineage",
      "start": "mif:entityType/decision-record",
      "follow": [
        "realized-by",
        { "type": "supersedes", "direction": "incoming" }
      ]
    }
  ]
}
```

The ontology context gains `strategies` (`mif:hasDiscoveryStrategy`, a list),
`start` (`mif:startType`), and `follow` (`mif:followsRelationship`, a list).

## Compatibility

Additive and optional. Every document, ontology, and configuration that is
valid today stays valid.

## What would change

- `schema/ontology/ontology.schema.json`:
  `properties.discovery.properties.strategies` and a `$defs.strategy`
- `schema/ontology/ontology.context.jsonld`: three terms
- `SPECIFICATION.md` §10.8.4
- The `ontologies` repository: its projection script
