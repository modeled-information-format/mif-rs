---
id: "da8e934a-57cb-5003-8fc8-a182caadb7f5"
type: "procedural"
created: "2024-10-05T00:00:00Z"
modified: "2024-10-05T00:00:00Z"
namespace: "operations/procedures"
title: "Bilge Pumping Procedure Issue 3"
summary: "Pump for 37 minutes, then look for oil before going on."
tags:
  - "procedure"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2024-10-05T00:00:00Z"
  recordedAt: "2024-10-05T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "moderate_confidence"
  confidence: 0.8
relationships:
  - type: "supersedes"
    target: "/operations/procedures/bilge-pumping-procedure-issue-2.md"
  - type: "implements"
    target: "../../_shared/policies/fare-refund-policy-2025.md"
  - type: "uses"
    target: "../systems/bow-door-sensor.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Bilge Pumping Procedure Issue 3"
  entity_type: "procedure"
  status: "active"
---

# Bilge Pumping Procedure Issue 3

1. Tell the bridge.
2. Pump for 37 minutes, then look for oil before going on.
3. Write the time in the log.

## Relationships

- supersedes [Bilge Pumping Procedure Issue 2](/operations/procedures/bilge-pumping-procedure-issue-2.md)
- implements [Fare Refund Policy 2025](../../_shared/policies/fare-refund-policy-2025.md)
- uses [Bow Door Sensor](../systems/bow-door-sensor.md)
