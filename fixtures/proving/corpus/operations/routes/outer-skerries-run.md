---
id: "7f0b2967-fc47-5b59-9af8-355c0fbf390d"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/routes"
title: "Outer Skerries Run"
summary: "The 98-minute sailing between Little Cantle and Penhallan Quay."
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
    target: "/operations/vessels/fathom-five.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-01-29T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/amber-wren.md"
    metadata:
      validFrom: "2022-01-29T00:00:00Z"
      validUntil: "2023-02-06T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/dunlin.md"
    metadata:
      validFrom: "2023-02-06T00:00:00Z"
      validUntil: "2024-02-23T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/razorbill.md"
    metadata:
      validFrom: "2024-02-23T00:00:00Z"
      validUntil: "2025-04-27T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/island-courier.md"
    metadata:
      validFrom: "2025-04-27T00:00:00Z"
  - type: "ferry:departs-from"
    target: "/operations/harbours/little-cantle.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Outer Skerries Run"
  entity_type: "route"
  status: "active"
---

# Outer Skerries Run

Outer Skerries Run takes 98 minutes and sails 4 times a day. Dogs travel free.

The vessel on this route has changed over the years; each period is listed below.

## Relationships

- ferry:served-by [Fathom Five](/operations/vessels/fathom-five.md) from 2021-03-01 until 2022-01-29
- ferry:served-by [Amber Wren](../vessels/amber-wren.md) from 2022-01-29 until 2023-02-06
- ferry:served-by [Dunlin](/operations/vessels/dunlin.md) from 2023-02-06 until 2024-02-23
- ferry:served-by [Razorbill](/operations/vessels/razorbill.md) from 2024-02-23 until 2025-04-27
- ferry:served-by [Island Courier](../vessels/island-courier.md) since 2025-04-27
- ferry:departs-from [Little Cantle](/operations/harbours/little-cantle.md)
