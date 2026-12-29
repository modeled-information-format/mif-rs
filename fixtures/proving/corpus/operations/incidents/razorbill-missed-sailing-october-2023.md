---
id: "fc9e6863-28de-5522-af60-d9cec1dd1edc"
type: "episodic"
created: "2023-10-16T00:00:00Z"
modified: "2023-10-16T00:00:00Z"
namespace: "operations/incidents"
title: "Razorbill Missed Sailing October 2023"
summary: "Razorbill left forty passengers behind after a count went wrong."
tags:
  - "incident"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2023-10-08T00:00:00Z"
  recordedAt: "2023-10-16T00:00:00Z"
  decay:
    model: "exponential"
    halfLife: "P180D"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "low_confidence"
  confidence: 0.5
relationships:
  - type: "ferry:concerns"
    target: "../vessels/razorbill.md"
  - type: "mentioned-in"
    target: "../../board/minutes/autumn-2023-board-minutes.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Razorbill Missed Sailing October 2023"
  entity_type: "incident"
  status: "active"
---

# Razorbill Missed Sailing October 2023

On 8 October 2023 Razorbill left forty passengers behind after a count went wrong. Nobody was hurt. The report was closed after 3 days.

## Relationships

- ferry:concerns [Razorbill](../vessels/razorbill.md)
- mentioned-in [Autumn 2023 Board Minutes](../../board/minutes/autumn-2023-board-minutes.md)
