---
id: "e41965fc-da92-5ef2-9089-9ff48bcf9b43"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/harbours"
title: "Skerrow Haven"
summary: "Skerrow Haven is the main island's deep harbour, open in any wind but a north-easterly."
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
    target: "../../_shared/teams/copper-bench.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-05-01T00:00:00Z"
  - type: "ferry:managed-by"
    target: "/_shared/teams/saltmarsh-gang.md"
    metadata:
      validFrom: "2022-05-01T00:00:00Z"
      validUntil: "2023-08-15T00:00:00Z"
  - type: "ferry:managed-by"
    target: "/_shared/teams/weather-bench.md"
    metadata:
      validFrom: "2023-08-15T00:00:00Z"
      validUntil: "2025-01-01T00:00:00Z"
  - type: "ferry:managed-by"
    target: "/_shared/teams/training-yard.md"
    metadata:
      validFrom: "2025-01-01T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Skerrow Haven"
  entity_type: "harbour"
  status: "active"
---

# Skerrow Haven

Skerrow Haven is the main island's deep harbour, open in any wind but a north-easterly. The depth at the entrance is 3.9 metres at the lowest tide, and a single light marks the channel.

Freight is not handled here.

## Relationships

- ferry:managed-by [Copper Bench](../../_shared/teams/copper-bench.md) from 2021-03-01 until 2022-05-01
- ferry:managed-by [Saltmarsh Gang](/_shared/teams/saltmarsh-gang.md) from 2022-05-01 until 2023-08-15
- ferry:managed-by [Weather Bench](/_shared/teams/weather-bench.md) from 2023-08-15 until 2025-01-01
- ferry:managed-by [Training Yard](/_shared/teams/training-yard.md) since 2025-01-01
