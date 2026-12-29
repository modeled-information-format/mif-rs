---
id: "c9d4987b-9ced-58b3-8a93-311418cab7f2"
type: "semantic"
created: "2025-02-12T00:00:00Z"
modified: "2025-02-12T00:00:00Z"
namespace: "_shared/policies"
title: "Fog Speed Policy 2025"
summary: "In fog a vessel makes no more than 7 knots."
tags:
  - "policy"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2025-03-07T00:00:00Z"
  recordedAt: "2025-02-12T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "high_confidence"
  confidence: 0.95
relationships:
  - type: "supersedes"
    target: "fog-speed-policy-2023.md"
  - type: "ferry:owned-by"
    target: "../teams/rope-loft.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
  - type: "derived-from"
    target: "/board/decisions/fog-speed-policy-decision.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Fog Speed Policy 2025"
  entity_type: "policy"
  status: "active"
---

# Fog Speed Policy 2025

In fog a vessel makes no more than 7 knots. The rule applies from 7 March 2025.

Breaches are reported within a day.

## Relationships

- supersedes [Fog Speed Policy 2023](fog-speed-policy-2023.md)
- ferry:owned-by [Rope Loft](../teams/rope-loft.md) since 2021-03-01
- derived-from [Fog Speed Policy Decision](/board/decisions/fog-speed-policy-decision.md)
