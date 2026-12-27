---
id: c405d93c-2127-59e8-8b4e-bd0a67a5b967
type: procedural
created: '2026-07-02T00:00:00Z'
modified: '2026-12-27T00:00:00Z'
namespace: how-to/cli
title: How to Generate Shell Completions for mif-cli
tags:
  - how-to
  - cli
  - shell-completions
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
  name: Generate Shell Completions for mif-cli
  entity_type: how-to-guide
---

# How to Generate Shell Completions for mif-cli

**`mif-cli` has no shell completions today.** These steps add a `completions` command
that prints a completion script, and then install the script for your shell.

## Prerequisites

- The `mif-rs` workspace checked out, with `cargo build -p mif-cli` working.

## Step 1 — Add clap_complete

In the root `Cargo.toml`, add `clap_complete = "4.6"` to `[workspace.dependencies]`. In
`crates/mif-cli/Cargo.toml`:

```toml
[dependencies]
clap_complete.workspace = true
```

## Step 2 — Add the command

In `crates/mif-cli/src/main.rs`, add one variant to the `Command` enum, and leave the
others as they are:

```rust
    /// Print a shell completion script.
    Completions {
        /// The shell to write it for.
        shell: clap_complete::Shell,
    },
```

## Step 3 — Run it

Add `CommandFactory` to the `clap` import. Then add one arm to the `match` in `run`:

```rust
        Command::Completions { shell } => Ok(completions(*shell)),
```

and the function that it calls. `run` returns the text, and `main` prints it:

```rust
/// The completion script for `shell`.
fn completions(shell: clap_complete::Shell) -> String {
    let mut script = Vec::new();
    clap_complete::generate(shell, &mut Cli::command(), "mif-cli", &mut script);
    String::from_utf8_lossy(&script).into_owned()
}
```

## Step 4 — Build, and print a script

```bash
cargo clippy -p mif-cli --all-targets -- -D warnings
cargo build -p mif-cli
./target/debug/mif-cli completions bash > mif-cli.bash
```

Use `zsh`, `fish`, `powershell`, or `elvish` for another shell.

## Step 5 — Install it (bash)

```bash
mkdir -p ~/.local/share/bash-completion/completions
cp mif-cli.bash ~/.local/share/bash-completion/completions/mif-cli
source ~/.local/share/bash-completion/completions/mif-cli
```

## Step 6 — Check it

Type `mif-cli `, and press Tab twice. The shell lists the commands, `completions`
among them.
