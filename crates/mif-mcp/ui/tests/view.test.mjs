// The built page, in a real browser, against a stand-in host: what it draws
// for a report, that text from documents stays text, and which tools it
// calls.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { fileURLToPath, pathToFileURL } from "node:url";

import { chromium } from "playwright";

const here = (path) => pathToFileURL(fileURLToPath(new URL(path, import.meta.url))).href;
const text = (value) => ({ content: [{ type: "text", text: JSON.stringify(value) }] });

const REPORT = {
  action: "validate",
  dir: "docs",
  total: 5,
  succeeded: 2,
  failed: 3,
  failures: [
    { file: "docs/a.md", problem: "https://mif-spec.dev/problems/schema-invalid", detail: "missing id" },
    { file: "docs/b.md", problem: "https://mif-spec.dev/problems/schema-invalid", detail: "<img src=x onerror=window.top.postMessage('pwned','*')>" },
  ],
  failures_omitted: 1,
  note: "Some failures are not listed.",
};

let browser;
before(async () => {
  browser = await chromium.launch();
});
after(async () => {
  await browser?.close();
});

/** Opens the view under the stand-in host with `script`; returns the host page and the view's frame. */
async function open(script) {
  const page = await browser.newPage();
  await page.goto(here("./host.html"));
  await page.evaluate(`window.script = ${script}`);
  await page.evaluate((url) => window.open_view(url), here("../dist/app.html"));
  const view = page.frameLocator("#view");
  return { page, view };
}

test("a report is drawn with its counts, failures and what was left out", async () => {
  const { page, view } = await open(`{
    input: { dir: "docs", level: 2 },
    result: ${JSON.stringify(text(REPORT))},
    answer: () => (${JSON.stringify(text({ valid: true }))}),
  }`);
  await view.getByRole("heading", { name: "Validation report" }).waitFor();
  assert.deepEqual(await view.locator(".counts li").allInnerTexts(), ["5documents", "2passed", "3failed"]);
  assert.equal(await view.locator("tbody tr").count(), 2);
  assert.match(await view.locator("p.note").nth(1).innerText(), /2 of 2 listed failures shown; 1 more are not listed/);
  assert.match(await view.locator("p.note").first().innerText(), /Some failures are not listed/);
  await page.close();
});

test("text from a document is shown as text and never run", async () => {
  const { page, view } = await open(`{
    input: { dir: "docs" },
    result: ${JSON.stringify(text(REPORT))},
    answer: () => ({ content: [] }),
  }`);
  await view.getByRole("heading", { name: "Validation report" }).waitFor();
  assert.equal(await view.locator("tbody img").count(), 0);
  assert.match(await view.locator("tbody tr").nth(1).innerText(), /<img src=x/);
  await page.close();
});

test("the filter narrows the failures", async () => {
  const { page, view } = await open(`{
    input: { dir: "docs" },
    result: ${JSON.stringify(text(REPORT))},
    answer: () => ({ content: [] }),
  }`);
  await view.getByRole("searchbox").fill("missing id");
  assert.equal(await view.locator("tbody tr:visible").count(), 1);
  assert.match(await view.locator("p.note").nth(1).innerText(), /1 of 2 listed/);
  // The label of a row's button is no part of the failure.
  await view.getByRole("searchbox").fill("check again");
  assert.equal(await view.locator("tbody tr:visible").count(), 0);
  await page.close();
});

