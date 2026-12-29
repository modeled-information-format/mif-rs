---
id: "d0fde579-1a09-553a-9cd3-c04fdef29c98"
type: "episodic"
created: "2026-02-14T09:00:00Z"
modified: "2026-02-14T09:00:00Z"
namespace: "growers/observations"
title: "Heron Flood Log"
summary: "Heron Plot was under water for nine days."
tags:
  - "observation"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2026-02-14T09:00:00Z"
  recordedAt: "2026-02-14T09:00:00Z"
  decay:
    model: "exponential"
    halfLife: "P180D"
    currentStrength: 0.9
    lastReinforced: "2026-04-01T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "moderate_confidence"
  confidence: 0.8
relationships:
  - type: "relates-to"
    target: "../plots/heron-plot.md"
  - type: "mentioned-in"
    target: "/board/minutes/spring-board-minutes.md"
entities:
  - "@type": "EntityReference"
    entity:
      "@id": "urn:mif:entity:person:tomas-reed"
    entityType: "person"
    name: "Tomas Reed"
    role: "author"
ontology:
  "@type": "OntologyReference"
  id: "seed-library"
  version: "0.1.0"
entity:
  name: "Heron Flood Log"
  entity_type: "observation"
  status: "active"
---

# Heron Flood Log

Water stood on Heron Plot for nine days from 3 February. The Marsh King leeks survived and the garlic beside them rotted.

## Relationships

- relates-to [Heron Plot](../plots/heron-plot.md)
- mentioned-in [Spring Board Minutes](/board/minutes/spring-board-minutes.md)
