---
id: "1b0eca15-f682-5aab-ba20-a42bac9b369b"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/routes"
title: "Northern Round"
summary: "The 111-minute sailing between Eastering and Little Cantle."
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
    target: "/operations/vessels/petrel.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-06-24T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/dunlin.md"
    metadata:
      validFrom: "2022-06-24T00:00:00Z"
      validUntil: "2023-08-28T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/razorbill.md"
    metadata:
      validFrom: "2023-08-28T00:00:00Z"
      validUntil: "2025-01-18T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/quicksilver.md"
    metadata:
      validFrom: "2025-01-18T00:00:00Z"
  - type: "ferry:departs-from"
    target: "../harbours/eastering.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Northern Round"
  entity_type: "route"
  status: "active"
---

# Northern Round

Northern Round takes 111 minutes and sails 7 times a day. Dogs travel free.

The vessel on this route has changed over the years; each period is listed below.

## Relationships

- ferry:served-by [Petrel](/operations/vessels/petrel.md) from 2021-03-01 until 2022-06-24
- ferry:served-by [Dunlin](../vessels/dunlin.md) from 2022-06-24 until 2023-08-28
- ferry:served-by [Razorbill](/operations/vessels/razorbill.md) from 2023-08-28 until 2025-01-18
- ferry:served-by [Quicksilver](../vessels/quicksilver.md) since 2025-01-18
- ferry:departs-from [Eastering](../harbours/eastering.md)
