import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig } from "astro/config";
import { satteri } from "@astrojs/markdown-satteri";
import starlight from "@astrojs/starlight";
import starlightLlmsTxt from "starlight-llms-txt";
import astroMermaid from "astro-mermaid";
import retrievalLinks from "./src/plugins/retrieval-links.mjs";

// mif-rs documentation site — Astro + Starlight, modeled on the org's
// doc-site (same llms.txt + Mermaid + mif-brand wiring). Deployed to project
// Pages at /mif-rs. The error-reference catalog (docs/references/errors/),
// the ADR log (docs/adr/), docs/DEPLOYMENT.md, docs/runbooks/, docs/security/,
// and the pages of mif-retrieval (docs/retrieval/) are sourced via src/content/docs symlinks (see
// src/content.config.ts) — the error catalog's markdown is also
// mif_problem::ERROR_TYPE_BASE_URI's dereference target, not just site content.
const repoRoot = join(dirname(fileURLToPath(import.meta.url)), "..");
const githubRepo = "https://github.com/modeled-information-format/mif-rs";
const base = "/mif-rs";

// Driven by `cargo metadata`, not a hand-written list — mirrors this repo's
// own publish.yml/release.yml convention of resolving workspace members
// dynamically so a crate add/remove/rename needs no manual sidebar edit.
// Only crates with a README.md get a sidebar entry, so a future crate
// without one is silently skipped rather than linking to a 404.
function crateSidebarItems() {
  let raw;
  try {
    raw = execFileSync(
      "cargo",
      ["metadata", "--no-deps", "--format-version", "1"],
      { cwd: repoRoot, encoding: "utf-8" },
    );
  } catch (cause) {
    throw new Error(
      "Failed to run `cargo metadata` while building the Crates sidebar — " +
        "is a Rust toolchain installed and on PATH?",
      { cause },
    );
  }
  const { packages } = JSON.parse(raw);
  return packages
    .map((pkg) => pkg.name)
    .filter((name) => existsSync(join(repoRoot, "crates", name, "README.md")))
    .sort()
    .map((name) => ({
      label: name,
      link: `${githubRepo}/blob/main/crates/${name}/README.md`,
    }));
}

