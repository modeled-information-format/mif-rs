---
id: 2c3f8e74-5d90-4f3b-9ea6-7a4c9d3f6b82
type: procedural
created: '2019-04-02T11:00:00Z'
modified: '2019-10-20T16:45:00Z'
namespace: tarn-skerry/procedures
title: 'Sounding the Fog Signal'
tags:
  - procedure
  - fog
ontology:
  '@type': OntologyReference
  id: tarn-signals
  version: 0.9.0
temporal:
  '@type': TemporalMetadata
  validFrom: '2019-04-02T00:00:00Z'
  recordedAt: '2019-04-02T11:00:00Z'
  ttl: P1Y
provenance:
  '@type': Provenance
  sourceType: user_explicit
  trustLevel: verified
relationships:
  - type: relates-to
    target: lamp-room.md
  - type: depends-on
    target: /stations/generator.md
---

# Sounding the Fog Signal

Sound the signal whenever the far marker cannot be seen from the gallery.

## Before starting

- Check the compressor oil level.
- Confirm the standby generator is ready, since the compressor draws more
  than the battery bank can give.

## Sounding

Open the air valve and set the timer to one blast of three seconds every
forty-five seconds. Enter the start time in the station log.