test("checking a file again calls the read-only tool with the level, and shows the answer", async () => {
  const { page, view } = await open(`{
    input: { dir: "docs", level: 2, ontologies_dir: "ontologies", strict: true },
    result: ${JSON.stringify(text(REPORT))},
    answer: (params) => params.arguments.file === "docs/a.md"
      ? ({ content: [{ type: "text", text: "docs/a.md: valid\\ndocs/a.md: warning: missing-target" }] })
      : (${JSON.stringify(text({ type: "https://mif-spec.dev/problems/schema-invalid", title: "Invalid", detail: "still missing" }))}),
  }`);
  await view.getByRole("button", { name: "Check again" }).first().click();
  await view.getByText("Passes now.").waitFor();
  await view.getByRole("button", { name: "Check again" }).nth(1).click();
  await view.getByText("still missing").waitFor();

  const calls = (await page.evaluate(() => window.calls)).filter((call) => call.name !== "get_job_progress");
  assert.deepEqual(calls.map((call) => call.name), ["validate_mif_document", "validate_mif_document"]);
  assert.deepEqual(calls[0].arguments, {
    file: "docs/a.md",
    level: 2,
    ontologies_dir: "ontologies",
    strict: true,
    dir: "docs",
  });
  await page.close();
});

test("the documents with warnings are listed, also when nothing failed", async () => {
  const report = {
    action: "validate",
    dir: "docs",
    total: 3,
    succeeded: 3,
    failed: 0,
    warned: [{ file: "docs/c.md", detail: "undeclared-attribute at entity.colour" }],
    warned_omitted: 1,
  };
  const { page, view } = await open(
    `{ input: {}, result: ${JSON.stringify(text(report))}, answer: () => ({ content: [] }) }`,
  );
  await view.getByRole("heading", { name: "Warnings" }).waitFor();
  const shown = await view.locator("#view").innerText();
  assert.match(shown, /Nothing failed/);
  assert.match(shown, /docs\/c\.md\s+undeclared-attribute at entity\.colour/);
  assert.match(shown, /Not listed: 1 more/);
  await page.close();

  const none = { ...report, warned: undefined, warned_omitted: 3 };
  const other = await open(
    `{ input: {}, result: ${JSON.stringify(text(none))}, answer: () => ({ content: [] }) }`,
  );
  await other.view.getByText("Not listed: 3 more").waitFor();
  assert.equal(await other.view.locator("table").count(), 0);
  await other.page.close();
});

test("an ingest report names the store, and a problem is shown as one", async () => {
  const ingest = { action: "ingest", dir: "docs", db: "/data/vectors.db", total: 1, succeeded: 1, failed: 0 };
  let opened = await open(`{ input: {}, result: ${JSON.stringify(text(ingest))}, answer: () => ({ content: [] }) }`);
  await opened.view.getByRole("heading", { name: "Ingest report" }).waitFor();
  assert.match(await opened.view.locator(".where").innerText(), /docs into \/data\/vectors\.db/);
  assert.match(await opened.view.locator("#view").innerText(), /Nothing failed/);
  await opened.page.close();

  // What a refresh left alone was not stored, and what it passed over is told.
  const refresh = { ...ingest, total: 3, succeeded: 3, unchanged: 2, skipped: 1 };
  opened = await open(`{ input: {}, result: ${JSON.stringify(text(refresh))}, answer: () => ({ content: [] }) }`);
  await opened.view.getByRole("heading", { name: "Ingest report" }).waitFor();
  assert.deepEqual(await opened.view.locator(".counts li").allInnerTexts(), [
    "3documents",
    "1stored",
    "0failed",
    "2unchanged",
    "1skipped: no frontmatter",
  ]);
  await opened.page.close();

  const problem = { type: "https://mif-spec.dev/problems/not-found", title: "Not found", detail: "no such directory: nope" };
  opened = await open(`{ input: {}, result: ${JSON.stringify(text(problem))}, answer: () => ({ content: [] }) }`);
  await opened.view.getByRole("heading", { name: "Not found" }).waitFor();
  assert.match(await opened.view.locator("#view").innerText(), /no such directory: nope/);
  await opened.page.close();
});

