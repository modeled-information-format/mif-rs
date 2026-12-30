// The corpus report view: what `validate_mif_corpus` and `ingest_mif_corpus`
// answered, as counts and a list of failures that can be filtered and
// checked again one file at a time.
//
// Everything here takes the document to draw into, so it runs the same in a
// host's sandbox and under a test.

/** One document a job could not finish. */
export interface Failure {
  file: string;
  problem: string;
  detail: string;
}

/** One document that passed with warnings of the check against its ontology. */
export interface Warned {
  file: string;
  detail: string;
}

/** The report a batch tool returns as JSON text. */
export interface BatchReport {
  action: string;
  dir: string;
  db?: string;
  total: number;
  succeeded: number;
  /** Of those that succeeded, how many an ingest left alone. */
  unchanged?: number;
  /** The `.md` files that are no documents, and so not in `total`. */
  skipped?: number;
  failed: number;
  not_reached?: number;
  failures?: Failure[];
  failures_omitted?: number;
  warned?: Warned[];
  warned_omitted?: number;
  note?: string;
}

/** A problem a tool returned in place of its answer (RFC 9457). */
export interface Problem {
  type: string;
  title?: string;
  detail?: string;
}

/** The first text block of a tool result, or `null`. */
export function textOf(result: { content?: unknown }): string | null {
  const blocks = Array.isArray(result.content) ? result.content : [];
  for (const block of blocks) {
    if (typeof block === "object" && block !== null && "text" in block) {
      const text = (block as { text: unknown }).text;
      if (typeof text === "string") return text;
    }
  }
  return null;
}

/** `text` as JSON, or `null` when it is not JSON. Never throws. */
export function parse(text: string | null): unknown {
  if (text === null) return null;
  try {
    return JSON.parse(text) as unknown;
  } catch {
    return null;
  }
}

export const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

/** Whether `value` is a batch report. */
export function isBatchReport(value: unknown): value is BatchReport {
  return (
    isRecord(value) &&
    typeof value["action"] === "string" &&
    typeof value["total"] === "number" &&
    typeof value["succeeded"] === "number" &&
    typeof value["failed"] === "number"
  );
}

/** Whether `value` is a problem a tool returned. */
export function isProblem(value: unknown): value is Problem {
  return isRecord(value) && typeof value["type"] === "string" && !("action" in value);
}

/** Checks one file again; resolves to what is wrong, or `null` when it passes. */
export type Recheck = (file: string) => Promise<string | null>;

/** A new element holding `text` as text, never as markup. */
export function element<K extends keyof HTMLElementTagNameMap>(
  document: Document,
  tag: K,
  text?: string,
  className?: string,
): HTMLElementTagNameMap[K] {
  const made = document.createElement(tag);
  // Text from documents is untrusted: it is only ever set as text.
  if (text !== undefined) made.textContent = text;
  if (className !== undefined) made.className = className;
  return made;
}

function count(document: Document, value: number, label: string, className?: string): HTMLLIElement {
  const item = element(document, "li", undefined, className);
  item.append(element(document, "b", String(value)), label);
  return item;
}

function row(document: Document, failure: Failure, recheck: Recheck | null): HTMLTableRowElement {
  const line = element(document, "tr");
  line.dataset["file"] = failure.file;
  const state = element(document, "td", failure.detail);
  line.append(
    element(document, "td", failure.file),
    element(document, "td", failure.problem.split("/").pop() ?? failure.problem),
    state,
  );
  const action = element(document, "td");
  if (recheck !== null) {
    const button = element(document, "button", "Check again");
    button.type = "button";
    button.addEventListener("click", () => {
      button.disabled = true;
      button.textContent = "Checking";
      recheck(failure.file)
        .then((wrong) => {
          state.textContent = wrong ?? "Passes now.";
          state.className = wrong === null ? "state-ok" : "state-bad";
        })
        .catch((error: unknown) => {
          state.textContent = `Could not check: ${String(error)}`;
          state.className = "state-bad";
        })
        .finally(() => {
          button.disabled = false;
          button.textContent = "Check again";
        });
    });
    action.append(button);
  }
  line.append(action);
  return line;
}

/** The documents of `report` with warnings, or `null` if there are none. */
function warnings(document: Document, report: BatchReport): HTMLElement | null {
  const warned = report.warned ?? [];
  const omitted = report.warned_omitted ?? 0;
  if (warned.length + omitted === 0) return null;
  const part = element(document, "section");
  part.append(element(document, "h2", "Warnings"));
  if (omitted > 0) part.append(element(document, "p", `Not listed: ${omitted} more.`, "note"));
  if (warned.length === 0) return part;
  const table = element(document, "table");
  const head = element(document, "tr");
  for (const title of ["File", "Warnings"]) head.append(element(document, "th", title));
  const top = element(document, "thead");
  top.append(head);
  const body = element(document, "tbody");
  for (const { file, detail } of warned) {
    const line = element(document, "tr");
    line.append(element(document, "td", file), element(document, "td", detail));
    body.append(line);
  }
  table.append(top, body);
  part.append(table);
  return part;
}

