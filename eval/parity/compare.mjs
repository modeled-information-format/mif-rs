// Asks the Obsidian plugin and mif-retrieval the same questions about the same
// documents, and reports every answer that differs (Requirement 7.5).
//
// The plugin runs as its own Node harness serves it, without Obsidian, at the
// commit in eval/plugin.lock; the documents are those of the commit in
// eval/gold.lock. Differences that are intended are in
// docs/retrieval/reference/plugin-parity.md, and are evened out here, each where the
// comment says so.
//
// Usage: node eval/parity/compare.mjs <mif-retrieval binary> <plugin clone> <corpus clone>

import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, symlinkSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { createServer } from "node:net";
import { dirname, join, relative, resolve, sep } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath, pathToFileURL } from "node:url";

// The plugin reads a date-time without a zone in local time, and mif-retrieval
// in UTC (D18).
process.env.TZ = "UTC";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const [binary, pluginRepo, corpusRepo] = process.argv.slice(2).map((path) => resolve(path));
if (!corpusRepo) throw new Error("usage: compare.mjs <mif-retrieval binary> <plugin clone> <corpus clone>");
const work = join(root, "target/parity");
const AS_OF = "2026-12-01T00:00:00Z";

const pinned = (file, section) => {
  const text = readFileSync(join(root, file), "utf8");
  const from = section ? text.slice(text.indexOf(`[${section}]`)) : text;
  return from.match(/^commit = "([0-9a-f]{40})"/m)[1];
};

/** The files of `repo` at `commit`, in a folder of their own. */
const checkout = (repo, commit, name) => {
  const to = join(work, name);
  mkdirSync(to, { recursive: true });
  const tar = execFileSync("git", ["-C", repo, "archive", commit], { maxBuffer: 2 ** 30 });
  execFileSync("tar", ["-x", "-C", to], { input: tar });
  return to;
};

// --- the two servers ---------------------------------------------------------------

/** What the plugin reads of the vault at `folder`. */
const vault = (folder) => {
  const notes = {}, dot = {};
  const walk = (at) => {
    for (const entry of readdirSync(at, { withFileTypes: true })) {
      const path = join(at, entry.name);
      if (entry.isDirectory()) walk(path);
      else if (/\.(md|ya?ml|json|jsonld|base|txt)$/i.test(entry.name) && statSync(path).size < 2_000_000) {
        const name = relative(folder, path).split(sep).join("/");
        const hidden = name.split("/").some((part) => part.startsWith("."));
        (hidden ? dot : notes)[name] = readFileSync(path, "utf8");
      }
    }
  };
  walk(folder);
  return { notes, dot };
};

const freePort = () => new Promise((done, fail) => {
  const server = createServer();
  server.on("error", fail);
  server.listen(0, "127.0.0.1", () => {
    const { port } = server.address();
    server.close(() => done(port));
  });
});

