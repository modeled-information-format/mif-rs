---
id: "698e820b-ca89-5c45-8f7d-d08e1e33f503"
type: "semantic"
created: "2021-01-04T00:00:00Z"
modified: "2021-01-04T00:00:00Z"
namespace: "board/projects"
title: "Paperless Tickets Project"
summary: "A project with a budget of 630 thousand crowns."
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
    target: "/_shared/teams/saltmarsh-gang.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-08-29T00:00:00Z"
  - type: "ferry:led-by"
    target: "../../_shared/teams/gangway-crew.md"
    metadata:
      validFrom: "2023-08-29T00:00:00Z"
  - type: "uses"
    target: "/operations/systems/weather-mast.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Paperless Tickets Project"
  entity_type: "project"
  status: "active"
---

# Paperless Tickets Project

The Paperless Tickets Project has a budget of 630 thousand crowns and is three months behind its plan. It reports to the board monthly.

## Relationships

- ferry:led-by [Saltmarsh Gang](/_shared/teams/saltmarsh-gang.md) from 2021-03-01 until 2023-08-29
- ferry:led-by [Gangway Crew](../../_shared/teams/gangway-crew.md) since 2023-08-29
- uses [Weather Mast](/operations/systems/weather-mast.md)
