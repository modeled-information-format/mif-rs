---
id: "47f6e676-5832-5f08-b419-0d8c2bcf1511"
type: "semantic"
created: "2024-11-21T00:00:00Z"
modified: "2024-11-21T00:00:00Z"
namespace: "_shared/policies"
title: "Gale Limit Policy 2024"
summary: "No sailing leaves in winds above 30 knots."
tags:
  - "policy"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2024-12-16T00:00:00Z"
  recordedAt: "2024-11-21T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "high_confidence"
  confidence: 0.95
relationships:
  - type: "supersedes"
    target: "gale-limit-policy-2023.md"
  - type: "ferry:owned-by"
    target: "../teams/grey-coats.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
  - type: "derived-from"
    target: "/board/decisions/gale-limit-policy-decision.md"
  - type: "conflicts-with"
    target: "/_shared/policies/fog-speed-policy-2025.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Gale Limit Policy 2024"
  entity_type: "policy"
  status: "active"
---

# Gale Limit Policy 2024

No sailing leaves in winds above 30 knots. The rule applies from 16 December 2024.

Breaches are reported within a day.

## Relationships

- supersedes [Gale Limit Policy 2023](gale-limit-policy-2023.md)
- ferry:owned-by [Grey Coats](../teams/grey-coats.md) since 2021-03-01
- derived-from [Gale Limit Policy Decision](/board/decisions/gale-limit-policy-decision.md)
- conflicts-with [Fog Speed Policy 2025](/_shared/policies/fog-speed-policy-2025.md)
