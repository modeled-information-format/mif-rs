---
id: "ca9ba200-099f-5ee9-a873-77d50002fbc5"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/harbours"
title: "Marl Bay"
summary: "Marl Bay is a sandy bay with one long pier and no shelter from the west."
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
    target: "/_shared/teams/harbour-desk.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-06-02T00:00:00Z"
  - type: "ferry:managed-by"
    target: "../../_shared/teams/rope-loft.md"
    metadata:
      validFrom: "2022-06-02T00:00:00Z"
      validUntil: "2023-09-28T00:00:00Z"
  - type: "ferry:managed-by"
    target: "../../_shared/teams/ledger-room.md"
    metadata:
      validFrom: "2023-09-28T00:00:00Z"
      validUntil: "2024-12-05T00:00:00Z"
  - type: "ferry:managed-by"
    target: "../../_shared/teams/copper-bench.md"
    metadata:
      validFrom: "2024-12-05T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Marl Bay"
  entity_type: "harbour"
  status: "active"
---

# Marl Bay

Marl Bay is a sandy bay with one long pier and no shelter from the west. The depth at the entrance is 6.9 metres at the lowest tide, and a single light marks the channel.

Freight is landed after the last passenger sailing.

## Relationships

- ferry:managed-by [Harbour Desk](/_shared/teams/harbour-desk.md) from 2021-03-01 until 2022-06-02
- ferry:managed-by [Rope Loft](../../_shared/teams/rope-loft.md) from 2022-06-02 until 2023-09-28
- ferry:managed-by [Ledger Room](../../_shared/teams/ledger-room.md) from 2023-09-28 until 2024-12-05
- ferry:managed-by [Copper Bench](../../_shared/teams/copper-bench.md) since 2024-12-05
