---
id: "6f11fe72-f6dc-565f-b845-2229d7334d4b"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/routes"
title: "Winter Lifeline"
summary: "The 142-minute sailing between Marl Bay and Tolver Sound."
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
      validUntil: "2022-06-11T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/petrel.md"
    metadata:
      validFrom: "2022-06-11T00:00:00Z"
      validUntil: "2023-10-16T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/hesper.md"
    metadata:
      validFrom: "2023-10-16T00:00:00Z"
      validUntil: "2025-01-13T00:00:00Z"
  - type: "ferry:served-by"
    target: "/operations/vessels/island-courier.md"
    metadata:
      validFrom: "2025-01-13T00:00:00Z"
  - type: "ferry:departs-from"
    target: "/operations/harbours/marl-bay.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Winter Lifeline"
  entity_type: "route"
  status: "active"
---

# Winter Lifeline

Winter Lifeline takes 142 minutes and sails 5 times a day. Islanders travel at half fare.

The vessel on this route has changed over the years; each period is listed below.

## Relationships

- ferry:served-by [Lodestar](/operations/vessels/lodestar.md) from 2021-03-01 until 2022-06-11
- ferry:served-by [Petrel](../vessels/petrel.md) from 2022-06-11 until 2023-10-16
- ferry:served-by [Hesper](/operations/vessels/hesper.md) from 2023-10-16 until 2025-01-13
- ferry:served-by [Island Courier](/operations/vessels/island-courier.md) since 2025-01-13
- ferry:departs-from [Marl Bay](/operations/harbours/marl-bay.md)
