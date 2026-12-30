---
id: 00000000-0000-4000-8000-000000000003
type: semantic
created: '2026-01-01T00:00:00Z'
title: Sea Heron
namespace: _semantic/harbors
ontology:
  id: harbor
  version: 1.0.0
entity:
  name: Sea Heron
  entity_type: ferry
  length: 42
citations:
  - '@type': Citation
    citationType: documentation
    citationRole: source
    title: Invented harbor register
    url: https://example.com/register
relationships:
  - type: moors-at
    target: urn:mif:00000000-0000-4000-8000-000000000001
    metadata:
      season: winter
  - type: guided-by
    target: urn:mif:entity:harbor-pilot:ada-reyes
  - type: guided-by
    target: urn:mif:entity:senior-pilot:bo-lind
---

Sea Heron is invented.
