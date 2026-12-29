---
id: "3e64a605-5580-5f0a-9d0a-97d46326e3a3"
type: "procedural"
created: "2025-02-01T09:00:00Z"
modified: "2025-02-01T09:00:00Z"
namespace: "_shared/practices"
title: "Pod Threshing"
summary: "Freeing dry seed from pods and ears."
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
  - type: "implements"
    target: "/board/policies/seed-purity-standard.md"
  - type: "uses"
    target: "/_shared/tools/winnowing-bowls.md"
ontology:
  "@type": "OntologyReference"
  id: "seed-library"
  version: "0.1.0"
entity:
  name: "Pod Threshing"
  entity_type: "growing-practice"
  status: "active"
---

# Pod Threshing

Dry the pods until they rattle, then tread them in a canvas sack. Winnow the seed between two bowls in a light wind.

Stop if the seed coats crack: the pods are too dry.

## Relationships

- implements [Seed Purity Standard](/board/policies/seed-purity-standard.md)
- uses [Winnowing Bowls](/_shared/tools/winnowing-bowls.md)
