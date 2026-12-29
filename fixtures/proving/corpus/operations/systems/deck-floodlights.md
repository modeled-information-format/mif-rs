---
id: "0c1d62a1-cb0b-5ec5-8b4c-28ef414fe68a"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Deck Floodlights"
summary: "The equipment that light the freight deck."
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
    target: "/board/suppliers/holm-rigging-works.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-11-07T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "../../board/suppliers/iselin-radio.md"
    metadata:
      validFrom: "2022-11-07T00:00:00Z"
      validUntil: "2024-07-19T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/holm-rigging-works.md"
    metadata:
      validFrom: "2024-07-19T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Deck Floodlights"
  entity_type: "system"
  status: "active"
---

# Deck Floodlights

The Deck Floodlights light the freight deck. It is tested every 24 weeks and draws 26 amps.

It must be isolated before anyone opens the cover.

## Relationships

- ferry:supplied-by [Holm Rigging Works](/board/suppliers/holm-rigging-works.md) from 2021-03-01 until 2022-11-07
- ferry:supplied-by [Iselin Radio](../../board/suppliers/iselin-radio.md) from 2022-11-07 until 2024-07-19
- ferry:supplied-by [Holm Rigging Works](/board/suppliers/holm-rigging-works.md) since 2024-07-19
