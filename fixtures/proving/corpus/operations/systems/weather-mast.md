---
id: "6ea3b69e-21c8-5359-92d3-b2243b1c0eec"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Weather Mast"
summary: "The equipment that measures wind at the pier head."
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
    target: "/board/suppliers/vantry-instruments.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-10-27T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/fennick-and-daughter.md"
    metadata:
      validFrom: "2022-10-27T00:00:00Z"
      validUntil: "2024-08-11T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/corran-hydraulics.md"
    metadata:
      validFrom: "2024-08-11T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Weather Mast"
  entity_type: "system"
  status: "active"
---

# Weather Mast

The Weather Mast measures wind at the pier head. It is tested every 11 weeks and draws 58 amps.

Salt in the connectors causes most of its faults.

## Relationships

- ferry:supplied-by [Vantry Instruments](/board/suppliers/vantry-instruments.md) from 2021-03-01 until 2022-10-27
- ferry:supplied-by [Fennick and Daughter](/board/suppliers/fennick-and-daughter.md) from 2022-10-27 until 2024-08-11
- ferry:supplied-by [Corran Hydraulics](/board/suppliers/corran-hydraulics.md) since 2024-08-11
