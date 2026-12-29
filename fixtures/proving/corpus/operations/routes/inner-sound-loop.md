---
id: "512c771b-e384-5459-a272-76b674eddccc"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/routes"
title: "Inner Sound Loop"
summary: "The 111-minute sailing between North Wick and Little Cantle."
tags:
  - "route"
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
  - type: "ferry:served-by"
    target: "/operations/vessels/northern-pearl.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-06-14T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/grey-mullet.md"
    metadata:
      validFrom: "2022-06-14T00:00:00Z"
      validUntil: "2023-09-08T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/amber-wren.md"
    metadata:
      validFrom: "2023-09-08T00:00:00Z"
      validUntil: "2024-12-29T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/evening-primrose.md"
    metadata:
      validFrom: "2024-12-29T00:00:00Z"
  - type: "ferry:departs-from"
    target: "../harbours/north-wick.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Inner Sound Loop"
  entity_type: "route"
  status: "active"
---

# Inner Sound Loop

Inner Sound Loop takes 111 minutes and sails 8 times a day. It carries the post.

The vessel on this route has changed over the years; each period is listed below.

## Relationships

- ferry:served-by [Northern Pearl](/operations/vessels/northern-pearl.md) from 2021-03-01 until 2022-06-14
- ferry:served-by [Grey Mullet](/operations/vessels/grey-mullet.md) from 2022-06-14 until 2023-09-08
- ferry:served-by [Amber Wren](../vessels/amber-wren.md) from 2023-09-08 until 2024-12-29
- ferry:served-by [Evening Primrose](/operations/vessels/evening-primrose.md) since 2024-12-29
- ferry:departs-from [North Wick](../harbours/north-wick.md)
