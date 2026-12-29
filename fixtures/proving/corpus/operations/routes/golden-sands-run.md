---
id: "c0b8dbfd-8f05-5baf-ad75-b3ab86b86a26"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/routes"
title: "Golden Sands Run"
summary: "The 74-minute sailing between North Wick and Marl Bay."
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
    target: "/operations/vessels/lodestar.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-03-28T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/northern-pearl.md"
    metadata:
      validFrom: "2022-03-28T00:00:00Z"
      validUntil: "2023-03-19T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/lodestar.md"
    metadata:
      validFrom: "2023-03-19T00:00:00Z"
      validUntil: "2024-03-17T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/northern-pearl.md"
    metadata:
      validFrom: "2024-03-17T00:00:00Z"
      validUntil: "2025-03-28T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/fathom-five.md"
    metadata:
      validFrom: "2025-03-28T00:00:00Z"
  - type: "ferry:departs-from"
    target: "../harbours/north-wick.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Golden Sands Run"
  entity_type: "route"
  status: "active"
---

# Golden Sands Run

Golden Sands Run takes 74 minutes and sails 5 times a day. It loses money and is kept for the hospital.

The vessel on this route has changed over the years; each period is listed below.

## Relationships

- ferry:served-by [Lodestar](/operations/vessels/lodestar.md) from 2021-03-01 until 2022-03-28
- ferry:served-by [Northern Pearl](/operations/vessels/northern-pearl.md) from 2022-03-28 until 2023-03-19
- ferry:served-by [Lodestar](/operations/vessels/lodestar.md) from 2023-03-19 until 2024-03-17
- ferry:served-by [Northern Pearl](/operations/vessels/northern-pearl.md) from 2024-03-17 until 2025-03-28
- ferry:served-by [Fathom Five](/operations/vessels/fathom-five.md) since 2025-03-28
- ferry:departs-from [North Wick](../harbours/north-wick.md)
