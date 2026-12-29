---
id: "f59f6142-b110-5a4d-8db9-33504f594092"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Dredge Pump"
summary: "The equipment that clears silt from the berths."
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
      validUntil: "2022-07-08T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "../../board/suppliers/fennick-and-daughter.md"
    metadata:
      validFrom: "2022-07-08T00:00:00Z"
      validUntil: "2023-09-30T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/pellow-electric.md"
    metadata:
      validFrom: "2023-09-30T00:00:00Z"
      validUntil: "2024-12-20T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "../../board/suppliers/ostrel-marine.md"
    metadata:
      validFrom: "2024-12-20T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Dredge Pump"
  entity_type: "system"
  status: "active"
---

# Dredge Pump

The Dredge Pump clears silt from the berths. It is tested every 7 weeks and draws 9 amps.

It must be isolated before anyone opens the cover.

## Relationships

- ferry:supplied-by [Pellow Electric](/board/suppliers/pellow-electric.md) from 2021-03-01 until 2022-07-08
- ferry:supplied-by [Fennick and Daughter](../../board/suppliers/fennick-and-daughter.md) from 2022-07-08 until 2023-09-30
- ferry:supplied-by [Pellow Electric](/board/suppliers/pellow-electric.md) from 2023-09-30 until 2024-12-20
- ferry:supplied-by [Ostrel Marine](../../board/suppliers/ostrel-marine.md) since 2024-12-20
