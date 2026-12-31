#!/usr/bin/env node
// Writes cli.md and mcp-server.md in docs/retrieval/reference/ from the
// program itself, so the two pages say what the code does:
//
//   - the command line, from `--help` of every command and subcommand;
//   - the server, from what it answers to `initialize`, `tools/list`,
//     `prompts/list`, `resources/list`, and `resources/templates/list` when it
//     serves the fixture corpus.
//
//   node site/scripts/gen-reference.mjs <mif-retrieval binary> <index file>
//
// `just docs-reference` builds the binary, indexes fixtures/corpus, and runs
// this. With `--check` nothing is written, and the exit status is 1 when a
// page is out of date.
import { execFileSync, spawn } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const args = process.argv.slice(2);
const check = args.includes("--check");
const [bin, index] = args.filter((arg) => arg !== "--check");
if (!bin || !index) {
  console.error("usage: gen-reference.mjs [--check] <mif-retrieval binary> <index file>");
  process.exit(2);
}
const docs = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "docs", "retrieval", "reference");

// ---------------------------------------------------------------- command line

// The help text prints the value of each MIF_RETRIEVAL_* variable that is set,
// which would put a path of this machine into a published page.
function quiet(env) {
  return Object.fromEntries(Object.entries(env).filter(([name]) => !name.startsWith("MIF_RETRIEVAL_")));
}

function help(path) {
  // A fixed width, so the text does not depend on the terminal it was made in.
  return execFileSync(bin, [...path, "--help"], {
    encoding: "utf8",
    env: { ...quiet(process.env), COLUMNS: "100", NO_COLOR: "1" },
  }).trimEnd();
}

function subcommands(text) {
  const lines = text.split("\n");
  const start = lines.indexOf("Commands:");
  if (start < 0) return [];
  const found = [];
  for (const line of lines.slice(start + 1)) {
    const match = /^ {2}([a-z][a-z0-9-]*)\s/.exec(line);
    if (match) found.push(match[1]);
    else if (line.trim() === "") break;
  }
  return found.filter((name) => name !== "help");
}

function commandPages(path, out) {
  const text = help(path);
  out.push({ path, text });
  for (const name of subcommands(text)) commandPages([...path, name], out);
  return out;
}

function cliPage() {
  const version = execFileSync(bin, ["--version"], { encoding: "utf8" }).trim();
  const pages = commandPages([], []);
  const rows = pages
    .filter((page) => page.path.length > 0 && subcommands(page.text).length === 0)
    .map((page) => {
      const name = `mif-retrieval ${page.path.join(" ")}`;
      const anchor = name.replaceAll(" ", "-");
      return `| [\`${name}\`](#${anchor}) | ${page.text.split("\n")[0]} |`;
    });
  const sections = pages.map((page) => {
    const name = ["mif-retrieval", ...page.path].join(" ");
    return `## \`${name}\`\n\n\`\`\`text\n${page.text}\n\`\`\``;
  });
  return `---
id: a5c3bb6c-ab86-476e-b99b-d0355d59b817
type: semantic
created: '2026-12-29T09:26:37-05:00'
diataxis_type: reference
title: Command line
description: Every command of the mif-retrieval binary, with its arguments and options, as the program's own --help prints them.
---

# Command line

Every command of the \`mif-retrieval\` binary, as \`${version}\` prints it with
\`--help\`. This page is written by \`just docs-reference\` from the program
itself; change the help text in \`crates/mif-retrieval-commands\`, or for
\`eval\` in \`crates/mif-retrieval-cli\`, not this page.

A command that reads an index takes the folder of the bundle (\`<ROOT>\`) or
\`--index <FILE>\` for an index file, such as one loaded from a release.

A \`mif-cli\` that was [built with the feature \`retrieval\`](../how-to/build-mif-cli-with-retrieval.md)
has the same commands, without \`eval\`, as \`mif-cli retrieval <command>\`. They also take
its global options \`--data-dir\`, \`--cache-dir\`, and \`--format\`.

| Command | Does |
| --- | --- |
${rows.join("\n")}

${sections.join("\n\n")}
`;
}

// ---------------------------------------------------------------------- server

