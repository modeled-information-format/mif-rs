---
id: "3793a736-9cec-51e3-a485-db82ada660b3"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Shore Power Cabinet"
summary: "The equipment that feeds berthed vessels."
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
    target: "../../board/suppliers/iselin-radio.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-10-24T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/ostrel-marine.md"
    metadata:
      validFrom: "2023-10-24T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Shore Power Cabinet"
  entity_type: "system"
  status: "active"
---

# Shore Power Cabinet

The Shore Power Cabinet feeds berthed vessels. It is tested every 14 weeks and draws 60 amps.

It must be isolated before anyone opens the cover.

## Relationships

- ferry:supplied-by [Iselin Radio](../../board/suppliers/iselin-radio.md) from 2021-03-01 until 2023-10-24
- ferry:supplied-by [Ostrel Marine](/board/suppliers/ostrel-marine.md) since 2023-10-24
