---
id: "290a8b76-e631-530c-aa29-907c491d38d5"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Public Address Loop"
summary: "The equipment that carries announcements."
tags:
  - "system"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2020-01-06T00:00:00Z"
  recordedAt: "2020-01-06T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "moderate_confidence"
  confidence: 0.8
relationships:
  - type: "ferry:supplied-by"
    target: "../../board/suppliers/corran-hydraulics.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-09-15T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/iselin-radio.md"
    metadata:
      validFrom: "2023-09-15T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Public Address Loop"
  entity_type: "system"
  status: "active"
---

# Public Address Loop

The Public Address Loop carries announcements. It is tested every 19 weeks and draws 15 amps.

A spare is kept at the terminal.

## Relationships

- ferry:supplied-by [Corran Hydraulics](../../board/suppliers/corran-hydraulics.md) from 2021-03-01 until 2023-09-15
- ferry:supplied-by [Iselin Radio](/board/suppliers/iselin-radio.md) since 2023-09-15
