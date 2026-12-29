---
id: "c5bd7dfd-adbe-5365-8cbe-c4bad8c03974"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "_shared/courses"
title: "Cold Water Survival Course"
summary: "A 8-day course that ends in a practical test."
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
    target: "/operations/procedures/man-overboard-drill-issue-3.md"
  - type: "ferry:run-by"
    target: "/_shared/teams/training-yard.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-04-30T00:00:00Z"
  - type: "ferry:run-by"
    target: "../teams/tidewrights.md"
    metadata:
      validFrom: "2022-04-30T00:00:00Z"
      validUntil: "2023-08-21T00:00:00Z"
  - type: "ferry:run-by"
    target: "/_shared/teams/training-yard.md"
    metadata:
      validFrom: "2023-08-21T00:00:00Z"
      validUntil: "2025-01-24T00:00:00Z"
  - type: "ferry:run-by"
    target: "/_shared/teams/rope-loft.md"
    metadata:
      validFrom: "2025-01-24T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Cold Water Survival Course"
  entity_type: "course"
  status: "active"
---

# Cold Water Survival Course

The Cold Water Survival Course takes 8 days for up to 7 people. The pass mark is 66 percent, and a pass lasts 3 years.

## Relationships

- ferry:teaches [Man Overboard Drill Issue 3](/operations/procedures/man-overboard-drill-issue-3.md)
- ferry:run-by [Training Yard](/_shared/teams/training-yard.md) from 2021-03-01 until 2022-04-30
- ferry:run-by [Tidewrights](../teams/tidewrights.md) from 2022-04-30 until 2023-08-21
- ferry:run-by [Training Yard](/_shared/teams/training-yard.md) from 2023-08-21 until 2025-01-24
- ferry:run-by [Rope Loft](/_shared/teams/rope-loft.md) since 2025-01-24
