---
id: "00f90cdf-130b-5cbe-bc69-e1929580216c"
type: "semantic"
created: "2025-01-31T00:00:00Z"
modified: "2025-01-31T00:00:00Z"
namespace: "_shared/policies"
title: "Crew Rest Policy 2025"
summary: "Crew rest for at least 9 hours between duties."
tags:
  - "policy"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2025-02-28T00:00:00Z"
  recordedAt: "2025-01-31T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "high_confidence"
  confidence: 0.95
relationships:
  - type: "supersedes"
    target: "/_shared/policies/crew-rest-policy-2023.md"
  - type: "ferry:owned-by"
    target: "/_shared/teams/saltmarsh-gang.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
  - type: "derived-from"
    target: "/board/decisions/crew-rest-policy-decision.md"
  - type: "conflicts-with"
    target: "livestock-policy-2025.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Crew Rest Policy 2025"
  entity_type: "policy"
  status: "active"
---

# Crew Rest Policy 2025

Crew rest for at least 9 hours between duties. The rule applies from 28 February 2025.

There are no exceptions.

## Relationships

- supersedes [Crew Rest Policy 2023](/_shared/policies/crew-rest-policy-2023.md)
- ferry:owned-by [Saltmarsh Gang](/_shared/teams/saltmarsh-gang.md) since 2021-03-01
- derived-from [Crew Rest Policy Decision](/board/decisions/crew-rest-policy-decision.md)
- conflicts-with [Livestock Policy 2025](livestock-policy-2025.md)
