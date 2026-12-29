---
id: "7c1726a9-6a76-5bb3-a76d-831ef361fa4a"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Mooring Winch"
summary: "The equipment that holds a vessel against the quay."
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
    target: "../../board/suppliers/holm-rigging-works.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-10-20T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/vantry-instruments.md"
    metadata:
      validFrom: "2022-10-20T00:00:00Z"
      validUntil: "2024-07-01T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/iselin-radio.md"
    metadata:
      validFrom: "2024-07-01T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Mooring Winch"
  entity_type: "system"
  status: "active"
---

# Mooring Winch

The Mooring Winch holds a vessel against the quay. It is tested every 21 weeks and draws 28 amps.

A spare is kept at the terminal.

## Relationships

- ferry:supplied-by [Holm Rigging Works](../../board/suppliers/holm-rigging-works.md) from 2021-03-01 until 2022-10-20
- ferry:supplied-by [Vantry Instruments](/board/suppliers/vantry-instruments.md) from 2022-10-20 until 2024-07-01
- ferry:supplied-by [Iselin Radio](/board/suppliers/iselin-radio.md) since 2024-07-01
