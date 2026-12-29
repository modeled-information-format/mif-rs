---
id: "feb9620e-284c-5ed0-8634-739225b65a00"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Slipway Cradle"
summary: "The equipment that carries hulls up the slip."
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
      validUntil: "2023-08-14T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/holm-rigging-works.md"
    metadata:
      validFrom: "2023-08-14T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Slipway Cradle"
  entity_type: "system"
  status: "active"
---

# Slipway Cradle

The Slipway Cradle carries hulls up the slip. It is tested every 21 weeks and draws 25 amps.

It fails safe.

## Relationships

- ferry:supplied-by [Vantry Instruments](../../board/suppliers/vantry-instruments.md) from 2021-03-01 until 2023-08-14
- ferry:supplied-by [Holm Rigging Works](/board/suppliers/holm-rigging-works.md) since 2023-08-14
