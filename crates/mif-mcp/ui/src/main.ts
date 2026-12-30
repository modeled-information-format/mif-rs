// The page mif-mcp serves as an MCP App. It draws the result of the tool it
// was opened for, and calls only tools that read.
import {
  App,
  applyDocumentTheme,
  applyHostFonts,
  applyHostStyleVariables,
  type McpUiHostContext,
} from "@modelcontextprotocol/ext-apps";
import "./styles.css";
import {
  isBatchReport,
  isJobProgress,
  isProblem,
  isRecord,
  parse,
  renderMessage,
  renderProgress,
  renderReport,
  textOf,
  type Recheck,
} from "./report";
import { isSetReport, renderSet } from "./graph";
import { isSearchResult, renderSearch, type Asks, type SearchResult } from "./search";

const root = document.getElementById("view") as HTMLElement;
const app = new App({ name: "mif-mcp views", version: "0.1.0" });

/** The arguments the tool was called with, once the host has sent them. */
let input: Record<string, unknown> = {};

function follow(context: McpUiHostContext | undefined): void {
  if (context?.theme) applyDocumentTheme(context.theme);
  if (context?.styles?.variables) applyHostStyleVariables(context.styles.variables);
  if (context?.styles?.css?.fonts) applyHostFonts(context.styles.css.fonts);
}

/**
 * Validates one file again. It passes only on the tool's own verdict,
 * "<file>: valid", which is the first line, before any warnings: a refusal, an error, or an answer that cannot be read is
 * reported as not checked, never as a pass.
 */
const recheck: Recheck = async (file) => {
  const asked: Record<string, unknown> = { file };
  for (const key of ["level", "ontologies_dir", "strict"]) {
    if (input[key] !== undefined && input[key] !== null) asked[key] = input[key];
  }
  // Where the targets of relationships are looked for, as in the batch.
  if (asked["ontologies_dir"] !== undefined && typeof input["dir"] === "string") asked["dir"] = input["dir"];
  const result = await app.callServerTool({ name: "validate_mif_document", arguments: asked });
  const said = textOf(result);
  const answer = parse(said);
  if (isProblem(answer)) return answer.detail ?? answer.title ?? answer.type;
  if (!result.isError && said !== null && said.split("\n", 1)[0]?.trimEnd().endsWith(": valid")) return null;
  return `Could not check: ${said ?? "the tool gave no answer"}`;
};

/** The tool's answer as text, or a rejection saying what went wrong. */
async function ask(name: string, args: Record<string, unknown>): Promise<string> {
  const result = await app.callServerTool({ name, arguments: args });
  const said = textOf(result);
  const answer = parse(said);
  if (isProblem(answer)) throw new Error(answer.detail ?? answer.title ?? answer.type);
  if (result.isError || said === null) throw new Error(said ?? "the tool gave no answer");
  return said;
}

/** The arguments that say which stores to read, as the tool was called with them. */
function stores(): Record<string, unknown> {
  const kept: Record<string, unknown> = {};
  for (const key of ["db_path", "extra_db_paths"]) {
    if (input[key] !== undefined && input[key] !== null) kept[key] = input[key];
  }
  return kept;
}

/** Every store a match has been seen to come from since the tool was called, in the order seen. */
let seen: string[] = [];

/** Remembers the stores the matches of `result` came from. */
function remember(result: SearchResult): void {
  for (const match of result.matches) {
    if (typeof match.root === "string" && !seen.includes(match.root)) seen.push(match.root);
  }
}

async function matches(name: string, args: Record<string, unknown>): Promise<SearchResult> {
  const answer = parse(await ask(name, args));
  if (!isSearchResult(answer)) throw new Error("the answer was not a list of matches");
  remember(answer);
  return answer;
}

/**
 * The stores to look for documents similar to a match in. The tool reads
 * the document from the first store that holds its id, so the store the
 * match came from is put first: two stores may hold a document of the same
 * id. The others follow it: those the call named, and any a match has been
 * seen to come from, which is how the default store is known when the call
 * named none.
 */
function storesFrom(root: string | undefined): Record<string, unknown> {
  if (!root) return stores();
  const extra = Array.isArray(input["extra_db_paths"]) ? input["extra_db_paths"] : [];
  const others = [input["db_path"], ...extra, ...seen].filter(
    (path, at, all): path is string => typeof path === "string" && path !== root && all.indexOf(path) === at,
  );
  return { db_path: root, ...(others.length > 0 ? { extra_db_paths: others } : {}) };
}

/** What the search explorer may ask for: reads only, against the same stores. */
function asks(): Asks {
  return {
    // Searching again keeps the call's filters and changes the query alone.
    // Only a search has a query; the host need not say which tool this was.
    search: typeof input["query"] === "string" ? (query) => matches("search_documents", { ...input, query }) : null,
    similar: async (id, root) => {
      const from = storesFrom(root);
      const found = await matches("find_similar_documents", { id, ...from });
      // An answer from one store does not name it, but the next question
      // about one of its matches has to.
      if (root && from["extra_db_paths"] === undefined) for (const match of found.matches) match.root ??= root;
      return found;
    },
    section: async (id, heading, root) => {
      // A match from one of several stores is read from that store: two
      // stores may hold a document of the same id.
      const from = root ? { db_path: root } : stores();
      const answer = parse(await ask("get_passage", { id, ...(heading ? { heading } : {}), ...from }));
      const sections = isRecord(answer) && Array.isArray(answer["sections"]) ? answer["sections"] : [];
      const text = sections
        .map((section: unknown) => (isRecord(section) && typeof section["text"] === "string" ? section["text"] : ""))
        .filter((part: string) => part !== "")
        .join("\n\n");
      if (text === "") throw new Error("the document has no stored text; ingest it again");
      return text;
    },
  };
}

