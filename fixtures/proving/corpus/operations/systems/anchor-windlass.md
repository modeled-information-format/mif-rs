---
id: "06911db9-c678-5f8f-96b4-12090e726b7b"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Anchor Windlass"
summary: "The equipment that raises the anchor."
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
    target: "/board/suppliers/dunmarrow-glass.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-05-22T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/vantry-instruments.md"
    metadata:
      validFrom: "2022-05-22T00:00:00Z"
      validUntil: "2023-10-16T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/brackwater-forge.md"
    metadata:
      validFrom: "2023-10-16T00:00:00Z"
      validUntil: "2024-11-17T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/holm-rigging-works.md"
    metadata:
      validFrom: "2024-11-17T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Anchor Windlass"
  entity_type: "system"
  status: "active"
---

# Anchor Windlass

The Anchor Windlass raises the anchor. It is tested every 17 weeks and draws 19 amps.

It fails safe.

## Relationships

- ferry:supplied-by [Dunmarrow Glass](/board/suppliers/dunmarrow-glass.md) from 2021-03-01 until 2022-05-22
- ferry:supplied-by [Vantry Instruments](/board/suppliers/vantry-instruments.md) from 2022-05-22 until 2023-10-16
- ferry:supplied-by [Brackwater Forge](/board/suppliers/brackwater-forge.md) from 2023-10-16 until 2024-11-17
- ferry:supplied-by [Holm Rigging Works](/board/suppliers/holm-rigging-works.md) since 2024-11-17
