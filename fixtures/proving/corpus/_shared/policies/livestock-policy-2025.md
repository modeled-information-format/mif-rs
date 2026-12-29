---
id: "121fb601-0b7f-5cc0-8a1a-7426569ea811"
type: "semantic"
created: "2025-01-15T00:00:00Z"
modified: "2025-01-15T00:00:00Z"
namespace: "_shared/policies"
title: "Livestock Policy 2025"
summary: "Up to 39 sheep travel on a freight sailing."
tags:
  - "policy"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2025-01-23T00:00:00Z"
  recordedAt: "2025-01-15T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "high_confidence"
  confidence: 0.95
relationships:
  - type: "supersedes"
    target: "/_shared/policies/livestock-policy-2024.md"
  - type: "ferry:owned-by"
    target: "../teams/weather-bench.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
  - type: "derived-from"
    target: "../../board/decisions/livestock-policy-decision.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Livestock Policy 2025"
  entity_type: "policy"
  status: "active"
---

# Livestock Policy 2025

Up to 39 sheep travel on a freight sailing. The rule applies from 23 January 2025.

The master may depart from it to save life.

## Relationships

- supersedes [Livestock Policy 2024](/_shared/policies/livestock-policy-2024.md)
- ferry:owned-by [Weather Bench](../teams/weather-bench.md) since 2021-03-01
- derived-from [Livestock Policy Decision](../../board/decisions/livestock-policy-decision.md)
