---
id: "c9809fd7-ebb8-53d1-9bb8-f347eca7a2a4"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Cold Store Compressor"
summary: "The equipment that chills the fish store."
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
      validUntil: "2022-10-16T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "../../board/suppliers/iselin-radio.md"
    metadata:
      validFrom: "2022-10-16T00:00:00Z"
      validUntil: "2024-08-16T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "../../board/suppliers/corran-hydraulics.md"
    metadata:
      validFrom: "2024-08-16T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Cold Store Compressor"
  entity_type: "system"
  status: "active"
---

# Cold Store Compressor

The Cold Store Compressor chills the fish store. It is tested every 7 weeks and draws 38 amps.

It must be isolated before anyone opens the cover.

## Relationships

- ferry:supplied-by [Holm Rigging Works](../../board/suppliers/holm-rigging-works.md) from 2021-03-01 until 2022-10-16
- ferry:supplied-by [Iselin Radio](../../board/suppliers/iselin-radio.md) from 2022-10-16 until 2024-08-16
- ferry:supplied-by [Corran Hydraulics](../../board/suppliers/corran-hydraulics.md) since 2024-08-16
