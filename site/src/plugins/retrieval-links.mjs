// Makes the pages under docs/retrieval/ read the same on GitHub and on the
// site.
//
// They link to each other the way GitHub follows: by file
// (`../reference/cli.md`, `/docs/retrieval/specs/graph-rag/design.md`). Astro
// writes an address as it is, and no route ends in `.md`, so each such link is
// turned into the page's route here, at build time. A link to a file that is not
// on the site goes to that file on GitHub. A link to nothing stops the build.
//
// It also drops a page's `# Heading`: Starlight writes the title from the front
// matter, and the page would have two.
//
// Pages outside docs/retrieval/ are left alone: they write their links in full.
import { existsSync, realpathSync, statSync } from "node:fs";
import { dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const SCHEME = /^[a-z][a-z0-9+.-]*:/i;

/** The route of a page of docs/, as Starlight names it. */
function routeOf(pathInDocs) {
  const parts = pathInDocs
    .replace(/\.mdx?$/, "")
    .toLowerCase()
    .split("/");
  if (parts.at(-1) === "index") parts.pop();
  return parts.length ? `${parts.join("/")}/` : "";
}

/**
 * @param {{ repoRoot: string, base: string, repoUrl: string }} site
 * @returns a plugin for `satteri({ mdastPlugins })`
 */
export default function retrievalLinks({ repoRoot, base, repoUrl }) {
  const docs = join(repoRoot, "docs");
  const content = join(repoRoot, "site", "src", "content", "docs");
  const pages = join(docs, "retrieval") + sep;

  /** The real path of the page, or undefined when it is not one of these. */
  function pageOf(context) {
    if (!context.fileURL) return undefined;
    // The page is read through the links in src/content/docs.
    const file = realpathSync(fileURLToPath(context.fileURL));
    return file.startsWith(pages) ? file : undefined;
  }

  function addressOf(url, page) {
    if (!url || url.startsWith("#") || url.startsWith("//") || SCHEME.test(url)) return url;
    const [, path, hash] = /^([^#]*)(.*)$/.exec(url);
    const target = path.startsWith("/") ? join(repoRoot, path) : resolve(dirname(page), path);
    if (!existsSync(target)) throw new Error(`${page} links to ${url}, which is not there`);
    const inDocs = relative(docs, target).split(sep).join("/");
    // The site has a page if the first folder of its path is linked there.
    const onSite =
      /\.mdx?$/.test(target) && !inDocs.startsWith("..") && existsSync(join(content, inDocs));
    if (onSite) return `${base}/${routeOf(inDocs)}${hash}`;
    const kind = statSync(target).isDirectory() ? "tree" : "blob";
    return `${repoUrl}/${kind}/main/${relative(repoRoot, target).split(sep).join("/")}${hash}`;
  }

  function rewrite(node, context) {
    const page = pageOf(context);
    if (!page) return;
    const address = addressOf(node.url, page);
    if (address !== node.url) context.setField(node, "url", address);
  }

  return {
    name: "retrieval-links",
    link: rewrite,
    definition: rewrite,
    heading(node, context) {
      if (node.depth === 1 && pageOf(context)) context.removeNode(node);
    },
  };
}
