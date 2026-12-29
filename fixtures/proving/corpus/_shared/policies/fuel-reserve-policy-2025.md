---
id: "afe4eca3-e1ce-5c74-a753-6fb8ac3fbcfd"
type: "semantic"
created: "2025-01-21T00:00:00Z"
modified: "2025-01-21T00:00:00Z"
namespace: "_shared/policies"
title: "Fuel Reserve Policy 2025"
summary: "A vessel sails with at least 19 percent of her fuel in reserve."
tags:
  - "policy"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2025-02-13T00:00:00Z"
  recordedAt: "2025-01-21T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "high_confidence"
  confidence: 0.95
relationships:
  - type: "supersedes"
    target: "fuel-reserve-policy-2023.md"
  - type: "ferry:owned-by"
    target: "../teams/gangway-crew.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
  - type: "derived-from"
    target: "../../board/decisions/fuel-reserve-policy-decision.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Fuel Reserve Policy 2025"
  entity_type: "policy"
  status: "active"
---

# Fuel Reserve Policy 2025

A vessel sails with at least 19 percent of her fuel in reserve. The rule applies from 13 February 2025.

The master may depart from it to save life.

## Relationships

- supersedes [Fuel Reserve Policy 2023](fuel-reserve-policy-2023.md)
- ferry:owned-by [Gangway Crew](../teams/gangway-crew.md) since 2021-03-01
- derived-from [Fuel Reserve Policy Decision](../../board/decisions/fuel-reserve-policy-decision.md)
