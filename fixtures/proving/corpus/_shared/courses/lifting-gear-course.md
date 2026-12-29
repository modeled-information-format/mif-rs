---
id: "f2c633ff-20f7-5ee0-a8be-3b2a23876e10"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "_shared/courses"
title: "Lifting Gear Course"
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
    target: "/operations/procedures/life-raft-inspection-issue-3.md"
  - type: "ferry:run-by"
    target: "../teams/harbour-desk.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-12-11T00:00:00Z"
  - type: "ferry:run-by"
    target: "/_shared/teams/weather-bench.md"
    metadata:
      validFrom: "2022-12-11T00:00:00Z"
      validUntil: "2024-08-01T00:00:00Z"
  - type: "ferry:run-by"
    target: "../teams/ledger-room.md"
    metadata:
      validFrom: "2024-08-01T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Lifting Gear Course"
  entity_type: "course"
  status: "active"
---

# Lifting Gear Course

The Lifting Gear Course takes 5 days for up to 18 people. The pass mark is 77 percent, and a pass lasts 2 years.

## Relationships

- ferry:teaches [Life Raft Inspection Issue 3](/operations/procedures/life-raft-inspection-issue-3.md)
- ferry:run-by [Harbour Desk](../teams/harbour-desk.md) from 2021-03-01 until 2022-12-11
- ferry:run-by [Weather Bench](/_shared/teams/weather-bench.md) from 2022-12-11 until 2024-08-01
- ferry:run-by [Ledger Room](../teams/ledger-room.md) since 2024-08-01
