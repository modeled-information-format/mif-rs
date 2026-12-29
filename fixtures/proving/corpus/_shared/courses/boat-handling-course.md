---
id: "c93ab557-1446-5c1c-a630-e08b3cb52e17"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "_shared/courses"
title: "Boat Handling Course"
summary: "A 1-day course that ends in a practical test."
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
    target: "/operations/procedures/cold-start-procedure-issue-3.md"
  - type: "ferry:run-by"
    target: "/_shared/teams/gangway-crew.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-09-14T00:00:00Z"
  - type: "ferry:run-by"
    target: "../teams/grey-coats.md"
    metadata:
      validFrom: "2023-09-14T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Boat Handling Course"
  entity_type: "course"
  status: "active"
---

# Boat Handling Course

The Boat Handling Course takes 1 days for up to 7 people. The pass mark is 73 percent, and a pass lasts 5 years.

## Relationships

- ferry:teaches [Cold Start Procedure Issue 3](/operations/procedures/cold-start-procedure-issue-3.md)
- ferry:run-by [Gangway Crew](/_shared/teams/gangway-crew.md) from 2021-03-01 until 2023-09-14
- ferry:run-by [Grey Coats](../teams/grey-coats.md) since 2023-09-14
