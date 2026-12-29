---
id: "475c8f00-ad21-5f43-abfa-de74be8a92e4"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "_shared/courses"
title: "Ticket Office Course"
summary: "A 4-day course that ends in a practical test."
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
    target: "../../operations/procedures/radio-silence-procedure-issue-3.md"
  - type: "ferry:run-by"
    target: "/_shared/teams/gangway-crew.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-10-23T00:00:00Z"
  - type: "ferry:run-by"
    target: "../teams/harbour-desk.md"
    metadata:
      validFrom: "2022-10-23T00:00:00Z"
      validUntil: "2024-06-23T00:00:00Z"
  - type: "ferry:run-by"
    target: "/_shared/teams/signal-house.md"
    metadata:
      validFrom: "2024-06-23T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Ticket Office Course"
  entity_type: "course"
  status: "active"
---

# Ticket Office Course

The Ticket Office Course takes 4 days for up to 10 people. The pass mark is 68 percent, and a pass lasts 1 years.

## Relationships

- ferry:teaches [Radio Silence Procedure Issue 3](../../operations/procedures/radio-silence-procedure-issue-3.md)
- ferry:run-by [Gangway Crew](/_shared/teams/gangway-crew.md) from 2021-03-01 until 2022-10-23
- ferry:run-by [Harbour Desk](../teams/harbour-desk.md) from 2022-10-23 until 2024-06-23
- ferry:run-by [Signal House](/_shared/teams/signal-house.md) since 2024-06-23
