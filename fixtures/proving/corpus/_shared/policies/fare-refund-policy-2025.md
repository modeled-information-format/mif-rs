---
id: "eff796a0-137b-5bc0-be84-ef856e5a7e36"
type: "semantic"
created: "2024-12-17T00:00:00Z"
modified: "2024-12-17T00:00:00Z"
namespace: "_shared/policies"
title: "Fare Refund Policy 2025"
summary: "A fare is refunded when a sailing is more than 38 minutes late."
tags:
  - "policy"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2025-01-28T00:00:00Z"
  recordedAt: "2024-12-17T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "high_confidence"
  confidence: 0.95
relationships:
  - type: "supersedes"
    target: "fare-refund-policy-2023.md"
  - type: "ferry:owned-by"
    target: "../teams/saltmarsh-gang.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
  - type: "derived-from"
    target: "/board/decisions/fare-refund-policy-decision.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Fare Refund Policy 2025"
  entity_type: "policy"
  status: "active"
---

# Fare Refund Policy 2025

A fare is refunded when a sailing is more than 38 minutes late. The rule applies from 28 January 2025.

There are no exceptions.

## Relationships

- supersedes [Fare Refund Policy 2023](fare-refund-policy-2023.md)
- ferry:owned-by [Saltmarsh Gang](../teams/saltmarsh-gang.md) since 2021-03-01
- derived-from [Fare Refund Policy Decision](/board/decisions/fare-refund-policy-decision.md)
