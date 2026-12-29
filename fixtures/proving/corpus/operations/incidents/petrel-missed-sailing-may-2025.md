---
id: "c76c50e2-fc25-5e6c-bba1-ff6c485b6d57"
type: "episodic"
created: "2025-05-19T00:00:00Z"
modified: "2025-05-19T00:00:00Z"
namespace: "operations/incidents"
title: "Petrel Missed Sailing May 2025"
summary: "Petrel left forty passengers behind after a count went wrong."
tags:
  - "incident"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2025-05-16T00:00:00Z"
  recordedAt: "2025-05-19T00:00:00Z"
  decay:
    model: "exponential"
    halfLife: "P180D"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "low_confidence"
  confidence: 0.5
relationships:
  - type: "ferry:concerns"
    target: "../vessels/petrel.md"
  - type: "mentioned-in"
    target: "../../board/minutes/autumn-2025-board-minutes.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Petrel Missed Sailing May 2025"
  entity_type: "incident"
  status: "active"
---

# Petrel Missed Sailing May 2025

On 16 May 2025 Petrel left forty passengers behind after a count went wrong. One crew member was treated ashore. The report was closed after 20 days.

## Relationships

- ferry:concerns [Petrel](../vessels/petrel.md)
- mentioned-in [Autumn 2025 Board Minutes](../../board/minutes/autumn-2025-board-minutes.md)
