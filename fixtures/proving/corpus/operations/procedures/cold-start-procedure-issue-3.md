---
id: "b0357d2f-8956-5d53-bf4f-51ecd4dd9b82"
type: "procedural"
created: "2024-11-09T00:00:00Z"
modified: "2024-11-09T00:00:00Z"
namespace: "operations/procedures"
title: "Cold Start Procedure Issue 3"
summary: "Warm the block for 41 minutes before turning the engine."
tags:
  - "procedure"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2024-11-09T00:00:00Z"
  recordedAt: "2024-11-09T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "moderate_confidence"
  confidence: 0.8
relationships:
  - type: "supersedes"
    target: "cold-start-procedure-issue-2.md"
  - type: "implements"
    target: "../../_shared/policies/life-jacket-policy-2025.md"
  - type: "uses"
    target: "/operations/systems/foghorn-array.md"
  - type: "conflicts-with"
    target: "fuel-transfer-procedure-issue-3.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Cold Start Procedure Issue 3"
  entity_type: "procedure"
  status: "active"
---

# Cold Start Procedure Issue 3

1. Tell the bridge.
2. Warm the block for 41 minutes before turning the engine.
3. Sign the sheet by the door.

## Relationships

- supersedes [Cold Start Procedure Issue 2](cold-start-procedure-issue-2.md)
- implements [Life Jacket Policy 2025](../../_shared/policies/life-jacket-policy-2025.md)
- uses [Foghorn Array](/operations/systems/foghorn-array.md)
- conflicts-with [Fuel Transfer Procedure Issue 3](fuel-transfer-procedure-issue-3.md)
