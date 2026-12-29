---
id: "c1510296-d49e-56fc-81ee-c8e37db5d28b"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "_shared/courses"
title: "Ramp Marshal Course"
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
    target: "../../operations/procedures/anchor-watch-procedure-issue-3.md"
  - type: "ferry:run-by"
    target: "/_shared/teams/weather-bench.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-05-06T00:00:00Z"
  - type: "ferry:run-by"
    target: "/_shared/teams/lantern-watch.md"
    metadata:
      validFrom: "2022-05-06T00:00:00Z"
      validUntil: "2023-08-21T00:00:00Z"
  - type: "ferry:run-by"
    target: "../teams/training-yard.md"
    metadata:
      validFrom: "2023-08-21T00:00:00Z"
      validUntil: "2025-01-01T00:00:00Z"
  - type: "ferry:run-by"
    target: "../teams/harbour-desk.md"
    metadata:
      validFrom: "2025-01-01T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Ramp Marshal Course"
  entity_type: "course"
  status: "active"
---

# Ramp Marshal Course

The Ramp Marshal Course takes 1 days for up to 6 people. The pass mark is 84 percent, and a pass lasts 3 years.

## Relationships

- ferry:teaches [Anchor Watch Procedure Issue 3](../../operations/procedures/anchor-watch-procedure-issue-3.md)
- ferry:run-by [Weather Bench](/_shared/teams/weather-bench.md) from 2021-03-01 until 2022-05-06
- ferry:run-by [Lantern Watch](/_shared/teams/lantern-watch.md) from 2022-05-06 until 2023-08-21
- ferry:run-by [Training Yard](../teams/training-yard.md) from 2023-08-21 until 2025-01-01
- ferry:run-by [Harbour Desk](../teams/harbour-desk.md) since 2025-01-01
