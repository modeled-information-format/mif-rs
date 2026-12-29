---
id: "4af6111e-79f5-5162-ab84-734642a986e4"
type: "semantic"
created: "2025-02-01T09:00:00Z"
modified: "2025-02-01T09:00:00Z"
namespace: "board/policies"
title: "Glasshouse Heating Policy"
summary: "Heat the glasshouse to eight degrees at night."
tags:
  - "policy"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2025-02-01T09:00:00Z"
  recordedAt: "2025-02-01T09:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "moderate_confidence"
  confidence: 0.8
relationships:
  - type: "derived-from"
    target: "/board/decisions/second-stove-check-decision.md"
ontology:
  "@type": "OntologyReference"
  id: "seed-library"
  version: "0.1.0"
entity:
  name: "Glasshouse Heating Policy"
  entity_type: "policy"
  status: "active"
---

# Glasshouse Heating Policy

The glasshouse is heated to 8 degrees at night from November to March. The stove is checked at ten and at two.

## Relationships

- derived-from [Second Stove Check Decision](/board/decisions/second-stove-check-decision.md)
