---
id: "59517b90-b53e-5afa-be8d-879796321ee9"
type: "procedural"
created: "2024-11-04T00:00:00Z"
modified: "2024-11-04T00:00:00Z"
namespace: "operations/procedures"
title: "Passenger Count Procedure Issue 3"
summary: "Count twice; recount when the two differ by more than 39."
tags:
  - "procedure"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2024-11-04T00:00:00Z"
  recordedAt: "2024-11-04T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "moderate_confidence"
  confidence: 0.8
relationships:
  - type: "supersedes"
    target: "/operations/procedures/passenger-count-procedure-issue-2.md"
  - type: "implements"
    target: "/_shared/policies/crew-rest-policy-2025.md"
  - type: "uses"
    target: "../systems/waiting-room-heater.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Passenger Count Procedure Issue 3"
  entity_type: "procedure"
  status: "active"
---

# Passenger Count Procedure Issue 3

1. Tell the bridge.
2. Count twice; recount when the two differ by more than 39.
3. Report to the duty manager.

## Relationships

- supersedes [Passenger Count Procedure Issue 2](/operations/procedures/passenger-count-procedure-issue-2.md)
- implements [Crew Rest Policy 2025](/_shared/policies/crew-rest-policy-2025.md)
- uses [Waiting Room Heater](../systems/waiting-room-heater.md)
