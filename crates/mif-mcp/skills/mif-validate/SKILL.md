---
name: mif-validate
description: Deterministically prove a document is MIF-conformant — schema-check its JSON-LD against the canonical mif-spec.dev schema, enforce the L1/L2/L3 floor, and verify the markdown<->JSON-LD round-trip is lossless. Use as the gate after authoring or editing any MIF document, and to convert a doc to either output form.
argument-hint: "<path to the document> [--level 1|2|3]"
---

# mif-validate

The deterministic conformance gate for the suite. **No LLM judgment is in the
conformance path** — identical input + identical resolved schema yields an
identical verdict. Backed by `ajv` (+ `ajv-formats`) against the **canonical**
schema at `https://mif-spec.dev/schema/`.

## Which gate you have

How you run the gate depends on how this skill reached you. The gate itself,
schema, level floor and lossless round trip, gives the same verdict either
way.

| This skill came from | Run the gate with |
| --- | --- |
| The mif-docs plugin (a `scripts/` folder is beside `skills/`) | The node commands under Commands below |
| The `mif-mcp` server (a `skill://` resource, no `scripts/` folder) | The server's tools, in the table below |

From `mif-mcp` there are no node scripts and nothing to hydrate: the server
carries the pinned schema. Nothing checks a document unless you call the tool,
so call it after every write of a document this gate covers.

| To do this | Call this `mif-mcp` tool |
| --- | --- |
| Gate one document at a level | `validate_mif_document` with `file` and `level` |
| Gate every document under a directory | `validate_mif_corpus` with `dir` and `level` |
| Prove the round trip is lossless | `roundtrip_mif_document` with `file` |
| Markdown to JSON-LD | `emit_jsonld_document` with `file` |
| JSON-LD to markdown | `validate_mif_document` on the JSON-LD, then `emit_markdown_document` with `file` |

The server's `emit_markdown_document` proves the round trip but does not
schema-check its input, where the node command does. Validate the JSON-LD
first so that a schema-invalid document is not projected unnoticed.

A document of `type: adr` is not gated here by either route: the ADR genre is
checked by the structured-madr Action, as the `adr` skill says.

A tool answers with the verdict, or with a problem that names what failed.
Where the text below says "exits non-zero", read "answers with a problem".

## What it proves

1. **Schema-conformant** — the doc's JSON-LD projection validates against the
   canonical `mif.schema.json`.
2. **Level floor** — `--level 1|2|3` enforces an original required-field overlay
   (`schema/profiles/level-*.json`) layered over the canonical core.
3. **Lossless round-trip** — `markdown -> JSON-LD -> markdown` loses no
   information (the two projections are deep-equal).

Fail-closed: any failure exits non-zero.

These are per-document checks. MIF 1.4.0+ Level 1 (spec §13.1) also requires
the document to sit in an OKF bundle (a directory of `.md` concept files, each
frontmatter relationship mirrored by a body link), which a single-document
check cannot see; report a per-document pass as "meets the L1 document floor",
not as bundle-level conformance.

## When reporting results

State the properties above as part of the answer, not just in your own
reasoning: say the verdict is deterministic (described above) when reporting
VALID/INVALID, and say the round-trip is lossless (described above) when
reporting an `emit-jsonld`/`emit-markdown`/`roundtrip` result.

## The schema is a refreshable cache, never the authority

This section is about the plugin's node engine. The `mif-mcp` server embeds
the schema of the MIF release it pins and fetches nothing.

The bundled schema hydrates from `mif-spec.dev` into `schema/.cache/<ver>/`
from the pinned MIF release's mirror (`MIF_SPEC_VERSION` in
`scripts/hydrate-schema.mjs`), never the floating `latest`; `schema/VENDOR.lock`
records the resolved version and a sha256 per file. A fresh install has no
cache: the first validation fetches it, checks each file against those
digests, and says so on stderr. If that fetch fails, `mif-validate` exits 3
with the reason; that is a tooling gap, not a document failure, and the remedy
is `npm run hydrate-schema` with network access. Offline, validation uses the
last hydrated version. Determinism holds *within* a resolved version.

## Commands

These run from the plugin's folder. From `mif-mcp`, use the tools in "Which
gate you have".

```bash
npm run hydrate-schema                      # refresh canonical schema cache
node scripts/mif-validate.mjs DOC.md --level 1     # gate (md or .json/.jsonld input)
node scripts/mif-convert.mjs emit-jsonld DOC.md    # markdown -> JSON-LD (either output)
node scripts/mif-convert.mjs emit-markdown DOC.json # JSON-LD -> markdown (schema-checked first)
node scripts/mif-convert.mjs roundtrip DOC.md      # lossless oracle
```

Every genre skill's `templates/good.md` MUST pass `mif-validate --level 1`. CI
runs this gate on every shipped `good.md`.
