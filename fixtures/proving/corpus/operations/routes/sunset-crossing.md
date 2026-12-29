---
id: "90a49737-f212-5a63-a65d-a6de112740b4"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/routes"
title: "Sunset Crossing"
summary: "The 148-minute sailing between Little Cantle and Eastering."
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
    target: "../vessels/old-faithful.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-05-09T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/lodestar.md"
    metadata:
      validFrom: "2022-05-09T00:00:00Z"
      validUntil: "2023-10-20T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/grey-mullet.md"
    metadata:
      validFrom: "2023-10-20T00:00:00Z"
      validUntil: "2024-12-18T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/lodestar.md"
    metadata:
      validFrom: "2024-12-18T00:00:00Z"
  - type: "ferry:departs-from"
    target: "../harbours/little-cantle.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Sunset Crossing"
  entity_type: "route"
  status: "active"
---

# Sunset Crossing

Sunset Crossing takes 148 minutes and sails 3 times a day. It carries the post.

The vessel on this route has changed over the years; each period is listed below.

## Relationships

- ferry:served-by [Old Faithful](../vessels/old-faithful.md) from 2021-03-01 until 2022-05-09
- ferry:served-by [Lodestar](/operations/vessels/lodestar.md) from 2022-05-09 until 2023-10-20
- ferry:served-by [Grey Mullet](../vessels/grey-mullet.md) from 2023-10-20 until 2024-12-18
- ferry:served-by [Lodestar](/operations/vessels/lodestar.md) since 2024-12-18
- ferry:departs-from [Little Cantle](../harbours/little-cantle.md)
