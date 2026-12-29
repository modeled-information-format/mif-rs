---
id: "bf4cd09b-d72e-5338-8c25-2f9c503f2458"
type: "procedural"
created: "2024-07-21T00:00:00Z"
modified: "2024-07-21T00:00:00Z"
namespace: "operations/procedures"
title: "Ramp Loading Order Issue 3"
summary: "Load the heaviest 36 vehicles first, along the centre line."
tags:
  - "procedure"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2024-07-21T00:00:00Z"
  recordedAt: "2024-07-21T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "moderate_confidence"
  confidence: 0.8
relationships:
  - type: "supersedes"
    target: "/operations/procedures/ramp-loading-order-issue-2.md"
  - type: "implements"
    target: "../../_shared/policies/spare-parts-policy-2025.md"
  - type: "uses"
    target: "../systems/evacuation-slide.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Ramp Loading Order Issue 3"
  entity_type: "procedure"
  status: "active"
---

# Ramp Loading Order Issue 3

1. Tell the bridge.
2. Load the heaviest 36 vehicles first, along the centre line.
3. Write the time in the log.

## Relationships

- supersedes [Ramp Loading Order Issue 2](/operations/procedures/ramp-loading-order-issue-2.md)
- implements [Spare Parts Policy 2025](../../_shared/policies/spare-parts-policy-2025.md)
- uses [Evacuation Slide](../systems/evacuation-slide.md)
