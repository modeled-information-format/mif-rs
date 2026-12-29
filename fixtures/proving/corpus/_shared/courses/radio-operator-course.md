---
id: "ef902db6-d637-5a36-9bd5-a02980ee3bec"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "_shared/courses"
title: "Radio Operator Course"
summary: "A 10-day course that ends in a practical test."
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
    target: "../../operations/procedures/passenger-count-procedure-issue-3.md"
  - type: "ferry:run-by"
    target: "/_shared/teams/training-yard.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-05-08T00:00:00Z"
  - type: "ferry:run-by"
    target: "/_shared/teams/copper-bench.md"
    metadata:
      validFrom: "2022-05-08T00:00:00Z"
      validUntil: "2023-10-09T00:00:00Z"
  - type: "ferry:run-by"
    target: "../teams/ledger-room.md"
    metadata:
      validFrom: "2023-10-09T00:00:00Z"
      validUntil: "2024-11-27T00:00:00Z"
  - type: "ferry:run-by"
    target: "/_shared/teams/gangway-crew.md"
    metadata:
      validFrom: "2024-11-27T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Radio Operator Course"
  entity_type: "course"
  status: "active"
---

# Radio Operator Course

The Radio Operator Course takes 10 days for up to 16 people. The pass mark is 62 percent, and a pass lasts 3 years.

## Relationships

- ferry:teaches [Passenger Count Procedure Issue 3](../../operations/procedures/passenger-count-procedure-issue-3.md)
- ferry:run-by [Training Yard](/_shared/teams/training-yard.md) from 2021-03-01 until 2022-05-08
- ferry:run-by [Copper Bench](/_shared/teams/copper-bench.md) from 2022-05-08 until 2023-10-09
- ferry:run-by [Ledger Room](../teams/ledger-room.md) from 2023-10-09 until 2024-11-27
- ferry:run-by [Gangway Crew](/_shared/teams/gangway-crew.md) since 2024-11-27
