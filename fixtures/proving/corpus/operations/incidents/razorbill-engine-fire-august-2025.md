---
id: "c9198f17-c64c-51da-8fed-e023bdb44321"
type: "episodic"
created: "2025-08-07T00:00:00Z"
modified: "2025-08-07T00:00:00Z"
namespace: "operations/incidents"
title: "Razorbill Engine Fire August 2025"
summary: "Razorbill lost an engine to a small fire that the crew put out in four minutes."
tags:
  - "incident"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2025-08-06T00:00:00Z"
  recordedAt: "2025-08-07T00:00:00Z"
  ttl: "P2Y"
  decay:
    model: "exponential"
    halfLife: "P180D"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "high_confidence"
  confidence: 0.95
relationships:
  - type: "ferry:concerns"
    target: "/operations/vessels/razorbill.md"
  - type: "mentioned-in"
    target: "../../board/minutes/autumn-2025-board-minutes.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Razorbill Engine Fire August 2025"
  entity_type: "incident"
  status: "active"
---

# Razorbill Engine Fire August 2025

On 6 August 2025 Razorbill lost an engine to a small fire that the crew put out in four minutes. Nobody was hurt. The report was closed after 23 days.

## Relationships

- ferry:concerns [Razorbill](/operations/vessels/razorbill.md)
- mentioned-in [Autumn 2025 Board Minutes](../../board/minutes/autumn-2025-board-minutes.md)
