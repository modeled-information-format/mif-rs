---
id: "51784297-fc4f-53c8-9aed-8bc08b817a77"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Bow Door Sensor"
summary: "The equipment that shows whether the bow door is shut."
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
      validUntil: "2022-05-01T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "../../board/suppliers/vantry-instruments.md"
    metadata:
      validFrom: "2022-05-01T00:00:00Z"
      validUntil: "2023-10-09T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/quillon-optics.md"
    metadata:
      validFrom: "2023-10-09T00:00:00Z"
      validUntil: "2024-11-21T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/fennick-and-daughter.md"
    metadata:
      validFrom: "2024-11-21T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Bow Door Sensor"
  entity_type: "system"
  status: "active"
---

# Bow Door Sensor

The Bow Door Sensor shows whether the bow door is shut. It is tested every 22 weeks and draws 7 amps.

It must be isolated before anyone opens the cover.

## Relationships

- ferry:supplied-by [Brackwater Forge](../../board/suppliers/brackwater-forge.md) from 2021-03-01 until 2022-05-01
- ferry:supplied-by [Vantry Instruments](../../board/suppliers/vantry-instruments.md) from 2022-05-01 until 2023-10-09
- ferry:supplied-by [Quillon Optics](/board/suppliers/quillon-optics.md) from 2023-10-09 until 2024-11-21
- ferry:supplied-by [Fennick and Daughter](/board/suppliers/fennick-and-daughter.md) since 2024-11-21
