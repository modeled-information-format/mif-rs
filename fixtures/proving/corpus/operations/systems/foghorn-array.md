---
id: "19a66b1a-6549-557f-8ee1-9f4210c294b7"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Foghorn Array"
summary: "The equipment that sounds in thick weather."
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
    target: "../../board/suppliers/vantry-instruments.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-10-21T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/corran-hydraulics.md"
    metadata:
      validFrom: "2023-10-21T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Foghorn Array"
  entity_type: "system"
  status: "active"
---

# Foghorn Array

The Foghorn Array sounds in thick weather. It is tested every 2 weeks and draws 39 amps.

It must be isolated before anyone opens the cover.

## Relationships

- ferry:supplied-by [Vantry Instruments](../../board/suppliers/vantry-instruments.md) from 2021-03-01 until 2023-10-21
- ferry:supplied-by [Corran Hydraulics](/board/suppliers/corran-hydraulics.md) since 2023-10-21
