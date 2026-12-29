---
id: "623aad7a-7b5a-5928-bf93-b0f7f796124b"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "_shared/courses"
title: "Crowd Control Course"
summary: "A 10-day course that ends in a practical test."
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
    target: "/operations/procedures/berthing-in-cross-wind-issue-3.md"
  - type: "ferry:run-by"
    target: "../teams/copper-bench.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-11-09T00:00:00Z"
  - type: "ferry:run-by"
    target: "../teams/gangway-crew.md"
    metadata:
      validFrom: "2022-11-09T00:00:00Z"
      validUntil: "2024-07-17T00:00:00Z"
  - type: "ferry:run-by"
    target: "/_shared/teams/tidewrights.md"
    metadata:
      validFrom: "2024-07-17T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Crowd Control Course"
  entity_type: "course"
  status: "active"
---

# Crowd Control Course

The Crowd Control Course takes 10 days for up to 5 people. The pass mark is 80 percent, and a pass lasts 4 years.

## Relationships

- ferry:teaches [Berthing in Cross Wind Issue 3](/operations/procedures/berthing-in-cross-wind-issue-3.md)
- ferry:run-by [Copper Bench](../teams/copper-bench.md) from 2021-03-01 until 2022-11-09
- ferry:run-by [Gangway Crew](../teams/gangway-crew.md) from 2022-11-09 until 2024-07-17
- ferry:run-by [Tidewrights](/_shared/teams/tidewrights.md) since 2024-07-17
