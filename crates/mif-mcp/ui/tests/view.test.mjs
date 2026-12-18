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
  await page.close();
});

test("checking a file again calls the read-only tool with the level, and shows the answer", async () => {
  const { page, view } = await open(`{
    input: { dir: "docs", level: 2 },
    result: ${JSON.stringify(text(REPORT))},
    answer: (params) => params.arguments.file === "docs/a.md"
      ? (${JSON.stringify(text({ valid: true }))})
      : (${JSON.stringify(text({ type: "https://mif-spec.dev/problems/schema-invalid", title: "Invalid", detail: "still missing" }))}),
  }`);
  await view.getByRole("button", { name: "Check again" }).first().click();
  await view.getByText("Passes now.").waitFor();
  await view.getByRole("button", { name: "Check again" }).nth(1).click();
  await view.getByText("still missing").waitFor();

  const calls = await page.evaluate(() => window.calls);
  assert.deepEqual(calls.map((call) => call.name), ["validate_mif_document", "validate_mif_document"]);
  assert.deepEqual(calls[0].arguments, { file: "docs/a.md", level: 2 });
  await page.close();
});

test("an ingest report names the store, and a problem is shown as one", async () => {
  const ingest = { action: "ingest", dir: "docs", db: "/data/vectors.db", total: 1, succeeded: 1, failed: 0 };
  let opened = await open(`{ input: {}, result: ${JSON.stringify(text(ingest))}, answer: () => ({ content: [] }) }`);
  await opened.view.getByRole("heading", { name: "Ingest report" }).waitFor();
  assert.match(await opened.view.locator(".where").innerText(), /docs into \/data\/vectors\.db/);
  assert.match(await opened.view.locator("#view").innerText(), /Nothing failed/);
  await opened.page.close();

  const problem = { type: "https://mif-spec.dev/problems/not-found", title: "Not found", detail: "no such directory: nope" };
  opened = await open(`{ input: {}, result: ${JSON.stringify(text(problem))}, answer: () => ({ content: [] }) }`);
  await opened.view.getByRole("heading", { name: "Not found" }).waitFor();
  assert.match(await opened.view.locator("#view").innerText(), /no such directory: nope/);
  await opened.page.close();
});

test("the view calls no tool on its own", async () => {
  const { page, view } = await open(`{
    input: { dir: "docs" },
    result: ${JSON.stringify(text(REPORT))},
    answer: () => ({ content: [] }),
  }`);
  await view.getByRole("heading", { name: "Validation report" }).waitFor();
  assert.deepEqual(await page.evaluate(() => window.calls), []);
  await page.close();
});
