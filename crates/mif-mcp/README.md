# mif-mcp

MCP server for the [MIF (Modeled Information Format)](https://mif-spec.dev) ecosystem.

Serves over stdio: fifteen tools, most mirroring `mif-cli`; the [mif-docs skills](#skills); and whole-directory jobs as [tasks](#batch-jobs-and-tasks).

## Set up

1. Install the server, with Rust 1.95 or later and a C compiler:

   ```bash
   cargo install mif-mcp
   ```

   Or take a [binary from a GitHub Release](https://github.com/modeled-information-format/mif-rs/blob/main/docs/distribution/PACKAGE-MANAGERS.md#from-a-github-release).
   To run it as a container instead, use the command in
   [Container Images](https://github.com/modeled-information-format/mif-rs/blob/main/docs/distribution/DOCKER-REGISTRIES.md#pull-and-run)
   in place of step 2.

2. Register it with your client. For Claude Code, run this in your project:

   ```bash
   claude mcp add mif-mcp -- mif-mcp
   ```

   For a client that is configured with JSON:

   ```json
   {"mcpServers": {"mif-mcp": {"command": "mif-mcp", "args": ["--project", "/path/to/project"]}}}
   ```

   Claude Code starts the server in your project. Other clients may not, so
   [name the folder](#the-project-folder).

3. Ask the client to validate a document in the project, such as the one in the
   [quick start](https://github.com/modeled-information-format/mif-rs#quick-start).
   It calls `validate_mif_document` with `{"file": "cats.md"}`, and the answer is:

   ```text
   cats.md: valid
   ```

The first ingest or search downloads the embedding model once, from
`huggingface.co`. After that, the server needs no network.

## Tools

- `validate_mif_document` — validate a MIF document (markdown with frontmatter, or JSON-LD) against the canonical schema, with no side effects (no embedding model load, no vector store write). `level` is the MIF level to require: 1 (the default), 2, or 3. `shape` says how to read a JSON-LD document that does not say it itself: `v1-canonical`, the default, or `pre-projected`.
- `resolve_ontology_reference` — resolve the `extends` chain of the ontology `id`. `ontologies_dir` is the folder that holds the ontology definitions as YAML files.
- `resolve_identifier` — say what one identifier leads to: `urn:mif:<uuid>` to a concept, `urn:mif:entity:<type>:<name>` to an entity, which has a record in `.mif/entities/` or a document that defines it with `entity.entity_id`, as the whole identifier or in short beside its `entity_type`. It looks in `bundle`, a bundle's root folder that needs no `.mif/config.yaml`, or else in the project folder if that has one, and then in the bundles that it links to, inside the project folder. `outcome` is `found`, `ambiguous`, `unresolved`, `not-dereferenceable` (a form without a lookup rule, such as `urn:mif:agent:`), or `malformed`. The answer has the record, and in `trail` each place that was looked in. `findings` says where the entity type is not the ontology's: the ontology `ontology`, or the one that the record names, from the bundle's `.mif/ontologies`. It reads only. `mif-cli resolve` answers the same.
- `ingest_mif_document` — lint, validate, prove a lossless round trip, embed, and store one MIF document (markdown with frontmatter, or JSON-LD). The document is embedded as a summary passage plus one or more passages per body section; the result's `passages` is the count. `db_path` defaults to the store kept for the project in the server's current directory, `$XDG_DATA_HOME/mif/stores/<folder>-<digest>/vectors.db`, created (with its parent directory) if absent. The project is the folder the server runs in, unless `--project` or `MIF_PROJECT_DIR` names another (see [The project folder](#the-project-folder)); from the root of the file system the default is refused. While an earlier release's `.mif/vectors.db` is there, which is used only when it is named, the `note` of this result and of `corpus_stats` says so. `shape` says how to read a JSON-LD document that does not say it itself: `v1-canonical`, the default, or `pre-projected`. A document stored earlier under the same `id` is replaced; if that one came from another file, which is still there with that `id`, `note` names both. In a store that several projects share, a file of another project is not found, and there is no `note`.
- `search_documents` — free-text search over previously ingested documents. `mode` is `hybrid` by default: each document is ranked by reciprocal rank fusion of its best-matching passage by meaning and its best by exact terms, so an identifier such as `P23` is found by the text that holds it, and `score` is a fusion value (at most `2/61`) while `cosine` is the similarity. `mode: "semantic"` ranks by cosine similarity alone, as releases before 0.13.0 did. Each match carries `cosine`, `bm25` (when a passage holds a query term), the document's `path`, `title`, `entity_type`, and `concept_type`, and the matching passage's `heading`, `text`, and `span` (character offsets and lines in the document body); a field with nothing to report is omitted. `id_prefix`, `source_prefix`, and `namespace_prefix`, and the exact-match lists `entity_types`, `exclude_entity_types`, `concept_types`, and `exclude_concept_types`, limit which documents are ranked. `limit` defaults to 10.
- `get_passage` — fetch one section of an ingested document as it was written, by `id` and the `heading` a match reports, instead of reading the whole document. A heading that occurs more than once returns each occurrence. Without `heading` it returns the document's summary and then any text before the first heading, which is what a match with no `heading` points at; the summary is the entry with no `span`.
- `remove_document` — remove one document's vectors from the vector store by id; `removed` says whether anything was stored for it.
- `find_similar_documents` — find previously ingested documents similar to an already-ingested one, identified by its id. `limit` defaults to 10 and excludes the anchor document itself.
- `corpus_stats` — summary statistics (count, embedding dimensionality) over the vector store. A single-root query also returns `passages`, `documents_without_passages`, and `documents_without_text` (documents `hybrid` search ranks by their vectors alone until they are ingested again).
- `roundtrip_mif_document` — prove a MIF document's markdown <-> JSON-LD round trip is lossless. Pure: no db, no embedder.
- `emit_jsonld_document` — project a MIF document to its canonical JSON-LD form, proving the round trip is lossless in the process. No db, no embedder. With `out`, it writes the result to that path in the project folder and **replaces any file there**; without it, it writes nothing.
- `emit_markdown_document` — project a JSON-LD MIF document to its canonical markdown-with-frontmatter form, proving the round trip is lossless in the process. No db, no embedder. `out` works as for `emit_jsonld_document`, and replaces any file there.
- `validate_mif_corpus` — validate every MIF markdown document beneath `dir`, as `validate_mif_document` does for one, with the same `level`. See [Batch jobs and tasks](#batch-jobs-and-tasks).
- `ingest_mif_corpus` — ingest every MIF markdown document beneath `dir`, as `ingest_mif_document` does for one, loading the embedding model once, when the first document needs it; a run with nothing to store loads none. If the model cannot be loaded, or the store cannot be opened, the job stops with that one problem.
- `check_document_set` — say whether a set of documents (`files`, and every document beneath `dir`) is link-complete: every `relationships[]` target of a member is another member, by its `urn:mif:` id or by path, and no two members share an id. A path target follows the MIF specification, section 5.3. One without a leading `/` starts at the folder of the declaring document. `/spec/b.md` starts at the bundle's root, which is the nearest folder above the declaring document with a `.mif/config.yaml`, or the folder of a linked bundle that a bundle of the set declares, if that is nearer. Without a configuration, the path starts at the folder that holds the whole set, or else at the nearest one above it where the file is, but never at the root of the file system: a path from there works on one computer only. A `%20` stands for a space, and what follows a `#` is left out. The first file met is the one named, member or not, but never the declaring document itself: a relationship is to another. In a bundle with a `.mif/config.yaml`, a path leads only to a place in that bundle or in one that it declares under `linked_bundles`. A document reached by a symbolic link has the folder of the link as well as its own, and a bundle for each. A path in another letter case is not the member, also where the file system would find it. If a path is unresolved and a `.mif/config.yaml` outside the project folder was not read, `linked_bundle_notes` says so. A relationship with no `type` or no `target` counts, with that part empty, and one with no target is unresolved. A file named twice under different spellings is one member. A set with no members is not `complete`, and `skipped` counts the `.md` files in `dir` that do not open with frontmatter. The answer has `complete`, the counts, and what is `unresolved`, duplicated, or `unreadable`. It reads only, and does not validate the members. A target in a form that has no lookup rule, such as `urn:mif:agent:` or a URN of another namespace, is not unresolved: `not_looked_up` counts those. `resolve_links: true` also looks for an entity (`urn:mif:entity:<type>:<name>`) in the member's own bundle, and `entity_links` counts those found; `ontology_findings` lists the relationships and entity types that the ontology a member names does not allow, from the `.mif/ontologies` of its bundle, and does not make the set incomplete. The rules are those of `mif-cli validate --resolve`. An entity that is claimed more than once is not judged, and `linked_bundle_notes` names it. It also looks for a `urn:mif:<uuid>` target, or a path, that is no member in the bundles that the member's bundle declares under `linked_bundles` in its `.mif/config.yaml` (MIF 1.6.0, section 5.3.1; the bundle is the nearest folder above the member with a `.mif/config.yaml`): a target found there is listed in `resolved_elsewhere` with the bundle's name and the concept's file, and does not make the set incomplete, and `linked_bundle_notes` names each declared bundle that was not read. Each of the two lists has at most 50 entries, and `elsewhere_omitted` counts the rest. A member in no bundle, or in a bundle that declares none, is looked up nowhere else. A member in a linked bundle that lies inside another bundle and has no `.mif/config.yaml` of its own is not resolved, and a note says so. A member's bundle whose root is outside the project folder, and a linked bundle whose folder is outside it, are not read, and `linked_bundle_notes` says so without naming a folder outside the project folder; a linked location that is not a folder inside the project folder gets one wording, whether it is outside, missing or a file: the configuration that names it is not written by whoever calls the tool. A concept of the member's own bundle that is no member stays `unresolved`. `links: true` also lists the `members` and the `links` between them, as many as fit in the 25,000 characters an answer may have; `graph_omitted` counts the rest. `unresolved` and `unreadable` each list at most 50 entries, and `duplicate_ids` at most 50 ids with 10 files each; the three are then shortened further, the longest first, until the answer fits those 25,000 characters. `omitted` counts the unresolved targets and unreadable files left out, and `duplicates_omitted` the duplicated ids left out plus the files left out of an id that is listed. `shape` says how to read a JSON-LD document that does not say it itself: `v1-canonical`, the default, or `pre-projected`.

`validate_mif_document`, `validate_mif_corpus`, `ingest_mif_document`, and `ingest_mif_corpus` can also check a document against the ontology that it names, as [`mif-cli ontology check`](https://github.com/modeled-information-format/mif-rs/blob/main/crates/mif-cli/README.md#ontology-check) does. `ontologies_dir` is the folder that holds the ontology definitions as YAML files, and `strict: true` turns an undeclared attribute, namespace, or `metadata` key of a relationship into an error. The two tools for one document also take `dir`: if the document is in no bundle, the targets of its relationships are looked for among the documents of that folder too. To check a document again that a batch tool reported, give the `dir` of that call. A `dir` that does not hold the document is refused. So is a `dir`, or `strict: true`, without `ontologies_dir`. Without `ontologies_dir`, nothing is compared with an ontology.

- An error is the problem [`ontology-check-failed`](https://modeled-information-format.github.io/mif-rs/references/errors/ontology-check-failed/v1), and an ingest does not store the document. A folder with no ontology in it is this problem too, and so is a `dir` with no document.
- A warning leaves the document valid. `validate_mif_document` gives it on a line after the verdict, `ingest_mif_document` in `ontology`, and the two batch tools in `warned`. A statement that is not used, in the ontology or in the `.mif/config.yaml` of the bundle, is a warning too. An entity that is claimed more than once belongs to no one document, so it is in the notes: a `note:` line, `ontology`, or `note`.
- A document that names no ontology passes, and the answer says so.
- A bundle, and the target of a link, are not read outside the project folder. The documents in a folder that the call names as `dir` are read wherever it is, but a bundle configuration there is not. Where that limits the check, the answer says so.

A call that fails answers with a problem in text and `isError: true`. So does one that a defect in the server ends, with the problem `mif-mcp-unfinished`: the server goes on, and writes the cause to standard error only, because it may quote a document. Every tool refuses an argument it does not have and names it.

`search_documents`, `find_similar_documents`, `get_passage`, and `corpus_stats` all also accept an `extra_db_paths` array alongside `db_path` to query multiple vector store roots (e.g. a project-local store layered with a shared central one): `search_documents` and `find_similar_documents` merge-rank matches from every root into one result list (in `hybrid` mode, cosine similarities are ranked together and each document keeps the lexical rank it has in its own root); `get_passage` takes the document from the first root that holds it; `corpus_stats` instead returns a summed `total_count` across every root plus a per-root `extra_roots` breakdown (there is no query vector in a stats call, so nothing is ranked). Omitting `extra_db_paths` (or passing an empty array) queries only `db_path` (or its default), unchanged from single-root usage, and no `root` field appears in the output. One of the `extra_db_paths` whose file is not there, or is empty, counts as empty, but its folder has to be there, or the path is taken for a mistake, as is a file that is no vector store; a `db_path` that is not there is refused. In a project with nothing stored yet, the default store counts as empty if one of the `extra_db_paths` is there. While only an earlier release has stored documents, naming its `.mif/vectors.db` in `extra_db_paths` leaves the default store out, so `corpus_stats` reports the first path given as `db`.

## Batch jobs and tasks

`validate_mif_corpus` and `ingest_mif_corpus` walk `dir` as `mif-cli ingest` does: every `.md` file that opens with frontmatter is a document, and hidden directories and `node_modules` are not entered.

A client that declares the MCP tasks extension (`io.modelcontextprotocol/tasks`) gets a task in answer. `tasks/get` reports its progress in `statusMessage` and, once it is `completed`, the report in `result`; `tasks/cancel` stops it before the next document, and the `cancelled` task keeps its counts in `statusMessage`, since it has no result. Any other client gets the same report from the call itself, which blocks until the job is done or the client cancels the request. Every running job stops when the session ends. Tasks are held in memory: one is lost if the server stops, and the job is run again.

The report has `total`, `skipped` (the `.md` files that are not in it, because they do not open with frontmatter; left out when there are none), `succeeded`, `failed`, and up to `max_failures` (default 25, at most 100) `failures`, each with the `file`, the `problem` type the single-document tool reports, and a `detail` of at most 300 characters. It never exceeds 25,000 characters: failures past that are counted in `failures_omitted`. With `ontologies_dir`, `warned` lists the documents with warnings, each with the `file` and a `detail`, up to `max_failures` too, and `warned_omitted` counts the rest. Two ingests run at once at most, and another waits for its turn.

`ingest_mif_corpus` writes the vector store, and appends one JSON line per document to `audit.log` in the data folder (`$XDG_DATA_HOME/mif` by default): the `time`, the `client`, the `action`, the `target` (the document), the `store`, and the `outcome`. Both paths are absolute, since the log is one for every project. For the same reason the log is kept for the user alone: access given to others is taken away at the next ingest. If the log cannot be written, the job goes on and the report's `note` says so. The `note` also points out the unused store of an earlier release, as `ingest_mif_document` does, and names the first document that took the place of another file's, stored by an earlier call under the same `id`, with a count of the others. A document with the `id` of one stored earlier in the same job is a failure, and so is a `.md` file that cannot be read, a link that leads nowhere included, and a subfolder that cannot be read. With `changed_only: true`, a document the store already holds with the same content and current passages is left alone, counted in `unchanged` as well as `succeeded`, and gets no line in the log.

## The project folder

The server works on one project folder. A relative path given to a tool resolves against it, the store used when no `db_path` is given is that project's, and a tool that writes a file or ingests refuses a path outside it with the problem `mif-mcp-outside-project`. While the project folder is the root of the file system, every path is inside it, so those tools are refused with `mif-mcp-no-project`. An ingest that names its store with `db_path` takes documents from anywhere, and that store may be anywhere, as may the one `remove_document` is given. Tools that only read take any path.

The folder is, in this order:

1. the one named with `--project <DIR>`;
2. the one named by the `MIF_PROJECT_DIR` variable, when it is not empty;
3. the folder the server was started in.

A client decides where it starts a server. Claude Code starts it in the session's folder, so nothing needs naming there. A client that starts it somewhere else, or one registration meant for one fixed project, names the folder:

```json
{"mcpServers": {"mif-mcp": {"command": "mif-mcp", "args": ["--project", "/path/to/project"]}}}
```

An empty `MIF_PROJECT_DIR` counts as unset, so a configuration may fill it from a variable the client does not always have.

A relative `--data-dir`, `--cache-dir` or `--skills-dir` is read from the folder the server was started in, whatever the project folder is. A named folder that does not exist stops the server with the reason. The server's instructions name the folder in use, and `corpus_stats` reports it as `project`, with `project_from` saying which of the three it came from.

Asking the client for its roots is not used: protocol revision 2026-07-28 forbids requests from a server to a client.

## Skills

The server delivers the [mif-docs](https://github.com/modeled-information-format/mif-docs-plugin) skills, one per document genre, over the MCP skills extension (`io.modelcontextprotocol/skills`): `skills/list`, `skills/get`, and each file through `resources/read` at `skill://<name>/...`, with its sha256 digest. They are embedded from one `mif-docs-plugin` release, which the server names in its `serverInfo.description`; [`skills/VENDOR.json`](skills/VENDOR.json) pins it.

Four of the plugin's skills are not served, because they run the plugin's node scripts: `audit-docs`, `mif-provenance`, `mif-to-pdf`, and `svg-charts`. [`skills/VENDOR.json`](skills/VENDOR.json) names them under `excluded`, and `vendor-skills.sh` skips whatever is named there.

`audit-docs`, `mif-provenance`, and `mif-to-pdf` stay plugin-only by decision (owner, 2026-12-18). This is not a gap waiting to be filled: each depends on the mif-docs plugin's Node scripts (the audit scripts, the provenance ledger and its hooks, and the browser PDF renderer), which this server does not carry. Install the plugin to use them.

Nothing checks a document written from a served skill: the plugin's guard is a Claude Code hook. Call `validate_mif_document` on it.

A client that does not support the extension sees no difference.

If the built-in skills cannot be unpacked, because the temporary folder cannot be written, the server starts without them and says so in its instructions. A `--skills-dir` folder that cannot be read still stops it, and a skill in it that cannot be served is named in the instructions.

A client of protocol revision 2026-07-28, which has no `initialize` handshake, is served the skills from its first request: `server/discover` offers the revision and the extension, and `skills/list` and `skills/get` carry that revision's caching fields. `skills/get` takes the `uri` of a skill's `SKILL.md`, as the extension says, not its name. An `initialize` request can only settle on 2025-11-25 or earlier, because the later revision has none.

## Views

A host that supports MCP Apps (`io.modelcontextprotocol/ui`) can show a page beside a tool's result. The server serves one, `ui://mif-mcp/app.html`, and points five tools at it. The one page draws whichever answer it is given:

- **Corpus report**, for `validate_mif_corpus` and `ingest_mif_corpus`: counts, a list of failures that can be filtered, and the documents with warnings of the check against their ontology. A validation has a button to check one file again.
- **Document-set graph**, for `check_document_set`: the members on a circle with a line for each relationship, the members with a target that is no member marked, and the unresolved targets, shared ids and unreadable files in tables. Choosing a member lists its relationships. The view asks for the members and links itself, with `links: true`, so the model's own answer stays short and the picture is a fresh read of the set. A set too large to list whole is drawn in part, and the view says so.
- **Search explorer**, for `search_documents` and `find_similar_documents`: the matches with their path, similarity and passage, a box to search again with the same store and filters, and for each match its whole section (`get_passage`) and the documents similar to it.

- Every tool still answers in full as text. A client without Apps loses nothing.
- While a job runs, the view shows how many documents are done. It reads that from `get_job_progress`, a tool listed only for a client that declares Apps and marked as the view's alone, so a model is never offered it. Progress is kept in memory, by tool, `dir` and `db_path`, for the latest such job.
- The views call only tools that read: `validate_mif_document`, `get_job_progress`, `check_document_set`, `search_documents`, `find_similar_documents` and `get_passage`. The tools that write (`ingest_mif_document`, `ingest_mif_corpus`, `remove_document`, and the two `emit_` tools) are marked as the model's alone, so a host does not let a view call them.
- The page is one self-contained file. It asks for no network access and no permissions, and takes its colors and fonts from the host.
- `--no-apps` serves no view and leaves the tools' metadata as it was.

The page is built from `ui/` (`just build-views`) and committed as `ui/dist/app.html`, which the binary embeds, so building the crate needs no Node. CI rebuilds it and fails on any difference, and tests it in a browser against a stand-in host (`just test-views`).

## Arguments

| Argument | Meaning |
| --- | --- |
| `--data-dir DIR` | The folder for vector stores no `db_path` names. |
| `--cache-dir DIR` | The folder for the downloaded embedding model. |
| `--skills-dir DIR` | Serve the skills beneath `DIR`, each a folder with a `SKILL.md`, in place of those built in. |
| `--no-skills` | Serve no skills. |
| `--project DIR` | The [project folder](#the-project-folder). Defaults to `MIF_PROJECT_DIR`, or else the folder the server was started in. |
| `--no-apps` | Serve no interactive view. |
| `--help`, `--version` | Print and exit. |

The [defaults and the configuration file](https://github.com/modeled-information-format/mif-rs#folders)
are those of every MIF tool.

## Evaluation

[`evals/`](evals/README.md) holds ten question and answer pairs over a fixed corpus, in the mcp-builder evaluation format, for testing how well a model answers with these tools alone. `cargo test -p mif-mcp --test evaluation` checks that every answer still holds. The tools that need the embedding model are not covered; the folder's README says why.

## Error output format

An MCP client is inherently a machine consumer — there is no terminal to detect — so every tool failure renders as a compact RFC 9457 `application/problem+json` envelope rather than plain text, using the same `mif_problem`/`ToProblem` pattern as `mif-cli`'s `--format json`.

## License

MIT
