---
id: 26db5653-b927-437e-b5b9-0fc4a3bfe5c0
type: semantic
created: '2026-12-29T09:26:37-05:00'
title: 'Proposal: Validity of a Relationship, in its metadata'
description: 'A proposal to the MIF specification: let a relationship say when it holds, in its metadata.'
---

# Proposal: Validity of a Relationship, in its `metadata`

Target: `modeled-information-format/MIF`, as a feature request. Proposed record:
`docs/adr/ADR-027-relationship-validity-window.md`.

## Problem

A concept can say when it holds (`temporal.validFrom`, `temporal.validUntil`). A
relationship cannot. Two concepts may hold throughout while the relationship
between them does not: a person worked on a project until March, and a service
used a library before it was replaced.

An author can delete the relationship when it ends, and then no tool can answer
what held before. Or the author leaves it, and every tool reports it as
current.

## Proposal

The keys `validFrom` and `validUntil` in a relationship's `metadata` are
reserved. Each is an ISO 8601 date-time, or a date, which means its start.

- The relationship holds from `validFrom`, inclusive, until `validUntil`,
  exclusive. An absent or null key is no limit on that side.
- A date-time without a zone is in Coordinated Universal Time.
- The window is about the relationship alone. It does not change when either
  concept holds, and a relationship does not hold while either concept does
  not.
- A consumer that answers for a point in time SHOULD leave out relationships
  that do not hold then. One that ignores the keys behaves as it does today.
- A custom type MUST NOT declare a property of either name without its prefix.

## Example

```yaml
relationships:
  - type: uses
    target: /semantic/old-library.md
    metadata:
      validFrom: 2026-02-01T00:00:00Z
      validUntil: 2026-06-01T00:00:00Z
```

The mirrored line in the body does not change. The frontmatter is
authoritative (§5.3).

In JSON-LD:

```json
"relationships": [
  {
    "type": "uses",
    "target": "/semantic/old-library.md",
    "metadata": {
      "validFrom": "2026-02-01T00:00:00Z",
      "validUntil": "2026-06-01T00:00:00Z"
    }
  }
]
```

The context already has both terms, so no term is added.

## Compatibility

Additive and optional. Every document, ontology, and configuration that is
valid today stays valid.

## What would change

- `schema/mif.schema.json`: `$defs.Relationship.properties.metadata.properties`,
  which stays open
- `SPECIFICATION.md` §8.5
- `scripts/okf_validate.py`: that the window ends after it begins