test("a running job shows its progress until the report arrives", async () => {
  const { page, view } = await open(`{
    hold: true,
    tool: "validate_mif_corpus",
    input: { dir: "docs" },
    result: ${JSON.stringify(text(REPORT))},
    answer: () => (${JSON.stringify(text({ state: "working", done: 3, total: 5, working_on: "docs/d.md" }))}),
  }`);
  await view.getByText("3 of 5 done").waitFor();
  assert.equal(await view.locator("progress").getAttribute("value"), "3");
  assert.match(await view.locator("#view").innerText(), /docs\/d\.md/);
  const [call] = await page.evaluate(() => window.calls);
  assert.equal(call.name, "get_job_progress");
  assert.deepEqual(call.arguments, { tool: "validate_mif_corpus", dir: "docs" });

  await page.evaluate(() => window.finish());
  await view.getByRole("heading", { name: "Validation report" }).waitFor();
  const asked = (await page.evaluate(() => window.calls)).length;
  await page.waitForTimeout(1500);
  assert.equal((await page.evaluate(() => window.calls)).length, asked, "polling stops with the report");
  await page.close();
});

test("the progress asked for is that of the store the call names", async () => {
  const { page, view } = await open(`{
    hold: true,
    tool: "ingest_mif_corpus",
    input: { dir: "docs", db_path: "b.db" },
    result: ${JSON.stringify(text(REPORT))},
    answer: () => (${JSON.stringify(text({ state: "working", done: 1, total: 5 }))}),
  }`);
  await view.getByText("1 of 5 done").waitFor();
  const [call] = await page.evaluate(() => window.calls);
  assert.deepEqual(call.arguments, { tool: "ingest_mif_corpus", dir: "docs", db_path: "b.db" });
  await page.close();
});

test("a host that will not answer for progress still gets the report", async () => {
  const { page, view } = await open(`{
    hold: true,
    input: { dir: "docs" },
    result: ${JSON.stringify(text(REPORT))},
    answer: () => ({ isError: true, content: [{ type: "text", text: "no such tool" }] }),
  }`);
  await view.getByRole("heading", { name: "Working" }).waitFor();
  await page.evaluate(() => window.finish());
  await view.getByRole("heading", { name: "Validation report" }).waitFor();
  await page.close();
});

test("the view calls no tool but the one that reads progress, on its own", async () => {
  const { page, view } = await open(`{
    input: { dir: "docs" },
    result: ${JSON.stringify(text(REPORT))},
    answer: () => ({ content: [] }),
  }`);
  await view.getByRole("heading", { name: "Validation report" }).waitFor();
  const names = new Set((await page.evaluate(() => window.calls)).map((call) => call.name));
  names.delete("get_job_progress");
  assert.deepEqual([...names], []);
  await page.close();
});

test("a check that the host refuses or cannot be read is never shown as a pass", async () => {
  const { page, view } = await open(`{
    input: { dir: "docs" },
    result: ${JSON.stringify(text(REPORT))},
    answer: (params) => params.arguments.file === "docs/a.md"
      ? ({ isError: true, content: [{ type: "text", text: "tool not permitted for apps" }] })
      : ({ content: [] }),
  }`);
  await view.getByRole("button", { name: "Check again" }).first().click();
  await view.getByText("Could not check: tool not permitted for apps").waitFor();
  await view.getByRole("button", { name: "Check again" }).nth(1).click();
  await view.getByText("Could not check: the tool gave no answer").waitFor();
  assert.equal(await view.getByText("Passes now.").count(), 0);
  await page.close();
});

test("a failed ingest cannot be checked again by validating", async () => {
  const ingest = { ...REPORT, action: "ingest", db: "/data/vectors.db" };
  const { page, view } = await open(`{
    tool: "ingest_mif_corpus",
    input: { dir: "docs" },
    result: ${JSON.stringify(text(ingest))},
    answer: () => ({ content: [] }),
  }`);
  await view.getByRole("heading", { name: "Ingest report" }).waitFor();
  assert.equal(await view.locator("tbody tr").count(), 2);
  assert.equal(await view.getByRole("button", { name: "Check again" }).count(), 0);
  await page.close();
});

