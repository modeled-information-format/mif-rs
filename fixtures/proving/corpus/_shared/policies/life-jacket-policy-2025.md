---
id: "75c41fcd-1933-5e8a-bbcc-f496b6258318"
type: "semantic"
created: "2025-01-02T00:00:00Z"
modified: "2025-01-02T00:00:00Z"
namespace: "_shared/policies"
title: "Life Jacket Policy 2025"
summary: "Every passenger under 15 years old wears a life jacket on deck."
tags:
  - "policy"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2025-02-01T00:00:00Z"
  recordedAt: "2025-01-02T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "high_confidence"
  confidence: 0.95
relationships:
  - type: "supersedes"
    target: "life-jacket-policy-2023.md"
  - type: "ferry:owned-by"
    target: "../teams/grey-coats.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
  - type: "derived-from"
    target: "../../board/decisions/life-jacket-policy-decision.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Life Jacket Policy 2025"
  entity_type: "policy"
  status: "active"
---

# Life Jacket Policy 2025

Every passenger under 15 years old wears a life jacket on deck. The rule applies from 1 February 2025.

Breaches are reported within a day.

## Relationships

- supersedes [Life Jacket Policy 2023](life-jacket-policy-2023.md)
- ferry:owned-by [Grey Coats](../teams/grey-coats.md) since 2021-03-01
- derived-from [Life Jacket Policy Decision](../../board/decisions/life-jacket-policy-decision.md)
