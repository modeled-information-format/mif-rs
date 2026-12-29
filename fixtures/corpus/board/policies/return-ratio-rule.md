---
id: "c0dca458-fc3a-53f8-82c5-a611fb4f8cb6"
type: "semantic"
created: "2025-02-01T09:00:00Z"
modified: "2025-02-01T09:00:00Z"
namespace: "board/policies"
title: "Return Ratio Rule"
summary: "Return twice the seed you borrow."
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
    target: "/board/decisions/double-return-decision.md"
  - type: "conflicts-with"
    target: "/board/policies/lending-limits-2026.md"
ontology:
  "@type": "OntologyReference"
  id: "seed-library"
  version: "0.1.0"
entity:
  name: "Return Ratio Rule"
  entity_type: "policy"
  status: "active"
---

# Return Ratio Rule

A borrower returns twice the weight of seed taken, within 14 months. A failed crop is forgiven once.

## Relationships

- derived-from [Double Return Decision](/board/decisions/double-return-decision.md)
- conflicts-with [Lending Limits 2026](/board/policies/lending-limits-2026.md)
