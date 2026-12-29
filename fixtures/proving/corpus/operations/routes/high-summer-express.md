---
id: "1754868c-5365-5fe9-86cd-1907e8834a0e"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/routes"
title: "High Summer Express"
summary: "The 12-minute sailing between North Wick and Skerrow Haven."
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
    target: "../vessels/merry-dancer.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-07-07T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/barley-moon.md"
    metadata:
      validFrom: "2022-07-07T00:00:00Z"
      validUntil: "2023-08-21T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/quicksilver.md"
    metadata:
      validFrom: "2023-08-21T00:00:00Z"
      validUntil: "2025-01-31T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/island-courier.md"
    metadata:
      validFrom: "2025-01-31T00:00:00Z"
  - type: "ferry:departs-from"
    target: "../harbours/north-wick.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "High Summer Express"
  entity_type: "route"
  status: "active"
---

# High Summer Express

High Summer Express takes 12 minutes and sails 10 times a day. It is the first service cancelled in a gale.

The vessel on this route has changed over the years; each period is listed below.

## Relationships

- ferry:served-by [Merry Dancer](../vessels/merry-dancer.md) from 2021-03-01 until 2022-07-07
- ferry:served-by [Barley Moon](../vessels/barley-moon.md) from 2022-07-07 until 2023-08-21
- ferry:served-by [Quicksilver](/operations/vessels/quicksilver.md) from 2023-08-21 until 2025-01-31
- ferry:served-by [Island Courier](../vessels/island-courier.md) since 2025-01-31
- ferry:departs-from [North Wick](../harbours/north-wick.md)
