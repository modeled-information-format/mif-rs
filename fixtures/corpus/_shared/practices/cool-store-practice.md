---
id: "547d2622-1027-5e80-93a9-aa094ddffb00"
type: "procedural"
created: "2025-02-01T09:00:00Z"
modified: "2025-02-01T09:00:00Z"
namespace: "_shared/practices"
title: "Cool Store Practice"
summary: "Keeping harvested crops at four degrees."
tags:
  - "growing-practice"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2025-02-01T09:00:00Z"
  recordedAt: "2025-02-01T09:00:00Z"
  ttl: "P3Y"
  decay:
    model: "step"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "moderate_confidence"
  confidence: 0.8
relationships:
  - type: "implements"
    target: "/board/policies/storage-standard.md"
  - type: "uses"
    target: "/_shared/tools/clay-hygrometer.md"
ontology:
  "@type": "OntologyReference"
  id: "seed-library"
  version: "0.1.0"
entity:
  name: "Cool Store Practice"
  entity_type: "growing-practice"
  status: "active"
---

# Cool Store Practice

Hold the store at 4 degrees and open the vents for an hour each morning. Turn squash weekly and remove any fruit that softens.

## Relationships

- implements [Storage Standard](/board/policies/storage-standard.md)
- uses [Clay Hygrometer](/_shared/tools/clay-hygrometer.md)
