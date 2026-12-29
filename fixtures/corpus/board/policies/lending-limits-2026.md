---
id: "8d2e4306-afe9-56a0-a117-a532d4770ad6"
type: "semantic"
created: "2025-12-07T09:00:00Z"
modified: "2025-12-07T09:00:00Z"
namespace: "board/policies"
title: "Lending Limits 2026"
summary: "Three packets per member in each season."
tags:
  - "policy"
aliases:
  - "lending limit"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2026-01-01T00:00:00Z"
  recordedAt: "2025-12-07T09:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "moderate_confidence"
  confidence: 0.8
relationships:
  - type: "supersedes"
    target: "urn:mif:a0edd5e2-83e8-5c2c-a3be-0a75134d1235"
  - type: "derived-from"
    target: "/board/decisions/trim-lending-decision.md"
ontology:
  "@type": "OntologyReference"
  id: "seed-library"
  version: "0.1.0"
entity:
  name: "Lending Limits 2026"
  entity_type: "policy"
  status: "active"
---

# Lending Limits 2026

A member may borrow three packets in each season. Requests for a fourth go to the board.

## Relationships

- supersedes [Lending Limits 2025](urn:mif:a0edd5e2-83e8-5c2c-a3be-0a75134d1235)
- derived-from [Trim Lending Decision](/board/decisions/trim-lending-decision.md)
