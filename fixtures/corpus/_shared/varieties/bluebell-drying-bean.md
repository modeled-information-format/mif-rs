---
id: "4cb2a9ce-d8d5-5ca8-8dd0-2bfe94222795"
type: "semantic"
created: "2025-02-01T09:00:00Z"
modified: "2025-02-01T09:00:00Z"
namespace: "_shared/varieties"
title: "Bluebell Drying Bean"
summary: "A climbing bean with slate-blue seed, grown to dry."
tags:
  - "seed-variety"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2025-02-01T09:00:00Z"
  recordedAt: "2025-02-01T09:00:00Z"
  decay:
    model: "none"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "moderate_confidence"
  confidence: 0.8
relationships:
  - type: "part-of"
    target: "/_shared/varieties/dry-store-collection.md"
  - type: "uses"
    target: "/_shared/practices/pod-threshing.md"
  - type: "seedlib:grown-in"
    target: "/growers/plots/mill-plot.md"
    strength: 0.8
    metadata:
      validFrom: "2025-04-01T00:00:00Z"
      validUntil: "2026-04-01T00:00:00Z"
entities:
  - "@type": "EntityReference"
    entity:
      "@id": "urn:mif:entity:crop-family:legumes"
    entityType: "crop-family"
    name: "Legumes"
    role: "subject"
ontology:
  "@type": "OntologyReference"
  id: "seed-library"
  version: "0.1.0"
entity:
  name: "Bluebell Drying Bean"
  entity_type: "seed-variety"
  status: "active"
---

# Bluebell Drying Bean

Bluebell is a climbing bean grown for its slate-blue dry seed. It sets pods even in cool summers.

Beans pollinate themselves, so two metres between varieties is enough to keep the seed true.

## Relationships

- part-of [Dry Store Collection](/_shared/varieties/dry-store-collection.md)
- uses [Pod Threshing](/_shared/practices/pod-threshing.md)
- seedlib:grown-in [Mill Plot](/growers/plots/mill-plot.md)