export default defineConfig({
  site: "https://mif-spec.dev",
  base,
  // The decision records were renamed from NNNN-title to ADR-NNN-title in
  // December 2026. Each old route redirects to the record's new route.
  redirects: {
    "/adr/0001-use-architectural-decision-records/": "/mif-rs/adr/adr-001-use-architectural-decision-records/",
    "/adr/0002-documentation-directory-structure/": "/mif-rs/adr/adr-002-documentation-directory-structure/",
    "/adr/0003-virtual-cargo-workspace/": "/mif-rs/adr/adr-003-virtual-cargo-workspace/",
    "/adr/0004-libraries-never-depend-on-binaries/": "/mif-rs/adr/adr-004-libraries-never-depend-on-binaries/",
    "/adr/0005-per-crate-thiserror-error-enums/": "/mif-rs/adr/adr-005-per-crate-thiserror-error-enums/",
    "/adr/0006-vendor-json-schema-at-compile-time/": "/mif-rs/adr/adr-006-vendor-json-schema-at-compile-time/",
    "/adr/0007-generic-frontmatter-passthrough/": "/mif-rs/adr/adr-007-generic-frontmatter-passthrough/",
    "/adr/0008-hand-written-core-types-not-codegen/": "/mif-rs/adr/adr-008-hand-written-core-types-not-codegen/",
    "/adr/0009-pedantic-clippy-lint-groups/": "/mif-rs/adr/adr-009-pedantic-clippy-lint-groups/",
    "/adr/0010-release-profile-panic-abort/": "/mif-rs/adr/adr-010-release-profile-panic-abort/",
    "/adr/0011-ban-openssl-and-atty/": "/mif-rs/adr/adr-011-ban-openssl-and-atty/",
    "/adr/0012-cargo-chef-docker-layer-caching/": "/mif-rs/adr/adr-012-cargo-chef-docker-layer-caching/",
    "/adr/0013-chainguard-glibc-dynamic-container-base/": "/mif-rs/adr/adr-013-chainguard-glibc-dynamic-container-base/",
    "/adr/0014-ghcr-package-visibility-manual-process/": "/mif-rs/adr/adr-014-ghcr-package-visibility-manual-process/",
    "/adr/0015-local-embeddings-sqlite-vector-store/": "/mif-rs/adr/adr-015-local-embeddings-sqlite-vector-store/",
    "/adr/0016-lefthook-ci-parity-git-hooks/": "/mif-rs/adr/adr-016-lefthook-ci-parity-git-hooks/",
    "/adr/0017-rfc9457-error-uri-hosted-on-pages/": "/mif-rs/adr/adr-017-rfc9457-error-uri-hosted-on-pages/",
    "/adr/0018-rustdoc-and-starlight-unified-pages-deployment/": "/mif-rs/adr/adr-018-rustdoc-and-starlight-unified-pages-deployment/",
    "/adr/0019-mif-rh-crates-in-mif-rs-workspace/": "/mif-rs/adr/adr-019-mif-rh-crates-in-mif-rs-workspace/",
    "/adr/0020-mif-rh-mcp-stdio-only-transport/": "/mif-rs/adr/adr-020-mif-rh-mcp-stdio-only-transport/",
    "/adr/0021-passage-level-embedding-and-search/": "/mif-rs/adr/adr-021-passage-level-embedding-and-search/",
    "/adr/0022-hybrid-search-and-stored-passage-text/": "/mif-rs/adr/adr-022-hybrid-search-and-stored-passage-text/",
    "/adr/0023-xdg-folders-for-user-files/": "/mif-rs/adr/adr-023-xdg-folders-for-user-files/",
    "/adr/0024-mif-mcp-serves-skills-and-tasks/": "/mif-rs/adr/adr-024-mif-mcp-serves-skills-and-tasks/",
    "/adr/0025-mif-mcp-serves-interactive-views/": "/mif-rs/adr/adr-025-mif-mcp-serves-interactive-views/",
  },
  // The references/, adr/, and deployment.md paths are symlinked into
  // src/content/docs. Without preserveSymlinks, Vite resolves a symlinked
  // file to its real repo-root path, where the site's own node_modules can't
  // be found during dev/build.
  vite: { resolve: { preserveSymlinks: true } },
  // The default processor of Astro 7, with one plugin for docs/retrieval/.
  // astro-mermaid adds its own to it.
  markdown: {
    processor: satteri({
      mdastPlugins: [retrievalLinks({ repoRoot, base, repoUrl: githubRepo })],
    }),
  },
  integrations: [
    astroMermaid(),
    starlight({
      plugins: [starlightLlmsTxt()],
      title: "mif-rs",
      customCss: ["./src/styles/mif-brand.css"],
      logo: {
        light: "./src/assets/logo-light.svg",
        dark: "./src/assets/logo-dark.svg",
        replacesTitle: true,
      },
      social: [
        {
          icon: "github",
          label: "GitHub",
          href: githubRepo,
        },
      ],
      sidebar: [
        {
          label: "Reference",
          items: [
            { label: "Error catalog", link: "/references/errors/" },
            { label: "Rust API docs (rustdoc)", link: "/rustdoc/mif_core/" },
          ],
        },
        {
          label: "Tutorials",
          items: [{ autogenerate: { directory: "tutorials" } }],
        },
        {
          label: "Retrieval",
          items: [
            { label: "Overview", link: "/retrieval/" },
            {
              label: "Tutorials",
              items: [{ autogenerate: { directory: "retrieval/tutorials" } }],
            },
            {
              label: "How-to guides",
              items: [{ autogenerate: { directory: "retrieval/how-to" } }],
            },
            {
              label: "Reference",
              items: [{ autogenerate: { directory: "retrieval/reference" } }],
            },
            {
              label: "Explanation",
              items: [{ autogenerate: { directory: "retrieval/explanation" } }],
            },
            {
              label: "Specifications",
              collapsed: true,
              items: [
                { label: "Concept: requirements", link: "/retrieval/specs/graph-rag/requirements/" },
                { label: "Concept: design and decision log", link: "/retrieval/specs/graph-rag/design/" },
                { label: "Concept: tasks", link: "/retrieval/specs/graph-rag/tasks/" },
                { label: "Scale: requirements", link: "/retrieval/specs/graph-rag-scale/requirements/" },
                { label: "Scale: design", link: "/retrieval/specs/graph-rag-scale/design/" },
                { label: "Scale: tasks", link: "/retrieval/specs/graph-rag-scale/tasks/" },
              ],
            },
            {
              label: "Proposals to the specification",
              collapsed: true,
              items: [{ autogenerate: { directory: "retrieval/proposals" } }],
            },
            {
              label: "Audits",
              collapsed: true,
              items: [{ autogenerate: { directory: "retrieval/audits" } }],
            },
          ],
        },
        {
          label: "Architecture Decision Records",
          items: [{ autogenerate: { directory: "adr" } }],
        },
        {
          label: "Runbooks",
          items: [
            { label: "Deploying a release", link: "/deployment/" },
            { label: "Releasing mif-rs", link: "/runbooks/releasing/" },
            { label: "Troubleshooting a failing CI run", link: "/runbooks/ci-troubleshooting/" },
            { label: "Managing dependency updates", link: "/runbooks/dependency-updates/" },
            { label: "Responding to a security report", link: "/runbooks/security-response/" },
          ],
        },
        {
          label: "Security",
          items: [
            { label: "Signed releases & SLSA provenance", link: "/security/signed-releases/" },
            { label: "Attested delivery, end to end", link: "/security/attested-delivery/" },
          ],
        },
        {
          // Rendered as external GitHub pages (not symlinked into the
          // content collection like the ADRs/deployment guide) so these
          // stay the single crates.io-facing README, with no duplicated or
          // drifting copy inside the site.
          label: "Crates",
          items: crateSidebarItems(),
        },
        {
          label: "MIF ecosystem",
          items: [
            { label: "MIF home", link: "https://mif-spec.dev/" },
            { label: "Ecosystem docs", link: "https://mif-spec.dev/docs/" },
            { label: "mif-release", link: "https://mif-spec.dev/mif-release/" },
            { label: "mif-docs", link: "https://mif-spec.dev/mif-docs-plugin/" },
            { label: "Ontology corpus", link: "https://mif-spec.dev/ontologies/" },
            { label: "Plugin marketplace", link: "https://mif-spec.dev/claude-code-plugins/" },
            { label: "Structured MADR", link: "https://smadr.dev/" },
            { label: "Specification (mif-spec.dev)", link: "https://mif-spec.dev/introduction/" },
          ],
        },
      ],
    }),
  ],
});
