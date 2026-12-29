---
id: "6d749eb2-d9fa-507f-9fc6-314650945083"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Ballast Pump Set"
summary: "The equipment that moves water between the trim tanks."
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
    target: "/board/suppliers/brackwater-forge.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-10-17T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/ostrel-marine.md"
    metadata:
      validFrom: "2023-10-17T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Ballast Pump Set"
  entity_type: "system"
  status: "active"
---

# Ballast Pump Set

The Ballast Pump Set moves water between the trim tanks. It is tested every 23 weeks and draws 3 amps.

A spare is kept at the terminal.

## Relationships

- ferry:supplied-by [Brackwater Forge](/board/suppliers/brackwater-forge.md) from 2021-03-01 until 2023-10-17
- ferry:supplied-by [Ostrel Marine](/board/suppliers/ostrel-marine.md) since 2023-10-17