test("a job that is allowed late still shows its progress", async () => {
  const { page, view } = await open(`{
    hold: true,
    input: { dir: "docs" },
    result: ${JSON.stringify(text(REPORT))},
    answer: () => window.calls.length <= 6
      ? (${JSON.stringify(text({ state: "unknown", done: 0, total: 0 }))})
      : (${JSON.stringify(text({ state: "working", done: 1, total: 5 }))}),
  }`);
  await view.getByText("1 of 5 done").waitFor({ timeout: 20000 });
  await page.close();
});

test("polling stops once the job has ended, and a second call is followed alone", async () => {
  const ended = await open(`{
    hold: true,
    input: { dir: "docs" },
    result: ${JSON.stringify(text(REPORT))},
    answer: () => window.calls.length === 2
      ? (${JSON.stringify(text({ state: "working", done: 1, total: 5 }))})
      : (${JSON.stringify(text({ state: "failed", done: 1, total: 5 }))}),
  }`);
  // The first answer is the end of an earlier run over the same folder.
  await ended.view.getByText("1 of 5 done").waitFor();
  await ended.page.waitForTimeout(3000);
  assert.equal((await ended.page.evaluate(() => window.calls)).length, 3, "a job that worked and ended is let go");
  await ended.page.close();

  const twice = await open(`{
    hold: true,
    input: { dir: "docs" },
    result: ${JSON.stringify(text(REPORT))},
    answer: () => (${JSON.stringify(text({ state: "working", done: 1, total: 5 }))}),
  }`);
  await twice.view.getByText("1 of 5 done").waitFor();
  await twice.page.evaluate(() => window.again());
  await twice.page.waitForTimeout(500);
  const before = (await twice.page.evaluate(() => window.calls)).length;
  await twice.page.waitForTimeout(3000);
  const made = (await twice.page.evaluate(() => window.calls)).length - before;
  assert.ok(made >= 2 && made <= 4, `one loop polls about once a second, made ${made} in 3s`);
  await twice.page.close();
});

const SET = {
  complete: false,
  documents: 3,
  relationships: 3,
  unresolved: [{ file: "docs/c.md", type: "relates-to", target: "docs/<b>gone</b>.md" }],
};
const SET_FULL = {
  ...SET,
  members: [
    { file: "docs/a.md", title: "Alpha" },
    { file: "docs/b.md", title: "<img src=x onerror=window.top.postMessage('pwned','*')>" },
    { file: "docs/c.md" },
  ],
  links: [
    { from: "docs/a.md", type: "relates-to", to: "docs/b.md" },
    { from: "docs/b.md", type: "derived-from", to: "docs/a.md" },
  ],
};

test("a document set is drawn from a second, read-only call that asks for its links", async () => {
  const { page, view } = await open(`{
    tool: "check_document_set",
    input: { dir: "docs" },
    result: ${JSON.stringify(text(SET))},
    answer: (call) => call.arguments.links === true ? (${JSON.stringify(text(SET_FULL))}) : (${JSON.stringify(text(SET))}),
  }`);
  await view.getByRole("heading", { name: "Document set" }).waitFor();
  await view.locator("svg.graph").waitFor();
  assert.equal(await view.locator("svg.graph circle").count(), 3);
  assert.equal(await view.locator("svg.graph line").count(), 2);
  assert.equal(await view.locator("svg.graph circle.bad").count(), 1, "the member with a lost target is marked");
  const calls = (await page.evaluate(() => window.calls)).map(({ name, arguments: given }) => ({ name, arguments: given }));
  assert.deepEqual(calls, [{ name: "check_document_set", arguments: { dir: "docs", links: true } }]);
  // No job is polled for: this tool reports no progress.
  assert.equal(calls.some((call) => call.name === "get_job_progress"), false);

  await view.locator("svg.graph circle").first().click();
  await view.getByRole("heading", { name: "Alpha" }).waitFor();
  assert.equal(await view.locator(".chosen tbody tr").count(), 2);
  assert.equal(await view.locator("svg.graph line.on").count(), 2);
  // The lost target is listed as text, and a title from a document is never run.
  assert.match(await view.locator("table").last().innerText(), /<b>gone<\/b>/);
  assert.equal(await view.locator("img").count(), 0);
  await page.close();
});

