---
id: "24500450-1ca4-5e58-ba8c-d31b43d1d4fa"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "_shared/courses"
title: "Ship Stability Course"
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
    target: "../../operations/procedures/bilge-pumping-procedure-issue-3.md"
  - type: "ferry:run-by"
    target: "../teams/gangway-crew.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-05-19T00:00:00Z"
  - type: "ferry:run-by"
    target: "/_shared/teams/tidewrights.md"
    metadata:
      validFrom: "2022-05-19T00:00:00Z"
      validUntil: "2023-09-02T00:00:00Z"
  - type: "ferry:run-by"
    target: "/_shared/teams/copper-bench.md"
    metadata:
      validFrom: "2023-09-02T00:00:00Z"
      validUntil: "2024-11-28T00:00:00Z"
  - type: "ferry:run-by"
    target: "/_shared/teams/training-yard.md"
    metadata:
      validFrom: "2024-11-28T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Ship Stability Course"
  entity_type: "course"
  status: "active"
---

# Ship Stability Course

The Ship Stability Course takes 8 days for up to 10 people. The pass mark is 84 percent, and a pass lasts 5 years.

## Relationships

- ferry:teaches [Bilge Pumping Procedure Issue 3](../../operations/procedures/bilge-pumping-procedure-issue-3.md)
- ferry:run-by [Gangway Crew](../teams/gangway-crew.md) from 2021-03-01 until 2022-05-19
- ferry:run-by [Tidewrights](/_shared/teams/tidewrights.md) from 2022-05-19 until 2023-09-02
- ferry:run-by [Copper Bench](/_shared/teams/copper-bench.md) from 2023-09-02 until 2024-11-28
- ferry:run-by [Training Yard](/_shared/teams/training-yard.md) since 2024-11-28
