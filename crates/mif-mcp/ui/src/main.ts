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
  parse,
  renderMessage,
  renderProgress,
  renderReport,
  textOf,
  type Recheck,
} from "./report";

const root = document.getElementById("view") as HTMLElement;
const app = new App({ name: "mif-mcp views", version: "0.1.0" });

/** The arguments the tool was called with, once the host has sent them. */
let input: Record<string, unknown> = {};

function follow(context: McpUiHostContext | undefined): void {
  if (context?.theme) applyDocumentTheme(context.theme);
  if (context?.styles?.variables) applyHostStyleVariables(context.styles.variables);
  if (context?.styles?.css?.fonts) applyHostFonts(context.styles.css.fonts);
}

const recheck: Recheck = async (file) => {
  const level = typeof input["level"] === "number" ? { level: input["level"] } : {};
  const result = await app.callServerTool({ name: "validate_mif_document", arguments: { file, ...level } });
  const answer = parse(textOf(result));
  if (isProblem(answer)) return answer.detail ?? answer.title ?? answer.type;
  return null;
};

/** How often a running job is asked how far it has come. */
const POLL_MS = 1000;

/** The timer that polls a running job; `undefined` once its answer is in. */
let polling: ReturnType<typeof setTimeout> | undefined;
let answered = false;

function stopPolling(): void {
  answered = true;
  clearTimeout(polling);
  polling = undefined;
}

/**
 * Asks the server how far the job has come, and again a second later, until
 * the tool's own answer arrives. A host that will not make the call, or a
 * server without the tool, ends it quietly: the report still comes.
 */
async function poll(tool: string, dir: string): Promise<void> {
  try {
    const result = await app.callServerTool({ name: "get_job_progress", arguments: { tool, dir } });
    const progress = parse(textOf(result));
    if (answered || result.isError || !isJobProgress(progress)) return;
    if (progress.state === "working") renderProgress(root, dir, progress);
    polling = setTimeout(() => void poll(tool, dir), POLL_MS);
  } catch {
    // No progress to show.
  }
}

app.ontoolinput = (params) => {
  input = params.arguments ?? {};
  const dir = typeof input["dir"] === "string" ? input["dir"] : "";
  renderMessage(root, "Working", dir ? `Going through ${dir}.` : undefined);
  const tool = app.getHostContext()?.toolInfo?.tool.name;
  if (tool && dir && !answered) void poll(tool, dir);
};

app.ontoolresult = (result) => {
  stopPolling();
  const answer = parse(textOf(result));
  if (isBatchReport(answer)) {
    renderReport(root, answer, recheck);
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