test("a document set is still listed when the links cannot be fetched", async () => {
  const { page, view } = await open(`{
    tool: "check_document_set",
    input: { files: ["docs/c.md"] },
    result: ${JSON.stringify(text(SET))},
    answer: () => ({ isError: true, content: [{ type: "text", text: "refused" }] }),
  }`);
  await view.getByRole("heading", { name: "Targets that are no member" }).waitFor();
  assert.match(await view.locator("p.note").first().innerText(), /Not complete/);
  // The refused call has been answered before the picture is looked for.
  await page.waitForFunction(() => window.calls.length === 1);
  await page.waitForTimeout(100);
  assert.equal(await view.locator("svg.graph").count(), 0);
  await page.close();
});

test("a second answer about another set never replaces the tool's own report", async () => {
  // A host that did not pass on the call's arguments: the second call names
  // no member.
  const { page, view } = await open(`{
    tool: "check_document_set",
    input: {},
    result: ${JSON.stringify(text(SET))},
    answer: () => (${JSON.stringify(text({ complete: true, documents: 0, relationships: 0, members: [], links: [] }))}),
  }`);
  await view.getByRole("heading", { name: "Targets that are no member" }).waitFor();
  await page.waitForFunction(() => window.calls.length === 1);
  await page.waitForTimeout(100);
  assert.match(await view.locator("p.note").first().innerText(), /Not complete/);
  assert.deepEqual((await view.locator(".counts li").allInnerTexts()).slice(0, 2), ["3documents", "3relationships"]);
  assert.equal(await view.locator("svg.graph").count(), 0);
  await page.close();
});

test("a set with no documents says so", async () => {
  const none = { complete: false, documents: 0, skipped: 1, relationships: 0, members: [], links: [] };
  const { page, view } = await open(`{
    tool: "check_document_set",
    input: { dir: "docs" },
    result: ${JSON.stringify(text(none))},
    answer: () => (${JSON.stringify(text(none))}),
  }`);
  await view.getByText("Not complete: no documents were found.").waitFor();
  assert.match(await view.locator(".counts").innerText(), /1\s*skipped/);
  await page.close();
});

test("a set that changed between the two calls keeps the tool's own report", async () => {
  // As many documents, but the lost target has since been written.
  const fixed = { ...SET_FULL, complete: true, unresolved: undefined };
  const { page, view } = await open(`{
    tool: "check_document_set",
    input: { dir: "docs" },
    result: ${JSON.stringify(text(SET))},
    answer: () => (${JSON.stringify(text(fixed))}),
  }`);
  await view.getByRole("heading", { name: "Targets that are no member" }).waitFor();
  await page.waitForFunction(() => window.calls.length === 1);
  await page.waitForTimeout(100);
  assert.match(await view.locator("p.note").first().innerText(), /Not complete/);
  assert.equal(await view.locator("svg.graph").count(), 0);
  await page.close();
});

const FOUND = {
  matches: [
    { id: "urn:mif:1", score: 0.031, cosine: 0.82, path: "docs/a.md", title: "Alpha", heading: "Scope", text: "The first passage." },
    { id: "urn:mif:2", score: 0.02, cosine: 0.4, path: "docs/b.md", text: "<img src=x onerror=window.top.postMessage('pwned','*')>" },
  ],
};

