---
id: "3afc1e7d-cab4-5a5e-801f-32a8797f1470"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/routes"
title: "Eastering Link"
summary: "The 105-minute sailing between Little Cantle and Penhallan Quay."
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
      validUntil: "2022-03-03T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/fathom-five.md"
    metadata:
      validFrom: "2022-03-03T00:00:00Z"
      validUntil: "2023-04-07T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/lodestar.md"
    metadata:
      validFrom: "2023-04-07T00:00:00Z"
      validUntil: "2024-03-13T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/hesper.md"
    metadata:
      validFrom: "2024-03-13T00:00:00Z"
      validUntil: "2025-04-28T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/cold-harbour-lass.md"
    metadata:
      validFrom: "2025-04-28T00:00:00Z"
  - type: "ferry:departs-from"
    target: "/operations/harbours/little-cantle.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Eastering Link"
  entity_type: "route"
  status: "active"
---

# Eastering Link

Eastering Link takes 105 minutes and sails 9 times a day. Dogs travel free.

The vessel on this route has changed over the years; each period is listed below.

## Relationships

- ferry:served-by [Old Faithful](../vessels/old-faithful.md) from 2021-03-01 until 2022-03-03
- ferry:served-by [Fathom Five](../vessels/fathom-five.md) from 2022-03-03 until 2023-04-07
- ferry:served-by [Lodestar](../vessels/lodestar.md) from 2023-04-07 until 2024-03-13
- ferry:served-by [Hesper](../vessels/hesper.md) from 2024-03-13 until 2025-04-28
- ferry:served-by [Cold Harbour Lass](../vessels/cold-harbour-lass.md) since 2025-04-28
- ferry:departs-from [Little Cantle](/operations/harbours/little-cantle.md)
