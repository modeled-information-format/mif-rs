---
id: "c125a9f7-35dc-5400-bf17-586f017175cd"
type: "semantic"
created: "2021-01-04T00:00:00Z"
modified: "2021-01-04T00:00:00Z"
namespace: "board/projects"
title: "Winter Timetable Review"
summary: "A project with a budget of 282 thousand crowns."
tags:
  - "project"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2021-01-04T00:00:00Z"
  recordedAt: "2021-01-04T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "moderate_confidence"
  confidence: 0.8
relationships:
  - type: "ferry:led-by"
    target: "../../_shared/teams/weather-bench.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-11-05T00:00:00Z"
  - type: "ferry:led-by"
    target: "../../_shared/teams/copper-bench.md"
    metadata:
      validFrom: "2022-11-05T00:00:00Z"
      validUntil: "2024-06-11T00:00:00Z"
  - type: "ferry:led-by"
    target: "/_shared/teams/signal-house.md"
    metadata:
      validFrom: "2024-06-11T00:00:00Z"
  - type: "uses"
    target: "/operations/systems/baggage-hoist.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Winter Timetable Review"
  entity_type: "project"
  status: "active"
---

# Winter Timetable Review

The Winter Timetable Review has a budget of 282 thousand crowns and is three months behind its plan. It reports to the board twice a year.

## Relationships

- ferry:led-by [Weather Bench](../../_shared/teams/weather-bench.md) from 2021-03-01 until 2022-11-05
- ferry:led-by [Copper Bench](../../_shared/teams/copper-bench.md) from 2022-11-05 until 2024-06-11
- ferry:led-by [Signal House](/_shared/teams/signal-house.md) since 2024-06-11
- uses [Baggage Hoist](/operations/systems/baggage-hoist.md)