test("search results can be searched again, opened, and followed to similar documents", async () => {
  const { page, view } = await open(`{
    tool: "search_documents",
    input: { query: "cats", db_path: "store.db", mode: "hybrid" },
    result: ${JSON.stringify(text(FOUND))},
    answer: (call) => {
      if (call.name === "get_passage") return ${JSON.stringify(text({ id: "urn:mif:1", sections: [{ heading: "Scope", text: "The whole section, as written." }] }))};
      if (call.name === "find_similar_documents") return ${JSON.stringify(text({ matches: [{ id: "urn:mif:9", score: 0.9, path: "docs/z.md", title: "Zed" }] }))};
      return ${JSON.stringify(text({ matches: [] }))};
    },
  }`);
  await view.getByRole("heading", { name: "Search: cats" }).waitFor();
  assert.equal(await view.locator("li.match").count(), 2);
  assert.match(await view.locator("li.match .where").first().innerText(), /docs\/a\.md · similarity 0\.820/);
  assert.equal(await view.locator("img").count(), 0, "text from a document is never markup");

  await view.getByRole("button", { name: "Show the whole section" }).first().click();
  await view.getByText("The whole section, as written.").waitFor();

  await view.getByRole("button", { name: "Find similar documents" }).first().click();
  await view.getByRole("heading", { name: "Similar to Alpha" }).waitFor();
  assert.equal(await view.locator("li.match").count(), 1);

  await view.getByRole("searchbox").fill("dogs");
  await view.getByRole("button", { name: "Search", exact: true }).click();
  await view.getByText("Nothing matched.").waitFor();

  const calls = (await page.evaluate(() => window.calls)).map(({ name, arguments: given }) => ({ name, arguments: given }));
  assert.deepEqual(calls, [
    { name: "get_passage", arguments: { id: "urn:mif:1", heading: "Scope", db_path: "store.db" } },
    { name: "find_similar_documents", arguments: { id: "urn:mif:1", db_path: "store.db" } },
    // Searching again keeps the store and the filters of the first call.
    { name: "search_documents", arguments: { query: "dogs", db_path: "store.db", mode: "hybrid" } },
  ]);
  await page.close();
});

test("a failed lookup from a match is reported and never shown as a result", async () => {
  const { page, view } = await open(`{
    tool: "find_similar_documents",
    input: { id: "urn:mif:1" },
    result: ${JSON.stringify(text(FOUND))},
    answer: () => ({ isError: true, content: [{ type: "text", text: ${JSON.stringify(JSON.stringify({ type: "https://mif-spec.dev/problems/x", title: "Not found", status: 404, detail: "no such document", exit_code: 2 }))} }] }),
  }`);
  await view.getByRole("heading", { name: "Similar documents" }).waitFor();
  // A call that was not a search with a query has no box to search again.
  assert.equal(await view.getByRole("searchbox").count(), 0);
  await view.getByRole("button", { name: "Show the whole section" }).first().click();
  await view.getByText("Could not read it: no such document").waitFor();
  assert.equal(await view.locator("li.match").count(), 2);
  await page.close();
});

test("a late answer about an earlier set never replaces what came after it", async () => {
  const { page, view } = await open(`{
    tool: "check_document_set",
    input: { dir: "docs" },
    result: ${JSON.stringify(text(SET))},
    answer: () => new Promise(() => {}),
  }`);
  await view.getByRole("heading", { name: "Document set" }).waitFor();
  await page.waitForFunction(() => window.calls.length === 1);
  // The host reuses the view for a call that is then cancelled; only then
  // does the first call's answer arrive.
  await page.evaluate(() => window.again());
  await view.getByRole("heading", { name: "Working" }).waitFor();
  await page.evaluate((full) => window.late(full), text(SET_FULL));
  await page.waitForTimeout(150);
  assert.equal(await view.locator("svg.graph").count(), 0);
  await view.getByRole("heading", { name: "Working" }).waitFor();
  await page.close();
});

