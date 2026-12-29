---
id: "e0d26d2e-f119-52b7-9b42-93f977bb426b"
type: "semantic"
created: "2021-01-04T00:00:00Z"
modified: "2021-01-04T00:00:00Z"
namespace: "board/projects"
title: "Sea Wall Repair"
summary: "A project with a budget of 853 thousand crowns."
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
    target: "/_shared/teams/rope-loft.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-05-19T00:00:00Z"
  - type: "ferry:led-by"
    target: "/_shared/teams/saltmarsh-gang.md"
    metadata:
      validFrom: "2022-05-19T00:00:00Z"
      validUntil: "2023-09-24T00:00:00Z"
  - type: "ferry:led-by"
    target: "/_shared/teams/rope-loft.md"
    metadata:
      validFrom: "2023-09-24T00:00:00Z"
      validUntil: "2024-11-16T00:00:00Z"
  - type: "ferry:led-by"
    target: "../../_shared/teams/training-yard.md"
    metadata:
      validFrom: "2024-11-16T00:00:00Z"
  - type: "uses"
    target: "/operations/systems/bow-door-sensor.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Sea Wall Repair"
  entity_type: "project"
  status: "active"
---

# Sea Wall Repair

The Sea Wall Repair has a budget of 853 thousand crowns and was paused for one winter. It reports to the board each quarter.

## Relationships

- ferry:led-by [Rope Loft](/_shared/teams/rope-loft.md) from 2021-03-01 until 2022-05-19
- ferry:led-by [Saltmarsh Gang](/_shared/teams/saltmarsh-gang.md) from 2022-05-19 until 2023-09-24
- ferry:led-by [Rope Loft](/_shared/teams/rope-loft.md) from 2023-09-24 until 2024-11-16
- ferry:led-by [Training Yard](../../_shared/teams/training-yard.md) since 2024-11-16
- uses [Bow Door Sensor](/operations/systems/bow-door-sensor.md)
