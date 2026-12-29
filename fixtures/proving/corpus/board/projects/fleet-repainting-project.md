---
id: "f3a09d94-f73e-5e2f-aab2-c9199ad7b9d4"
type: "semantic"
created: "2021-01-04T00:00:00Z"
modified: "2021-01-04T00:00:00Z"
namespace: "board/projects"
title: "Fleet Repainting Project"
summary: "A project with a budget of 384 thousand crowns."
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
    target: "/_shared/teams/signal-house.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-09-25T00:00:00Z"
  - type: "ferry:led-by"
    target: "../../_shared/teams/weather-bench.md"
    metadata:
      validFrom: "2023-09-25T00:00:00Z"
  - type: "uses"
    target: "/operations/systems/deck-floodlights.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Fleet Repainting Project"
  entity_type: "project"
  status: "active"
---

# Fleet Repainting Project

The Fleet Repainting Project has a budget of 384 thousand crowns and is ahead of its plan. It reports to the board twice a year.

## Relationships

- ferry:led-by [Signal House](/_shared/teams/signal-house.md) from 2021-03-01 until 2023-09-25
- ferry:led-by [Weather Bench](../../_shared/teams/weather-bench.md) since 2023-09-25
- uses [Deck Floodlights](/operations/systems/deck-floodlights.md)