/** Draws `report` into `root`. `recheck` is `null` when a file cannot be checked alone. */
export function renderReport(root: HTMLElement, report: BatchReport, recheck: Recheck | null): void {
  const document = root.ownerDocument;
  const verb = report.action === "ingest" ? "Ingest" : "Validation";
  const good = report.action === "ingest" ? "stored" : "passed";
  const counts = element(document, "ul", undefined, "counts");
  counts.append(
    count(document, report.total, "documents"),
    count(document, report.succeeded - (report.unchanged ?? 0), good, "ok"),
    count(document, report.failed, "failed", report.failed > 0 ? "bad" : undefined),
  );
  if (report.unchanged) counts.append(count(document, report.unchanged, "unchanged", "ok"));
  if (report.skipped) counts.append(count(document, report.skipped, "skipped: no frontmatter"));
  if (report.not_reached) counts.append(count(document, report.not_reached, "not reached", "bad"));

  const where = report.db ? `${report.dir} into ${report.db}` : report.dir;
  root.replaceChildren(
    element(document, "h1", `${verb} report`),
    element(document, "p", where, "where"),
    counts,
  );
  if (report.note) root.append(element(document, "p", report.note, "note"));

  const failures = report.failures ?? [];
  const warned = warnings(document, report);
  if (failures.length === 0) {
    if (report.failed === 0) root.append(element(document, "p", "Nothing failed.", "note"));
    if (warned !== null) root.append(warned);
    return;
  }

  const filter = element(document, "input");
  filter.type = "search";
  filter.placeholder = "Filter failures by file, problem or detail";
  filter.setAttribute("aria-label", filter.placeholder);

  const table = element(document, "table");
  const head = element(document, "tr");
  for (const title of ["File", "Problem", "Detail", ""]) head.append(element(document, "th", title));
  const body = element(document, "tbody");
  const rows = failures.map((failure) => row(document, failure, recheck));
  body.append(...rows);
  const top = element(document, "thead");
  top.append(head);
  table.append(top, body);

  const shown = element(document, "p", undefined, "note");
  const say = (visible: number): void => {
    const omitted = report.failures_omitted ?? 0;
    const more = omitted > 0 ? `; ${omitted} more are not listed` : "";
    shown.textContent = `${visible} of ${failures.length} listed failures shown${more}.`;
  };
  filter.addEventListener("input", () => {
    const wanted = filter.value.trim().toLowerCase();
    let visible = 0;
    for (const line of rows) {
      // The button is no part of the failure.
      const said = [...line.cells].slice(0, 3).map((cell) => cell.textContent ?? "");
      const match = wanted === "" || said.join(" ").toLowerCase().includes(wanted);
      line.hidden = !match;
      if (match) visible += 1;
    }
    say(visible);
  });
  say(rows.length);
  root.append(filter, shown, table);
  if (warned !== null) root.append(warned);
}

/** How far a running job has come, as `get_job_progress` answers. */
export interface JobProgress {
  state: string;
  done: number;
  total: number;
  working_on?: string;
}

/** Whether `value` is a job's progress. */
export function isJobProgress(value: unknown): value is JobProgress {
  return (
    isRecord(value) &&
    typeof value["state"] === "string" &&
    typeof value["done"] === "number" &&
    typeof value["total"] === "number"
  );
}

/** Draws a running job: how many documents are done, and the one in hand. */
export function renderProgress(root: HTMLElement, dir: string, progress: JobProgress): void {
  const document = root.ownerDocument;
  const bar = element(document, "progress");
  bar.max = Math.max(progress.total, 1);
  bar.value = progress.done;
  bar.setAttribute("aria-label", "Documents done");
  const counted = progress.total > 0 ? `${progress.done} of ${progress.total} done` : "Finding the documents";
  root.replaceChildren(
    element(document, "h1", "Working"),
    element(document, "p", dir, "where"),
    bar,
    element(document, "p", counted, "note"),
  );
  if (progress.working_on) root.append(element(document, "p", progress.working_on, "where"));
}

/** Draws a line of text in place of a report: waiting, or what went wrong. */
export function renderMessage(root: HTMLElement, title: string, detail?: string): void {
  const document = root.ownerDocument;
  root.replaceChildren(element(document, "h1", title));
  if (detail) root.append(element(document, "p", detail, "note"));
}
