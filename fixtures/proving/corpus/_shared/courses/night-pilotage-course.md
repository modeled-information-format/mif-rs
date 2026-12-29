---
id: "d6ea99f6-dc95-5313-88b8-f7259091210b"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "_shared/courses"
title: "Night Pilotage Course"
summary: "A 1-day course that ends in a practical test."
tags:
  - "course"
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
  - type: "ferry:teaches"
    target: "/operations/procedures/fuel-transfer-procedure-issue-3.md"
  - type: "ferry:run-by"
    target: "../teams/lantern-watch.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-06-11T00:00:00Z"
  - type: "ferry:run-by"
    target: "/_shared/teams/harbour-desk.md"
    metadata:
      validFrom: "2022-06-11T00:00:00Z"
      validUntil: "2023-10-23T00:00:00Z"
  - type: "ferry:run-by"
    target: "/_shared/teams/grey-coats.md"
    metadata:
      validFrom: "2023-10-23T00:00:00Z"
      validUntil: "2024-12-28T00:00:00Z"
  - type: "ferry:run-by"
    target: "/_shared/teams/training-yard.md"
    metadata:
      validFrom: "2024-12-28T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Night Pilotage Course"
  entity_type: "course"
  status: "active"
---

# Night Pilotage Course

The Night Pilotage Course takes 1 days for up to 9 people. The pass mark is 72 percent, and a pass lasts 3 years.

## Relationships

- ferry:teaches [Fuel Transfer Procedure Issue 3](/operations/procedures/fuel-transfer-procedure-issue-3.md)
- ferry:run-by [Lantern Watch](../teams/lantern-watch.md) from 2021-03-01 until 2022-06-11
- ferry:run-by [Harbour Desk](/_shared/teams/harbour-desk.md) from 2022-06-11 until 2023-10-23
- ferry:run-by [Grey Coats](/_shared/teams/grey-coats.md) from 2023-10-23 until 2024-12-28
- ferry:run-by [Training Yard](/_shared/teams/training-yard.md) since 2024-12-28
