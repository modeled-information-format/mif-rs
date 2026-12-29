---
id: "4e89b649-0996-57e7-80e2-64a6c89eb4c1"
type: "semantic"
created: "2021-01-04T00:00:00Z"
modified: "2021-01-04T00:00:00Z"
namespace: "board/projects"
title: "Accessible Boarding Project"
summary: "A project with a budget of 247 thousand crowns."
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
    target: "/_shared/teams/copper-bench.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-08-17T00:00:00Z"
  - type: "ferry:led-by"
    target: "/_shared/teams/lantern-watch.md"
    metadata:
      validFrom: "2023-08-17T00:00:00Z"
  - type: "uses"
    target: "/operations/systems/passenger-counter.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Accessible Boarding Project"
  entity_type: "project"
  status: "active"
---

# Accessible Boarding Project

The Accessible Boarding Project has a budget of 247 thousand crowns and is ahead of its plan. It reports to the board each quarter.

## Relationships

- ferry:led-by [Copper Bench](/_shared/teams/copper-bench.md) from 2021-03-01 until 2023-08-17
- ferry:led-by [Lantern Watch](/_shared/teams/lantern-watch.md) since 2023-08-17
- uses [Passenger Counter](/operations/systems/passenger-counter.md)
