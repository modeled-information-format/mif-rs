---
id: "fcbb9d86-1a7a-5eac-a8b2-90fdb777d734"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "_shared/courses"
title: "Rope Work Course"
summary: "A 3-day course that ends in a practical test."
tags:
  - "course"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2020-01-06T00:00:00Z"
  recordedAt: "2020-01-06T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "moderate_confidence"
  confidence: 0.8
relationships:
  - type: "ferry:teaches"
    target: "../../operations/procedures/frozen-deck-procedure-issue-3.md"
  - type: "ferry:run-by"
    target: "../teams/gangway-crew.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-05-18T00:00:00Z"
  - type: "ferry:run-by"
    target: "/_shared/teams/ledger-room.md"
    metadata:
      validFrom: "2022-05-18T00:00:00Z"
      validUntil: "2023-08-11T00:00:00Z"
  - type: "ferry:run-by"
    target: "../teams/gangway-crew.md"
    metadata:
      validFrom: "2023-08-11T00:00:00Z"
      validUntil: "2024-12-25T00:00:00Z"
  - type: "ferry:run-by"
    target: "/_shared/teams/ledger-room.md"
    metadata:
      validFrom: "2024-12-25T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Rope Work Course"
  entity_type: "course"
  status: "active"
---

# Rope Work Course

The Rope Work Course takes 3 days for up to 15 people. The pass mark is 87 percent, and a pass lasts 4 years.

## Relationships

- ferry:teaches [Frozen Deck Procedure Issue 3](../../operations/procedures/frozen-deck-procedure-issue-3.md)
- ferry:run-by [Gangway Crew](../teams/gangway-crew.md) from 2021-03-01 until 2022-05-18
- ferry:run-by [Ledger Room](/_shared/teams/ledger-room.md) from 2022-05-18 until 2023-08-11
- ferry:run-by [Gangway Crew](../teams/gangway-crew.md) from 2023-08-11 until 2024-12-25
- ferry:run-by [Ledger Room](/_shared/teams/ledger-room.md) since 2024-12-25
