---
id: "284901ec-87c0-5ed5-a7f7-050d88cfde0c"
type: "procedural"
created: "2024-07-16T00:00:00Z"
modified: "2024-07-16T00:00:00Z"
namespace: "operations/procedures"
title: "Fire Door Check Issue 3"
summary: "Close every fire door and time it; 42 seconds is the limit."
tags:
  - "procedure"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2024-07-16T00:00:00Z"
  recordedAt: "2024-07-16T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "moderate_confidence"
  confidence: 0.8
relationships:
  - type: "supersedes"
    target: "/operations/procedures/fire-door-check-issue-2.md"
  - type: "implements"
    target: "../../_shared/policies/fuel-reserve-policy-2025.md"
  - type: "uses"
    target: "/operations/systems/harbour-radar.md"
  - type: "conflicts-with"
    target: "frozen-deck-procedure-issue-3.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Fire Door Check Issue 3"
  entity_type: "procedure"
  status: "active"
---

# Fire Door Check Issue 3

1. Tell the bridge.
2. Close every fire door and time it; 42 seconds is the limit.
3. Sign the sheet by the door.

## Relationships

- supersedes [Fire Door Check Issue 2](/operations/procedures/fire-door-check-issue-2.md)
- implements [Fuel Reserve Policy 2025](../../_shared/policies/fuel-reserve-policy-2025.md)
- uses [Harbour Radar](/operations/systems/harbour-radar.md)
- conflicts-with [Frozen Deck Procedure Issue 3](frozen-deck-procedure-issue-3.md)
