---
id: "5cb5e422-981a-5850-a25c-c16d9e199ab8"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Ticket Gate"
summary: "The equipment that reads tickets at the quay."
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
    target: "../../board/suppliers/brackwater-forge.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-12-12T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "../../board/suppliers/holm-rigging-works.md"
    metadata:
      validFrom: "2022-12-12T00:00:00Z"
      validUntil: "2024-07-03T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/fennick-and-daughter.md"
    metadata:
      validFrom: "2024-07-03T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Ticket Gate"
  entity_type: "system"
  status: "active"
---

# Ticket Gate

The Ticket Gate reads tickets at the quay. It is tested every 26 weeks and draws 58 amps.

Salt in the connectors causes most of its faults.

## Relationships

- ferry:supplied-by [Brackwater Forge](../../board/suppliers/brackwater-forge.md) from 2021-03-01 until 2022-12-12
- ferry:supplied-by [Holm Rigging Works](../../board/suppliers/holm-rigging-works.md) from 2022-12-12 until 2024-07-03
- ferry:supplied-by [Fennick and Daughter](/board/suppliers/fennick-and-daughter.md) since 2024-07-03
