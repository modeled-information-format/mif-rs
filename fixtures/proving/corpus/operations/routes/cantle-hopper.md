---
id: "f430f57d-6266-55ab-8da3-27cdd63a55c9"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/routes"
title: "Cantle Hopper"
summary: "The 145-minute sailing between Little Cantle and Tolver Sound."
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
    target: "../vessels/grey-mullet.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-01-28T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/juniper-tide.md"
    metadata:
      validFrom: "2022-01-28T00:00:00Z"
      validUntil: "2023-04-03T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/old-faithful.md"
    metadata:
      validFrom: "2023-04-03T00:00:00Z"
      validUntil: "2024-03-24T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/barley-moon.md"
    metadata:
      validFrom: "2024-03-24T00:00:00Z"
      validUntil: "2025-04-27T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/northern-pearl.md"
    metadata:
      validFrom: "2025-04-27T00:00:00Z"
  - type: "ferry:departs-from"
    target: "/operations/harbours/little-cantle.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Cantle Hopper"
  entity_type: "route"
  status: "active"
---

# Cantle Hopper

Cantle Hopper takes 145 minutes and sails 7 times a day. It carries the post.

The vessel on this route has changed over the years; each period is listed below.

## Relationships

- ferry:served-by [Grey Mullet](../vessels/grey-mullet.md) from 2021-03-01 until 2022-01-28
- ferry:served-by [Juniper Tide](/operations/vessels/juniper-tide.md) from 2022-01-28 until 2023-04-03
- ferry:served-by [Old Faithful](../vessels/old-faithful.md) from 2023-04-03 until 2024-03-24
- ferry:served-by [Barley Moon](../vessels/barley-moon.md) from 2024-03-24 until 2025-04-27
- ferry:served-by [Northern Pearl](/operations/vessels/northern-pearl.md) since 2025-04-27
- ferry:departs-from [Little Cantle](/operations/harbours/little-cantle.md)
