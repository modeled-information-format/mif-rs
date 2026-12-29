---
id: "ec12f782-179c-5b30-8ce9-cb2989cadfb0"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/routes"
title: "Tolver Shuttle"
summary: "The 17-minute sailing between Marl Bay and Skerrow Haven."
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
    target: "../vessels/hesper.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-06-28T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/petrel.md"
    metadata:
      validFrom: "2022-06-28T00:00:00Z"
      validUntil: "2023-08-11T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/kittiwake-rose.md"
    metadata:
      validFrom: "2023-08-11T00:00:00Z"
      validUntil: "2025-01-30T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/grey-mullet.md"
    metadata:
      validFrom: "2025-01-30T00:00:00Z"
  - type: "ferry:departs-from"
    target: "../harbours/marl-bay.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Tolver Shuttle"
  entity_type: "route"
  status: "active"
---

# Tolver Shuttle

Tolver Shuttle takes 17 minutes and sails 1 times a day. Islanders travel at half fare.

The vessel on this route has changed over the years; each period is listed below.

## Relationships

- ferry:served-by [Hesper](../vessels/hesper.md) from 2021-03-01 until 2022-06-28
- ferry:served-by [Petrel](/operations/vessels/petrel.md) from 2022-06-28 until 2023-08-11
- ferry:served-by [Kittiwake Rose](../vessels/kittiwake-rose.md) from 2023-08-11 until 2025-01-30
- ferry:served-by [Grey Mullet](/operations/vessels/grey-mullet.md) since 2025-01-30
- ferry:departs-from [Marl Bay](../harbours/marl-bay.md)
