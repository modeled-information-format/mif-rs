---
mode: ask
description: Add a new thiserror variant with proper attributes
---

# Add Error Variant

Add a new variant to an existing `thiserror` error enum.

## Inputs

- **Error enum**: Which error type to extend (e.g., `StoreError` in `crates/mif-store/src/lib.rs`)
- **Variant name**: Name for the new variant (PascalCase)
- **Message**: Human-readable error message for `#[error(...)]`
- **Fields**: Any fields the variant should carry

## Steps

1. Add the new variant to the error enum with `#[error("...")]` attribute
2. If wrapping another error, use `#[from]` or `#[source]` as appropriate:
   - `#[from]` for automatic conversion (one per source type)
   - `#[source]` for manual conversion or multiple variants from same type
3. Update any match arms that handle this error enum exhaustively
4. If the crate's error enum implements `ToProblem` (`mif-core`'s `FoldersError` and `BundleError`, `mif-schema`, `mif-ontology`, `mif-frontmatter`, `mif-embed`, `mif-store`, `mif-cli`'s `CliError`, `mif-mcp`'s `McpError`, and every `mif-retrieval-*` crate's error all do), you must also add a corresponding match arm in `to_problem()` (and typically `meta()`) for the new variant — the match is exhaustive, so omitting this fails to compile
5. Add the page `docs/references/errors/<slug>/v1.md` in the form of its neighbors, and list it in
   `docs/references/errors/index.md` — a test in `mif-problem` fails without the page
6. Add a unit test verifying the error Display output
7. Update doc comments on functions that can now return this variant
8. Run `just check`
