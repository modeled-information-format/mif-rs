---
id: "d2f40553-068f-58a0-a6a5-699bd1550d20"
type: "procedural"
created: "2025-02-01T09:00:00Z"
modified: "2025-02-01T09:00:00Z"
namespace: "_shared/practices"
title: "Frost Cover Practice"
summary: "Covering tender crops when frost is forecast."
tags:
  - "growing-practice"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2025-02-01T09:00:00Z"
  recordedAt: "2025-02-01T09:00:00Z"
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
  - type: "uses"
    target: "/_shared/tools/fleece-hoops.md"
  - type: "mentioned-in"
    target: "/growers/observations/glasshouse-night-log.md"
ontology:
  "@type": "OntologyReference"
  id: "seed-library"
  version: "0.1.0"
entity:
  name: "Frost Cover Practice"
  entity_type: "growing-practice"
  status: "active"
---

# Frost Cover Practice

Lay fleece over hoops when the forecast falls below 2 degrees. Take it off by ten in the morning so that bees can reach the flowers.

## Relationships

- uses [Fleece Hoops](/_shared/tools/fleece-hoops.md)
- mentioned-in [Glasshouse Night Log](/growers/observations/glasshouse-night-log.md)
