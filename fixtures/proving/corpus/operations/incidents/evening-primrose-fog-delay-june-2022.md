---
id: "4468abdc-f3c8-58b0-94a3-7cd000f544b3"
type: "episodic"
created: "2022-06-18T00:00:00Z"
modified: "2022-06-18T00:00:00Z"
namespace: "operations/incidents"
title: "Evening Primrose Fog Delay June 2022"
summary: "Evening Primrose waited three hours outside the harbour in fog."
tags:
  - "incident"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2022-06-11T00:00:00Z"
  recordedAt: "2022-06-18T00:00:00Z"
  ttl: "P2Y"
  decay:
    model: "exponential"
    halfLife: "P180D"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "moderate_confidence"
  confidence: 0.8
relationships:
  - type: "ferry:concerns"
    target: "/operations/vessels/evening-primrose.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Evening Primrose Fog Delay June 2022"
  entity_type: "incident"
  status: "active"
---

# Evening Primrose Fog Delay June 2022

On 11 June 2022 Evening Primrose waited three hours outside the harbour in fog. The sailing was cancelled and fares were refunded. The report was closed after 36 days.

## Relationships

- ferry:concerns [Evening Primrose](/operations/vessels/evening-primrose.md)
