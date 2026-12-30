# Contributing

Thank you for your interest in contributing to mif-rs!

## Prerequisites

- [Rust](https://rustup.rs/) stable, 1.99 or later — install via `rustup`, **not** Homebrew.
  The crates build with 1.95, but the lint settings need clippy 1.99
- A C compiler
- [just](https://just.systems/man/en/packages.html), which runs the project's checks. `just` alone lists them
- [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) for supply chain checks
- [Lefthook](https://lefthook.dev/install/), which runs checks before you commit and push

## Getting Started

1. Fork the repository
2. Clone your fork:

   ```bash
   git clone https://github.com/YOUR_USERNAME/mif-rs.git
   cd mif-rs
   ```

3. Install the git hooks (mirrors this repo's own CI checks locally, via
   [Lefthook](https://github.com/evilmartians/lefthook)):

   ```bash
   lefthook install
   ```

4. Create a feature branch:

   ```bash
   git switch -c feat/your-feature
   ```

5. Make your changes and verify:

   ```bash
   just check
   RUSTDOCFLAGS="-D warnings" just doc-build
   ```

   The first test run downloads the embedding model. CI runs a few more checks:
   [CI Troubleshooting](docs/runbooks/CI-TROUBLESHOOTING.md#quick-reference-ci-jobs-and-local-equivalents)
   lists each one with its local command.

6. Add what a user would notice to [CHANGELOG.md](CHANGELOG.md), under
   `## [Unreleased]`.

7. Push the branch to your fork, and open a pull request against `main`. It needs
   one approving review, and the checks `CI Checks / All Checks Pass` and
   `pin-check / pin-check`.

## Commit Conventions

This project uses [Conventional Commits](https://www.conventionalcommits.org/):

- `feat:` new features
- `fix:` bug fixes
- `docs:` documentation changes
- `refactor:` code changes that neither fix bugs nor add features
- `test:` adding or updating tests
- `chore:` maintenance tasks
- `ci:` CI/CD changes

The prefixes say what kind of change a commit is. The changelog is written by
hand: add your own entry to `CHANGELOG.md`.

## Commit Signing

This project encourages signed commits. Signed commits display a
"Verified" badge on GitHub, confirming the committer's identity.

### SSH key signing (recommended)

Most developers already have SSH keys, making this the simplest
option:

```bash
git config --global gpg.format ssh
git config --global user.signingkey ~/.ssh/id_ed25519.pub
git config --global commit.gpgsign true
```

Then upload the same public key as a **Signing Key** at
<https://github.com/settings/ssh/new> (select "Signing Key" as the
key type).

### gitsign (keyless, Sigstore OIDC)

For fully keyless signing via your GitHub/Google/Microsoft identity:

```bash
brew install sigstore/tap/gitsign          # macOS
# or: go install github.com/sigstore/gitsign@latest

git config --global gpg.format x509
git config --global gpg.x509.program gitsign
git config --global commit.gpgsign true
```

Each commit opens a browser for OIDC authentication. No keys to
manage.

## Pull Request Checklist

Before submitting a PR, ensure:

- [ ] `just check` passes
- [ ] Documentation builds without warnings (`RUSTDOCFLAGS="-D warnings" just doc-build`)
- [ ] `CHANGELOG.md` has an entry under `## [Unreleased]`, if a user would notice the change
- [ ] Public items have documentation with `# Examples` and `# Errors`
- [ ] No `unwrap()`, `expect()`, or `panic!()` in library code
- [ ] Error types use `thiserror`, and a new error has its page (see [Adding an error](#adding-an-error))
- [ ] Recommended: commits are signed (see [Commit Signing](#commit-signing))
- [ ] `lefthook install` has been run, so the pre-commit/pre-push hooks caught
      the above locally before pushing

## Code Style

This project enforces strict linting via clippy with pedantic and nursery
lint groups. Key rules:

- **No panics in library code**: Use `Result` types for fallible operations
- **Document all public items**: Include examples and error conditions
- **Prefer borrowing**: Use `&str` over `String`, `&[T]` over `Vec<T>`
- **Use `const fn`** where possible
- **Line length**: 100 characters maximum

See [AGENTS.md](AGENTS.md) for detailed coding patterns and examples.

## Adding an Error

Each error has a page that its `type` URI leads to, and a test fails without it:

1. Add the variant to the crate's error enum, and its arms in `to_problem()` and
   `meta()`.
2. Add the page `docs/references/errors/<slug>/v1.md`, in the form of its
   neighbors, and list it in `docs/references/errors/index.md`.
3. Run `cargo test -p mif-problem`, which checks that every error has a page.

## Operational Runbooks

For ongoing project operations, see the runbooks in [`docs/runbooks/`](docs/runbooks/):

- [Releasing](docs/runbooks/RELEASING.md) — End-to-end release process
- [Dependency Updates](docs/runbooks/DEPENDENCY-UPDATES.md) — Dependabot policy and manual auditing
- [Security Response](docs/runbooks/SECURITY-RESPONSE.md) — Vulnerability triage and disclosure
- [CI Troubleshooting](docs/runbooks/CI-TROUBLESHOOTING.md) — Common CI failure patterns and fixes

## AI-Assisted Contributions

AI-assisted contributions are welcome. If using AI tools, please ensure
generated code follows the same quality standards as hand-written code.
See `AGENTS.md` and `.github/copilot-instructions.md` for AI-specific
guidelines.