test("a set drawn in part says so, and long names are cut in the picture only", async () => {
  const long = "docs/a-member-with-a-very-long-file-name-indeed.md";
  const partial = {
    ...SET_FULL,
    members: [...SET_FULL.members, { file: long }],
    graph_omitted: 7,
  };
  const { page, view } = await open(`{
    tool: "check_document_set",
    input: { dir: "docs" },
    result: ${JSON.stringify(text(SET))},
    answer: () => (${JSON.stringify(text(partial))}),
  }`);
  await view.locator("svg.graph").waitFor();
  assert.match(await view.locator("p.note").filter({ hasText: "too large" }).innerText(), /7 more/);
  const labels = await view.locator("svg.graph text").allTextContents();
  assert.ok(labels.every((label) => label.length <= 24), labels.join());
  // Every label lies inside the picture.
  const inside = await view.locator("svg.graph").evaluate((svg) => {
    const box = svg.getBoundingClientRect();
    return [...svg.querySelectorAll("text")].every((label) => {
      const at = label.getBoundingClientRect();
      return at.left >= box.left - 1 && at.right <= box.right + 1;
    });
  });
  assert.equal(inside, true);
  await view.locator("svg.graph circle").last().click();
  await view.getByText("not all of them are listed").waitFor();
  await page.close();
});

test("targets found in a linked bundle are listed, and are not counted as lost", async () => {
  const elsewhere = {
    complete: true,
    documents: 1,
    relationships: 2,
    resolved_elsewhere: [
      { file: "story/a.md", type: "relates-to", target: "urn:mif:1", bundle: "universe", to: "universe/<b>c</b>.md" },
    ],
    linked_bundle_notes: ["story: linked bundle 'gone': location ../gone is not a folder"],
    elsewhere_omitted: 30,
  };
  const { page, view } = await open(`{
    tool: "check_document_set",
    input: { dir: "story", resolve_links: true },
    result: ${JSON.stringify(text(elsewhere))},
    answer: () => (${JSON.stringify(text(elsewhere))}),
  }`);
  await view.getByRole("heading", { name: "Document set" }).waitFor();
  await view.getByText("Complete: every target is a member or a concept of a linked bundle.").waitFor();
  const tiles = await view.locator("ul.counts li").allInnerTexts();
  assert.ok(tiles.some((tile) => /^0\s*not resolved or not readable$/.test(tile)), tiles.join(" | "));
  assert.ok(tiles.some((tile) => /^1\+\s*resolved in a linked bundle$/.test(tile)), tiles.join(" | "));
  await view.getByRole("heading", { name: "Targets that are a concept of a linked bundle" }).waitFor();
  // The file name from the report is shown as text.
  assert.match(await view.locator("table").last().innerText(), /universe\/<b>c<\/b>\.md/);
  await view.getByText("linked bundle 'gone'").waitFor();
  await view.getByText("30 more targets or linked bundles are not listed.").waitFor();
  // The option is kept when the view asks for the links.
  const calls = (await page.evaluate(() => window.calls)).map((call) => call.arguments);
  assert.deepEqual(calls, [{ dir: "story", resolve_links: true, links: true }]);
  await page.close();
});

test("a chosen document shows its targets that were found in a linked bundle", async () => {
  const report = {
    complete: true,
    documents: 1,
    relationships: 1,
    members: [{ file: "story/a.md", title: "Alpha" }],
    links: [],
    resolved_elsewhere: [
      { file: "story/a.md", type: "relates-to", target: "urn:mif:1", bundle: "universe", to: "universe/c.md" },
    ],
  };
  const { page, view } = await open(`{
    tool: "check_document_set",
    input: { dir: "story", resolve_links: true },
    result: ${JSON.stringify(text(report))},
    answer: () => (${JSON.stringify(text(report))}),
  }`);
  await view.locator("svg.graph circle").first().click();
  await view.getByText("Targets that are a concept of a linked bundle:").waitFor();
  assert.match(await view.locator(".chosen table").innerText(), /universe\/c\.md/);
  assert.equal(await view.getByText("It declares no relationship").count(), 0);
  await page.close();
});

