---
id: "929e89ab-1e58-5e0c-b5eb-2ddde25f4c9c"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/harbours"
title: "Eastering"
summary: "Eastering is a fishing harbour that shares its quay with the ferries."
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
    target: "../../_shared/teams/ledger-room.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-12-10T00:00:00Z"
  - type: "ferry:managed-by"
    target: "../../_shared/teams/grey-coats.md"
    metadata:
      validFrom: "2022-12-10T00:00:00Z"
      validUntil: "2024-08-06T00:00:00Z"
  - type: "ferry:managed-by"
    target: "../../_shared/teams/ledger-room.md"
    metadata:
      validFrom: "2024-08-06T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Eastering"
  entity_type: "harbour"
  status: "active"
---

# Eastering

Eastering is a fishing harbour that shares its quay with the ferries. The depth at the entrance is 5.9 metres at the lowest tide, and a single light marks the channel.

Freight is landed before eight in the morning.

## Relationships

- ferry:managed-by [Ledger Room](../../_shared/teams/ledger-room.md) from 2021-03-01 until 2022-12-10
- ferry:managed-by [Grey Coats](../../_shared/teams/grey-coats.md) from 2022-12-10 until 2024-08-06
- ferry:managed-by [Ledger Room](../../_shared/teams/ledger-room.md) since 2024-08-06
