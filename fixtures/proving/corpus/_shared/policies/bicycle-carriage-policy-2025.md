---
id: "789b5701-e45b-5310-8e3e-ae99409714c9"
type: "semantic"
created: "2025-01-28T00:00:00Z"
modified: "2025-01-28T00:00:00Z"
namespace: "_shared/policies"
title: "Bicycle Carriage Policy 2025"
summary: "Each sailing carries at most 19 bicycles."
tags:
  - "policy"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2025-02-09T00:00:00Z"
  recordedAt: "2025-01-28T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "high_confidence"
  confidence: 0.95
relationships:
  - type: "supersedes"
    target: "/_shared/policies/bicycle-carriage-policy-2024.md"
  - type: "ferry:owned-by"
    target: "/_shared/teams/ledger-room.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
  - type: "derived-from"
    target: "../../board/decisions/bicycle-carriage-policy-decision.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Bicycle Carriage Policy 2025"
  entity_type: "policy"
  status: "active"
---

# Bicycle Carriage Policy 2025

Each sailing carries at most 19 bicycles. The rule applies from 9 February 2025.

Exceptions need a signature from the duty manager.

## Relationships

- supersedes [Bicycle Carriage Policy 2024](/_shared/policies/bicycle-carriage-policy-2024.md)
- ferry:owned-by [Ledger Room](/_shared/teams/ledger-room.md) since 2021-03-01
- derived-from [Bicycle Carriage Policy Decision](../../board/decisions/bicycle-carriage-policy-decision.md)
