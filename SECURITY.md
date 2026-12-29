# Security Policy

## Supported Versions

| Version | Supported          |
|---------|--------------------|
| latest  | Yes                |
| < latest | No                |

## Reporting a Vulnerability

**Please do not report security vulnerabilities through public GitHub issues.**

Instead, please report them via [GitHub Security Advisories](https://github.com/modeled-information-format/mif-rs/security/advisories/new).

### What to Include

- A description of the vulnerability
- Steps to reproduce the issue
- Potential impact
- Suggested fix (if any)

### Response Timeline

- **Acknowledgment**: Within 48 hours of the report
- **Initial assessment**: Within 1 week
- **Fix and disclosure**: Coordinated with the reporter, typically within 90 days

### Disclosure Policy

We follow responsible disclosure practices:

1. The reporter privately notifies us of the vulnerability.
2. We work together to understand and fix the issue.
3. We release a patched version.
4. The vulnerability is publicly disclosed after users have had time to update.

### Scope

This policy applies to all 9 published `mif-rs` workspace crates (`mif-core`,
`mif-problem`, `mif-schema`, `mif-frontmatter`, `mif-ontology`, `mif-embed`,
`mif-store`, `mif-cli`, `mif-mcp`), to the `mif-retrieval-*` crates, which are not on
crates.io yet, and to the published artifacts of all of them. `mif-rh`, `mif-rh-cli`,
and `mif-rh-mcp` are retired and get no security fixes. Third-party
dependencies are managed via `cargo-deny` and audited regularly through our CI
pipeline.

## Security Measures

This project employs several security practices:

- **cargo-deny**: Audits dependencies for known vulnerabilities, yanked versions, license compliance, and banned crates
- **cargo-audit**: Checks for known security advisories in dependencies
- **Dependabot**: Automated dependency updates for security patches
- **No unsafe code**: `unsafe` is forbidden in every crate, with no exceptions
- **Minimal dependencies**: Only essential dependencies are included
- **SHA-pinned actions**: Every GitHub Actions `uses:` reference is pinned to a full commit SHA, enforced by a `pin-check` CI gate
- **Attested releases**: Container images are signed and attested (SLSA provenance, signature, SBOM, vulnerability report) by a centralized signer workflow. A GitHub Release is created only after its files pass verification. Crates and container images are published first and verified straight after, so check them yourself, as below, before you rely on them

## Verifying Release Artifacts

Container images are signed and attested by the centralized signer workflow
`modeled-information-format/.github/.github/workflows/sign-and-attest.yml` (SLSA Build L3:
the signing identity is the central workflow, not this repository).
Prerequisites: `gh` CLI authenticated, `cosign` installed.

There is one image for each binary. Set the one to check, and the version. Image
tags have no `v`:

```bash
IMAGE=ghcr.io/modeled-information-format/mif-rs/mif-cli   # or .../mif-mcp, .../mif-retrieval
VERSION=<X.Y.Z>
```

### Resolve the digest for a tag

This needs Docker with Buildx, and no sign-in:

```bash
DIGEST=$(docker buildx imagetools inspect "${IMAGE}:${VERSION}" --format '{{.Manifest.Digest}}')
```

### SLSA provenance

`--repo` asserts where the build ran; `--signer-workflow` asserts the
signing identity. Both are required — `--repo` alone fails by design.

```bash
gh attestation verify "oci://${IMAGE}@${DIGEST}" \
  --repo modeled-information-format/mif-rs \
  --signer-workflow modeled-information-format/.github/.github/workflows/sign-and-attest.yml \
  --predicate-type https://slsa.dev/provenance/v1
```

### Keyless signature

```bash
cosign verify "${IMAGE}@${DIGEST}" \
  --certificate-identity-regexp '^https://github.com/modeled-information-format/\.github/\.github/workflows/sign-and-attest\.yml@.*$' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
```

### SBOM and vulnerability report attestations

```bash
cosign verify-attestation "${IMAGE}@${DIGEST}" \
  --type cyclonedx \
  --certificate-identity-regexp '^https://github.com/modeled-information-format/\.github/\.github/workflows/sign-and-attest\.yml@.*$' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
# Vulnerability report: same command with
#   --type "https://in-toto.io/attestation/vulns/v0.1"
```

### Release binaries and SBOM

Binaries attached to a GitHub Release carry SLSA build provenance and a
CycloneDX SBOM attestation, both attested by this repository's own
release workflow (no `--signer-workflow` needed). Artifact names embed
the version: `<bin>-<version>-<platform>`, for each of the three
binaries (`mif-cli`, `mif-mcp`, and `mif-retrieval`, which is in no release up to
0.20.0).

```bash
gh release download v<X.Y.Z> --repo modeled-information-format/mif-rs
gh attestation verify mif-cli-<X.Y.Z>-linux-amd64 \
  --repo modeled-information-format/mif-rs
gh attestation verify mif-cli-<X.Y.Z>-linux-amd64 \
  --repo modeled-information-format/mif-rs \
  --predicate-type https://cyclonedx.org/bom
shasum -a 256 -c mif-rs-<X.Y.Z>-checksums.txt
```

A passing `gh attestation verify` is the contract: it confirms the artifact's
exact bytes are covered by a valid, keyless, digest-bound attestation from this
repo's release workflow. A single digest may legitimately carry **more than one**
attestation. When two runs happen to build the same bytes, both attestations
cover the one digest, and both are valid. Nothing in the release checks that
builds are reproducible, so do not rely on it. For releases tagged before dry-runs were made non-attesting, an
earlier `workflow_dispatch` dry-run from a feature branch did exactly this — its
subject is named for that branch's `Cargo.toml` version plus `-dev` (which is
**independent of the release tag**: a tag's binaries may also
carry a `<version>-dev` subject from a pre-release dry-run). That is
not a discrepancy — but tooling that inspects only the first
returned attestation may surface the `-dev` subject. To pin the release-specific
one, filter by the tag ref:

