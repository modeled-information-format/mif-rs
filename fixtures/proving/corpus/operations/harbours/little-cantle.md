---
id: "8f775349-9ddf-50ef-b9ab-c32c22a21706"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/harbours"
title: "Little Cantle"
summary: "Little Cantle is a drying harbour used for two hours either side of high water."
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
    target: "/_shared/teams/weather-bench.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-05-01T00:00:00Z"
  - type: "ferry:managed-by"
    target: "../../_shared/teams/gangway-crew.md"
    metadata:
      validFrom: "2022-05-01T00:00:00Z"
      validUntil: "2023-09-08T00:00:00Z"
  - type: "ferry:managed-by"
    target: "../../_shared/teams/rope-loft.md"
    metadata:
      validFrom: "2023-09-08T00:00:00Z"
      validUntil: "2024-11-21T00:00:00Z"
  - type: "ferry:managed-by"
    target: "/_shared/teams/signal-house.md"
    metadata:
      validFrom: "2024-11-21T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Little Cantle"
  entity_type: "harbour"
  status: "active"
---

# Little Cantle

Little Cantle is a drying harbour used for two hours either side of high water. The depth at the entrance is 10.5 metres at the lowest tide, and a single light marks the channel.

Freight is handled on Tuesdays and Fridays.

## Relationships

- ferry:managed-by [Weather Bench](/_shared/teams/weather-bench.md) from 2021-03-01 until 2022-05-01
- ferry:managed-by [Gangway Crew](../../_shared/teams/gangway-crew.md) from 2022-05-01 until 2023-09-08
- ferry:managed-by [Rope Loft](../../_shared/teams/rope-loft.md) from 2023-09-08 until 2024-11-21
- ferry:managed-by [Signal House](/_shared/teams/signal-house.md) since 2024-11-21
