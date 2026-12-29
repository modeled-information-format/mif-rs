---
id: "d1810eb2-ee5d-570b-b45e-106f058294a1"
type: "semantic"
created: "2025-02-01T09:00:00Z"
modified: "2025-02-01T09:00:00Z"
namespace: "growers/plots"
title: "Mill Plot"
summary: "The dry, stony plot above the mill."
tags:
  - "plot"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2025-02-01T09:00:00Z"
  recordedAt: "2025-02-01T09:00:00Z"
  ttl: "P3Y"
  decay:
    model: "linear"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "moderate_confidence"
  confidence: 0.8
relationships:
  - type: "implements"
    target: "/board/policies/no-dig-policy.md"
  - type: "seedlib:tended-by"
    target: "/growers/plots/mill-crew.md"
    strength: 0.9
    metadata:
      validFrom: "2026-01-01"
ontology:
  "@type": "OntologyReference"
  id: "seed-library"
  version: "0.1.0"
entity:
  name: "Mill Plot"
  entity_type: "plot"
  status: "active"
---

# Mill Plot

Mill Plot is stony and drains within an hour of rain. It warms early, which suits climbing beans.

## Relationships

- implements [No-Dig Policy](/board/policies/no-dig-policy.md)
- seedlib:tended-by [Mill Crew](/growers/plots/mill-crew.md)
- relates-to [Bean Moisture Log](/growers/observations/bean-moisture-log.md)
