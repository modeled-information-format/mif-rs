---
id: "7e674512-fb3f-537f-bae3-ed04fefa5aaf"
type: "episodic"
created: "2026-03-02T09:00:00Z"
modified: "2026-03-02T09:00:00Z"
namespace: "growers/observations"
title: "Bean Moisture Log"
summary: "Jar-dried beans reached eight percent moisture."
tags:
  - "observation"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2026-03-02T09:00:00Z"
  recordedAt: "2026-03-02T09:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "moderate_confidence"
  confidence: 0.8
  wasGeneratedBy:
    "@id": "urn:mif:activity:moisture-trial"
    "@type": "prov:Activity"
relationships:
  - type: "derived-from"
    target: "/_shared/practices/humidity-jar-practice.md"
  - type: "relates-to"
    target: "/_shared/varieties/bluebell-drying-bean.md"
citations:
  - "@type": "Citation"
    citationType: "documentation"
    citationRole: "supports"
    title: "Humidity Jar Practice"
    url: "urn:mif:4d9c04fc-ae4d-509b-8b1f-b57279af3aa9"
  - "@type": "Citation"
    citationType: "documentation"
    citationRole: "refutes"
    title: "Paper Packet Practice"
    url: "urn:mif:c9b25c55-dfd5-5a9b-8f36-f730d2500442"
ontology:
  "@type": "OntologyReference"
  id: "seed-library"
  version: "0.1.0"
entity:
  name: "Bean Moisture Log"
  entity_type: "observation"
  status: "active"
---

# Bean Moisture Log

Bluebell beans dried in a silica jar reached 8 percent moisture in six days. The same beans in paper packets stalled at 12 percent.

## Relationships

- derived-from [Humidity Jar Practice](/_shared/practices/humidity-jar-practice.md)
- relates-to [Bluebell Drying Bean](/_shared/varieties/bluebell-drying-bean.md)
