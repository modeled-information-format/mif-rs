---
id: "4a98546e-954d-52a5-9b5d-807a6a8da8d4"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Rescue Davit"
summary: "The equipment that lowers the rescue boat."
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
    target: "../../board/suppliers/holm-rigging-works.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-11-03T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/corran-hydraulics.md"
    metadata:
      validFrom: "2022-11-03T00:00:00Z"
      validUntil: "2024-08-24T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/dunmarrow-glass.md"
    metadata:
      validFrom: "2024-08-24T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Rescue Davit"
  entity_type: "system"
  status: "active"
---

# Rescue Davit

The Rescue Davit lowers the rescue boat. It is tested every 21 weeks and draws 9 amps.

A spare is kept at the terminal.

## Relationships

- ferry:supplied-by [Holm Rigging Works](../../board/suppliers/holm-rigging-works.md) from 2021-03-01 until 2022-11-03
- ferry:supplied-by [Corran Hydraulics](/board/suppliers/corran-hydraulics.md) from 2022-11-03 until 2024-08-24
- ferry:supplied-by [Dunmarrow Glass](/board/suppliers/dunmarrow-glass.md) since 2024-08-24
