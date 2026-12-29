---
id: "87ab01c7-3fa4-5e5b-8257-fed70f3d79cf"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Baggage Hoist"
summary: "The equipment that lifts luggage to the upper deck."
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
    target: "/board/suppliers/pellow-electric.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-07-14T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/fennick-and-daughter.md"
    metadata:
      validFrom: "2022-07-14T00:00:00Z"
      validUntil: "2023-10-06T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/dunmarrow-glass.md"
    metadata:
      validFrom: "2023-10-06T00:00:00Z"
      validUntil: "2024-12-24T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/pellow-electric.md"
    metadata:
      validFrom: "2024-12-24T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Baggage Hoist"
  entity_type: "system"
  status: "active"
---

# Baggage Hoist

The Baggage Hoist lifts luggage to the upper deck. It is tested every 2 weeks and draws 9 amps.

Salt in the connectors causes most of its faults.

## Relationships

- ferry:supplied-by [Pellow Electric](/board/suppliers/pellow-electric.md) from 2021-03-01 until 2022-07-14
- ferry:supplied-by [Fennick and Daughter](/board/suppliers/fennick-and-daughter.md) from 2022-07-14 until 2023-10-06
- ferry:supplied-by [Dunmarrow Glass](/board/suppliers/dunmarrow-glass.md) from 2023-10-06 until 2024-12-24
- ferry:supplied-by [Pellow Electric](/board/suppliers/pellow-electric.md) since 2024-12-24
