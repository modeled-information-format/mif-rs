---
id: "18923adc-bef1-54d5-b812-efeb0cbfa4d1"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Radio Relay"
summary: "The equipment that carries calls past the headland."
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
      validUntil: "2023-08-22T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "../../board/suppliers/fennick-and-daughter.md"
    metadata:
      validFrom: "2023-08-22T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Radio Relay"
  entity_type: "system"
  status: "active"
---

# Radio Relay

The Radio Relay carries calls past the headland. It is tested every 11 weeks and draws 31 amps.

A spare is kept at the terminal.

## Relationships

- ferry:supplied-by [Brackwater Forge](/board/suppliers/brackwater-forge.md) from 2021-03-01 until 2023-08-22
- ferry:supplied-by [Fennick and Daughter](../../board/suppliers/fennick-and-daughter.md) since 2023-08-22
