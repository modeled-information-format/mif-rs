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
import { isBatchReport, isProblem, parse, renderMessage, renderReport, textOf, type Recheck } from "./report";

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

app.ontoolinput = (params) => {
  input = params.arguments ?? {};
  const dir = typeof input["dir"] === "string" ? input["dir"] : "";
  renderMessage(root, "Working", dir ? `Going through ${dir}.` : undefined);
};

app.ontoolresult = (result) => {
  const answer = parse(textOf(result));
  if (isBatchReport(answer)) {
    renderReport(root, answer, recheck);
  } else if (isProblem(answer)) {
    renderMessage(root, answer.title ?? "The job could not run", answer.detail);
  } else {
    renderMessage(root, "Nothing to show", "The tool's answer was not a report this view can draw.");
  }
};

app.ontoolcancelled = () => renderMessage(root, "Cancelled", "The job was stopped before it answered.");
app.onhostcontextchanged = (context) => follow(context);

renderMessage(root, "Waiting for the result");
app
  .connect()
  .then(() => follow(app.getHostContext()))
  .catch((error: unknown) => renderMessage(root, "Not connected to a host", String(error)));