test("similar documents are looked for from the store the match came from", async () => {
  // Two stores hold a document of the same id; the match is the second one's.
  const rooted = {
    matches: [
      { id: "urn:mif:1", score: 0.03, path: "docs/a.md", title: "Alpha", heading: "Scope", root: "b.db" },
      { id: "urn:mif:2", score: 0.02, path: "docs/b.md", title: "Beta", root: "default.db" },
    ],
  };
  const { page, view } = await open(`{
    tool: "search_documents",
    input: { query: "cats", extra_db_paths: ["b.db", "c.db"] },
    result: ${JSON.stringify(text(rooted))},
    answer: () => (${JSON.stringify(text({ matches: [] }))}),
  }`);
  await view.getByRole("heading", { name: "Search: cats" }).waitFor();
  await view.getByRole("button", { name: "Find similar documents" }).first().click();
  await view.getByText("Nothing matched.").waitFor();
  const calls = (await page.evaluate(() => window.calls)).map(({ name, arguments: given }) => ({ name, arguments: given }));
  assert.deepEqual(calls, [
    // The match's store first, so the id is read from it; then the other
    // stores named, and the default one, known from a match it gave.
    { name: "find_similar_documents", arguments: { id: "urn:mif:1", db_path: "b.db", extra_db_paths: ["c.db", "default.db"] } },
  ]);
  await page.close();
});

test("a late answer to an earlier question never replaces a later one's matches", async () => {
  const { page, view } = await open(`{
    tool: "search_documents",
    input: { query: "cats", db_path: "store.db" },
    result: ${JSON.stringify(text(FOUND))},
    answer: (call) =>
      call.name === "find_similar_documents"
        ? new Promise((resolve) => { window.release = resolve; })
        : (${JSON.stringify(text({ matches: [{ id: "urn:mif:7", score: 0.5, path: "docs/d.md", title: "Dogs" }] }))}),
  }`);
  await view.getByRole("heading", { name: "Search: cats" }).waitFor();
  // The look for similar documents is slow; a search asked after it is not.
  await view.getByRole("button", { name: "Find similar documents" }).first().click();
  await page.waitForFunction(() => window.calls.length === 1);
  await view.getByRole("searchbox").fill("dogs");
  await view.getByRole("button", { name: "Search", exact: true }).click();
  await view.getByRole("heading", { name: "Search: dogs" }).waitFor();
  await page.evaluate((late) => window.release(late), text({ matches: [{ id: "urn:mif:9", score: 0.9, path: "docs/z.md", title: "Zed" }] }));
  await page.waitForTimeout(150);
  assert.equal(await view.getByRole("heading", { name: "Search: dogs" }).count(), 1);
  assert.deepEqual(await view.locator("li.match h2").allInnerTexts(), ["Dogs"]);
  await page.close();
});

test("a match found in one store alone is asked after in that store", async () => {
  const from = (id, root) => ({ matches: [{ id, score: 0.5, path: `docs/${id}.md`, title: id, ...(root ? { root } : {}) }] });
  // An answer from one store does not name it.
  const { page, view } = await open(`{
    tool: "search_documents",
    input: { query: "cats", extra_db_paths: ["b.db"] },
    result: ${JSON.stringify(text(from("first", "b.db")))},
    answer: () => (${JSON.stringify(text(from("second")))}),
  }`);
  await view.getByRole("heading", { name: "Search: cats" }).waitFor();
  await view.getByRole("button", { name: "Find similar documents" }).first().click();
  await view.getByText("docs/second.md").waitFor();
  await view.getByRole("button", { name: "Find similar documents" }).first().click();
  await page.waitForFunction(() => window.calls.length === 2);
  const asked = await page.evaluate(() => window.calls.map((call) => call.arguments));
  assert.deepEqual(asked, [
    { id: "first", db_path: "b.db" },
    { id: "second", db_path: "b.db" },
  ]);
  await page.close();
});
