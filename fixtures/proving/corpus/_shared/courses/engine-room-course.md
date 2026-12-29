---
id: "28a968d1-4723-5755-b146-894d480d0c55"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "_shared/courses"
title: "Engine Room Course"
summary: "A 5-day course that ends in a practical test."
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
    target: "../../operations/procedures/ramp-loading-order-issue-3.md"
  - type: "ferry:run-by"
    target: "/_shared/teams/tidewrights.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-09-29T00:00:00Z"
  - type: "ferry:run-by"
    target: "../teams/ledger-room.md"
    metadata:
      validFrom: "2023-09-29T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Engine Room Course"
  entity_type: "course"
  status: "active"
---

# Engine Room Course

The Engine Room Course takes 5 days for up to 5 people. The pass mark is 60 percent, and a pass lasts 1 years.

## Relationships

- ferry:teaches [Ramp Loading Order Issue 3](../../operations/procedures/ramp-loading-order-issue-3.md)
- ferry:run-by [Tidewrights](/_shared/teams/tidewrights.md) from 2021-03-01 until 2023-09-29
- ferry:run-by [Ledger Room](../teams/ledger-room.md) since 2023-09-29