/**
 * Draws a document set, then asks for its members and links to draw the
 * picture. The model's own call leaves them out, since they make the answer
 * long; without them the counts and the lists are still shown.
 *
 * The second answer is drawn only when it describes the set the first one
 * did: as many documents, and the same verdict. A host that did not pass on
 * the call's arguments, or files that changed in between, would otherwise
 * put another set's report, such as an empty one, in place of the tool's
 * own. The first report then stands, without the picture.
 */
function drawSet(report: Parameters<typeof renderSet>[1]): void {
  drawing += 1;
  const call = drawing;
  renderSet(root, report);
  if (report.members !== undefined) return;
  ask("check_document_set", { ...input, links: true })
    .then((said) => {
      const full = parse(said);
      if (call !== drawing || !isSetReport(full)) return;
      if (full.documents === report.documents && full.complete === report.complete) renderSet(root, full);
    })
    .catch(() => {
      // The lists already drawn stand.
    });
}

/** Which call's set is being drawn; an older answer is dropped. */
let drawing = 0;

/** How often a running job is asked how far it has come. */
const POLL_MS = 1000;

/** How often a job is asked after that has not started after a few times. */
const SLOW_POLL_MS = 5000;

/** How many times it is asked after before that. The user may still have to allow the call. */
const START_TRIES = 5;

/** The timer that polls a running job; `undefined` when none is waiting. */
let polling: ReturnType<typeof setTimeout> | undefined;
/** Which call is being followed; a poll of an earlier one stops itself. */
let following = 0;

function stopPolling(): void {
  following += 1;
  // A set's links asked for by an earlier call are no longer wanted.
  drawing += 1;
  clearTimeout(polling);
  polling = undefined;
}

/**
 * Asks the server how far the job has come, and again a second later, until
 * the tool's own answer arrives. A host that will not make the call, or a
 * server without the tool, ends it quietly: the report still comes.
 */
async function poll(job: Record<string, string>, call: number, tried = 0, started = false): Promise<void> {
  try {
    const result = await app.callServerTool({ name: "get_job_progress", arguments: job });
    const progress = parse(textOf(result));
    if (call !== following || result.isError || !isJobProgress(progress)) return;
    // A job that has ended has nothing more to say: its report, or the
    // host's word that it was cancelled, is what comes next. Until it was
    // seen working it may not have started, and an end is that of an earlier
    // run over the same folder, so it is asked after again.
    const working = progress.state === "working";
    if (working) {
      renderProgress(root, job["dir"] ?? "", progress);
    } else if (started && progress.state !== "unknown") {
      return;
    }
    const tries = working ? 0 : tried + 1;
    polling = setTimeout(() => void poll(job, call, tries, started || working), tries > START_TRIES ? SLOW_POLL_MS : POLL_MS);
  } catch {
    // No progress to show.
  }
}

app.ontoolinput = (params) => {
  // A second call to the same view is followed in place of the first.
  stopPolling();
  input = params.arguments ?? {};
  seen = [];
  const dir = typeof input["dir"] === "string" ? input["dir"] : "";
  renderMessage(root, "Working", dir ? `Going through ${dir}.` : undefined);
  const tool = app.getHostContext()?.toolInfo?.tool.name;
  // Only the batch jobs report how far they have come.
  const batch = tool === "validate_mif_corpus" || tool === "ingest_mif_corpus";
  const store = input["db_path"];
  if (batch && dir) void poll({ tool, dir, ...(typeof store === "string" ? { db_path: store } : {}) }, following);
};

app.ontoolresult = (result) => {
  stopPolling();
  const answer = parse(textOf(result));
  if (isBatchReport(answer)) {
    // Only a validation can be checked again by validating: a document
    // that failed to ingest may have failed for another reason.
    renderReport(root, answer, answer.action === "validate" ? recheck : null);
  } else if (isSetReport(answer)) {
    drawSet(answer);
  } else if (isSearchResult(answer)) {
    const query = typeof input["query"] === "string" ? input["query"] : "";
    remember(answer);
    const title = query ? `Search: ${query}` : typeof input["id"] === "string" ? "Similar documents" : "Search results";
    renderSearch(root, title, query, answer, asks());
  } else if (isProblem(answer)) {
    renderMessage(root, answer.title ?? "The job could not run", answer.detail);
  } else {
    renderMessage(root, "Nothing to show", "The tool's answer was not a report this view can draw.");
  }
};

app.ontoolcancelled = () => {
  stopPolling();
  renderMessage(root, "Cancelled", "The job was stopped before it answered.");
};
app.onhostcontextchanged = (context) => follow(context);

renderMessage(root, "Waiting for the result");
app
  .connect()
  .then(() => follow(app.getHostContext()))
  .catch((error: unknown) => renderMessage(root, "Not connected to a host", String(error)));
