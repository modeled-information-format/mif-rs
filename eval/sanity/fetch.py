#!/usr/bin/env python3
"""Fetch the documents of the two outside question sets (Requirement 13.7).

    python3 eval/sanity/fetch.py          write corpus/ from what is pinned
    python3 eval/sanity/fetch.py --pin    choose the questions again and pin them

`sources.json` pins the dataset files by revision and SHA-256 and the Wikipedia
pages by revision. Only the questions are committed, under `gold/`: the article
text belongs to its publishers and stays in `corpus/`, which Git ignores.
Standard library only.
"""

import ast
import csv
import hashlib
import io
import json
import pathlib
import re
import sys
import time
import urllib.parse
import urllib.request
import uuid

HERE = pathlib.Path(__file__).resolve().parent
PINS = HERE / "sources.json"
WIKI = "https://en.wikipedia.org/w/api.php"
FILES = {
    "MultiHopRAG.json": ("yixuantt/MultiHopRAG", "71ac0d0bd1f951d2d6b70311f7d2ae404e1ffa82"),
    "corpus.json": ("yixuantt/MultiHopRAG", "71ac0d0bd1f951d2d6b70311f7d2ae404e1ffa82"),
    "test.tsv": ("google/frames-benchmark", "58d9fb6330f3ab1316d1eca12e5e8ef23dcc22ef"),
}
TYPES = {
    "inference_query": "multi-hop",
    "comparison_query": "multi-hop",
    "temporal_query": "temporal",
    "null_query": "abstain",
}
PRINCIPAL = {"subject": "local", "scopes": ["local/_local"]}


def get(url, data=None):
    request = urllib.request.Request(url, data, {"User-Agent": "dataset-fetch/1.0"})
    for attempt in range(4):
        try:
            with urllib.request.urlopen(request, timeout=120) as response:
                return response.read()
        except OSError as error:
            if attempt == 3:
                raise
            # A busy server says how long to wait.
            asked = getattr(error, "headers", None) or {}
            wait = str(asked.get("Retry-After", ""))
            time.sleep(int(wait) + 1 if wait.isdigit() else 20 * (attempt + 1))


def dataset_files(pins):
    """The dataset files, checked against their pinned digests."""
    cache = HERE / "corpus" / "downloads"
    cache.mkdir(parents=True, exist_ok=True)
    out = {}
    for name, (repo, revision) in FILES.items():
        path = cache / f"{revision[:12]}-{name}"
        if not path.exists():
            url = f"https://huggingface.co/datasets/{repo}/resolve/{revision}/{name}"
            path.write_bytes(get(url))
        data = path.read_bytes()
        digest = hashlib.sha256(data).hexdigest()
        if pins and pins["files"][name]["sha256"] != digest:
            path.unlink()
            sys.exit(f"{name}: SHA-256 is {digest}, not the pinned one; removed it")
        out[name] = data
    return out


def doc_id(url):
    return str(uuid.uuid5(uuid.NAMESPACE_URL, url))


def order(text):
    return hashlib.sha256(text.encode()).hexdigest()


def item(name, question, answer, kind, docs):
    return {
        "id": order(f"{name}\n{question}")[:16],
        "template": {"temporal": "temporal", "abstain": "negative"}.get(kind, "bridge"),
        "question_type": kind,
        "question": question,
        "answer": answer,
        "hops": [[f"urn:mif:{doc}"] for doc in docs],
        "path": [],
        "split_key": name,
        "entities": [],
        "abstain": kind == "abstain",
        "as_of": None,
        "principal": PRINCIPAL,
        "split": "held-out",
        "review": None,
    }


def write_gold(name, items):
    path = HERE / "gold" / f"{name}.jsonl"
    path.parent.mkdir(exist_ok=True)
    lines = [json.dumps(i, ensure_ascii=False, separators=(",", ":")) for i in items]
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def doc_path(name, url, revision=""):
    """Where a document is kept; the name changes with its revision."""
    suffix = f"-{revision}" if revision else ""
    return HERE / "corpus" / name / f"{doc_id(url)}{suffix}.md"


def keep_only(name, paths):
    """Remove the documents of `name` that are no longer pinned."""
    for path in (HERE / "corpus" / name).glob("*.md"):
        if path not in paths:
            path.unlink()


def write_doc(path, url, title, text):
    head = [
        "---",
        f"id: {doc_id(url)}",
        "type: semantic",
        "created: 2024-01-01T00:00:00Z",
        f"title: {json.dumps(title, ensure_ascii=False)}",
        "---",
    ]
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(head) + f"\n\n# {title}\n\n{text}\n", encoding="utf-8")


def pin_multihop(files):
    """Fifty questions of each of the four kinds, by the hash of the question."""
    chosen = []
    questions = json.loads(files["MultiHopRAG.json"])
    for kind in TYPES:
        of_kind = {q["query"]: q for q in questions if q["question_type"] == kind}
        for query in sorted(of_kind, key=order)[:50]:
            q = of_kind[query]
            docs = list(dict.fromkeys(doc_id(e["url"]) for e in q["evidence_list"]))
            answer = "" if kind == "null_query" else q["answer"]
            chosen.append(item("multihop-rag", query, answer, TYPES[kind], docs))
    write_gold("multihop-rag", chosen)


def wiki_title(url):
    """The page title in a Wikipedia address, or None for another address."""
    parts = urllib.parse.urlsplit(url.strip())
    if parts.hostname not in ("en.wikipedia.org", "en.m.wikipedia.org"):
        return None
    if not parts.path.startswith("/wiki/"):
        return None
    return urllib.parse.unquote(parts.path[len("/wiki/"):]).replace("_", " ").strip()


