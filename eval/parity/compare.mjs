// Asks the Obsidian plugin and mif-retrieval the same questions about the same
// documents, and reports every answer that differs (Requirement 7.5).
//
// The plugin runs as its own Node harness serves it, without Obsidian, at the
// commit in eval/plugin.lock; the documents are those of the commit in
// eval/gold.lock. Differences that are intended are in
// docs/retrieval/reference/plugin-parity.md. Those in form are evened out here, each
// where the comment says so.
//
// Two decisions change the answers themselves: D60 and D61 in
// docs/retrieval/specs/graph-rag/design.md. known-differences.json lists every question
// whose answer differs for one of them, by a fingerprint: the corpus is not public, and
// not all identifiers of its documents are. For every question about paths and changes,
// this script also works out what each of the two must answer, from the documents and
// from what the plugin says of them. For changes it works out the documents that were
// created or modified; the rest must be the plugin's. The run fails
//   - when an answer is not the one that was worked out, also where the two agree,
//     or when a question about paths or changes is refused or cut short,
//   - when an answer differs and is not listed, and
//   - when a listed answer does not differ, or cannot be compared, any more.
//
// Usage: node eval/parity/compare.mjs <mif-retrieval binary> <plugin clone> <corpus clone> [--record]
//
// --record writes the list again, after a new commit in one of the lock files. It
// refuses while any answer is not the one that was worked out.

import { execFileSync, spawn } from "node:child_process";
import { createHash } from "node:crypto";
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
const record = process.argv.includes("--record");
const [binary, pluginRepo, corpusRepo] = process.argv.slice(2).filter((arg) => arg !== "--record").map((path) => resolve(path));
if (!corpusRepo) throw new Error("usage: compare.mjs <mif-retrieval binary> <plugin clone> <corpus clone> [--record]");
const KNOWN = join(root, "eval/parity/known-differences.json");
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

/** A change in words: its instant, its kind, and its documents. */
const inWords = ({ at, kind, rest }) => `${at} ${kind} ${rest}`;
const rest = ([from, to, reason, ...replaced]) => [from, to, reason, ...replaced].join(" ");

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
        .map(([kind, at, ...documents], place) => ({ kind, at, rest: rest(documents), place }))
        .sort((a, b) => (a.at === b.at && a.kind === b.kind ? (a.rest < b.rest ? -1 : 1) : a.place - b.place))
        .map(inWords),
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

// --- the differences that two decisions explain -----------------------------------------

/** When a document says that it was created and last changed. */
function datesOf(text) {
  const frontmatter = text.slice(0, text.indexOf("\n---", 3));
  const at = (field) => frontmatter.match(new RegExp(`^${field}: *['"]?([^'"#\\n]+)`, "m"))?.[1].trim();
  return { created: at("created"), modified: at("modified") };
}

/** What the plugin says of each document: all its relationships, and whether it holds at AS_OF. */
async function factsOf(plugin, ids, corpus) {
  const facts = new Map();
  for (const id of ids) {
    const at = { as_of: AS_OF };
    const listed = await pages(plugin, "list_relationships", { concept: id, depth: 1, include_expired: true, ...at }, "relationships");
    const around = await plugin.call("expand_neighborhood", { id, depth: 1, limit: 1, ...at });
    if (listed.refused || around.refused) throw new Error(`${id}: ${listed.refused ?? around.refused}`);
    const [{ concept, relationship_counts }] = listed.concepts;
    const sides = Object.values(relationship_counts ?? {}).flatMap((side) => Object.values(side));
    facts.set(id, {
      path: concept.path,
      title: concept.title.toLowerCase(),
      episodic: concept.type === "episodic",
      related: sides.reduce((sum, one) => sum + one, 0),
      standing: standing(around.nodes[0]),
      rows: listed.relationships.filter((row) => row.path),
      ...datesOf(readFileSync(join(corpus, concept.path), "utf8")),
    });
  }
  const byPath = new Map([...facts].map(([id, { path }]) => [path, id]));
  for (const one of facts.values()) {
    one.links = one.rows.filter((row) => byPath.has(row.path)).map((row) => ({ to: byPath.get(row.path), type: row.type, direction: row.direction }));
  }
  return facts;
}

