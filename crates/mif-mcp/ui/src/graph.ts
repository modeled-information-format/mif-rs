// The document-set graph view: the members `check_document_set` read, the
// relationships between them, and the targets that resolve to no member.
//
// The picture is drawn by hand as SVG: members on a circle, a line for each
// relationship. Everything it shows is also in the tables beneath it, so
// nothing depends on seeing the picture.

import { element, isRecord } from "./report";

/** A member of the set. */
export interface Member {
  file: string;
  id?: string;
  title?: string;
}

/** A relationship whose target is a member. */
export interface Link {
  from: string;
  type: string;
  to: string;
}

/** A relationship whose target is no member. */
export interface Unresolved {
  file: string;
  type: string;
  target: string;
}

/** The answer of `check_document_set`. */
export interface SetReport {
  complete: boolean;
  documents: number;
  /** The `.md` files that are no documents, and so no members. */
  skipped?: number;
  relationships: number;
  unresolved?: Unresolved[];
  duplicate_ids?: Record<string, string[]>;
  unreadable?: { file: string; problem: string; detail: string }[];
  omitted?: number;
  /** Targets that are no member and name a concept of a linked bundle. */
  resolved_elsewhere?: { file: string; type: string; target: string; bundle: string; to: string }[];
  /** Linked bundles that were not read, or not read in full. */
  linked_bundle_notes?: string[];
  elsewhere_omitted?: number;
  duplicates_omitted?: number;
  members?: Member[];
  links?: Link[];
  graph_omitted?: number;
}

/** Whether `value` is a document-set report. */
export function isSetReport(value: unknown): value is SetReport {
  return (
    isRecord(value) &&
    typeof value["complete"] === "boolean" &&
    typeof value["documents"] === "number" &&
    typeof value["relationships"] === "number"
  );
}

const SVG = "http://www.w3.org/2000/svg";
const SIZE = 520;
const MIDDLE = SIZE / 2;
const RADIUS = 200;
/** Room on each side of the circle for the labels. */
const MARGIN = 150;
/** The longest label drawn; a longer name is cut and shown whole on hover. */
const LABEL = 24;

function shape(document: Document, tag: string, attributes: Record<string, string | number>): SVGElement {
  const made = document.createElementNS(SVG, tag);
  for (const [name, value] of Object.entries(attributes)) made.setAttribute(name, String(value));
  return made;
}

/** The last part of a path, for a short label. */
function short(file: string): string {
  const name = file.split("/").pop() ?? file;
  return name.length > LABEL ? `${name.slice(0, LABEL - 1)}…` : name;
}

function picture(
  document: Document,
  members: Member[],
  links: Link[],
  broken: Set<string>,
  choose: (file: string | null) => void,
): { svg: SVGElement; mark: (file: string | null) => void } {
  const svg = shape(document, "svg", {
    viewBox: `${-MARGIN} 0 ${SIZE + 2 * MARGIN} ${SIZE}`,
    role: "group",
    class: "graph",
  });
  const place = new Map<string, { x: number; y: number }>();
  members.forEach((member, index) => {
    const angle = (2 * Math.PI * index) / Math.max(members.length, 1) - Math.PI / 2;
    place.set(member.file, { x: MIDDLE + RADIUS * Math.cos(angle), y: MIDDLE + RADIUS * Math.sin(angle) });
  });

  const lines: { line: SVGElement; link: Link }[] = [];
  for (const link of links) {
    const from = place.get(link.from);
    const to = place.get(link.to);
    if (!from || !to) continue;
    const line = shape(document, "line", { x1: from.x, y1: from.y, x2: to.x, y2: to.y, class: "edge" });
    lines.push({ line, link });
    svg.append(line);
  }
  svg.setAttribute(
    "aria-label",
    `${members.length} documents and ${lines.length} relationships between them; the tables below list them.`,
  );

  const dots: { dot: SVGElement; file: string }[] = [];
  // A label for every member is unreadable past a few dozen.
  const labelled = members.length <= 40;
  for (const member of members) {
    const at = place.get(member.file);
    if (!at) continue;
    const dot = shape(document, "circle", {
      cx: at.x,
      cy: at.y,
      r: 7,
      class: broken.has(member.file) ? "node bad" : "node",
      tabindex: 0,
      role: "button",
    });
    const name = member.title ?? member.file;
    const tip = document.createElementNS(SVG, "title");
    tip.textContent = broken.has(member.file) ? `${name} (has a target that is no member)` : name;
    dot.append(tip);
    dot.setAttribute("aria-label", tip.textContent);
    dot.addEventListener("click", () => choose(member.file));
    dot.addEventListener("keydown", (event) => {
      const key = (event as KeyboardEvent).key;
      if (key === "Enter" || key === " ") {
        event.preventDefault();
        choose(member.file);
      }
    });
    dots.push({ dot, file: member.file });
    svg.append(dot);
    if (labelled) {
      const right = at.x >= MIDDLE;
      const label = shape(document, "text", {
        x: at.x + (right ? 11 : -11),
        y: at.y + 4,
        "text-anchor": right ? "start" : "end",
        class: "label",
      });
      label.textContent = short(member.file);
      svg.append(label);
    }
  }

  const mark = (file: string | null): void => {
    for (const { line, link } of lines) {
      const on = file !== null && (link.from === file || link.to === file);
      line.setAttribute("class", on ? "edge on" : file === null ? "edge" : "edge off");
    }
    for (const { dot, file: mine } of dots) {
      dot.setAttribute("aria-pressed", String(mine === file));
    }
  };
  return { svg, mark };
}