async function startPlugin(folder, corpus) {
  const modules = join(pluginRepo, "node_modules");
  if (!existsSync(modules)) throw new Error(`run npm ci in ${pluginRepo} first`);
  const lock = (text) => JSON.stringify(JSON.parse(text).packages);
  if (lock(readFileSync(join(folder, "package-lock.json"), "utf8")) !== lock(readFileSync(join(pluginRepo, "package-lock.json"), "utf8"))) {
    throw new Error(`the packages in ${modules} are not those of the pinned commit; check it out there and run npm ci`);
  }
  symlinkSync(modules, join(folder, "node_modules"));
  // Its sources import validators that it generates from its schemas.
  execFileSync(process.execPath, ["scripts/build-validators.mjs"], { cwd: folder, stdio: ["ignore", "ignore", "inherit"] });
  const { build } = createRequire(join(folder, "package.json"))("esbuild");
  const outfile = join(work, "memory-vault.mjs");
  // As evals/mcp-client/memory.mjs bundles it, which serves only its own vault.
  await build({
    entryPoints: [join(folder, "evals/mcp-client/memory-vault.ts")],
    outfile,
    bundle: true,
    platform: "node",
    format: "esm",
    target: "node20",
    alias: { obsidian: join(folder, "tests/support/obsidian-stub.ts") },
    banner: { js: 'import { createRequire as __cr } from "node:module"; const require = __cr(import.meta.url);' },
    logLevel: "error",
  });
  const { startMemoryVault } = await import(pathToFileURL(outfile).href);
  const token = "parity".repeat(8);
  const server = await startMemoryVault({ ...vault(corpus), settings: { mcpGraphTools: true }, port: await freePort(), token });
  let id = 0, session;
  const post = async (message) => {
    const response = await fetch(server.url, {
      method: "POST",
      headers: {
        authorization: `Bearer ${token}`,
        accept: "application/json, text/event-stream",
        "content-type": "application/json",
        "mcp-protocol-version": "2025-11-25",
        ...(session ? { "mcp-session-id": session } : {}),
      },
      body: JSON.stringify({ jsonrpc: "2.0", ...message }),
    });
    session ??= response.headers.get("mcp-session-id") ?? undefined;
    const text = await response.text();
    if (!text) return undefined;
    const data = response.headers.get("content-type")?.includes("event-stream")
      ? text.split("\n").filter((line) => line.startsWith("data: ")).map((line) => JSON.parse(line.slice(6)))
      : [JSON.parse(text)];
    return data.find((answer) => answer.id === message.id);
  };
  const ask = async (method, params) => {
    id += 1;
    const answer = await post({ id, method, params });
    if (!answer || answer.error) throw new Error(`${method}: ${JSON.stringify(answer?.error ?? "no answer")}`);
    return answer.result;
  };
  await ask("initialize", { protocolVersion: "2025-11-25", capabilities: {}, clientInfo: { name: "parity", version: "1" } });
  await post({ method: "notifications/initialized" });
  return {
    call: async (tool, args) => {
      const answer = await ask("tools/call", { name: `mif_vault_${tool}`, arguments: { ...args, response_format: "json" } });
      if (answer.isError) return { refused: answer.content?.[0]?.text };
      return answer.structuredContent ?? JSON.parse(answer.content[0].text);
    },
    close: () => server.close(),
  };
}

async function startOurs(corpus) {
  const scopes = join(work, "scopes.toml"), index = join(work, "index.db"), config = join(work, "config.toml");
  writeFileSync(scopes, '[[rules]]\npath = "**"\nscope = "local/_shared"\n');
  writeFileSync(config, "");
  const common = ["--index", index, "--config", config];
  execFileSync(binary, ["index", corpus, ...common, "--scopes", scopes, "--json", "--log-level", "off"], { stdio: ["ignore", "pipe", "inherit"], maxBuffer: 2 ** 30 });
  const child = spawn(binary, ["serve", corpus, ...common, "--scope", "local/_shared", "--stdio", "--log-level", "off"], { stdio: ["pipe", "pipe", "inherit"] });
  const waiting = new Map();
  createInterface({ input: child.stdout }).on("line", (line) => {
    const answer = JSON.parse(line);
    waiting.get(answer.id)?.(answer);
    waiting.delete(answer.id);
  });
  let id = 0;
  const send = (message) => child.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", ...message })}\n`);
  const ask = async (method, params) => {
    id += 1;
    const answer = new Promise((done) => waiting.set(id, done));
    send({ id, method, params });
    const { result, error } = await answer;
    if (error) throw new Error(`${method}: ${JSON.stringify(error)}`);
    return result;
  };
  await ask("initialize", { protocolVersion: "2025-11-25", capabilities: {}, clientInfo: { name: "parity", version: "1" } });
  send({ method: "notifications/initialized" });
  return {
    call: async (tool, args) => {
      const answer = await ask("tools/call", { name: `mif_retrieval_${tool}`, arguments: args });
      if (answer.isError) return { refused: JSON.parse(answer.content[0].text).detail };
      const { untrusted, ...says } = answer.structuredContent;
      return { ...says, ...untrusted };
    },
    resources: async () => {
      const all = [];
      let cursor;
      do {
        const page = await ask("resources/list", cursor ? { cursor } : {});
        all.push(...page.resources);
        cursor = page.nextCursor;
      } while (cursor);
      return all.filter(({ uri }) => uri.startsWith("urn:mif:"));
    },
    close: () => child.stdin.end(),
  };
}

