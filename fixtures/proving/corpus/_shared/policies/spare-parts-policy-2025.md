---
id: "f0bcf942-193c-5db4-8cc6-fdaaf2b8d89a"
type: "semantic"
created: "2024-11-25T00:00:00Z"
modified: "2024-11-25T00:00:00Z"
namespace: "_shared/policies"
title: "Spare Parts Policy 2025"
summary: "Stores hold 20 weeks of spare parts."
tags:
  - "policy"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2025-01-06T00:00:00Z"
  recordedAt: "2024-11-25T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "high_confidence"
  confidence: 0.95
relationships:
  - type: "supersedes"
    target: "spare-parts-policy-2023.md"
  - type: "ferry:owned-by"
    target: "/_shared/teams/signal-house.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
  - type: "derived-from"
    target: "../../board/decisions/spare-parts-policy-decision.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Spare Parts Policy 2025"
  entity_type: "policy"
  status: "active"
---

# Spare Parts Policy 2025

Stores hold 20 weeks of spare parts. The rule applies from 6 January 2025.

Exceptions need a signature from the duty manager.

## Relationships

- supersedes [Spare Parts Policy 2023](spare-parts-policy-2023.md)
- ferry:owned-by [Signal House](/_shared/teams/signal-house.md) since 2021-03-01
- derived-from [Spare Parts Policy Decision](../../board/decisions/spare-parts-policy-decision.md)
