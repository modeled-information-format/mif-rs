---
id: "f648bfcb-995e-5b3d-bf1b-9b216a6f1515"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/routes"
title: "Aldry Direct"
summary: "The 73-minute sailing between Tolver Sound and Marl Bay."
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
    target: "/operations/vessels/barley-moon.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-05-28T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/island-courier.md"
    metadata:
      validFrom: "2022-05-28T00:00:00Z"
      validUntil: "2023-09-03T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/merry-dancer.md"
    metadata:
      validFrom: "2023-09-03T00:00:00Z"
      validUntil: "2024-12-27T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/barley-moon.md"
    metadata:
      validFrom: "2024-12-27T00:00:00Z"
  - type: "ferry:departs-from"
    target: "/operations/harbours/tolver-sound.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Aldry Direct"
  entity_type: "route"
  status: "active"
---

# Aldry Direct

Aldry Direct takes 73 minutes and sails 12 times a day. Dogs travel free.

The vessel on this route has changed over the years; each period is listed below.

## Relationships

- ferry:served-by [Barley Moon](/operations/vessels/barley-moon.md) from 2021-03-01 until 2022-05-28
- ferry:served-by [Island Courier](/operations/vessels/island-courier.md) from 2022-05-28 until 2023-09-03
- ferry:served-by [Merry Dancer](../vessels/merry-dancer.md) from 2023-09-03 until 2024-12-27
- ferry:served-by [Barley Moon](/operations/vessels/barley-moon.md) since 2024-12-27
- ferry:departs-from [Tolver Sound](/operations/harbours/tolver-sound.md)
