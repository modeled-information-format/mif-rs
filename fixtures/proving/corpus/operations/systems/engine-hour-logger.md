---
id: "9156b088-0edd-5970-9fca-5b775203b826"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Engine Hour Logger"
summary: "The equipment that records running hours."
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
    target: "/board/suppliers/ostrel-marine.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-10-25T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "../../board/suppliers/iselin-radio.md"
    metadata:
      validFrom: "2023-10-25T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Engine Hour Logger"
  entity_type: "system"
  status: "active"
---

# Engine Hour Logger

The Engine Hour Logger records running hours. It is tested every 12 weeks and draws 16 amps.

A spare is kept at the terminal.

## Relationships

- ferry:supplied-by [Ostrel Marine](/board/suppliers/ostrel-marine.md) from 2021-03-01 until 2023-10-25
- ferry:supplied-by [Iselin Radio](../../board/suppliers/iselin-radio.md) since 2023-10-25
