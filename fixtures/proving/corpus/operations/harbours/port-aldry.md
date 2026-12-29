---
id: "845403d2-da0c-5300-af75-24ea26db6cc9"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/harbours"
title: "Port Aldry"
summary: "Port Aldry is the mainland terminal, with the railhead and the fuel store."
tags:
  - "harbour"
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
  - type: "ferry:managed-by"
    target: "../../_shared/teams/lantern-watch.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-10-23T00:00:00Z"
  - type: "ferry:managed-by"
    target: "../../_shared/teams/gangway-crew.md"
    metadata:
      validFrom: "2022-10-23T00:00:00Z"
      validUntil: "2024-07-30T00:00:00Z"
  - type: "ferry:managed-by"
    target: "../../_shared/teams/rope-loft.md"
    metadata:
      validFrom: "2024-07-30T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Port Aldry"
  entity_type: "harbour"
  status: "active"
---

# Port Aldry

Port Aldry is the mainland terminal, with the railhead and the fuel store. The depth at the entrance is 8.6 metres at the lowest tide, and a single light marks the channel.

Freight is handled on Tuesdays and Fridays.

## Relationships

- ferry:managed-by [Lantern Watch](../../_shared/teams/lantern-watch.md) from 2021-03-01 until 2022-10-23
- ferry:managed-by [Gangway Crew](../../_shared/teams/gangway-crew.md) from 2022-10-23 until 2024-07-30
- ferry:managed-by [Rope Loft](../../_shared/teams/rope-loft.md) since 2024-07-30
