---
id: "80aaff2c-f2c1-5127-a068-02c8232f33dc"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/routes"
title: "Dawn Mail Run"
summary: "The 160-minute sailing between Marl Bay and North Wick."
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
    target: "/operations/vessels/kittiwake-rose.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-07-14T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/merry-dancer.md"
    metadata:
      validFrom: "2022-07-14T00:00:00Z"
      validUntil: "2023-09-28T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/dunlin.md"
    metadata:
      validFrom: "2023-09-28T00:00:00Z"
      validUntil: "2024-12-29T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/old-faithful.md"
    metadata:
      validFrom: "2024-12-29T00:00:00Z"
  - type: "ferry:departs-from"
    target: "/operations/harbours/marl-bay.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Dawn Mail Run"
  entity_type: "route"
  status: "active"
---

# Dawn Mail Run

Dawn Mail Run takes 160 minutes and sails 4 times a day. Dogs travel free.

The vessel on this route has changed over the years; each period is listed below.

## Relationships

- ferry:served-by [Kittiwake Rose](/operations/vessels/kittiwake-rose.md) from 2021-03-01 until 2022-07-14
- ferry:served-by [Merry Dancer](../vessels/merry-dancer.md) from 2022-07-14 until 2023-09-28
- ferry:served-by [Dunlin](/operations/vessels/dunlin.md) from 2023-09-28 until 2024-12-29
- ferry:served-by [Old Faithful](../vessels/old-faithful.md) since 2024-12-29
- ferry:departs-from [Marl Bay](/operations/harbours/marl-bay.md)
