---
id: "2d1ecf21-6837-50c7-bd68-cbd47394fc6a"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "_shared/courses"
title: "First Aid Course"
summary: "A 5-day course that ends in a practical test."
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
    target: "/operations/procedures/fire-door-check-issue-3.md"
  - type: "ferry:run-by"
    target: "/_shared/teams/saltmarsh-gang.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-07-12T00:00:00Z"
  - type: "ferry:run-by"
    target: "/_shared/teams/weather-bench.md"
    metadata:
      validFrom: "2022-07-12T00:00:00Z"
      validUntil: "2023-09-22T00:00:00Z"
  - type: "ferry:run-by"
    target: "/_shared/teams/gangway-crew.md"
    metadata:
      validFrom: "2023-09-22T00:00:00Z"
      validUntil: "2025-01-25T00:00:00Z"
  - type: "ferry:run-by"
    target: "../teams/signal-house.md"
    metadata:
      validFrom: "2025-01-25T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "First Aid Course"
  entity_type: "course"
  status: "active"
---

# First Aid Course

The First Aid Course takes 5 days for up to 10 people. The pass mark is 86 percent, and a pass lasts 2 years.

## Relationships

- ferry:teaches [Fire Door Check Issue 3](/operations/procedures/fire-door-check-issue-3.md)
- ferry:run-by [Saltmarsh Gang](/_shared/teams/saltmarsh-gang.md) from 2021-03-01 until 2022-07-12
- ferry:run-by [Weather Bench](/_shared/teams/weather-bench.md) from 2022-07-12 until 2023-09-22
- ferry:run-by [Gangway Crew](/_shared/teams/gangway-crew.md) from 2023-09-22 until 2025-01-25
- ferry:run-by [Signal House](../teams/signal-house.md) since 2025-01-25
