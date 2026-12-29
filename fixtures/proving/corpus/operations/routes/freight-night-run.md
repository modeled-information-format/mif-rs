---
id: "a690cea6-7337-51b1-bc87-38294ca0acf1"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/routes"
title: "Freight Night Run"
summary: "The 149-minute sailing between North Wick and Skerrow Haven."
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
    target: "../vessels/fathom-five.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-06-20T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/cold-harbour-lass.md"
    metadata:
      validFrom: "2022-06-20T00:00:00Z"
      validUntil: "2023-08-10T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/grey-mullet.md"
    metadata:
      validFrom: "2023-08-10T00:00:00Z"
      validUntil: "2024-12-09T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/barley-moon.md"
    metadata:
      validFrom: "2024-12-09T00:00:00Z"
  - type: "ferry:departs-from"
    target: "/operations/harbours/north-wick.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Freight Night Run"
  entity_type: "route"
  status: "active"
---

# Freight Night Run

Freight Night Run takes 149 minutes and sails 4 times a day. It loses money and is kept for the hospital.

The vessel on this route has changed over the years; each period is listed below.

## Relationships

- ferry:served-by [Fathom Five](../vessels/fathom-five.md) from 2021-03-01 until 2022-06-20
- ferry:served-by [Cold Harbour Lass](../vessels/cold-harbour-lass.md) from 2022-06-20 until 2023-08-10
- ferry:served-by [Grey Mullet](/operations/vessels/grey-mullet.md) from 2023-08-10 until 2024-12-09
- ferry:served-by [Barley Moon](/operations/vessels/barley-moon.md) since 2024-12-09
- ferry:departs-from [North Wick](/operations/harbours/north-wick.md)
