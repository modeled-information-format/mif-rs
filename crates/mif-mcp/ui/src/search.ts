// The search explorer view: the matches `search_documents` or
// `find_similar_documents` answered, with a box to search again, and for
// each match its whole section and the documents similar to it.
//
// It calls only tools that read. Text from documents is untrusted and is
// only ever set as text.

import { element, isRecord } from "./report";

/** One match, as the search tools answer. */
export interface Match {
  id: string;
  score: number;
  cosine?: number;
  path?: string;
  title?: string;
  entity_type?: string;
  concept_type?: string;
  text?: string;
  heading?: string;
  root?: string;
}

/** The answer of `search_documents` and `find_similar_documents`. */
export interface SearchResult {
  matches: Match[];
}

/** Whether `value` is a search result. */
export function isSearchResult(value: unknown): value is SearchResult {
  return (
    isRecord(value) &&
    Array.isArray(value["matches"]) &&
    value["matches"].every((match) => isRecord(match) && typeof match["id"] === "string" && typeof match["score"] === "number")
  );
}

/** What the view asks the server for. Each resolves to matches or text, or rejects with what went wrong. */
export interface Asks {
  /** Searches again with the same store and filters. `null` when the call was not a search with a query. */
  search: ((query: string) => Promise<SearchResult>) | null;
  /** The documents similar to `id`. */
  similar: (id: string) => Promise<SearchResult>;
  /**
   * The whole section `heading` of `id` as written, or without a heading
   * what the store keeps for the document's opening. `root` is the store
   * the match came from, when several were searched.
   */
  section: (id: string, heading: string | undefined, root: string | undefined) => Promise<string>;
}

const score = (match: Match): string => (match.cosine ?? match.score).toFixed(3);

function card(document: Document, match: Match, asks: Asks, show: (title: string, result: SearchResult) => void): HTMLElement {
  const made = element(document, "li", undefined, "match");
  made.dataset["id"] = match.id;
  const kinds = [match.entity_type, match.concept_type].filter((kind): kind is string => typeof kind === "string");
  made.append(
    element(document, "h2", match.title ?? match.path ?? match.id),
    element(document, "p", [match.path ?? match.id, ...kinds, `similarity ${score(match)}`].join(" · "), "where"),
  );
  if (match.heading) made.append(element(document, "p", match.heading, "heading"));
  const text = element(document, "p", match.text ?? "", "passage");
  if (match.text) made.append(text);
  const state = element(document, "p", undefined, "note");

  const whole = element(document, "button", match.heading ? "Show the whole section" : "Show the opening");
  whole.type = "button";
  whole.addEventListener("click", () => {
    whole.disabled = true;
    asks
      .section(match.id, match.heading, match.root)
      .then((section) => {
        text.textContent = section;
        if (!text.isConnected) made.insertBefore(text, state);
        state.textContent = "";
      })
      .catch((error: unknown) => {
        state.textContent = `Could not read it: ${String(error instanceof Error ? error.message : error)}`;
        state.className = "note state-bad";
      })
      .finally(() => {
        whole.disabled = false;
      });
  });
  const like = element(document, "button", "Find similar documents");
  like.type = "button";
  like.addEventListener("click", () => {
    like.disabled = true;
    asks
      .similar(match.id)
      .then((result) => show(`Similar to ${match.title ?? match.path ?? match.id}`, result))
      .catch((error: unknown) => {
        state.textContent = `Could not search: ${String(error instanceof Error ? error.message : error)}`;
        state.className = "note state-bad";
        like.disabled = false;
      });
  });
  const actions = element(document, "p", undefined, "actions");
  actions.append(whole, like);
  made.append(state, actions);
  return made;
}

/** Draws `result` into `root` under `title`. `query` fills the search box. */
export function renderSearch(root: HTMLElement, title: string, query: string, result: SearchResult, asks: Asks): void {
  const document = root.ownerDocument;
  const list = element(document, "ol", undefined, "matches");
  const heading = element(document, "h1", title);
  const counted = element(document, "p", undefined, "note");
  const show = (shownTitle: string, shown: SearchResult): void => {
    heading.textContent = shownTitle;
    counted.className = "note";
    counted.textContent = shown.matches.length === 0 ? "Nothing matched." : `${shown.matches.length} documents, most similar first.`;
    list.replaceChildren(...shown.matches.map((match) => card(document, match, asks, show)));
  };

  root.replaceChildren(heading);
  const search = asks.search;
  if (search !== null) {
    // No form: a host's sandbox may not allow one to be submitted.
    const form = element(document, "div", undefined, "again");
    const box = element(document, "input");
    box.type = "search";
    box.value = query;
    box.placeholder = "Search the stored documents";
    box.setAttribute("aria-label", box.placeholder);
    const go = element(document, "button", "Search");
    go.type = "button";
    form.append(box, go);
    const run = (): void => {
      const wanted = box.value.trim();
      if (wanted === "" || go.disabled) return;
      go.disabled = true;
      search(wanted)
        .then((found) => show(`Search: ${wanted}`, found))
        .catch((error: unknown) => {
          counted.textContent = `Could not search: ${String(error instanceof Error ? error.message : error)}`;
          counted.className = "note state-bad";
        })
        .finally(() => {
          go.disabled = false;
        });
    };
    go.addEventListener("click", run);
    box.addEventListener("keydown", (event) => {
      if (event.key === "Enter") run();
    });
    root.append(form);
  }
  root.append(counted, list);
  show(title, result);
}
