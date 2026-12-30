---
id: "00000000-0000-4000-8000-000000000001"
type: procedural
created: "2026-02-01T09:00:00Z"
title: Check Tickets
relationships:
  - type: "precedes"
    target: /steps/cast-off.md
    strength: 0.9
    metadata: {"condition": "every ticket is checked"}
  - type: "precedes"
    target: /steps/cast-off.md
    strength: 0.4
    metadata: {"condition": "the harbor master waives the check", "approved_by": ["harbor master", "mate"]}
ontology:
  id: harbor
  version: 1.0.0
entity:
  name: Check Tickets
  entity_type: step
---

# Check Tickets

The crew looks at each ticket at the gangway.

## Relationships

- precedes [Cast Off](/steps/cast-off.md)