function table(document: Document, titles: string[], rows: string[][]): HTMLTableElement {
  const made = element(document, "table");
  const head = element(document, "tr");
  for (const title of titles) head.append(element(document, "th", title));
  const top = element(document, "thead");
  top.append(head);
  const body = element(document, "tbody");
  for (const cells of rows) {
    const line = element(document, "tr");
    for (const cell of cells) line.append(element(document, "td", cell));
    body.append(line);
  }
  made.append(top, body);
  return made;
}

/** Draws `report` into `root`. Without `members` it draws the counts and the lists alone. */
export function renderSet(root: HTMLElement, report: SetReport): void {
  const document = root.ownerDocument;
  const unresolved = report.unresolved ?? [];
  const unreadable = report.unreadable ?? [];
  const duplicates = Object.entries(report.duplicate_ids ?? {});
  const elsewhere = report.resolved_elsewhere ?? [];
  const notes = report.linked_bundle_notes ?? [];

  const counts = element(document, "ul", undefined, "counts");
  const tile = (value: number | string, label: string, className?: string): void => {
    const item = element(document, "li", undefined, className);
    item.append(element(document, "b", String(value)), label);
    counts.append(item);
  };
  tile(report.documents, "documents");
  tile(report.relationships, "relationships");
  // The lists are bounded; `omitted` says how many more there are.
  const missing = unresolved.length + unreadable.length + (report.omitted ?? 0);
  tile(missing, "not resolved or not readable", missing > 0 ? "bad" : "ok");
  if (report.skipped) tile(report.skipped, "skipped: no frontmatter");
  // What was left out of these two lists is not all of their kind, so it
  // cannot be added: "50+" is at least 50.
  const least = (listed: number, more?: number): string => `${listed}${more ? "+" : ""}`;
  if (duplicates.length > 0) tile(least(duplicates.length, report.duplicates_omitted), "ids used twice", "bad");
  if (elsewhere.length > 0) tile(least(elsewhere.length, report.elsewhere_omitted), "resolved in a linked bundle", "ok");

  root.replaceChildren(
    element(document, "h1", "Document set"),
    element(
      document,
      "p",
      !report.complete
        ? report.documents === 0 && missing === 0
          ? "Not complete: no documents were found."
          : "Not complete: see what is listed below."
        : elsewhere.length > 0
          ? "Complete: every target is a member or a concept of a linked bundle."
          : "Complete: every target is a member.",
      report.complete ? "note state-ok" : "note state-bad",
    ),
    counts,
  );

  const members = report.members ?? [];
  const links = report.links ?? [];
  if (members.length > 0) {
    const broken = new Set(unresolved.map((entry) => entry.file));
    const partial =
      (report.graph_omitted ?? 0) > 0 || (report.omitted ?? 0) > 0 || (report.elsewhere_omitted ?? 0) > 0;
    const chosen = element(document, "div", undefined, "chosen");
    const say = (file: string | null): void => {
      if (file === null) {
        chosen.replaceChildren(element(document, "p", "Choose a document in the picture to see its relationships.", "note"));
        return;
      }
      const member = members.find((entry) => entry.file === file);
      const own = links.filter((link) => link.from === file || link.to === file);
      const lost = unresolved.filter((entry) => entry.file === file);
      const found = elsewhere.filter((entry) => entry.file === file);
      const clear = element(document, "button", "Show all");
      clear.type = "button";
      clear.addEventListener("click", () => choose(null));
      chosen.replaceChildren(element(document, "h2", member?.title ?? file), element(document, "p", file, "where"), clear);
      if (own.length > 0) {
        chosen.append(
          table(
            document,
            ["From", "Relationship", "To"],
            own.map((link) => [link.from, link.type, link.to]),
          ),
        );
      }
      if (lost.length > 0) {
        chosen.append(
          element(document, "p", "Targets that are no member:", "note state-bad"),
          table(
            document,
            ["Relationship", "Target"],
            lost.map((entry) => [entry.type, entry.target]),
          ),
        );
      }
      if (found.length > 0) {
        chosen.append(
          element(document, "p", "Targets that are a concept of a linked bundle:", "note"),
          table(
            document,
            ["Relationship", "Target", "Linked bundle", "File"],
            found.map((entry) => [entry.type, entry.target, entry.bundle, entry.to]),
          ),
        );
      }
      if (own.length === 0 && lost.length === 0 && found.length === 0) {
        // A list that was cut short cannot say that there are none.
        const none = partial
          ? "None of the relationships listed are its own; not all of them are listed."
          : "It declares no relationship and nothing points at it.";
        chosen.append(element(document, "p", none, "note"));
      }
    };
    let mark: (file: string | null) => void = () => undefined;
    const choose = (file: string | null): void => {
      mark(file);
      say(file);
    };
    const drawn = picture(document, members, links, broken, choose);
    mark = drawn.mark;
    root.append(drawn.svg);
    if (report.graph_omitted) {
      root.append(
        element(
          document,
          "p",
          `The set is too large to draw whole: ${report.graph_omitted} more members or relationships are not listed, and a relationship is drawn only when both its documents are.`,
          "note",
        ),
      );
    }
    if (report.omitted) {
      root.append(element(document, "p", "Only the members with a listed lost target are marked.", "note"));
    }
    root.append(chosen);
    say(null);
  }

  if (unresolved.length > 0) {
    root.append(
      element(document, "h2", "Targets that are no member"),
      table(
        document,
        ["Document", "Relationship", "Target"],
        unresolved.map((entry) => [entry.file, entry.type, entry.target]),
      ),
    );
  }
  if (duplicates.length > 0) {
    root.append(
      element(document, "h2", "Ids used by more than one document"),
      table(
        document,
        ["Id", "Documents"],
        duplicates.map(([id, files]) => [id, files.join(", ")]),
      ),
    );
    if (report.duplicates_omitted) {
      root.append(element(document, "p", `${report.duplicates_omitted} more ids or documents with a shared id are not listed.`, "note"));
    }
  }
  if (unreadable.length > 0) {
    root.append(
      element(document, "h2", "Files that are not readable MIF documents"),
      table(
        document,
        ["File", "Problem", "Detail"],
        unreadable.map((entry) => [entry.file, entry.problem.split("/").pop() ?? entry.problem, entry.detail]),
      ),
    );
  }
  if (report.omitted) root.append(element(document, "p", `${report.omitted} more entries are not listed.`, "note"));
  if (elsewhere.length > 0) {
    root.append(
      element(document, "h2", "Targets that are a concept of a linked bundle"),
      table(
        document,
        ["Document", "Relationship", "Target", "Bundle", "File"],
        elsewhere.map((entry) => [entry.file, entry.type, entry.target, entry.bundle, entry.to]),
      ),
    );
  }
  if (notes.length > 0) {
    root.append(element(document, "h2", "Linked bundles that were not read"));
    for (const note of notes) root.append(element(document, "p", note, "note"));
  }
  if (report.elsewhere_omitted) {
    root.append(
      element(document, "p", `${report.elsewhere_omitted} more targets or linked bundles are not listed.`, "note"),
    );
  }
}
