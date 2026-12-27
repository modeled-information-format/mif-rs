---
id: 7adb6c79-179b-56db-b37c-a28d5c5f6fcc
type: procedural
created: '2026-07-02T00:00:00Z'
modified: '2026-12-27T00:00:00Z'
namespace: how-to/cli
title: How to Generate Man Pages for mif-cli
tags:
  - how-to
  - cli
  - man-pages
  - mif-cli
temporal:
  '@type': TemporalMetadata
  validFrom: '2026-07-02T00:00:00Z'
  recordedAt: '2026-07-02T00:00:00Z'
  ttl: P1Y
ontology:
  '@type': OntologyReference
  id: mif-docs
  version: 1.0.0
  uri: https://mif-spec.dev/ontologies/mif-docs
entity:
  name: Generate Man Pages for mif-cli
  entity_type: how-to-guide
---

# How to Generate Man Pages for mif-cli

**`mif-cli` has no man pages today.** These steps add them: they change the crate so
that a build writes a manual page for each command, from the `clap` definition.
Without them, `mif-cli <command> --help` has the same text.

## Prerequisites

- The `mif-rs` workspace checked out, with `cargo build -p mif-cli` working.

## Step 1 — Move the command-line definition into its own module

`build.rs` cannot use private items of `main.rs`. **Move** the existing `Cli`,
`Command`, and `OntologyCommand`, with their attributes and doc comments, from
`crates/mif-cli/src/main.rs` to a new `crates/mif-cli/src/cli.rs`. Do not write them
again: a copy loses commands and arguments.

Start the new file with:

```rust
//! The command line, shared with `build.rs`.

use std::path::PathBuf;

use clap::{Parser, Subcommand};
```

Make the three types and the fields of `Cli` `pub`. Then, in `main.rs`, change the
`clap` import and add the module:

```rust
use clap::Parser;

use crate::cli::{Cli, Command, OntologyCommand};

mod cli;
```

## Step 2 — Add the build dependencies

In the root `Cargo.toml`, add `clap_mangen = "0.3"` to `[workspace.dependencies]`. In
`crates/mif-cli/Cargo.toml`:

```toml
[build-dependencies]
clap.workspace = true
clap_mangen.workspace = true
```

## Step 3 — Write the build script

```rust
//! Writes the man pages of `mif-cli` to `OUT_DIR/man`.
// crates/mif-cli/build.rs

use std::path::PathBuf;
use std::{env, fs, io::Write};

use clap::CommandFactory;

#[path = "src/cli.rs"]
mod cli;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Not `println!`, which this workspace's lints deny.
    writeln!(std::io::stdout(), "cargo:rerun-if-changed=src/cli.rs")?;

    let man_dir = PathBuf::from(env::var_os("OUT_DIR").ok_or("OUT_DIR is not set")?).join("man");
    fs::create_dir_all(&man_dir)?;
    clap_mangen::generate_to(cli::Cli::command(), &man_dir)?;
    Ok(())
}
```

`generate_to` writes `mif-cli.1` and one page for each command, those below
`ontology` included.

## Step 4 — Build, and read a page

```bash
cargo clippy -p mif-cli --all-targets -- -D warnings
cargo build -p mif-cli
MAN_DIR=$(find target/debug/build -path '*mif-cli*/out/man' -type d | tail -1)
ls "$MAN_DIR"
man "$MAN_DIR/mif-cli.1"
```

The list has one page for each command that `mif-cli --help` names, and `man` shows
the first one.
