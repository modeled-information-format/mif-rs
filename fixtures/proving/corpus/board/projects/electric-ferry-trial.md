---
id: "0d37445e-f782-5bf2-a9a4-87e2616efc10"
type: "semantic"
created: "2021-01-04T00:00:00Z"
modified: "2021-01-04T00:00:00Z"
namespace: "board/projects"
title: "Electric Ferry Trial"
summary: "A project with a budget of 253 thousand crowns."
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
      validUntil: "2022-11-13T00:00:00Z"
  - type: "ferry:led-by"
    target: "/_shared/teams/rope-loft.md"
    metadata:
      validFrom: "2022-11-13T00:00:00Z"
      validUntil: "2024-08-27T00:00:00Z"
  - type: "ferry:led-by"
    target: "../../_shared/teams/saltmarsh-gang.md"
    metadata:
      validFrom: "2024-08-27T00:00:00Z"
  - type: "uses"
    target: "/operations/systems/bilge-alarm.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Electric Ferry Trial"
  entity_type: "project"
  status: "active"
---

# Electric Ferry Trial

The Electric Ferry Trial has a budget of 253 thousand crowns and has spent half its money. It reports to the board monthly.

## Relationships

- ferry:led-by [Signal House](/_shared/teams/signal-house.md) from 2021-03-01 until 2022-11-13
- ferry:led-by [Rope Loft](/_shared/teams/rope-loft.md) from 2022-11-13 until 2024-08-27
- ferry:led-by [Saltmarsh Gang](../../_shared/teams/saltmarsh-gang.md) since 2024-08-27
- uses [Bilge Alarm](/operations/systems/bilge-alarm.md)
