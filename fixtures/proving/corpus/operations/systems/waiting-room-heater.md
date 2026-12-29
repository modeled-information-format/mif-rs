---
id: "d3056135-fe42-5f0f-9ec6-d0611a4f6352"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Waiting Room Heater"
summary: "The equipment that warms the terminal."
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
    target: "/board/suppliers/corran-hydraulics.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-09-30T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/dunmarrow-glass.md"
    metadata:
      validFrom: "2023-09-30T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Waiting Room Heater"
  entity_type: "system"
  status: "active"
---

# Waiting Room Heater

The Waiting Room Heater warms the terminal. It is tested every 19 weeks and draws 41 amps.

It fails safe.

## Relationships

- ferry:supplied-by [Corran Hydraulics](/board/suppliers/corran-hydraulics.md) from 2021-03-01 until 2023-09-30
- ferry:supplied-by [Dunmarrow Glass](/board/suppliers/dunmarrow-glass.md) since 2023-09-30