def wiki(**params):
    params.update(action="query", format="json", formatversion="2", maxlag="5")
    for _ in range(6):
        reply = json.loads(get(WIKI, urllib.parse.urlencode(params).encode()))
        # A lagging server answers with an error in a successful reply.
        if reply.get("error", {}).get("code") != "maxlag":
            break
        time.sleep(15)
    if "error" in reply:
        sys.exit(f"Wikipedia: {reply['error']}")
    time.sleep(3)
    return reply["query"]


def batches(values, size=50):
    for start in range(0, len(values), size):
        yield values[start : start + size]


def resolve(titles):
    """Each title's page and current revision, following redirects."""
    out = {}
    for batch in batches(sorted(titles)):
        reply = wiki(titles="|".join(batch), redirects="1", prop="revisions", rvprop="ids")
        moved = {m["from"]: m["to"] for k in ("normalized", "redirects") for m in reply.get(k, [])}
        pages = {p["title"]: p for p in reply["pages"] if p.get("revisions")}
        for title in batch:
            at = title
            for _ in range(4):
                at = moved.get(at, at)
            if at in pages:
                out[title] = (pages[at]["title"], pages[at]["revisions"][0]["revid"])
    return out


def pin_frames(files):
    """One hundred questions, by hash, whose every source page still exists."""
    rows = list(csv.DictReader(io.StringIO(files["test.tsv"].decode()), delimiter="\t"))
    rows.sort(key=lambda r: order(r["Prompt"]))
    rows = rows[:160]
    links = [[wiki_title(u) for u in ast.literal_eval(r["wiki_links"])] for r in rows]
    known = resolve({t for row in links for t in row if t and "|" not in t})
    chosen, pages = [], {}
    for row, titles in zip(rows, links):
        if len(chosen) == 100:
            break
        if not titles or any(t not in known for t in titles):
            continue
        found = dict(known[t] for t in titles)
        pages.update(found)
        docs = [doc_id(f"https://en.wikipedia.org/wiki/{t}") for t in found]
        chosen.append(item("frames", row["Prompt"], row["Answer"], "multi-hop", docs))
    if len(chosen) < 100:
        sys.exit(f"only {len(chosen)} FRAMES questions have all their pages")
    write_gold("frames", chosen)
    return dict(sorted(pages.items()))


def pin():
    files = dataset_files(None)
    pin_multihop(files)
    pages = pin_frames(files)
    PINS.write_text(
        json.dumps(
            {
                "files": {
                    name: {
                        "dataset": repo,
                        "revision": revision,
                        "sha256": hashlib.sha256(files[name]).hexdigest(),
                        "license": "Apache-2.0" if "frames" in repo else "ODC-BY-1.0",
                    }
                    for name, (repo, revision) in FILES.items()
                },
                "wikipedia": {"license": "CC-BY-SA-4.0", "revisions": pages},
            },
            indent=2,
            ensure_ascii=False,
        )
        + "\n",
        encoding="utf-8",
    )


def plain(text):
    """Wikitext with most of its markup removed."""
    text = re.sub(r"<!--.*?-->|<ref[^>]*/>|<ref.*?</ref>", "", text, flags=re.S)
    for _ in range(5):
        text = re.sub(r"\{\{[^{}|]*(?:\|([^{}]*))?\}\}", lambda m: " " + (m[1] or ""), text)
    text = re.sub(r"\[\[(?:File|Image|Category):[^\[\]]*(?:\[\[[^\]]*\]\][^\[\]]*)*\]\]", "", text)
    text = re.sub(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]", r"\1", text)
    text = re.sub(r"\[https?://\S+ ?([^\]]*)\]", r"\1", text)
    text = re.sub(r"<[^>]+>|'{2,}", "", text)
    text = re.sub(
        r"^(={2,6})\s*(.*?)\s*={2,6}\s*$", lambda m: "#" * len(m[1]) + " " + m[2], text, flags=re.M
    )
    return re.sub(r"\n{3,}", "\n\n", text).strip()


def fetch():
    pins = json.loads(PINS.read_text(encoding="utf-8"))
    files = dataset_files(pins)
    articles = {}
    for article in json.loads(files["corpus.json"]):
        path = doc_path("multihop-rag", article["url"])
        articles[path] = article
        write_doc(path, article["url"], article["title"], article["body"])
    keep_only("multihop-rag", articles)
    pages = {
        revision: (f"https://en.wikipedia.org/wiki/{title}", title)
        for title, revision in pins["wikipedia"]["revisions"].items()
    }
    paths = {revision: doc_path("frames", url, revision) for revision, (url, _) in pages.items()}
    missing = {revision for revision, path in paths.items() if not path.exists()}
    for batch in batches(sorted(missing), 20):
        reply = wiki(
            revids="|".join(map(str, batch)), prop="revisions", rvprop="ids|content", rvslots="main"
        )
        for page in reply["pages"]:
            for found in page["revisions"]:
                revision = found["revid"]
                url, title = pages[revision]
                write_doc(paths[revision], url, title, plain(found["slots"]["main"]["content"]))
                missing.discard(revision)
    if missing:
        sys.exit(f"Wikipedia no longer serves: {sorted(pages[r][1] for r in missing)}")
    keep_only("frames", set(paths.values()))


if __name__ == "__main__":
    if sys.argv[1:] == ["--pin"]:
        pin()
    elif sys.argv[1:]:
        sys.exit(__doc__)
    fetch()
