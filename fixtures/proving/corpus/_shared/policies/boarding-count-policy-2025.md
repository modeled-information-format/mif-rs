---
id: "2b4903bb-073c-500f-8efa-200e52c16977"
type: "semantic"
created: "2025-02-22T00:00:00Z"
modified: "2025-02-22T00:00:00Z"
namespace: "_shared/policies"
title: "Boarding Count Policy 2025"
summary: "Passengers are counted 9 minutes before departure."
tags:
  - "policy"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2025-03-24T00:00:00Z"
  recordedAt: "2025-02-22T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "high_confidence"
  confidence: 0.95
relationships:
  - type: "supersedes"
    target: "boarding-count-policy-2024.md"
  - type: "ferry:owned-by"
    target: "../teams/training-yard.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
  - type: "derived-from"
    target: "/board/decisions/boarding-count-policy-decision.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Boarding Count Policy 2025"
  entity_type: "policy"
  status: "active"
---

# Boarding Count Policy 2025

Passengers are counted 9 minutes before departure. The rule applies from 24 March 2025.

The master may depart from it to save life.

## Relationships

- supersedes [Boarding Count Policy 2024](boarding-count-policy-2024.md)
- ferry:owned-by [Training Yard](../teams/training-yard.md) since 2021-03-01
- derived-from [Boarding Count Policy Decision](/board/decisions/boarding-count-policy-decision.md)