// --- the same answer in the same words ------------------------------------------------

const last = (path) => path.slice(path.lastIndexOf("/") + 1);

/** Every page of a listing. */
const pages = async (server, tool, args, key) => {
  const all = [];
  let offset = 0, first;
  for (;;) {
    const page = await server.call(tool, { ...args, limit: 100, offset });
    if (page.refused) return page;
    first ??= page;
    all.push(...page[key]);
    if (page.next_offset === undefined || page.next_offset === null) return { ...first, [key]: all };
    offset = page.next_offset;
  }
};

const counts = (sides) => JSON.stringify(["outgoing", "incoming"].map((side) =>
  Object.entries(sides?.[side] ?? {}).sort(([a], [b]) => (a < b ? -1 : 1))));

/** Relationships with the ends as identifiers, sorted: each server lists them in an order of its own. */
const rows = (answer, idOf, args) => answer.relationships.map((row) => {
  const to = row.to?.id ?? row.id;
  const target = to ?? idOf.get(row.path) ?? `! ${row.target}`;
  // A set of documents names each once, with the first relationship in each server's own order.
  const way = (args.combine ?? "each") === "each" ? [row.type, row.direction] : [];
  return [row.hop, idOf.get(row.from) ?? row.from, ...way, target].join(" ");
}).sort();

const standing = (node) => node.standing ?? "current";

const comparisons = {
  relationships: {
    tool: "list_relationships",
    key: "relationships",
    say: (answer, idOf, args) => ({
      counts: answer.concepts.map((one) => counts(one.relationship_counts)),
      total: answer.total_count ?? answer.total,
      excluded: answer.excluded_expired,
      rows: rows(answer, idOf, args),
    }),
  },
  neighborhood: {
    tool: "expand_neighborhood",
    // The plugin cuts an answer at 25,000 characters, mif-retrieval never below
    // the limit that was asked for.
    cut: (plugin, args) => plugin.nodes.length - 1 < Math.min(args.limit, plugin.total_nodes),
    // The plugin counts a start that does not hold among the documents left out,
    // once a relationship leads back to it, though the answer shows it.
    even: (plugin, args) => {
      const back = args.depth > 1 && plugin.total_nodes > 0;
      if (back && !args.include_expired && ["expired", "not-yet-valid"].includes(plugin.nodes[0].standing)) plugin.omitted.expired -= 1;
    },
    say: (answer) => ({
      total: [answer.total_nodes, answer.total_edges],
      omitted: ["nodes", "edges", "expired", "unresolved"].map((what) => answer.omitted[what]),
      nodes: answer.nodes.map((node) => `${node.hop} ${node.id} ${standing(node)}`),
      edges: answer.edges.map((edge) => `${edge.from} ${edge.type} ${edge.to}`),
    }),
  },
  paths: {
    tool: "find_path",
    cut: (plugin, args) => plugin.paths.length < Math.min(args.limit, plugin.total_paths),
    say: (answer) => ({
      hops: answer.hops ?? null,
      total: answer.total_paths ?? answer.total,
      paths: answer.paths.map((path) => (path.steps ?? path).map((step) =>
        [step.id, standing(step), ...(step.to_next ?? []).map((way) => `${way.type} ${way.direction}`)].join(" "))),
    }),
  },
  changes: {
    tool: "list_changes",
    key: "changes",
    say: (answer) => ({
      counts: [answer.superseded, answer.ended],
      changes: answer.changes.map((change) => [change.kind, new Date(change.at).toISOString(), change.from?.id,
        change.to?.id, change.reason?.toLowerCase().replace(/[^a-z]/g, ""), ...(change.replaced_by ?? []).map((by) => by.id)])
        // Of one kind at one time, the plugin orders paths as the language of the device does (D18).
        .map(([kind, at, ...rest], place) => ({ kind, at, rest: rest.join(" "), place }))
        .sort((a, b) => (a.at === b.at && a.kind === b.kind ? (a.rest < b.rest ? -1 : 1) : a.place - b.place))
        .map(({ kind, at, rest }) => `${at} ${kind} ${rest}`),
    }),
  },
};

