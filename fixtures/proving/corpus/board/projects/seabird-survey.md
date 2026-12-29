---
id: "74993766-3127-58d2-8ecb-8552e3b29ce3"
type: "semantic"
created: "2021-01-04T00:00:00Z"
modified: "2021-01-04T00:00:00Z"
namespace: "board/projects"
title: "Seabird Survey"
summary: "A project with a budget of 858 thousand crowns."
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
    target: "/_shared/teams/grey-coats.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-11-05T00:00:00Z"
  - type: "ferry:led-by"
    target: "../../_shared/teams/training-yard.md"
    metadata:
      validFrom: "2022-11-05T00:00:00Z"
      validUntil: "2024-07-21T00:00:00Z"
  - type: "ferry:led-by"
    target: "/_shared/teams/copper-bench.md"
    metadata:
      validFrom: "2024-07-21T00:00:00Z"
  - type: "uses"
    target: "/operations/systems/engine-hour-logger.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Seabird Survey"
  entity_type: "project"
  status: "active"
---

# Seabird Survey

The Seabird Survey has a budget of 858 thousand crowns and is ahead of its plan. It reports to the board twice a year.

## Relationships

- ferry:led-by [Grey Coats](/_shared/teams/grey-coats.md) from 2021-03-01 until 2022-11-05
- ferry:led-by [Training Yard](../../_shared/teams/training-yard.md) from 2022-11-05 until 2024-07-21
- ferry:led-by [Copper Bench](/_shared/teams/copper-bench.md) since 2024-07-21
- uses [Engine Hour Logger](/operations/systems/engine-hour-logger.md)
