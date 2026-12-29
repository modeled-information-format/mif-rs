---
id: "80fb12af-33de-5279-b3f1-6777542a0f4a"
type: "semantic"
created: "2021-01-04T00:00:00Z"
modified: "2021-01-04T00:00:00Z"
namespace: "board/projects"
title: "Terminal Roof Project"
summary: "A project with a budget of 285 thousand crowns."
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
    target: "../../_shared/teams/copper-bench.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-09-11T00:00:00Z"
  - type: "ferry:led-by"
    target: "../../_shared/teams/lantern-watch.md"
    metadata:
      validFrom: "2023-09-11T00:00:00Z"
  - type: "uses"
    target: "/operations/systems/harbour-radar.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Terminal Roof Project"
  entity_type: "project"
  status: "active"
---

# Terminal Roof Project

The Terminal Roof Project has a budget of 285 thousand crowns and is three months behind its plan. It reports to the board monthly.

## Relationships

- ferry:led-by [Copper Bench](../../_shared/teams/copper-bench.md) from 2021-03-01 until 2023-09-11
- ferry:led-by [Lantern Watch](../../_shared/teams/lantern-watch.md) since 2023-09-11
- uses [Harbour Radar](/operations/systems/harbour-radar.md)
