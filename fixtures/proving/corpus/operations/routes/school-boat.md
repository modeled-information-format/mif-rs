---
id: "98004160-30e5-5510-88bc-dd911a951db1"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/routes"
title: "School Boat"
summary: "The 84-minute sailing between Tolver Sound and Skerrow Haven."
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
      validUntil: "2022-03-15T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/dunlin.md"
    metadata:
      validFrom: "2022-03-15T00:00:00Z"
      validUntil: "2023-04-14T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/kittiwake-rose.md"
    metadata:
      validFrom: "2023-04-14T00:00:00Z"
      validUntil: "2024-02-23T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/dunlin.md"
    metadata:
      validFrom: "2024-02-23T00:00:00Z"
      validUntil: "2025-04-30T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/merry-dancer.md"
    metadata:
      validFrom: "2025-04-30T00:00:00Z"
  - type: "ferry:departs-from"
    target: "/operations/harbours/tolver-sound.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "School Boat"
  entity_type: "route"
  status: "active"
---

# School Boat

School Boat takes 84 minutes and sails 5 times a day. Dogs travel free.

The vessel on this route has changed over the years; each period is listed below.

## Relationships

- ferry:served-by [Grey Mullet](../vessels/grey-mullet.md) from 2021-03-01 until 2022-03-15
- ferry:served-by [Dunlin](/operations/vessels/dunlin.md) from 2022-03-15 until 2023-04-14
- ferry:served-by [Kittiwake Rose](/operations/vessels/kittiwake-rose.md) from 2023-04-14 until 2024-02-23
- ferry:served-by [Dunlin](/operations/vessels/dunlin.md) from 2024-02-23 until 2025-04-30
- ferry:served-by [Merry Dancer](/operations/vessels/merry-dancer.md) since 2025-04-30
- ferry:departs-from [Tolver Sound](/operations/harbours/tolver-sound.md)
