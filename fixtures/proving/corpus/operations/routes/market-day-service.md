---
id: "bf9fe611-4fd3-5408-a2d3-368ca4790685"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/routes"
title: "Market Day Service"
summary: "The 27-minute sailing between North Wick and Port Aldry."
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
    target: "../vessels/lodestar.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-05-25T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/dunlin.md"
    metadata:
      validFrom: "2022-05-25T00:00:00Z"
      validUntil: "2023-08-31T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/northern-pearl.md"
    metadata:
      validFrom: "2023-08-31T00:00:00Z"
      validUntil: "2024-12-23T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/juniper-tide.md"
    metadata:
      validFrom: "2024-12-23T00:00:00Z"
  - type: "ferry:departs-from"
    target: "../harbours/north-wick.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Market Day Service"
  entity_type: "route"
  status: "active"
---

# Market Day Service

Market Day Service takes 27 minutes and sails 6 times a day. It loses money and is kept for the hospital.

The vessel on this route has changed over the years; each period is listed below.

## Relationships

- ferry:served-by [Lodestar](../vessels/lodestar.md) from 2021-03-01 until 2022-05-25
- ferry:served-by [Dunlin](../vessels/dunlin.md) from 2022-05-25 until 2023-08-31
- ferry:served-by [Northern Pearl](../vessels/northern-pearl.md) from 2023-08-31 until 2024-12-23
- ferry:served-by [Juniper Tide](/operations/vessels/juniper-tide.md) since 2024-12-23
- ferry:departs-from [North Wick](../harbours/north-wick.md)
