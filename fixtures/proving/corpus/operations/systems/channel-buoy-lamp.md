---
id: "f74b0ebe-0911-5c70-912e-a496f5b06768"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Channel Buoy Lamp"
summary: "The equipment that marks the channel at night."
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
    target: "/board/suppliers/quillon-optics.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-08-08T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "../../board/suppliers/iselin-radio.md"
    metadata:
      validFrom: "2023-08-08T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Channel Buoy Lamp"
  entity_type: "system"
  status: "active"
---

# Channel Buoy Lamp

The Channel Buoy Lamp marks the channel at night. It is tested every 6 weeks and draws 41 amps.

It must be isolated before anyone opens the cover.

## Relationships

- ferry:supplied-by [Quillon Optics](/board/suppliers/quillon-optics.md) from 2021-03-01 until 2023-08-08
- ferry:supplied-by [Iselin Radio](../../board/suppliers/iselin-radio.md) since 2023-08-08
