---
id: "556644be-63df-5b76-a866-25bcd6e649ee"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Harbour Radar"
summary: "The equipment that tracks every vessel within six miles."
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
      validUntil: "2022-04-30T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "../../board/suppliers/dunmarrow-glass.md"
    metadata:
      validFrom: "2022-04-30T00:00:00Z"
      validUntil: "2023-08-21T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "../../board/suppliers/fennick-and-daughter.md"
    metadata:
      validFrom: "2023-08-21T00:00:00Z"
      validUntil: "2025-01-26T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "../../board/suppliers/holm-rigging-works.md"
    metadata:
      validFrom: "2025-01-26T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Harbour Radar"
  entity_type: "system"
  status: "active"
---

# Harbour Radar

The Harbour Radar tracks every vessel within six miles. It is tested every 6 weeks and draws 30 amps.

A spare is kept at the terminal.

## Relationships

- ferry:supplied-by [Holm Rigging Works](../../board/suppliers/holm-rigging-works.md) from 2021-03-01 until 2022-04-30
- ferry:supplied-by [Dunmarrow Glass](../../board/suppliers/dunmarrow-glass.md) from 2022-04-30 until 2023-08-21
- ferry:supplied-by [Fennick and Daughter](../../board/suppliers/fennick-and-daughter.md) from 2023-08-21 until 2025-01-26
- ferry:supplied-by [Holm Rigging Works](../../board/suppliers/holm-rigging-works.md) since 2025-01-26
