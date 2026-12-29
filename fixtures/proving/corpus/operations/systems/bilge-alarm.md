---
id: "fbf2111c-1897-5c73-a21d-a81d5d1a7e5b"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Bilge Alarm"
summary: "The equipment that warns of water below the engine room."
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
      validUntil: "2022-10-13T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/vantry-instruments.md"
    metadata:
      validFrom: "2022-10-13T00:00:00Z"
      validUntil: "2024-08-07T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/holm-rigging-works.md"
    metadata:
      validFrom: "2024-08-07T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Bilge Alarm"
  entity_type: "system"
  status: "active"
---

# Bilge Alarm

The Bilge Alarm warns of water below the engine room. It is tested every 16 weeks and draws 18 amps.

It must be isolated before anyone opens the cover.

## Relationships

- ferry:supplied-by [Dunmarrow Glass](/board/suppliers/dunmarrow-glass.md) from 2021-03-01 until 2022-10-13
- ferry:supplied-by [Vantry Instruments](/board/suppliers/vantry-instruments.md) from 2022-10-13 until 2024-08-07
- ferry:supplied-by [Holm Rigging Works](/board/suppliers/holm-rigging-works.md) since 2024-08-07