```bash
gh attestation verify mif-cli-<X.Y.Z>-linux-amd64 \
  --repo modeled-information-format/mif-rs --format json \
| jq -r '.[] | select(.verificationResult.signature.certificate.buildSignerURI
        | endswith("release.yml@refs/tags/v<X.Y.Z>"))
        | .verificationResult.statement.subject[0].name'
```

### Gate-verdict attestations (seam-signed)

The SAST (CodeQL), SCA (OSV), and IaC/license (Trivy) verdicts are signed over
the published source snapshot, and the container-scan (Trivy image) verdict over
the image digest, by the central attestation seam `reusable-attest-scan.yml`.
Under SLSA Build L3 the signer identity is that central workflow — so
`--signer-workflow` is **required** and `--owner`/`--repo` alone is
insufficient. Verify one signer/predicate per command:

```bash
# SAST (CodeQL), SCA (OSV), IaC/license (Trivy) verdicts over the source snapshot.
# gh release download v<X.Y.Z> --repo modeled-information-format/mif-rs first.
SUBJECT=mif-rs-<X.Y.Z>-source.tar.gz
for PT in sast sca iac-license; do
  gh attestation verify "$SUBJECT" --owner modeled-information-format \
    --signer-workflow modeled-information-format/.github/.github/workflows/reusable-attest-scan.yml \
    --predicate-type "https://modeled-information-format.github.io/attestations/${PT}/v1"
done

# Vulnerability disposition (OpenVEX) over the source snapshot. Its signer differs.
gh attestation verify "$SUBJECT" --owner modeled-information-format \
  --signer-workflow modeled-information-format/.github/.github/workflows/reusable-vex.yml \
  --predicate-type https://openvex.dev/ns/v0.2.0

# Container-scan (Trivy image) verdict over the mif-cli image digest.
gh attestation verify "oci://${IMAGE}@${DIGEST}" \
  --owner modeled-information-format \
  --signer-workflow modeled-information-format/.github/.github/workflows/reusable-attest-scan.yml \
  --predicate-type https://modeled-information-format.github.io/attestations/container-scan/v1
```

The OpenVEX document has no real entries yet. It holds one sample,
`CVE-0000-00000`, so it says nothing about a real vulnerability.

The container-scan verdict exists for the `mif-cli` image only. The other
images are built from the same base and the same lock file, so one scan stands
for all, and this command answers HTTP 404 for them.

A passing verification proves the gate **ran and recorded a verdict** bound to
the subject digest; read the predicate body for the verdict itself (signed ≠
passed).

> **Coverage by release.** The SAST (`sast/v1`) and OpenVEX verdicts were added
> to the release pipeline after the first tags. The oldest GitHub Release is
> v0.2.0. A release made before a verdict was added carries only the `sca` and `iac-license` source-snapshot
> verdicts; `gh attestation verify … --predicate-type …/sast/v1` (and the VEX
> verify) returns HTTP 404 for them — the attestation was never minted, not
> dropped. Verify only the predicates a given release actually produced.

### Published crate

The `.crate` archive served by crates.io is downloaded back from the
registry after publish, byte-compared against the locally packaged
archive, and attested — the attestation covers the bytes the registry
actually serves. This runs for every one of the 9 published crates; the
example below uses `mif-cli`:

```bash
curl -fsSL -A 'release-check' \
  -O https://static.crates.io/crates/mif-cli/mif-cli-<X.Y.Z>.crate
gh attestation verify mif-cli-<X.Y.Z>.crate --repo modeled-information-format/mif-rs
```
