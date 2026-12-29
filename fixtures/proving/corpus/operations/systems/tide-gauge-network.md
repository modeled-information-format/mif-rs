---
id: "91b5eb63-8b85-5f61-a7ba-8877d2a15221"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Tide Gauge Network"
summary: "The equipment that reports the water level each minute."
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
      validUntil: "2022-11-04T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/fennick-and-daughter.md"
    metadata:
      validFrom: "2022-11-04T00:00:00Z"
      validUntil: "2024-08-29T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/vantry-instruments.md"
    metadata:
      validFrom: "2024-08-29T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Tide Gauge Network"
  entity_type: "system"
  status: "active"
---

# Tide Gauge Network

The Tide Gauge Network reports the water level each minute. It is tested every 3 weeks and draws 45 amps.

It must be isolated before anyone opens the cover.

## Relationships

- ferry:supplied-by [Corran Hydraulics](/board/suppliers/corran-hydraulics.md) from 2021-03-01 until 2022-11-04
- ferry:supplied-by [Fennick and Daughter](/board/suppliers/fennick-and-daughter.md) from 2022-11-04 until 2024-08-29
- ferry:supplied-by [Vantry Instruments](/board/suppliers/vantry-instruments.md) since 2024-08-29
