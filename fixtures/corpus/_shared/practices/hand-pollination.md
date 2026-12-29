---
id: "bfeee2f5-567a-56bc-8f6f-f46bcd2f6fa3"
type: "procedural"
created: "2025-02-01T09:00:00Z"
modified: "2025-02-01T09:00:00Z"
namespace: "_shared/practices"
title: "Hand Pollination"
summary: "How to pollinate squash by hand so its seed stays true."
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
  trustLevel: "verified"
  confidence: 0.8
relationships:
  - type: "implements"
    target: "/board/policies/seed-purity-standard.md"
  - type: "uses"
    target: "/_shared/tools/flower-tape.md"
ontology:
  "@type": "OntologyReference"
  id: "seed-library"
  version: "0.1.0"
entity:
  name: "Hand Pollination"
  entity_type: "growing-practice"
  status: "active"
---

# Hand Pollination

Tape shut a male and a female flower on the evening before they open. Next morning, rub the male anthers on the stigma and tape the female flower shut again.

Mark the stem with red wool so that the fruit is kept for seed.

## Relationships

- implements [Seed Purity Standard](/board/policies/seed-purity-standard.md)
- uses [Flower Tape](/_shared/tools/flower-tape.md)
