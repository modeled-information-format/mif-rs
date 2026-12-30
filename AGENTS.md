# AGENTS.md

Instructions for AI coding agents working on this Rust project.

**Read [CLAUDE.md](CLAUDE.md) for the full rules**, whatever agent you are. It has the
steps to add a type or an error, and the documentation standard. Run `just check`
before you commit.

## Project Context

- **Language**: Rust (edition 2024, MSRV 1.95)
- **Build System**: Cargo
- **Linting**: clippy with pedantic and nursery lints
- **Formatting**: rustfmt (100-char lines, 4-space indent)
- **Error Handling**: `thiserror` for custom error types
- **Testing**: Built-in test framework (proptest is NOT currently a workspace dependency — see CLAUDE.md's Testing section for the pattern if adding it)
- **Supply Chain**: cargo-deny for dependency auditing

## File Structure

Virtual Cargo workspace, its members under `crates/`:

```text
crates/
  mif-core/src/         # Shared types: OntologyReference, EntityReference, EntityData, ConceptType
  mif-problem/src/      # RFC 9457 Problem Details error envelopes
  mif-schema/src/       # JSON Schema validation (vendored schemas under src/schemas/)
  mif-ontology/src/     # Ontology extends-chain resolution, the check of records, MIF-level classification model
  mif-frontmatter/src/  # Markdown frontmatter <-> JSON-LD lossless round-trip
  mif-resolve/src/      # Identifier resolution (urn:mif:) in bundles and other sources, with ontology checks
  mif-embed/src/        # Local sentence-embedding inference
  mif-store/src/        # SQLite vector store for document embeddings
  mif-cli/src/          # CLI binary (fourteen subcommands — see this repo's CLAUDE.md for the full list)
  mif-mcp/src/          # MCP server binary (fifteen tools — see this repo's CLAUDE.md for the full list)
  mif-retrieval-*/src/  # Search and graph retrieval: libraries, and the binary mif-retrieval in mif-retrieval-cli
```

## Build and Test Commands

```bash
cargo build --workspace                                              # Build
cargo test --workspace --all-features                                # Run all tests
just test-alone                                                      # Test mif-cli and mif-mcp as a release builds them
cargo clippy --workspace --all-targets --all-features -- -D warnings # Lint
cargo fmt --all -- --check                                           # Check formatting
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features # Build docs
cargo deny check                                                     # Supply chain audit
just eval-ci                                                         # Fast retrieval evaluation, no search model
```

## Code Rules

### Never Panic in Library Code

Do not use `unwrap()`, `expect()`, or `panic!()`. Always return `Result`:

```rust
pub fn parse(input: &str) -> Result<Value, Error> {
    input.parse().map_err(Error::Parse)
}
```

### Use thiserror for Errors

```rust
use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
```

### Document All Public Items

Include `# Examples` and `# Errors` sections:

```rust
/// Processes the input data.
///
/// # Errors
///
/// Returns [`Error::InvalidInput`] if the input is empty.
///
/// # Examples
///
/// ```rust
/// use mif_core::process;
/// let result = process("data")?;
/// # Ok::<(), mif_core::Error>(())
/// ```
pub fn process(input: &str) -> Result<Output, Error> {
    // implementation
}
```

### Prefer Borrowing Over Ownership

```rust
// Preferred
pub fn process(data: &[u8]) -> Result<Vec<u8>, Error> { ... }

// Avoid
pub fn process(data: Vec<u8>) -> Result<Vec<u8>, Error> { ... }
```

### Use const fn Where Possible

```rust
#[must_use]
pub const fn new() -> Self {
    Self { value: 0 }
}
```

## Testing Patterns

### Unit Tests

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_success() {
        let result = function(valid_input);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_error() {
        let result = function(invalid_input);
        assert!(matches!(result, Err(Error::InvalidInput(_))));
    }
}
```

### Property-Based Tests

Only if `proptest` gets added as a dependency first — it is not one today:

```rust
use proptest::prelude::*;

proptest! {
    #[test]
    fn roundtrip(input in any::<i64>()) {
        let encoded = encode(input);
        prop_assert_eq!(decode(&encoded)?, input);
    }
}
```

## Forbidden Patterns

- `unsafe` blocks — no exceptions; `Cargo.toml` sets `unsafe_code = "forbid"` workspace-wide, so there is no justification path and such code cannot compile
- `unwrap()`, `expect()`, `panic!()` in library code
- `todo!()`, `unimplemented!()`
- `dbg!()`, `print!()`, `println!()`, `eprint!()`, `eprintln!()`