const byText = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
/** The plugin's order of the documents that a path can go on to. */
const byTitle = (a, b) => byText(a.title, b.title) || byText(a.path, b.path);
/** The order of D61. */
const byWeight = (a, b) => a.episodic - b.episodic || a.related - b.related || byTitle(a, b);

/** The shortest paths that `facts` hold, and the first of them in the given order, as `say` gives them. */
function shortest(facts, { from, to, max_hops, limit, direction, include_expired }, order) {
  const isOpen = (id) => id === to || include_expired || !["expired", "not-yet-valid"].includes(facts.get(id).standing);
  const links = (id) => facts.get(id).links.filter((link) => isOpen(link.to) && (!direction || link.direction === direction));
  const hopsTo = new Map([[from, 0]]);
  let frontier = [from];
  for (let hop = 1; hop <= max_hops && frontier.length && !hopsTo.has(to); hop += 1) {
    const next = new Set(frontier.flatMap((id) => links(id).map((link) => link.to)).filter((id) => !hopsTo.has(id)));
    for (const id of next) hopsTo.set(id, hop);
    frontier = [...next];
  }
  if (!hopsTo.has(to)) return { hops: null, total: 0, paths: [] };
  const counted = new Map([[to, 1]]);
  const onward = (id) => [...new Set(links(id).map((link) => link.to))].filter((next) => hopsTo.get(next) === hopsTo.get(id) + 1 && count(next));
  const count = (id) => {
    if (!counted.has(id)) counted.set(id, hopsTo.get(id) >= hopsTo.get(to) ? 0 : onward(id).reduce((sum, next) => sum + count(next), 0));
    return counted.get(id);
  };
  const paths = [];
  const extend = (path) => {
    const id = path.at(-1);
    if (paths.length === limit) return;
    if (id === to) paths.push(path);
    else for (const next of onward(id).sort((a, b) => order(facts.get(a), facts.get(b)))) extend([...path, next]);
  };
  extend([from]);
  const step = (id, place, path) => {
    const to = links(id).filter((link) => link.to === path[place + 1]);
    // By type, and what the document itself declares first.
    to.sort((a, b) => byText(a.type, b.type) || byText(b.direction, a.direction));
    return [id, facts.get(id).standing, ...new Set(to.map((link) => `${link.type} ${link.direction}`))].join(" ");
  };
  return { hops: hopsTo.get(to), total: count(from), paths: paths.map((path) => path.map(step)) };
}

/** The documents that were created in the period, and those created before it and last changed in it. */
function edits(facts, { since, until }) {
  const [from, to] = [new Date(since), new Date(until)];
  const within = (at) => at && from <= new Date(at) && new Date(at) <= to;
  return [...facts].flatMap(([id, { created, modified }]) => {
    if (created && new Date(created) > to) return [];
    const [kind, at] = within(created) ? ["created", created] : ["modified", modified];
    return within(at) ? [{ kind, at: new Date(at).toISOString(), rest: rest([id]) }] : [];
  });
}

const WORKED_OUT = { plugin: ["worked out was", "the plugin has"], ours: ["worked out was", "mif-retrieval has"] };
const KINDS = ["ended", "superseded", "created", "modified"];

/**
 * By kind of question, the decision that changes its answer, and what the answers must be.
 * `wrong` gives the first place where one is not that.
 */
const decisions = {
  // The same shortest paths, in another order, of which `limit` shows the first.
  paths: {
    decision: "D61",
    wrong: (a, b, args, facts) =>
      difference(shortest(facts, args, byTitle), a, "", WORKED_OUT.plugin) ?? difference(shortest(facts, args, byWeight), b, "", WORKED_OUT.ours),
  },
  // The documents that were created or modified are listed as well.
  changes: {
    decision: "D60",
    wrong: (a, b, args, facts, counted) => {
      const added = edits(facts, args);
      const both = a.changes.map((change) => {
        const [at, kind, ...words] = change.split(" ");
        return { at, kind, rest: words.join(" ") };
      });
      both.push(...added);
      both.sort((x, y) => byText(x.at, y.at) || KINDS.indexOf(x.kind) - KINDS.indexOf(y.kind) || byText(x.rest, y.rest));
      const count = (kind) => added.filter((one) => one.kind === kind).length;
      const must = { counts: a.counts, changes: both.map(inWords), total: both.length, created: count("created"), modified: count("modified") };
      const { total, created, modified } = counted;
      return difference(must, { ...b, total, created, modified }, "", WORKED_OUT.ours);
    },
  },
};