// --- the questions -------------------------------------------------------------------

function* questions(ids) {
  const at = { as_of: AS_OF };
  for (const id of ids) {
    for (const include_expired of [false, true]) {
      for (const depth of [1, 2]) yield ["relationships", { concept: id, depth, include_expired, ...at }];
      for (const [depth, limit] of [[1, 60], [2, 15], [2, 60]]) yield ["neighborhood", { id, depth, limit, include_expired, ...at }];
    }
    yield ["relationships", { concept: id, depth: 3, direction: "outgoing", ...at }];
    yield ["relationships", { concept: id, depth: 1, direction: "incoming", as_of: "2026-06-30T00:00:00Z" }];
  }
  // Each with some others, near and far in the order of identifiers.
  for (const [n, from] of ids.entries()) {
    for (const step of [1, 7, 31]) {
      const to = ids[(n + step) % ids.length];
      yield ["paths", { from, to, max_hops: 5, limit: 5, ...at }];
      yield ["paths", { from, to, max_hops: 6, limit: 5, direction: "outgoing", include_expired: true, ...at }];
    }
    const other = ids[(n + 1) % ids.length];
    for (const combine of ["intersect", "union", "subtract"]) yield ["relationships", { concept: [from, other], combine, ...at }];
  }
  for (const [since, until] of [["2020-01-01T00:00:00Z", "2030-01-01T00:00:00Z"], ["2026-06-01T00:00:00Z", AS_OF]]) yield ["changes", { since, until }];
}

/** The first place where two values differ. */
const difference = (a, b, at = "") => {
  if (JSON.stringify(a) === JSON.stringify(b)) return undefined;
  if (a && b && typeof a === "object" && typeof b === "object") {
    for (const key of new Set([...Object.keys(a), ...Object.keys(b)])) {
      const found = difference(a[key], b[key], `${at}/${key}`);
      if (found) return found;
    }
  }
  return `${at}: the plugin has ${JSON.stringify(a)} and mif-retrieval ${JSON.stringify(b)}`;
};

rmSync(work, { recursive: true, force: true });
const pluginAt = checkout(pluginRepo, pinned("eval/plugin.lock"), "plugin");
const corpus = checkout(corpusRepo, pinned("eval/gold.lock", "design-patterns-for-ai"), "corpus");
const plugin = await startPlugin(pluginAt, corpus);
const ours = await startOurs(corpus);
const documents = await ours.resources();
const idOf = new Map(documents.flatMap(({ uri, name }) => [[name, uri], [uri, uri]]));
const ids = documents.map(({ uri }) => uri).sort();

// Letters that the two languages do not make small alike (D18).
const unlike = documents.filter(({ title }) => /[\u0130\u03a3]/.test(title));
const tally = {}, differences = [];
for (const [kind, args] of questions(ids)) {
  const { tool, key, cut, even, say } = comparisons[kind];
  const ask = (server) => (key ? pages(server, tool, args, key) : server.call(tool, args));
  const [a, b] = await Promise.all([ask(plugin), ask(ours)]);
  tally[kind] ??= { asked: 0, same: 0, cut: 0 };
  tally[kind].asked += 1;
  if (a.refused || b.refused) {
    if (Boolean(a.refused) === Boolean(b.refused)) tally[kind].same += 1;
    else differences.push({ kind, args, found: `refused: ${a.refused ?? "-"} | ${b.refused ?? "-"}` });
    continue;
  }
  if (cut?.(a, args)) {
    tally[kind].cut += 1;
    continue;
  }
  even?.(a, args);
  const found = difference(say(a, idOf, args), say(b, idOf, args));
  if (found) differences.push({ kind, args, found });
  else tally[kind].same += 1;
}
await plugin.close();
ours.close();

const report = { documents: ids.length, as_of: AS_OF, titles_lowercased_differently: unlike.map(({ name }) => last(name)), tally, differences: Object.keys(tally).flatMap((kind) => differences.filter((one) => one.kind === kind).slice(0, 10)) };
console.log(JSON.stringify(report, null, 2));
if (differences.length) {
  console.error(`parity: ${differences.length} answers differ`);
  process.exit(1);
}
process.exit(0);
