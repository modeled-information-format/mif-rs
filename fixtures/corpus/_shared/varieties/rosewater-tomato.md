---
id: "78e80038-67d7-54b5-ab7c-c7325a5afe5a"
type: "semantic"
created: "2025-02-01T09:00:00Z"
modified: "2025-02-01T09:00:00Z"
namespace: "_shared/varieties"
title: "Rosewater Tomato"
summary: "A pink slicing tomato bred in the Quillmere glasshouse."
tags:
  - "seed-variety"
aliases:
  - "Rosewater"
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
    target: "urn:mif:d96efd35-d97e-5859-9a7f-d8fc0a8004fb"
  - type: "part-of"
    target: "/_shared/varieties/glasshouse-collection.md"
  - type: "uses"
    target: "/_shared/practices/wet-fermentation.md"
  - type: "seedlib:grown-in"
    target: "/growers/plots/lantern-glasshouse.md"
entities:
  - "@type": "EntityReference"
    entity:
      "@id": "urn:mif:entity:crop-family:nightshades"
    entityType: "crop-family"
    name: "Nightshades"
    role: "subject"
  - "@type": "EntityReference"
    entity:
      "@id": "urn:mif:entity:person:ines-varga"
    entityType: "person"
    name: "Ines Varga"
    role: "breeder"
ontology:
  "@type": "OntologyReference"
  id: "seed-library"
  version: "0.1.0"
entity:
  name: "Rosewater Tomato"
  entity_type: "seed-variety"
  status: "active"
---

# Rosewater Tomato

Rosewater is a pink slicing tomato with few seeds. It was selected over six summers from a chance cross.

The fruit splits if watering is uneven in August.

## Relationships

- derived-from [Old Quay Tomato](urn:mif:d96efd35-d97e-5859-9a7f-d8fc0a8004fb)
- part-of [Glasshouse Collection](/_shared/varieties/glasshouse-collection.md)
- uses [Wet Fermentation](/_shared/practices/wet-fermentation.md)
- seedlib:grown-in [Lantern Glasshouse](/growers/plots/lantern-glasshouse.md)