function ask() {
  const child = spawn(bin, ["serve", "--index", index, "--stdio", "--log-level", "off"], {
    stdio: ["pipe", "pipe", "inherit"],
  });
  let buffer = "";
  let next = 0;
  const waiting = new Map();
  child.stdout.on("data", (chunk) => {
    buffer += chunk;
    for (let end = buffer.indexOf("\n"); end >= 0; end = buffer.indexOf("\n")) {
      const line = buffer.slice(0, end).trim();
      buffer = buffer.slice(end + 1);
      if (!line) continue;
      const message = JSON.parse(line);
      waiting.get(message.id)?.(message);
      waiting.delete(message.id);
    }
  });
  const send = (message) => child.stdin.write(`${JSON.stringify(message)}\n`);
  const call = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = ++next;
      waiting.set(id, (message) =>
        message.error ? reject(new Error(`${method}: ${message.error.message}`)) : resolve(message.result),
      );
      send({ jsonrpc: "2.0", id, method, params });
    });
  return { call, send, stop: () => child.kill() };
}

const cell = (text) => (text ?? "").replace(/\s*\n\s*/g, " ").replaceAll("|", "\\|").trim();

function wrap(text, width = 80) {
  const lines = [""];
  for (const word of text.split(/\s+/)) {
    const last = lines.at(-1);
    if (last && last.length + word.length + 1 > width) lines.push(word);
    else lines[lines.length - 1] = last ? `${last} ${word}` : word;
  }
  return lines.join("\n");
}

function typeOf(schema, defs) {
  if (schema.$ref) {
    const def = defs[schema.$ref.split("/").at(-1)];
    return typeOf(def, defs);
  }
  const choices = schema.oneOf ?? schema.anyOf;
  if (choices) {
    if (choices.every((choice) => choice.const !== undefined)) {
      return choices.map((choice) => `\`"${choice.const}"\``).join(", ");
    }
    return choices.map((choice) => typeOf(choice, defs)).join(" or ");
  }
  if (schema.enum) return schema.enum.map((value) => `\`"${value}"\``).join(", ");
  if (schema.const !== undefined) return `\`"${schema.const}"\``;
  const types = [schema.type].flat().filter((type) => type && type !== "null");
  if (types[0] === "array") {
    const items = schema.items ? typeOf(schema.items, defs) : "value";
    return `array of ${items.includes(",") ? `(${items})` : `${items}s`}`;
  }
  if (types[0] === "object" && schema.properties) {
    return `object (${Object.keys(schema.properties).map((key) => `\`${key}\``).join(", ")})`;
  }
  return types.join(" or ") || "value";
}

function toolSection(tool) {
  const defs = tool.inputSchema.$defs ?? {};
  const required = new Set(tool.inputSchema.required ?? []);
  const rows = Object.entries(tool.inputSchema.properties ?? {}).map(([name, schema]) => {
    const fallback = schema.default === undefined ? "" : ` Default: \`${JSON.stringify(schema.default)}\`.`;
    return `| \`${name}\` | ${typeOf(schema, defs)} | ${required.has(name) ? "yes" : "no"} | ${cell(schema.description)}${fallback} |`;
  });
  const fields = Object.entries(tool.outputSchema?.properties ?? {}).map(
    ([name, schema]) => `| \`${name}\` | ${cell(schema.description)} |`,
  );
  const view = tool._meta?.ui?.resourceUri;
  return `### \`${tool.name}\`

${tool.title}. ${cell(tool.description)}
${view ? `\nA client that shows MCP Apps draws the answer with \`${view}\`.\n` : ""}
| Argument | Type | Required | Meaning |
| --- | --- | --- | --- |
${rows.join("\n")}

The structured answer has these fields at the top:

