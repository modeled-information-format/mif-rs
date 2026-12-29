---
id: "fc3c3f9f-54ea-5e15-b4c4-3818b3d69f13"
type: "procedural"
created: "2024-07-28T00:00:00Z"
modified: "2024-07-28T00:00:00Z"
namespace: "operations/procedures"
title: "Fuel Transfer Procedure Issue 3"
summary: "Stop and dip the tank after every 30 litres."
tags:
  - "procedure"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2024-07-28T00:00:00Z"
  recordedAt: "2024-07-28T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "moderate_confidence"
  confidence: 0.8
relationships:
  - type: "supersedes"
    target: "/operations/procedures/fuel-transfer-procedure-issue-2.md"
  - type: "implements"
    target: "/_shared/policies/boarding-count-policy-2025.md"
  - type: "uses"
    target: "../systems/engine-hour-logger.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Fuel Transfer Procedure Issue 3"
  entity_type: "procedure"
  status: "active"
---

# Fuel Transfer Procedure Issue 3

1. Tell the bridge.
2. Stop and dip the tank after every 30 litres.
3. Report to the duty manager.

## Relationships

- supersedes [Fuel Transfer Procedure Issue 2](/operations/procedures/fuel-transfer-procedure-issue-2.md)
- implements [Boarding Count Policy 2025](/_shared/policies/boarding-count-policy-2025.md)
- uses [Engine Hour Logger](../systems/engine-hour-logger.md)
