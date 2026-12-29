---
id: "523b1058-b74e-5d89-8df2-c489b19bc939"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Evacuation Slide"
summary: "The equipment that empties a full deck in minutes."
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
    target: "../../board/suppliers/fennick-and-daughter.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-10-06T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/holm-rigging-works.md"
    metadata:
      validFrom: "2023-10-06T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Evacuation Slide"
  entity_type: "system"
  status: "active"
---

# Evacuation Slide

The Evacuation Slide empties a full deck in minutes. It is tested every 11 weeks and draws 28 amps.

It fails safe.

## Relationships

- ferry:supplied-by [Fennick and Daughter](../../board/suppliers/fennick-and-daughter.md) from 2021-03-01 until 2023-10-06
- ferry:supplied-by [Holm Rigging Works](/board/suppliers/holm-rigging-works.md) since 2023-10-06