| Field | Holds |
| --- | --- |
${fields.join("\n")}`;
}

async function serverPage() {
  const server = ask();
  const info = await server.call("initialize", {
    protocolVersion: "2025-06-18",
    capabilities: {},
    clientInfo: { name: "gen-reference", version: "0" },
  });
  server.send({ jsonrpc: "2.0", method: "notifications/initialized" });
  const { tools } = await server.call("tools/list");
  const { prompts } = await server.call("prompts/list");
  const { resources } = await server.call("resources/list");
  const { resourceTemplates } = await server.call("resources/templates/list");
  server.stop();

  const hints = new Set(tools.map((tool) => JSON.stringify(tool.annotations)));
  const closed = tools.every((tool) => tool.inputSchema.additionalProperties === false);
  // The fixture's own documents are resources too; the page lists the fixed ones.
  const fixed = resources.filter((resource) => !resource.uri.startsWith("urn:mif:"));
  const capabilities = Object.keys(info.capabilities).filter((key) => key !== "extensions");
  const extensions = Object.keys(info.capabilities.extensions ?? {});

  return `---
id: 31c47de7-931a-4669-adea-6c7c34e69a79
type: semantic
created: '2026-12-29T09:26:37-05:00'
diataxis_type: reference
title: MCP server
description: The tools, prompts, and resources that mif-retrieval serve offers over the Model Context Protocol, with every argument, as the server itself lists them.
---

# MCP server

What \`mif-retrieval serve <root> --stdio\` offers a client over the Model
Context Protocol (MCP), as server \`${info.serverInfo.name}\` ${info.serverInfo.version} lists it.
This page is written by \`just docs-reference\` from the server's own answers;
change the tools in \`crates/mif-retrieval-mcp\`, not this page.

The server speaks over standard input and output. To a client that asks with
protocol version \`${info.protocolVersion}\` it declares the capabilities
${capabilities.map((key) => `\`${key}\``).join(", ")}${
    extensions.length ? `, and the extension${extensions.length > 1 ? "s" : ""} ${extensions.map((key) => `\`${key}\``).join(", ")}` : ""
  }.

It gives every client these instructions:

\`\`\`text
${wrap(info.instructions)}
\`\`\`

## Tools

${tools.length} tools.${
    hints.size === 1
      ? ` Every one is annotated ${Object.entries(tools[0].annotations)
          .map(([key, value]) => `\`${key}: ${value}\``)
          .join(", ")}: none of them writes.`
      : ""
  }${closed ? " Every one refuses an argument that it does not have." : ""}

| Tool | Title |
| --- | --- |
${tools.map((tool) => `| [\`${tool.name}\`](#${tool.name}) | ${tool.title} |`).join("\n")}

${tools.map(toolSection).join("\n\n")}

## Prompts

| Prompt | Title | Does | Arguments |
| --- | --- | --- | --- |
${prompts
  .map(
    (prompt) =>
      `| \`${prompt.name}\` | ${prompt.title} | ${cell(prompt.description)} | ${(prompt.arguments ?? [])
        .map((argument) => `\`${argument.name}\`${argument.required ? "" : " (optional)"}: ${cell(argument.description)}`)
        .join("<br>")} |`,
  )
  .join("\n")}

## Resources

Every document of the index is a resource at its identifier (\`urn:mif:…\`).
Besides those, the server lists:

| Address | Title | Type |
| --- | --- | --- |
${fixed.map((resource) => `| \`${resource.uri}\` | ${cell(resource.title)}${resource.description ? `. ${cell(resource.description)}` : ""} | \`${resource.mimeType}\` |`).join("\n")}

A document is also read through one of these templates:

| Template | Title | Gives |
| --- | --- | --- |
${resourceTemplates.map((template) => `| \`${template.uriTemplate}\` | ${cell(template.title)} | ${cell(template.description)} |`).join("\n")}
`;
}

// ----------------------------------------------------------------------- write

const pages = { "cli.md": cliPage(), "mcp-server.md": await serverPage() };
let stale = false;
for (const [name, text] of Object.entries(pages)) {
  const file = join(docs, name);
  if (check) {
    let now = "";
    try {
      now = readFileSync(file, "utf8");
    } catch {
      // A page that is not there is out of date.
    }
    if (now !== text) {
      console.error(`${file} is out of date: run \`just docs-reference\``);
      stale = true;
    }
  } else {
    writeFileSync(file, text);
    console.log(`wrote ${file}`);
  }
}
process.exit(stale ? 1 : 0);