/** What known-differences.json names a question by. */
const fingerprint = (kind, args) => createHash("sha256").update(JSON.stringify([kind, args])).digest("hex").slice(0, 16);

/** The first place where two values differ. */
const difference = (a, b, at = "", [first, second] = ["the plugin has", "mif-retrieval"]) => {
  if (JSON.stringify(a) === JSON.stringify(b)) return undefined;
  if (a && b && typeof a === "object" && typeof b === "object") {
    for (const key of new Set([...Object.keys(a), ...Object.keys(b)])) {
      const found = difference(a[key], b[key], `${at}/${key}`, [first, second]);
      if (found) return found;
    }
  }
  return `${at}: ${first} ${JSON.stringify(a)} and ${second} ${JSON.stringify(b)}`;
};

const known = new Map(record ? [] : JSON.parse(readFileSync(KNOWN, "utf8")).map((one) => [one.question, one]));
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
const facts = await factsOf(plugin, ids, corpus);
const tally = {}, differences = [], explained = [], gone = [];
for (const [kind, args] of questions(ids)) {
  const { tool, key, cut, even, say } = comparisons[kind];
  const ask = (server) => (key ? pages(server, tool, args, key) : server.call(tool, args));
  const [a, b] = await Promise.all([ask(plugin), ask(ours)]);
  tally[kind] ??= { asked: 0, same: 0, cut: 0, known: 0 };
  tally[kind].asked += 1;
  const question = fingerprint(kind, args);
  const listed = known.get(question);
  known.delete(question);
  if (a.refused || b.refused) {
    if (listed) gone.push({ kind, args, listed_as: listed.decision, now: "refused" });
    if (!decisions[kind] && Boolean(a.refused) === Boolean(b.refused)) tally[kind].same += 1;
    else differences.push({ kind, args, found: `refused: ${a.refused ?? "-"} | ${b.refused ?? "-"}` });
    continue;
  }
  if (cut?.(a, args)) {
    tally[kind].cut += 1;
    if (listed) gone.push({ kind, args, listed_as: listed.decision, now: "cut short by the plugin" });
    if (decisions[kind]) differences.push({ kind, args, found: "cut short by the plugin" });
    continue;
  }
  even?.(a, args);
  const [said, says] = [say(a, idOf, args), say(b, idOf, args)];
  const found = difference(said, says);
  const { decision, wrong } = decisions[kind] ?? {};
  const other = wrong?.(said, says, args, facts, b);
  if (other) {
    differences.push({ kind, args, found, not_as_worked_out: other });
  } else if (!found) {
    tally[kind].same += 1;
    if (listed) gone.push({ kind, args, listed_as: listed.decision, now: "the same" });
  } else {
    if (decision) explained.push({ decision, kind, question });
    if (decision && (record || decision === listed?.decision)) tally[kind].known += 1;
    else differences.push({ kind, args, found, explained_by: decision ?? null, listed_as: listed?.decision ?? null });
  }
}
// What is still here was listed and never asked.
gone.push(...[...known.values()].map(({ kind, question, decision }) => ({ kind, question, listed_as: decision, now: "not asked" })));
await plugin.close();
ours.close();

const stale = differences.every((one) => one.explained_by);
const first = (all) => Object.keys(tally).flatMap((kind) => all.filter((one) => one.kind === kind).slice(0, 10));
const report = {
  documents: ids.length,
  as_of: AS_OF,
  titles_lowercased_differently: unlike.map(({ name }) => last(name)),
  tally,
  differences: first(differences),
  listed_and_not_different: first(gone),
};
console.log(JSON.stringify(report, null, 2));
if (differences.length || gone.length) {
  console.error(`parity: ${differences.length} answers are wrong or differ without being listed, and ${gone.length} listed ones do not differ, or cannot be compared, any more`);
  if (stale) console.error("parity: decisions explain every difference. If a lock file has a new commit, write the list again with `just parity-record`");
  process.exit(1);
}
if (record) {
  writeFileSync(KNOWN, `[\n${explained.map((one) => `  ${JSON.stringify(one)}`).join(",\n")}\n]\n`);
  console.error(`parity: ${explained.length} known differences written`);
}
process.exit(0);
