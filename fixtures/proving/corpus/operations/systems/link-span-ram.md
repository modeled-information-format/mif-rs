---
id: "a76543ec-86c2-5039-8542-871909253924"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Link Span Ram"
summary: "The equipment that raises the car ramp."
tags:
  - "system"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2020-01-06T00:00:00Z"
  recordedAt: "2020-01-06T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "moderate_confidence"
  confidence: 0.8
relationships:
  - type: "ferry:supplied-by"
    target: "/board/suppliers/fennick-and-daughter.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-09-26T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/quillon-optics.md"
    metadata:
      validFrom: "2023-09-26T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Link Span Ram"
  entity_type: "system"
  status: "active"
---

# Link Span Ram

The Link Span Ram raises the car ramp. It is tested every 7 weeks and draws 21 amps.

It fails safe.

## Relationships

- ferry:supplied-by [Fennick and Daughter](/board/suppliers/fennick-and-daughter.md) from 2021-03-01 until 2023-09-26
- ferry:supplied-by [Quillon Optics](/board/suppliers/quillon-optics.md) since 2023-09-26
