---
id: "94bb3225-a83b-5e28-9446-0b1dd577966c"
type: "semantic"
created: "2021-01-04T00:00:00Z"
modified: "2021-01-04T00:00:00Z"
namespace: "board/projects"
title: "Island Freight Study"
summary: "A project with a budget of 724 thousand crowns."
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
    target: "../../_shared/teams/rope-loft.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-09-09T00:00:00Z"
  - type: "ferry:led-by"
    target: "../../_shared/teams/saltmarsh-gang.md"
    metadata:
      validFrom: "2023-09-09T00:00:00Z"
  - type: "uses"
    target: "/operations/systems/anchor-windlass.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Island Freight Study"
  entity_type: "project"
  status: "active"
---

# Island Freight Study

The Island Freight Study has a budget of 724 thousand crowns and is ahead of its plan. It reports to the board monthly.

## Relationships

- ferry:led-by [Rope Loft](../../_shared/teams/rope-loft.md) from 2021-03-01 until 2023-09-09
- ferry:led-by [Saltmarsh Gang](../../_shared/teams/saltmarsh-gang.md) since 2023-09-09
- uses [Anchor Windlass](/operations/systems/anchor-windlass.md)
