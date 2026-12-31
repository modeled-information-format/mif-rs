# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- **The ontology check** has five new warnings, also with `--strict`, by the rules of MIF 1.6.0
  to 1.9.0 (#365). They do not make a check fail:
  - `fixed-core-type`: an ontology or `.mif/config.yaml` states another `symmetric` or `inverse`
    for a core relationship type.
  - `inverse-of-symmetric`: a symmetric relationship type has another `inverse`.
  - `unusable-name`: an ontology gives a relationship a name that no record can use.
  - `unknown-in-strategy` and `repeated-in-strategy`: a discovery strategy names what nothing
    defines, or has a name or a type twice.

  A problem of `.mif/config.yaml` has the path of that file, and no record or ontology.
- **`mif-ontology`**: `ResolvedOntology::type_fields` gives the `symmetric`, `inverse`, and
  `weight` that hold for a relationship type, and `ResolvedOntology::routes` the discovery
  strategies of the chain. `OntologyCheck::declared_types` checks what a bundle declares.
- **`mif-core`**: `DeclaredTypes`, `DeclaredType`, `core_relationship_types`, and `core_inverse`.
- **`mif-ontology`**: `TypeFields::of` and `TypeFields::of_all` give what holds for one relationship
  type and for all, with or without an ontology.

### Changed

- **`mif-core`**: `declared_relationship_types` gives `DeclaredTypes`, with what each declaration
  states, and no longer a set of names. `OntologyCheck::record_and_relationships` and
  `ResolvedOntology::check_relationship` in `mif-ontology`, and
  `Vocabulary::with_relationship_types` in `mif-resolve`, take it. **This breaks a program that
  uses them.** `DeclaredTypes::contains` answers what the set did.
- **`mif-ontology`**: `OntologyDefinition` has the new field `discovery`. **This breaks a program
  that builds one field by field.** A discovery strategy without a `name`, a `start`, or a
  `follow` is now an error when the ontology is read, also when `mif-retrieval index` reads it.
- **A `symmetric` in `.mif/config.yaml` that is not `true` or `false`, or a `weight` that is not a
  number from 0 to 1,** is now the error `bundle-config-invalid` in the ontology check. Before, it
  was not read. `mif-retrieval index` refused it already.
- **The schemas are those of MIF 1.9.0** (#366). Two kinds of file that were accepted are now refused:
  - An ontology in which the `inverse` of a relationship is not one name, or its `weight` is not a
    number from 0 to 1, or in which a discovery strategy does not fit the schema.
  - A document in which `validFrom` or `validUntil` in the `metadata` of a relationship is no date, or
    has a time without a time zone. A date alone and `null` are still accepted.
- **`mif-retrieval`** takes its rules for relationship types from `mif-core` and `mif-ontology`, and
  has none of its own any more (#367). Run `mif-retrieval index` again. What changes:
  - A bundle or an ontology can no longer change the `symmetric` or `inverse` of a core type.
  - A document has the inverses of the ontology that it names, with those that it extends. Before,
    all ontologies counted together, and an `inverse` or a `weight` in one was not read. A weight, and
    the way back from an entity, hold only where all documents that use the type agree on them.
  - Where `.mif/config.yaml` declares a type twice, each field is that of the last declaration that
    states it. Before, the first declaration held.
  - Where the ontology of a document makes a type symmetric, an `inverse` in `.mif/config.yaml` does
    not hold. State `symmetric: false` beside it to keep it.
  - A relationship with an underscore or a capital in its name in an ontology is no type that a
    document can use, so its `symmetric`, `inverse`, and `weight` do not hold.
  - A document whose ontology extends itself has the types of the core and the bundle only.
  - With `typed_weights` on, a type without a declared weight counts 1. Before, search had weights of
    its own. It is off unless you turned it on.
- **`mif-retrieval-core`**: `kebab` is gone. Use `relationship_token`, which is that of `mif-core`.
  `TypeWeights::core_types` in `mif-retrieval-graph` is gone too, for `mif_core::core_relationship_types`.
  In `mif-retrieval-ingest`, `EdgeTypes::with_inverses` takes the ontology of the document, and
  `EdgeTypes::indexed`, with `UsedTypes`, replaces `weights` and `inverses`. **This breaks a program that uses them.**

### Fixed

- **The ontology check** follows `symmetric` in `.mif/config.yaml`: such a relationship may run
  against its `from` and `to` (#365).
- **The ontology check** always allows `validFrom` and `validUntil` in the `metadata` of a
  relationship. An ontology does not have to list them (#365).
- **The ontology check** no longer lets an ontology make a core relationship type symmetric, and
  reports no `relationship-conflict` for a `symmetric` or an `inverse` that does not count (#365).
- **The ontology check** no longer refuses a relationship that runs against its `from` and `to`
  where it may not read `.mif/config.yaml`, since that file can make the type symmetric.

## [0.22.0] - 2026-12-31

### Removed

- **`mif-core`**: `BundleLinks` and `Resolution`. **This breaks a program that uses
  them.** Use `BundleRecords` and `Resolution` of `mif-resolve`.

### Added

- **`mif-retrieval serve`** and **`mif-cli retrieval serve`** keep the index up to date
  themselves. `--update start`, the default, updates it once when the server starts, in the
  background. `--update watch` also takes in each later change within seconds, and
  `--update off` does what 0.21.0 did. The setting `update` in the configuration file does the
  same for all servers. An update goes by the settings of the last `mif-retrieval index`, which
  the index now holds. So run that command once after you upgrade, and again after you change a
  setting: a server leaves an index of an earlier version alone. Each answer says how it
  stands, in `index.update`. **Breaking** for a program that uses the libraries: `Settings` in
  `mif-retrieval-mcp` needs `updates` (`Updates::default()`), and `Indexer` in
  `mif-retrieval-ingest` needs `made_by` (`None`) (#331).
- **The ontology check** reports the `metadata` of a relationship that the ontology does not
  allow, in `mif-cli ontology check` and wherever else it runs. It applies only where an
  ontology declares `metadata` for the relationship. A value that does not fit is a
  `wrong-value`, an error. A key that is not declared is `undeclared-metadata`, a new code: a
  warning, or an error with `--strict`. This follows MIF ADR-032, which is proposed.
- **The ontology check** does not read `mappings` to outside vocabularies, which MIF 1.7.0
  allows. Traits or ontologies that differ only in them are not in conflict.
- **`mif-retrieval`**: every answer says when the index was built and how old it is, in
  `index` (`built_at`, `age_seconds`): those of the eleven tools, and those of `search`,
  `impact`, `connect`, `changes`, and `gaps`, as text and as JSON. `list_changes` gives
  `complete_until` when it is asked beyond the build of the index, and the error "No such
  document" names that instant and says whether to wait for the server or to run
  `mif-retrieval index`.
- **`mif-retrieval`**: the tools `list_relationships`, `expand_neighborhood`, `find_path`, and
  `read_concepts` with `about` give the `metadata` of each relationship, such as the
  condition under which it holds, and so does the command `connect`. Relationships that
  differ only in their metadata are now all listed; before, only the first was. In
  `mif-retrieval-graph`, `Related`, `Declares`, `TypedEdge`, and `Way` have the new field
  `metadata`, and `TypedEdge` has no order any more.
- **`mif-retrieval index`** gives a notice for each entity type and each relationship type
  that nothing defines, by the rule of `mif-cli ontology check`, once for a document. The
  document is indexed as before. `NoticeKind` in `mif-retrieval-ingest` has four new kinds.
- **`mif-retrieval`**: `trace_impact` and `impact` also list the relationships of the document
  in both directions, each with its type, direction, and metadata, in `relationships` beside
  the lines. They follow one hop, or up to three with `relationships_depth`, in pages of
  their own.
- **`mif-retrieval-core`**: `IndexAge`.
- **`mif-mcp`**: `validate_mif_document`, `validate_mif_corpus`, `ingest_mif_document`, and
  `ingest_mif_corpus` take `ontologies_dir` and `strict`, and then also check each document
  against the ontology that it names. A document with an error is not stored. The report of
  a batch lists the documents with warnings in `warned`, and its view shows them and checks
  a file again with the same ontologies. The two tools for one document also take `dir`, the
  folder to look for the targets of relationships in when the document is in no bundle.
- **`mif-cli`**: `ingest` takes `--ontologies-dir` and `--strict`, for the same check.
- **`mif-cli`**: `ontology check <path>... --ontologies-dir <dir>` checks records against the
  ontologies that they name. It prints one line for each problem, or a report with
  `--format json`, and ends with exit code 2 if there is an error. `--strict` makes an
  undeclared attribute or namespace an error. A document that cannot be checked is the new
  error [mif-cli-documents-not-checked](docs/references/errors/mif-cli-documents-not-checked/v1.md).
- **`mif-resolve`**: a new library that finds the record that a `urn:mif:`
  identifier names, a concept or an entity, and checks its type against an
  ontology ([ADR-030](docs/adr/ADR-030-resolve-identifiers-in-one-crate.md)).
  `mif-cli`, `mif-mcp`, and `mif-retrieval` all resolve through it.
- **`mif-cli resolve ID`** says what one identifier leads to, and where it was
  looked for. The exit code is 1 when it does not lead to one record.
- **`mif-cli validate --resolve`** also resolves links to entities, and checks
  links against the ontology that the document names. `--bundle` names the root of
  a bundle that has no `.mif/config.yaml`, and `--ontologies-dir` the definitions.
- **`mif-mcp`**: a tool, `resolve_identifier`, which answers as `mif-cli resolve`
  does. With `resolve_links`, `check_document_set` finds entities (`entity_links`)
  and lists what the ontology does not allow (`ontology_findings`).
- **`mif-retrieval`** reads the records of entities in `.mif/entities/`. A
  relationship to an entity leads to the document that defines it, or says what
  the entity is by its record. The tools `get_concept` and `list_relationships`
  take the identifier of an entity: they answer with its record, and with the
  documents that lead to it.
- **The ontologies of a bundle** may lie in folders beneath `.mif/ontologies`, in files
  named `*.ontology.yaml`, as
  the specification shows (section 10.8.1), for `mif-cli` and `mif-mcp`. No link
  out of the bundle is followed.
- **`mif-ontology`**: `load_definitions_from_files` loads the definitions in the
  files that it is given.
- **`mif-ontology`**: `OntologyDefinition` holds the namespaces and the traits of a
  definition, and `ResolvedOntology` those of the whole `extends` chain. `trait_fields`
  gives the attributes that traits add to an entity type, `declares_namespace` says whether
  a namespace is declared, and `conflicts` lists what the chain defines in two ways.
  `resolve_known` resolves a chain with a parent that is not there. Code that builds an
  `OntologyDefinition` field by field has to give the two new fields.
- **`mif-ontology`**: `OntologyCheck` checks a record against the ontology that it names:
  its type, its namespace, the version of the ontology, each value of its entity, and the
  fields that the traits of its entity type define or require. A trait that extends itself
  is the new error `OntologyError::TraitCycle`
  ([trait-extends-cycle](docs/references/errors/trait-extends-cycle/v1.md)).
- **`mif-schema`**: `is_date_time`, the meaning that `date-time` has to its validators, is
  public.
- **`mif-ontology`**: `OntologyCheck::record_and_relationships` checks a record with its
  relationships: the type of each has to be declared, both ends have to be allowed, and a
  target that cannot be found is a warning. Subtypes count. The rule is
  `ResolvedOntology::check_relationship`. `OntologyError` has the new variants `Bundle` and
  `CheckFailed` ([ontology-check-failed](docs/references/errors/ontology-check-failed/v1.md)).
  **Breaking** for code that matches `OntologyError` exhaustively: `TraitCycle`, `Bundle`, and
  `CheckFailed` need arms.
- **`mif-core`**: `declared_relationship_types` reads the relationship types that a bundle
  declares, and `relationship_token` writes one as documents do. The suggested fix of
  `bundle-config-invalid` names `relationship_types` too.
- **`mif-resolve`**: `RecordSetCheck` checks a set of records against their ontologies. It
  finds what each relationship leads to, by identifier with `Resolver` and by path, and
  reports an entity that is claimed more than once. The report is the same for the same
  records in any order ([ADR-029](docs/adr/ADR-029-check-records-against-their-ontology-in-the-libraries.md)).
- **`mif-core`**: `BundleFiles::of_set` finds the files of a folder that no configuration
  describes, and `is_reserved_file` says whether a file is an `index.md` or a `log.md`.
- **`mif-resolve`**: `follow_path` says what a relationship target that is a path leads to
  (MIF specification, section 5.3).
- **A short `entity_id`** names the entity with its `entity_type`, in `mif-cli`, `mif-mcp`,
  and `mif-retrieval`: `ram-001` with the type `ram` is `urn:mif:entity:ram:ram-001`. Before,
  only the whole identifier did. `mif-retrieval` finds it after the next `index`.
- **A document whose frontmatter is not valid YAML** is named by `mif-cli validate --resolve`,
  `mif-cli resolve`, and `check_document_set`. Before, it was left out without a word.
- **`mif-retrieval`** reads the ordinary words that an ontology gives for a relationship, in
  the field `phrases` of MIF 1.8.0, such as "is looked after by" and "looks after". A question
  with such words before a name counts as one about relationships, and the words say which way
  the relationship leads. Where that relationship is not there, the log has the outcome
  `abstained`. Without `phrases` nothing changes. An index takes them up at the next
  `mif-retrieval index`. **The words help only where a question uses them before a name.** On
  invented records, the search recognized 56 of 60 questions without an answer in fixed wording
  (43 without the words), but only 15 of 100 that an AI model worded freely (1 without the
  words). It marked no question that has an answer. So a question that is not marked may still
  have no answer in the records.
- **`mif-retrieval eval run`** takes `--ontologies FOLDER`, and indexes the documents with the
  ontologies in that folder. It still does not read those of the corpus itself.
- **`mif-ontology`**: `ResolvedOntology::phrases` gives the words of a relationship by the
  inheritance of MIF 1.8.0, and `is_symmetric` says whether it reads the same both ways. The
  ontology check has the new warning `unusable-phrase`, and reports different phrases of
  unrelated ontologies as `relationship-conflict`.

### Fixed

- **`mif-retrieval search`** and each call of the server answer from one build of the index.
  Before, a document could have the text of another when the index was updated meanwhile.
- **`mif-retrieval`, `mif-cli`, and `mif-mcp`**: a scope rule, a filter, or a
  `--namespace-prefix` with `semantic/plans` also finds the documents in `_semantic/plans`, and
  the other way round. Before, a rule in the other spelling did not apply, and a document could
  get the default scope unnoticed. Run `mif-retrieval index` again for the scopes, with the
  same arguments as before. **Check your `scopes.toml` first:** a rule for `semantic` now also
  takes documents in `_semantic` that only the default scope kept private, and a notice names
  each one. A document is left out when two rules in different spellings give it different
  scopes (#345).
- **`check_document_set`**, on Windows: a link that only Windows understands, such as
  `C:\docs\a.md` or `sub\b.md`, leads nowhere, as on other systems. Write
  the path with `/`, from the root of the bundle or the folder of the document.
- **`mif-retrieval`**: a short name that is the whole title of one document and part of the
  title of others no longer hides the others. The tools that take a name still use the document
  with that title, and list the others in `also_named`, those with the most relationships first.
  A refusal and a prompt list them too. A search names them beside a document that has no
  relationships, with `matched: "part"`, and `better_asked` leads to one instead when it is the
  only one and no other document with the very same title has relationships (#330).
- **`mif_retrieval_check_claims`** says when it cannot tell. It reads numbers in digits only.
  Before, a false figure in words came back as supported, and a true one in digits as not
  supported when the document has it in words. Where a number in words may matter, in the answer
  or in a document, the sentence now has `supported: null` and lists the figure in the new field
  `unclear`. A sentence without a figure has `supported: null` too, not `true`, and
  `without_verdict` counts them all. The `supported` of the whole answer is null when no
  sentence got a verdict, or when a figure is unclear and none is missing. **Breaking** in
  `mif-retrieval-graph`: `CheckedSentence::supported` is an `Option<bool>` (#328).
- **`mif-retrieval`**: a question that names what a document defines finds the document by its
  relationships, also when the document gives it an identifier in `entity.entity_id`. This
  holds when exactly one document defines the entity, for a short identifier, such as
  `PAY-A1`, and for `urn:mif:entity:…`.
- **`just eval-full`**: the comparison with the Obsidian plugin allows the differences that
  decisions D60 and D61 make on purpose, and works out each of those answers. It fails on any
  other. `just parity-record` writes the list of these differences again.
- **`mif-retrieval`**: a search that uses the relationships no longer loses a document that
  only relationships lead to, such as the end of a path, behind 50 documents that hold the
  words of the question. The list of the relationships now counts as much as the two lists
  of the text together, and the first ten of each list stay. The order of the
  answers changes in the mode `graph`, and in `auto` for questions about relationships and
  about time.
- **`mif-retrieval`**: "What is used by X?" no longer counts as a question without an answer
  only because MIF has a type `used-by` that no document of the collection uses. The outcome
  `abstained` in the log changes, and the abstention scores of `eval run`. The answers do not.
- **Release workflows**: a run that is started by hand publishes nothing, on any ref.
  Until now `release.yml` and `publish.yml` published when they were started by hand on
  a version tag, and `pipeline.yml` (stages `all` and `docker`) and `release-docker.yml`
  (with `push`) could push images from any ref. A run of `pipeline.yml` by hand still
  builds the images, and no longer scans them, because the scan needs a pushed image.
  `package-homebrew.yml` follows only a release that a pushed tag started, and by hand it
  only shows the formulas: its input `dry_run` is gone. The tags up to v0.21.0 keep their
  old workflow files, which still publish: never start one by hand on those tags.
  To repeat a release that failed, re-run the run that the tag started.

### Changed

- **Namespaces** are written without an underscore before the base type: `semantic/harbors`, not
  `_semantic/harbors`. Both spellings can still be read and mean the same. **Breaking** in
  `mif-ontology`: `ResolvedOntology::namespaces` and the places of conflicts, such as
  `namespaces.semantic/harbors.type_hint`, have the new spelling, and `comparable_namespace`
  returns it as a `&str`. It is now in `mif-core`, with the new `namespace_spellings` (#345).
- **MIF 1.8.0.** The vendored schemas move from MIF 1.6.0 to 1.8.0, and
  `mif_schema::MIF_SPEC_VERSION` is `1.8.0`. A document can give single statements a
  confidence of their own in `provenance.statements` (section 12.4). The conversion between
  Markdown and JSON-LD keeps the list as it is, in both directions. A document that already
  has another kind of value under this key is now invalid. In an ontology definition, the
  schema now checks `base_uri`, `mappings`, and the `metadata` and `phrases` of a
  relationship. An ontology that has one of them in another form can no longer be loaded.
- **`mif-retrieval serve`** reads the relationships and builds the graph for a search once,
  and keeps it until the index has another build. Before, it did so for each question. The
  answers do not change. `mif-retrieval-pipeline` has the new `Graphs` and
  `Searcher::with_graphs`, and `mif-retrieval-graph` the new `versions`.
- **The index of `mif-retrieval` has a new version, 3.** `mif-retrieval index`
  upgrades an index by itself, and reads the records of entities then. Until it
  has run, an index of 0.21.0 answers as before. An index that this release has
  written cannot be read by 0.21.0: to go back, build it again.
- **`mif-retrieval index`** no longer lists a link to an entity that has a record
  as one that leads nowhere. It lists a file in `.mif/entities/` that it cannot use
  under "Not indexed as they are", and keeps the record that the index has of it, as
  it does for a document. The scope rules and `pii.check` hold for those files too.
- **`check_document_set`** no longer lists a target that MIF gives no rule to look
  up, such as `urn:mif:agent:`, as unresolved. `not_looked_up` counts those.
- **Identifiers are read alike everywhere.** The letter case of `urn:mif:` does not
  count, and a `#fragment` or a `?=query` after a concept's identifier is left out.
  `urn:mif:entity:` without a type and a name is malformed.
- **`mif-ontology`**: `ResolvedOntology` combines the definitions of one relationship in a
  chain field by field, as the MIF specification now says in section 10.8.7. Before, the
  later definition replaced the whole earlier one, so that an ontology that stated only
  `to` lost the inherited `from`.
- **`mif-ontology`**: an ontology definition with one key twice in a mapping, which YAML
  does not allow, is refused with `invalid-yaml`. Before, the last one replaced
  the others without a word.
- **`mif-cli validate --resolve`**, and **`check_document_set`** with `resolve_links`, now judge
  the links of a document whose ontology is there, by the rule of the MIF specification
  (section 10.8.8). 0.21.0 compared no link with an ontology, so each of these findings is
  new. They only warn, and the exit code stays 0:
  - A relationship type that neither the ontology, nor `relationship_types` in
    `.mif/config.yaml`, nor MIF itself declares.
  - An end that the relationship does not allow. `relates-to`, `conflicts-with`, and a
    symmetric relationship hold in both directions. A `from` or `to` that unrelated
    ontologies state differently is not judged.
  - An ontology that extends one that is not there. It is used as far as it is known.
  - A link to an entity whose type the ontology does not declare, or whose record states
    another type than the identifier.
  - An ontology that the document names and that is not there. Nothing is compared with it.
  - An entity of the bundle that is claimed more than once, also if the document names no
    ontology or does not link to it. Its type is not judged.
- **`mif-cli validate --resolve`** also follows a target that is a path, reports one that leads
  nowhere, and counts them in a line of their own. A path is written with `/`, on Windows too.
- **`check_document_set`**: a path target without a `/` in front starts only at the folder of
  the document, as the MIF specification says (section 5.3). Before, it was also looked for
  from the root of the bundle: write such a target with a `/` in front. A `%20` in a path now
  stands for a space, and a `#fragment` is left out. In a bundle with a `.mif/config.yaml`, a
  path that leads out of it and of the bundles that it links to is unresolved. With
  `resolve_links`, a path can lead to a linked bundle.
- **`check_document_set`** with `resolve_links`: if two bundles in the set hold the same
  identifier, the record of the document's own bundle is the target. A link to an entity that
  only another bundle holds is unresolved (MIF specification, sections 5.3.1 and 7.4). Before,
  the first member of the set with the identifier was the target.
- **`mif-cli validate --resolve`** takes a document that is named by a symbolic link as part of
  the bundle that the link is in. Before, it was part of the bundle of the file behind the link.

## [0.21.0] - 2026-12-29

### Added

- **Issues**: a question form. GitHub Discussions is off, so questions and RFCs
  go in issues.
- **`mif-retrieval`**: the program that searches MIF documents and answers
  questions from the graph they form is now part of this workspace, as ten crates
  named `mif-retrieval-*` ([ADR-027](docs/adr/ADR-027-merge-mif-retrieval-into-mif-rs.md)).
  It came from the repository of the same name, at commit
  `ce65ffacf3c8e545839ef2f23f25e75388b39061`, and takes this workspace's version
  number. From this release on it is a binary and a container image beside
  `mif-cli` and `mif-mcp`. Its commands are the same, and so are its index and its
  answers for documents that follow the MIF specification.
  On Windows, a document can also be named with backslashes, as in `notes\a.md`,
  and the path of a bundle is shown in its usual form. The commands
  are in the library `mif-retrieval-commands`, so that another program can offer
  them. `entities merges`, `entities accept`, and `entities unmerge` take `--json`
  too. The crates are on crates.io, so that
  `cargo install mif-retrieval-cli` installs the program
  ([ADR-028](docs/adr/ADR-028-publish-the-mif-retrieval-program.md)). The libraries among
  them are parts of the program and not an interface to build on. `mif-retrieval eval`
  needs data from the repository, and says so where that is missing.
- **`mif-retrieval` no longer indexes some documents**: it now uses the validator
  of this workspace. That refuses a date and time without seconds or a time zone
  (`2026-07-02T10:30:00`), a value that is no date (`soon`), and an address that is
  relative or has letters outside ASCII that are not percent-encoded.
  `mif-retrieval index` skips such a document and lists it under "Not indexed as
  they are". Loading a release that holds one is refused. An index that exists keeps
  the old content of the document until you correct or remove it. To correct it,
  write the time zone (`2026-07-02T10:30:00Z`) or the date alone (`2026-07-02`),
  and the whole address, percent-encoded. Then run `mif-retrieval index` again.
- **`mif-cli`**: a Cargo feature, `retrieval`, adds the commands of `mif-retrieval`
  as `mif-cli retrieval <command>`, all but `eval`. It is off by default, and the
  released `mif-cli` is built without it: its commands and its dependencies are the
  same as before. `--data-dir`, `--cache-dir`, and `--format` apply to these commands
  too. Both programs use the same indexes.
- **Error addresses of `mif-retrieval`**: each problem has a page, and an address
  of its own. The 41 slugs that were general, or that two crates shared, now start
  with the name of the crate: `invalid-document` is
  `mif-retrieval-core-invalid-document`, for example. Of the four of the search
  models, only the last word is kept: `model-fetch` is `mif-retrieval-models-fetch`,
  and `models-config` is `mif-retrieval-models-config`.
- **`just test-alone`**: `just check` and CI also test `mif-cli` and `mif-mcp` by
  themselves, as a release builds them. CI now loads the embedding model on macOS too,
  so the tests that need it no longer skip there.
- **Release workflows**: a version tag now stops before anything is published when a
  crate to publish depends on one with `publish = false`, or has never been on
  crates.io. `just check-publishable` runs the same check.
- **`just eval-ci`**: the fast evaluation of retrieval runs in `just check` and in
  CI. `just test-models` runs the tests that load the search models, by hand.
- **Documentation**: the pages of `mif-retrieval` are in `docs/retrieval/`, and on
  the site under `/mif-rs/retrieval/`.

### Changed

- **Dependency policy**: `cargo-deny` refuses telemetry crates in the whole
  workspace.
- **Documentation**: the guides, the error pages, and the README files were
  checked against the code and corrected. The quick start has a document that
  works, and each library's README has an example or a link to one.
- **`cargo-deny`**: a yanked crate is now an error.
- **Release workflow**: the step that creates the GitHub Release always uses the
  built-in token, never the Homebrew one.
- **Release builds**: a panic no longer ends the `mif-mcp` server. A tool
  call that panicked answers with the new problem `mif-mcp-unfinished`, which for a
  batch job says how many documents it was done with. Any other request gets a
  protocol error. Neither holds the message of the panic, because that may quote a
  document. The message is written to standard error. After a panic, `mif-cli` ends with exit code 101. On Linux and
  macOS a signal used to end it, which a shell shows as 134. The released
  programs are about 15% larger, because they now unwind (`panic = "unwind"`).

### Fixed

- **`mif-core`**: `BundleLinks::resolve` no longer calls a `urn:mif:bundle:`
  identifier malformed, so `mif-cli validate --resolve` gives no warning about
  it. The specification reserves this form in section 6.1 since the changes
  that follow MIF 1.6.0, which are not released yet.
- **Coverage job**: it deletes the coverage data and test programs that its cache
  brings back from an earlier run. The data made the `mif-cli` test
  `a_project_with_nothing_stored_is_told_so` fail now and then.
- **Changelog**: the heading of 0.3.1 is back. Its entry stood under 0.4.0.

## [0.20.0] - 2026-12-27

### Added

- **`mif-store`**: `VectorStore::open_existing` opens a store to read it, and
  `VectorStore::open_existing_to_write` opens one to remove from it. Neither
  creates a store.
- **`mif-frontmatter`**: `opens_with_frontmatter` says whether a file is meant
  to be a markdown document, from the start of it that `opening_of` reads, of
  `OPENING_BYTES` at most.
- **`mif-store`**: `VectorStore::remove_listed` removes the documents of a
  `VectorStore::listing`, except those stored again since.
- **`mif-store`**: `VectorStore::replaces` names the other file whose document
  an ingest replaces.
- **`mif-store`**: `VectorStore::require_writable` refuses a store that may
  only be read.
- **`mif-store`**: `check_roots` says whether several stores can be read. A
  search opens each before it loads the model.
- **`mif-problem`**: `classify_write_error` gives the status and the advice for
  a write that failed.
- **`mif-store`**: `source_bases` gives the folders a recorded path may be
  relative to, and `own_store_first` puts a project's own store first in the
  statistics of several.
- **`mif-frontmatter`**: `named_id` reads the id of a document that may have
  mistakes. `no_frontmatter_hint` tells who reads a page without frontmatter
  what is missing, and `mif-cli` says it too.
- **`mif-core`**: `comparable_id` gives the one spelling to compare ids in: a
  concept URN's UUID may be written in either case. `id_spellings` gives the
  spellings an id may have been stored under, and `replace_file` writes a file
  without losing the one that was there. `can_create` says whether a file
  can be created. `bundle_of_folder` and
  `config_root_of_folder` answer for a folder what `bundle_of` and
  `config_root` answer for a file, and `distinct_files` leaves out a path that
  leads to the same file as an earlier one.
- **`mif-cli`, `mif-mcp`**: `validate` and `ingest`, and the tools
  `validate_mif_document`, `ingest_mif_document` and `check_document_set`, take
  a `shape`, as the round-trip and emit ones do. A JSON-LD document that is
  lossless only in the `pre-projected` shape could not be validated or stored.
- **`mif-mcp`**: `ingest_mif_corpus` takes `changed_only`, which leaves alone
  the documents that did not change and counts them in `unchanged`.

### Changed

- **`mif-store`**: **Breaking** — `StoreError` gains the variant
  `StoreNotFound` and is now `non_exhaustive`: a `match` on it needs an arm
  for any other error.
- **`mif-store`**: the advice of `missing-parent-dir` is to check the path
  first, and is no longer marked as safe to apply without a person.

### Removed

- **`mif-rh`, `mif-rh-cli`, `mif-rh-mcp`** are retired, because the research
  harness they served is archived. They are no longer built, tested, or
  released, as crates, binaries, or container images. Version 0.19.1 is their
  last release: it stays on crates.io, and its error pages stay published.

### Security

- **`mif-mcp`**: **Breaking** — a tool that writes a file, or ingests without a named store,
  is refused while the project folder is the root of the file system, with the
  new problem type `mif-mcp-no-project`. Every path is inside the root, so the
  tools could write anywhere. A desktop often starts programs there; name a
  folder with `--project` or `MIF_PROJECT_DIR`.

### Fixed

- **`mif-cli`, `mif-mcp`**: a command or tool that reads or removes never
  creates a vector store. Given a mistyped database path, it created an empty
  store there and answered as if nothing were stored, and it added tables to
  another program's SQLite file. It now reports `store-not-found`, also when
  more stores are given with `--extra-db-path` or `extra_db_paths`. One of
  those whose file is not there still counts as empty. A store on an older
  schema is upgraded by the next ingest or removal, and no longer by a read.
- **`mif-cli`, `mif-mcp`**: an ingest of several documents reports a second
  document with an `id` it has already stored, and keeps the first. It
  replaced the first and counted both as stored.
- **`mif-cli`, `mif-mcp`**: a markdown file that cannot be read counts as a
  failure of an ingest or validation of a folder, and makes a document set
  incomplete. It was left out without a word.
- **`mif-cli`, `mif-mcp`**: a file that cannot be written is reported as a
  failed write, with the new problem types `mif-cli-write-failure` and
  `mif-mcp-write-failure`, and no longer as a failed read.
- **`mif-mcp`**: a batch job run as a task no longer expires after five
  minutes. The client was told that the job had failed while it went on
  writing the store.
- **`mif-cli`, `mif-mcp`**: a project with nothing stored yet can read the
  stores named with `--extra-db-path` or `extra_db_paths`. It was refused with
  `nothing-stored`, though a shared store was there.
- **`mif-cli`, `mif-mcp`, `mif-ontology`, `mif-problem`**: a file that is not
  UTF-8 text is reported as such,
  with status 422. The advice was to check the disk and retry.
- **`mif-mcp`**: `check_document_set` no longer calls a set with no members
  complete, or a document that links only to itself. It and the batch jobs
  count the `.md` files they passed over, for want of frontmatter, in
  `skipped`, and a `.mif/config.yaml` that a path depends on and that cannot
  be used is listed as unreadable.
- **`mif-cli`, `mif-mcp`**: an ingest that is cut off or fails before its
  first document is written leaves no empty store behind (unless the disk
  fills up at that document), one into a store
  that may only be read stops at once, and the mark Emacs keeps for an unsaved
  file is no longer a failed document.
- **`mif-mcp`**: `check_document_set` does not take a path in another letter
  case for the member on a file system that ignores case.
- **`mif-mcp`**: no more tool calls run at once than there are processor cores,
  and no more than two corpus ingests, since each may load the model. Corpus validations are not limited. `skills/list` and `resources/list` refuse a
  cursor, as `tools/list` does.
- **`mif-cli`**: `prune` no longer takes a document for gone while the file it
  was stored from is there, whatever mistake the file has. The page of the new
  error lists the few cases in which it is not recognized. It removed what was
  stored for it. It now stops with the new problem type
  `mif-cli-unclear-document`, which names the file. A markdown file that is no
  document, and not UTF-8 text, no longer stops it.
- **`mif-cli`, `mif-mcp`**: a document with a blank line above its frontmatter
  is a failure of an ingest or validation of a folder. It was left out without
  a word.
- **`mif-cli`, `mif-mcp`**: a store that cannot be created is found out before
  the documents are embedded.
- **`mif-cli`**: `prune` refuses to empty a store, with `mif-cli-prune-empty-root`. It did so if the root held a
  page with some `id` and none of the stored documents.
- **`mif-mcp`** views: the progress shown for a corpus ingest is that of its own
  store when two ingests of one folder run at once.
- **`mif-mcp`**: a folder that cannot be read is reported with its own error, and
  a batch job that was stopped also gives the unchanged documents and the note.
- **`mif-mcp`**: a store that cannot be written to ends a corpus ingest with
  that one error. Each document failed with it. A file and a link to it are one
  document of a corpus.
- **`mif-store`**: an empty store path is refused, and `:memory:` is the name of
  a file. An ingest into either reported success and kept nothing. A store
  named through `..` gives documents the same recorded path as by its own.
- **`mif-cli`**: `corpus-stats` with extra stores lists the project's own as
  empty if nothing is stored for it, as `mif-mcp` does.
- **`mif-store`**: a store path that starts with `file:` is the name of a file.
  An ingest took it for an address, and a search then did not find the store.
- **`mif-cli`**: a reader of the output that ends early, such as `head`, no
  longer ends an ingest in the middle.
- **`mif-cli`**: an ingest of a folder says how many `.md` files it passed over.
- **`mif-cli`, `mif-mcp`**: a document in UTF-16, or one whose first line is
  `--- # comment` or `----` above a key such as `id`, is a failure of an ingest
  of a folder.
- **`mif-cli`, `mif-mcp`, `mif-ontology`, `mif-problem`**: a folder given for a
  file, or a file for a folder, is reported as a mistaken path, with status 400.
- **`mif-cli`**: `prune` no longer removes a document that another program
  stores while it runs.
- **`mif-cli`**: the last line of an ingest with `--changed-only` counts the
  documents it left alone by themselves. It counted them as ingested.
- **`mif-frontmatter`**: `serialize_markdown` keeps the line breaks at the end
  of the last value, and `jsonld_roundtrip_lossless` compares what is read back
  from the text.
- **`mif-frontmatter`**: a body that opens with an indented line, and JSON-LD
  whose `content` has white space around it, are no longer refused with
  `roundtrip-drift`.
- **`mif-cli`**: a store that cannot be used, or a model that cannot be loaded,
  ends an ingest of several files with that one error. Each document failed with
  it. A folder that cannot be read, named beside others, no longer ends it.
- **`mif-cli`, `mif-mcp`**: `--resolve` and `resolve_links` know a document
  with both an `@id` and an `id` by its `@id`, as an ingest does.
- **`mif-cli`**: an ingest of several files counts the folders that cannot be
  read by themselves, and a file that is named twice once.
- **`mif-embed`**: the advice on a cached `config.json` that is not text is to
  delete it, so that it is downloaded again.
- **`mif-cli`, `mif-mcp`**: a store that is named twice, or is the project's
  own, is read once. Each of its documents was found and counted twice.
- **`mif-store`**: the advice on one failed store of several is that for its
  own failure. It was the same for all.
- **`mif-store`**: `sections` reads one state of a document, and gives no
  passage with a heading as the summary.
- **`mif-store`**: the advice on a failed store is to delete the file only when
  it is damaged or no database. It was so for one that was in use, too.
- **`mif-store`**: a search reads one state of the store, also while another
  process writes to it. A match could be given the text of a newer version.
- **`mif-store`**: `upsert` clears the source and namespace of the document it
  replaces.
- **`mif-core`**: `bundle_of` names the innermost of the linked bundles that
  hold a file. It named the first one declared.
- **`mif-store`**: `prune` waits for another process that is writing to the
  store, as the other writes do. It failed at once.
- **`mif-core`**, **`mif-store`**: a store that may not be looked at, among
  several to read, is an error. It counted as empty.
- **`mif-mcp`**: a call that is cancelled while it waits for its turn does not
  run.
- **`mif-mcp`**: `ingest_mif_document` and `ingest_mif_corpus` are marked as
  destructive, since a document takes the place of the one stored under its id.
  A client may ask before it calls them.
- **`mif-mcp`**: the view of a batch job counts the documents left alone and
  those passed over by themselves, and the view of a document set says so when
  no documents were found.
- **`mif-mcp`**: a corpus ingest that ends early writes the audit line of the
  document it ended at.
- **`mif-store`**, **`mif-cli`**, **`mif-mcp`**: an ingest into the database
  of another program is refused with `store-not-found`. It added its tables to
  that file. One among several stores to read is refused too, where it counted
  as empty.
- **`mif-cli`, `mif-mcp`**: an ingest says so when a document replaces that of
  another file, still there, with the same `id`, stored by an earlier call. It
  was replaced without a word.
- **`mif-mcp`**: `check_document_set` no longer takes a full path of this
  computer for a path in the bundle, gives a linked bundle beside the one that
  declares it a root of its own, and looks for the paths of a linked document
  in the set also when only the original is in a bundle with a configuration.
- **`mif-mcp`**: a path that leads through a broken link is refused with the
  link named, and no longer as one outside the project folder.
- **`mif-cli`, `mif-mcp`**: `get-passage` and `get_passage` say that no summary
  is stored, where they said "no section summary".
- **`mif-mcp`**: the instructions name a linked folder of several skills, and
  a broken link, in the folder given with `--skills-dir`.
- **`mif-mcp`**: `check_document_set` stops when the client cancels it or the
  session ends, and with `resolve_links` it reads the linked bundles of the
  folder a symbolic link is in.
- **`mif-mcp`**: a JSON-LD file with a syntax error is no longer told to add
  frontmatter, and a broken `config.toml` is named when it keeps the audit log
  from being opened.
- **`mif-mcp`**: the audit log names a client of protocol revision
  2026-07-28, which it called `unknown`.
- **`mif-mcp`**: `check_document_set` compares concept ids without regard to
  case, and follows a target that is a symbolic link. `validate_mif_corpus`
  refuses a level that does not exist.
- **`mif-mcp`**: `check_document_set` no longer calls a set complete when a
  relationship has no `type` or no `target`, or when its target is a file
  outside the set whose name another member has. `duplicates_omitted` no
  longer counts the files of an id that is itself left out.
- **`mif-cli`, `mif-mcp`**: a `.md` symbolic link that leads nowhere is a
  document that cannot be read. It was left out, and `prune` took the
  document for gone.
- **`mif-mcp`**: the note about the unused store of an earlier release is in
  the report of `ingest_mif_corpus` too, and the server's instructions name
  each skill of a `--skills-dir` folder that cannot be served.
- **`mif-mcp`**: the view of a batch job follows the latest run over a folder.
  The end of an earlier run stopped it, and two runs at once mixed their
  counts.
- **`mif-store`**, **`mif-cli`**, **`mif-mcp`**: a concept is one document
  whichever case its id is written in, or any mix: it is found, removed, kept by `prune`,
  and replaced under either. One concept could be stored twice.
- **`mif-cli`, `mif-mcp`**: `emit-jsonld`, `emit-markdown` and the tools of
  those names put back the text that was there when the new one cannot be
  written in full, and say so if they cannot. It was lost. A new file that is
  cut short is removed.
- **`mif-cli`, `mif-mcp`**: a subfolder that cannot be read is one failure of
  an ingest, a validation or a document set, and the rest is reached. It
  stopped the whole run. `prune` still refuses, since the documents in it are
  not gone.
- **`mif-cli`, `mif-mcp`**: a `.md` file is a document only if its first line
  that is not blank is `---`, with or without spaces after it. One that opens with a longer rule
  was a failure, and still is if a key such as `id` follows.
- **`mif-mcp`**: the server answers other requests, and pings, while a tool
  loads the model or queries a store. A job that was cancelled before the
  model is loaded does not load it, and the server ends at most ten seconds
  after its session.
- **`mif-mcp`**: the audit log names the store, in the new field `store`, and
  the document by its absolute path. The log is one for every project.
- **`mif-mcp`**: with `--skills-dir`, the server no longer says that it serves
  the mif-docs skills. It says so when the folder holds no skill, and names a
  folder in it that cannot be opened.
- **`mif-mcp`**: **Breaking** — `check_document_set` takes a path target from the root of the
  bundle, as the MIF specification says, or from the folder that holds the set
  when no `.mif/config.yaml` says where the bundle starts. It took any member
  whose path ended the same way, so an archived copy could stand for a missing
  document. It also looks beside a link that leads to the declaring document.
  A set that was complete by such a match is so no longer: correct the path.
- **`mif-cli`, `mif-mcp`**: a store that cannot be opened is reported before
  any document is embedded. A batch tool answers with that one problem.
- **`mif-mcp`**: each line of the audit log is written in one piece, so two
  servers no longer mix their lines, and the log is for the user alone.
- **`mif-mcp`**: a batch job can be cancelled while it looks for documents.
- **`mif-mcp`**: while the project folder is the root of the file system,
  `check_document_set` reads no bundle, and the instructions say what is
  refused.
- **`mif-mcp`**: arguments a tool does not take are answered with the new
  problem type `mif-mcp-invalid-arguments`, and no longer in plain text.
- **`mif-mcp`**: `check_document_set` finds a member by each of the names it
  was given, and is quick for a large set. An `ingest_mif_document` of a link
  that leads nowhere says that it cannot be read, and not that it is outside
  the project.

## [0.19.1] - 2026-12-25

### Fixed

- **`mif-schema`**: a value that does not have the `format` its schema names
  is invalid. `validate_document`, `validate_citation` and
  `validate_ontology_definition` checked the type of such a field and not its
  format, so `mif-cli validate` and the `mif-mcp` validation tools accepted
  `invalidatedAtTime: yesterday`. The formats in the vendored schemas are
  `date-time`, `date` and `uri`. A `date-time` is a date and a time with its
  offset, or a date alone (`2026-07-03`), which documents written before this
  check carry; a time with no offset is invalid. A `uri` is an absolute RFC
  3986 URI: a relative path, or a URL with a letter outside ASCII, in a `uri`
  field of a document or an ontology definition is now invalid. A document
  that was accepted with such a value is now reported as invalid ([#285](https://github.com/modeled-information-format/mif-rs/issues/285)).
- The help of `mif-cli ontology resolve`, and the documentation of
  `mif-ontology`, `mif-core` and `mif-mcp`, no longer say that an `extends`
  chain has three tiers. MIF 1.6.0 (section 10.8.7) lets a chain be any
  depth, and `resolve_chain` never limited it; a test now covers a chain of
  five ([#286](https://github.com/modeled-information-format/mif-rs/issues/286)).

## [0.19.0] - 2026-12-24

### Changed

- **MIF 1.6.0.** The vendored schemas move from MIF 1.5.0 to 1.6.0, and
  `mif_schema::MIF_SPEC_VERSION` is `1.6.0`. `mif.schema.json` gains the
  optional `provenance.wasRevisionOf` and `provenance.invalidatedAtTime`
  fields, and `ontology.schema.json` describes `extends` as inheriting entity
  types (section 10.8.7). No code changes: `mif-ontology` already resolves an
  entity type through the whole `extends` chain, of any length.

### Added

- **Links between bundles (MIF 1.6.0, section 5.3.1).** A bundle may declare
  the bundles it links to under `linked_bundles` in `.mif/config.yaml`. A
  `urn:mif:<uuid>` relationship target then names a concept of the bundle
  that holds the relationship, or of the first declared bundle that holds
  it. Three parts read it:
  - **`mif-core`**: `BundleLinks` reads a bundle and its declared bundles
    once, and `resolve` says what a target names (`Resolution`).
    `linked_bundles` reads the declaration and `bundle_root` finds the
    bundle of a file. A new error, `bundle-config-invalid`, is for a
    declaration that cannot be used.
  - **`mif-cli`**: `validate --resolve` reports each target that names no
    concept, each declared bundle that was not read, and a count. A target
    that does not resolve leaves the document valid and the exit code 0, as
    the specification requires.
  - **`mif-mcp`**: `check_document_set` takes `resolve_links`. A target that
    is no member and is a concept of a linked bundle is then listed in
    `resolved_elsewhere` and does not make the set incomplete.
    `linked_bundle_notes` names each declared bundle that was not read. The
    document-set view shows both.
    Without the option the answer is as before.

  The bundle of a file is the nearest folder above it with a
  `.mif/config.yaml`; `validate --resolve` on a document in no bundle says
  so and resolves nothing. A folder inside the bundle that has a
  configuration of its own, or that the bundle declares as a linked bundle,
  is another bundle and keeps its own concepts. A declared
  bundle inside another declared bundle keeps its concepts too. `mif-mcp`
  does not read a bundle or a linked bundle outside the project folder. No symbolic
  link is followed, and `index.md` and `log.md` are never a concept, in any
  folder (specification section 3.3). Only folders are read: a `location` that is a URI is reported and holds
  nothing. A `location` that is the bundle itself, or a folder that holds
  it, is not read. The bundles a linked bundle declares are not followed.
  The declaration is in the bundle configuration, which no vendored schema
  describes.
- **`mif-frontmatter`**: `FrontmatterShape` implements `FromStr`, so
  `"v1-canonical".parse()` works. `TryFrom<&str>` stays and gives the same
  result. Clippy on Rust 1.101 requires `FromStr` here.

### Changed

- **Release**: `publish.yml` now verifies the provenance attestation of every
  crate it publishes. It reads each attestation back with
  `gh attestation verify` and fails the run unless it was signed by this
  workflow, for the release tag, at the release commit. Before, the workflow
  attested the crates and nothing checked the result.
- **Dependencies**: `jsonschema` 0.66.1 to 0.67.0 and `fancy-regex` 0.21.0 to 0.22.0. No code changed for either.
- **Site**: Starlight 0.41.3 to 0.43.4, with `astro` 7.5.3, `astro-mermaid` 2.2.2 and `starlight-llms-txt` 0.12.0. The built pages read the same.
- **`mif-mcp`**: the embedded skills are recorded as mif-docs-plugin v0.12.1 (was v0.12.0). No skill file changed between the two releases, so the skills served are the same.
- **Docs**: the decision records are named `docs/adr/ADR-NNN-title.md` (were `NNNN-title.md`), to follow the org style guide. Each keeps its number, so `0015` is now `ADR-015`, and each old page of the site redirects to the new one. Entries below this one keep the numbers they were written with.
- **Docs**: ADR-021 and ADR-022 say "bundle" for the measured set of MIF documents (was "vault"), and ADR-024 no longer presents the mif-docs plugin as serving Claude Code alone. No decision or measurement changed; each record has a dated Audit entry.
- **Docs**: the home page, the README, the error reference, the runbooks and the distribution, security and SBOM pages count and list all twelve workspace crates, eight libraries and four binaries, with the three `mif-rh` crates. Twelve crates are published and four binaries are built for a release; several pages said nine and two. The README lists all twelve `mif-cli` subcommands, and `docs/README.md` links the ADR index and the error reference.
- **Site**: the stylesheet is the org's canonical `mif-brand.css` with a lock file, the home page art follows the light and dark themes, and the "MIF ecosystem" links match the org style guide. Pull requests run the org `style-gate` check.

## [0.18.1] - 2026-12-18

### Added

- **`mif-mcp`**: an evaluation in `crates/mif-mcp/evals/`: ten question and answer pairs in the mcp-builder format, over a small invented corpus kept beside them. A new test, `evaluation`, works every answer out again from the tools, so an answer cannot go stale unnoticed. The tools that need the embedding model are not covered.

### Changed

- **`mif-mcp`**: `check_document_set` lists at most 50 duplicated ids and 10 files for each, and reports how many more there are in the new `duplicates_omitted`.
- **Docs**: the `mif-mcp` README and ADR-0024 record that `audit-docs`, `mif-provenance` and `mif-to-pdf` stay plugin-only by decision (owner, 2026-12-18), because they depend on the mif-docs plugin's Node scripts.

### Fixed

- **`mif-frontmatter`**, **`mif-cli`**, **`mif-mcp`**, **`mif-rh`**: a markdown document saved with Windows (`\r\n`) line endings is read. `parse_markdown` looked for `---` followed by `\n`, so such a document was reported as `missing-frontmatter` by every `mif` command and every `mif-mcp` tool; a Windows checkout with `core.autocrlf=true` gave that for every document. A `\r\n` line ending is now read as `\n`, and a leading UTF-8 byte order mark is ignored by the library as it already was by the two binaries, so the document's body, JSON-LD, passages, spans and round trip are those of the same document saved with `\n`. Markdown written back has `\n` line endings, as before. A bare `\r` is still not a line ending. The new `mif_frontmatter::normalize_text` is that reading of a text.
- **`mif-cli`**, **`mif-mcp`**: the hash `ingest` keeps to tell whether a document changed is of the text as read, so saving a document with the other line endings, or with a byte order mark, is not a change. A stored JSON-LD or markdown file that has `\r\n` line endings or a byte order mark is embedded once more by the next `ingest --changed-only`.
- **`mif-mcp`**: a `check_document_set` answer never exceeds 25,000 characters. `unresolved`, `unreadable` and `duplicate_ids` were bounded by count at most, so long paths, targets or ids made a longer answer; entries past the limit are now left out and counted in `omitted` and `duplicates_omitted`.
- **`mif-mcp`** views: the document-set view keeps the tool's own report when its second call, which asks for the members and links, answers about another set (a different document count or verdict), and draws no picture then. A host that did not pass on the call's arguments could otherwise replace an incomplete report with an empty, complete one.
- **`mif-mcp`** views: "Find similar documents" on a match from one of several stores reads the document from the store the match came from, as "Show the whole section" does; a document of the same id in an earlier store was used before.
- **`mif-mcp`** views: in the search explorer, a slow answer to an earlier search or look for similar documents no longer replaces the matches of a later one.
- **CI**: the `Vendor mif-docs skills` workflow mints the catalog App's token only when it has a pull request to open, with `contents` and `pull-requests` write alone, and the checkout no longer leaves a credential for the vendoring script to find. Its commits carry the bot's id in their address, so they link to the bot's account. It fails on a pinned tag that is not `vX.Y.Z`, and closes an earlier pull request of its own for an older release when it opens one for a newer.

## [0.18.0] - 2026-12-18

### Added

- **CI**: the `Vendor mif-docs skills` workflow opens a pull request that re-vendors the skills `mif-mcp` embeds when mif-docs-plugin has a newer release, after verifying that release's attestation. `just vendor-skills` now runs `crates/mif-mcp/vendor-skills.sh`, the script the workflow runs.
- **`mif-mcp`**: two more interactive views, drawn by the same page. `check_document_set` opens a document-set graph: the members, a line for each relationship, and the targets that are no member. `search_documents` and `find_similar_documents` open a search explorer: the matches, a box to search again, and for each match its whole section and its similar documents. Both call only tools that read.
- **`mif-mcp`**: `check_document_set` takes `links: true` to also list the `members` and the `links` between them, as many as fit in an answer, with `graph_omitted` counting the rest.
- **`mif-store`**: `VectorStore::origin` gives the path a stored document was ingested from and its title, as the new `DocumentOrigin`.

### Changed

- **`mif-mcp`**: the skills served are those of mif-docs-plugin v0.12.0. Each skill now carries its own copies of the shared pages it links to, under `references/`, so a link in a skill leads to a file the server serves.
- **`mif-mcp`**: a tool call that answers with a problem is marked `isError`, so a client that looks only at that flag knows the call failed. The text is the same problem as before. A whole-directory report that lists failed documents is not an error.
- **`mif-mcp`**: every tool refuses an argument it does not have and names it; the eleven earlier tools ignored one. Each tool's schema says so (`additionalProperties: false`).
- **`mif-mcp`**: a `find_similar_documents` match carries the `path` and `title` of its document, as a `search_documents` match does.

## [0.17.0] - 2026-12-18

### Added

- **`mif-mcp`**: serves the [mif-docs](https://github.com/modeled-information-format/mif-docs-plugin) skills over the MCP skills extension (`io.modelcontextprotocol/skills`): 43 skills from `mif-docs-plugin` 0.11.1, embedded in the binary and pinned by `crates/mif-mcp/skills/VENDOR.json`. `--skills-dir DIR` serves a folder in their place; `--no-skills` serves none. See ADR-0024.
- **`mif-mcp`**: `validate_mif_corpus` and `ingest_mif_corpus` work through every MIF markdown document beneath a directory and answer with one report of at most 25,000 characters. A client that declares the MCP tasks extension (`io.modelcontextprotocol/tasks`) gets a task it polls and may cancel; any other client gets the report from the call. `ingest_mif_corpus` loads the embedding model once, and appends one line per document to `audit.log` in the data folder.
- **`mif-mcp`**: `check_document_set` says whether every `relationships[]` target of a set of documents is a member of the set.
- **`just`**: `vendor-skills <tag> [src]` and `skills-drift`.
- **`mif-mcp`**: a project folder, named with `--project` or `MIF_PROJECT_DIR` and otherwise the folder the server was started in. Relative paths resolve against it and its store is the default. A tool that writes a file or ingests refuses a path outside it with the new problem `mif-mcp-outside-project/v1`; an ingest that names its store with `db_path` takes documents from anywhere, and tools that only read take any path. The server's instructions name the folder, and `corpus_stats` reports it as `project` and `project_from`.
- **`mif-mcp`**: serves an interactive view as an MCP App (`io.modelcontextprotocol/ui`) for `validate_mif_corpus` and `ingest_mif_corpus`: the report as counts and a filterable list of failures, each of which can be checked again, and the job's progress while it runs. Every tool still answers in full as text, a view cannot call a tool that writes, and `--no-apps` turns views off. ADR-0025.
- **`just`**: `build-views`, `views-drift` and `test-views`.

### Changed

- **`mif-mcp`**: the eleven existing tools have new descriptions, each saying when to use the tool, what it answers with, and which tool comes next, and each now carries the four annotations (`readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint`). `remove_document` and the two `emit_*` tools, which replace the file at `out`, are marked destructive. No tool's arguments or results change.
- **Deps**: `rmcp` 3.13.0 is the minimum, and `mif-mcp` enables its `skills-fs` feature (`cap-std`, `cap-fs-ext`, `yaml_serde`).
- **`mif-mcp`**: a file that is neither markdown opening with frontmatter nor JSON is still reported as `mif-mcp-invalid-json`, and the detail now says that the frontmatter block is what is missing and what it must hold.

### Fixed

- **`mif-cli`**, **`mif-mcp`**: reading the default store of a project that nothing was ingested for stops with the new problem `nothing-stored/v1` (`FoldersError::NothingStored` in **`mif-core`**), which says to ingest the documents or to work from the folder they were ingested from. It was `missing-parent-dir/v1`, which said to create a folder inside the data folder.

## [0.16.0] - 2026-12-16

What the tools keep for a user is now in the XDG folders, on every platform. See "Folders" in the README.

### Added

- **`mif-core`**: `Folders` (`load`, `models`, `store`, `store_here`, `filled_store_here`, `filled_stores_here`), `FolderSettings`, `set_folder_arguments`, `unused_earlier_store`, `create_folder`, and `FoldersError` (problem types `no-home-folder/v1`, `user-config-invalid/v1`, `current-dir-unavailable/v1`, `earlier-store-unused/v1`, `no-project-folder/v1`). The defaults follow the XDG Base Directory Specification; `$XDG_CONFIG_HOME/mif/config.toml` (`data_dir`, `cache_dir`) overrides them, and the command line overrides both.
- **`mif-cli`**, **`mif-mcp`**: `--data-dir` and `--cache-dir`. **`mif-rh-cli`**, **`mif-rh-mcp`**: `--cache-dir`. The two MCP servers also take `--help` and `--version`, and now refuse arguments they do not know.

### Changed

- **`mif-cli`**, **`mif-mcp`**: **Breaking** — without `--db-path` (`db_path`), the vector store is `$XDG_DATA_HOME/mif/stores/<folder>-<digest>/vectors.db`, one per current directory, and no longer `.mif/vectors.db`. Ingest the documents again, or name the old store with `--db-path .mif/vectors.db`. Until then, reading the store stops with the problem `earlier-store-unused/v1`, which names both, and for as long as the old store is there, ingesting and `corpus-stats` (`corpus_stats`) say that it is not used: `mif-cli` on standard error, `mif-mcp` in the result's `note`. From the root of a file system the default is refused (`no-project-folder/v1`), since every project would share it.
- **`mif-embed`**: the model is cached in `$XDG_CACHE_HOME/mif/models` on macOS and Windows too, where it was in the platform's cache folder, so it is downloaded once more there. Nothing changes on Linux.
- **`mif-embed`**: **Breaking** — `EmbedError::Folders` replaces `EmbedError::NoCacheDir`.
- **Deps**: `mif-core` depends on `mif-problem`, `thiserror`, and `toml`; `mif-embed` no longer depends on `dirs`.

## [0.15.0] - 2026-12-12

MIF specification pin moves to 1.5.0.

### Added

- **`mif-schema`**: vendors the MIF 1.5.0 schemas (`MIF_SPEC_VERSION` is `"1.5.0"`). An ontology reference's `version` may be the literal `latest`: the version of the ontology definition loaded for that `id` (MIF ADR-022, SPECIFICATION.md §4.3). `validate_document` accepts it. An ontology definition's own `version` is unchanged and is still a semantic version; of the four vendored files only `mif.schema.json` differs from 1.4.2.
- **`mif-core`**: `OntologyReference::LATEST` (`"latest"`), `OntologyReference::follows_latest`, `OntologyReference::resolved_version(loaded_version)` (the exact version a reference stands for: `None` for no version, the loaded version for `latest`, the written version otherwise), and `OntologyReference::agrees_with(loaded_version)` (no version, `latest`, or exactly that version). A consumer reports a version mismatch from `agrees_with`, and records `resolved_version` in anything durable it produces.

## [0.14.0] - 2026-12-12

`mif-ontology` returns what an ontology defines and checks an entity block against it. MIF specification pin unchanged (1.4.2).

### Added

- **`mif-ontology`**: what an ontology defines, and a check of an entity block against it. `OntologyDefinition` is one definition in full: its metadata, its `entity_types`, and its `relationships` (by name, each as the document holds it). `parse_full_definition` parses one from YAML text with the validation `parse_definition` applies, and `load_definitions_from_dir` loads a directory of them keyed by ontology id, selecting the same files as `load_corpus_from_dir`. `ResolvedOntology::resolve` walks one ontology's `extends` chain over those definitions and collects the entity types and relationships the chain defines, a definition later in the chain replacing one of the same name earlier in it; it answers `id`, `version`, `chain` (`(id, version)` pairs, base first), `entity_type`, `entity_types`, `relationship`, `relationships`, and `is_self_or_extended_by`. `ResolvedOntology::check_entity` and `EntityType::check_entity` check an entity block against the type's schema and return every `EntityViolation` (the top-level attribute at fault, where there is one, and a message). The schema applied is `EntityType::entity_schema`: an object schema built from the type's `required` and `properties`, with additional properties allowed. `EntityType::properties` returns the attributes a type declares. `parse_full_definition` and `load_definitions_from_dir` refuse a definition that declares two entity types of the same name; only a type from an ontology earlier in the `extends` chain can be replaced. `OntologyMetadata`, `parse_definition`, and `resolve_chain` behave as before; `load_corpus_from_dir` is stricter (see Changed).
- **`mif-ontology`**: `OntologyError::UnknownEntityType` (problem type `unknown-entity-type/v1`) and `OntologyError::EntityTypeSchemaUnusable` (`entity-type-schema-unusable/v1`). `OntologyError::DuplicateEntityType { path, ontology, entity_type }` (`duplicate-entity-type/v1`): one definition declares two entity types of the same name. `OntologyError::DuplicateOntologyId { id, first_path, second_path }` (`duplicate-ontology-id/v1`): two files in one directory declare the same ontology id. **Breaking** for code that matches `OntologyError` exhaustively: the four new variants need arms.

### Changed

- **`mif-ontology`**: **Breaking** — `load_corpus_from_dir` is stricter than before. A directory in which two files declare the same ontology id now returns `OntologyError::DuplicateOntologyId`, naming the id and both files; before, one of the two silently replaced the other, which one depending on directory-listing order. `load_definitions_from_dir` refuses the same directory. Both loaders now read a directory's files in path order, so which error a directory with several faults reports no longer depends on directory-listing order.
- **Deps**: `mif-ontology` now depends on the workspace `jsonschema` (already used by `mif-schema` and `mif-rh`); no new third-party crate.
- **Deps**: `serde_json` 1.0.154 → 1.0.157 for RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659, and `serde` off the yanked 1.0.229 to 1.0.230. Also `jsonschema` 0.60.2 → 0.65.0, `fancy-regex` 0.19.2 → 0.21.0, `rmcp` 3.11.0 → 3.13.0, `sysinfo` 0.39.6 → 0.40.5, `sha2` 0.11.1 → 0.11.3, and `clap` 4.6.9 → 4.6.10.

## [0.13.0] - 2026-11-25

Search is hybrid by default, and a match carries the passage that matched. MIF specification pin unchanged (1.4.2). See [ADR-0022](docs/adr/ADR-022-hybrid-search-and-stored-passage-text.md).

### Added

- **`mif-embed`**: each `Passage` and `EmbeddedPassage` carries its own text (`Passage::body`, `EmbeddedPassage::text`: the passage without its title and heading line and without the overlap), a `Span` (where that text sits in the document body, as character offsets and lines), and the index of the section it came from. `passages::sections` returns the body sections as they are written. **Breaking** for code that builds a `Passage` or an `EmbeddedPassage` with a struct literal: the new fields must be given.
- **`mif-store`**: schema version 2 stores passage text (in an FTS5 table), passage spans, each section's markdown, and a document's title, entity type, and concept type. `VectorStore::query` takes a `SearchQuery` and a `SearchMode`: `Semantic` is the cosine ranking of `search`, and `Hybrid` fuses it with a `bm25` ranking of passage text by reciprocal rank fusion (`1 / (60 + rank)` summed over the two rankings). `SearchMatch` gains `cosine`, `bm25`, `text`, `span`, `source`, `title`, `entity_type`, and `concept_type`. `SearchFilter` gains exact-match `entity_types`, `exclude_entity_types`, `concept_types`, and `exclude_concept_types`. `VectorStore::sections` returns a document's sections by heading, or with no heading its summary and any text before its first heading. `multi_root_query` and `multi_root_sections` do the same across roots. `PassageStats` gains `documents_without_text`. **Breaking**: `DocumentVectors`, `PassageVector`, `SearchFilter`, and `PassageStats` have new fields (the first three implement `Default`, so `..Default::default()` fills them), and `RootedSearchMatch` now holds its match as `document: SearchMatch` beside `root`.
- **`mif-cli`**: `search --format json` prints each match with its path, title, entity type, concept type, passage heading, passage text, character and line span, `cosine`, and `bm25`. JSON is printed only when `--format json` is given explicitly; the text output keeps its `score  id` form, with a hybrid score shown to six decimal places and a semantic one to four as before. `search` gains `--mode semantic|hybrid` and the repeatable exact-match filters `--entity-type`, `--exclude-entity-type`, `--concept-type`, and `--exclude-concept-type`. New `get-passage ID [--heading H]` prints one section of an ingested document as it was written, or with no heading its summary and any text before its first heading. `ingest` and `prune` gain a repeatable `--ignore GLOB`. `corpus-stats` for one root gains `documents_without_text=`.
- **`mif-mcp`**: `search_documents` returns the same match fields and takes `mode`, `entity_types`, `exclude_entity_types`, `concept_types`, and `exclude_concept_types`. New `get_passage` tool. A single-root `corpus_stats` returns `documents_without_text`.

### Changed

- **`mif-cli`**, **`mif-mcp`**: **Breaking**: `search` and `search_documents` rank in hybrid mode by default. Result order changes, and `score` is a reciprocal rank fusion value (never above `2/61`) instead of a cosine similarity. A caller that compares `score` with a similarity threshold should read the new `cosine` field or pass `--mode semantic` (`mode: "semantic"`), which gives the order and scores of 0.12.0. Measured over 191 documents, an identifier that occurs in one document returned that document first for 87% of 60 queries, against 22% before; a paraphrase sharing no key term returned its document first for 43% of 21 queries, against 48% (ADR-0022 has the full table).
- **`mif-cli`**, **`mif-mcp`**: documents ingested by an earlier release keep working and are ranked by their vectors alone, match no `--entity-type` or `--concept-type` filter, and have no sections for `get-passage`, until they are ingested again. `ingest --changed-only` ingests such a document rather than skipping it. **Re-ingest to get text, types, and sections.**
- **`mif-cli`**: **Breaking**: `prune` no longer looks in hidden directories, as `ingest` never ingests from them. A stored document whose only file is in a hidden directory, or matches `--ignore`, is now pruned. Run `prune --dry-run` first.
- **`mif-store`**: `VectorStore::open` upgrades a version-1 database (0.12.0) in place and rewrites no row. An upgraded database stays readable and writable by 0.11.0 and 0.12.0: triggers remove a passage's text and a document's sections when an older release deletes the rows they belong to, and a document an older release stores again is ranked by its vectors until this release ingests it. A read-only database is opened without the upgrade. `VectorStore::is_current` is false for a document whose passages were stored without text, except in a read-only database that could not be upgraded, where `ingest --changed-only` still reports unchanged documents as unchanged. A database grows by about half when re-ingested (4.3 MB to 6.8 MB for the measured corpus).
- **Deps**: `globset` 0.4.22 (no default features) for `--ignore`.

## [0.12.0] - 2026-11-24

Semantic search ranks by passage. MIF specification pin unchanged (1.4.2).

### Added

- **`mif-embed`**: `passages::passages` splits the JSON-LD projection of a MIF document into the passages to embed: a summary passage (title, entity name, description, and the entity definition or first statement), then the body split at headings of level 1 to 3, each passage prefixed with the title and heading and held to `PASSAGE_MAX_TOKENS` (256). Link targets, bare URLs, `**Related:**` lines, table rule rows, and the `Relationships` and `Navigation` sections are left out. `Embedder::passages` sizes them with the model's tokenizer, `Embedder::token_count` counts a text's tokens, and `Embedder::embed_passages` embeds a list of texts in batches. `Embedder::embed_document` does both for one document and is what `mif-cli` and `mif-mcp` ingest with. `Embedder::embed` and its truncation are untouched, so `mif-rh` embeddings and calibrations do not change.
- **`mif-store`**: passage vectors. `VectorStore::upsert_document` stores a document's vector, its passage vectors (each with the heading it came from), and its source path and namespace in one transaction, replacing whatever was stored for the id. `VectorStore::search` ranks each document by its best-matching passage, returns that passage's heading, and takes a `SearchFilter` (id, source, or namespace prefix); a document stored without passages is ranked by its document vector. `multi_root_search` does the same across roots. `VectorStore::remove` deletes one document, `VectorStore::prune` deletes every document not in a keep set, and `VectorStore::passage_stats` reports how many passages are stored and how many documents have none. `VectorStore::ids` lists every stored id, `VectorStore::is_current` says whether a document is already stored with a given content hash and source, and `document_source` gives the source to record for a file, relative to the tree that holds the store. `top_k_similar`, `get`, `count`, and `stats` are unchanged.
- **`mif-cli`**: `ingest` takes several files and directories (every `.md` file with frontmatter beneath a directory, skipping hidden directories), loads the model once, prints one result line per document, reports each failure on stderr, and exits non-zero if any failed. `--changed-only` skips a document the store already holds with the same content. `search` gains `--id-prefix`, `--source-prefix`, and `--namespace-prefix`, and `--show-passage`, which appends the heading of each document's best-matching passage as `[Heading]`. New `remove <id>` deletes one document's vectors. New `prune --root DIR [--dry-run]` deletes every stored document whose id no file under `DIR` carries, and refuses to run when it finds no document there.
- **`mif-mcp`**: `search_documents` takes `id_prefix`, `source_prefix`, and `namespace_prefix`, and each match carries the `heading` of its best-matching passage when it has one. New `remove_document` tool. `ingest_mif_document` returns `passages`, and a single-root `corpus_stats` returns `passages` and `documents_without_passages`.

### Changed

- **`mif-store`**: the database gains a schema version (`PRAGMA user_version`). `VectorStore::open` upgrades a database written by 0.11.0 or earlier in place: it adds the `passages` table and the nullable `source` and `namespace` columns on `embeddings`, and rewrites no row. An upgraded database stays readable and writable by 0.11.0; passages left behind when 0.11.0 stores a changed document are ignored by `search`. A read-only version-0 database is opened without the upgrade and searched on its document vectors. `VectorStore::upsert` now also removes any passages stored for the id it replaces. `top_k_similar` no longer ranks a vector that holds a NaN.
- **`mif-cli`**, **`mif-mcp`**: semantic search ranks by passage. `ingest` embeds each document as a summary passage (title, entity name, description, and the entity definition or first statement) plus one or more passages per body section, instead of one vector made from the first 512 tokens of the body, and `search` ranks each document by its best-matching passage. A document whose distinguishing text sits past the model's input window, behind boilerplate its siblings share, is now found by that text. Documents ingested by an earlier release keep working and are ranked by their old vector until they are ingested again; `corpus-stats` reports how many remain as `documents_without_passages`. **Re-ingest to get the new ranking.** `find-similar` now compares summary passages, so its results for re-ingested documents change too. The `ingest` result line gains `passages=` after `embedding_dim=`, and a single-root `corpus-stats` line gains `passages=` and `documents_without_passages=` after `db=`; the default `search` output is unchanged.

## [0.11.0] - 2026-10-09

### Added

- **`mif-embed`**: `NORMALIZED` (the vectors are L2-normalized), `Embedder::model_id`, and `Embedder::model_revision` (the Hugging Face Hub snapshot commit the cached model files came from, when the cache recorded it), so a consumer can write a MIF `EmbeddingReference` from the source of truth instead of assuming the model.
- **`mif-cli`**: `ingest` reports `model=`, `model_version=`, and `normalized=` on its result line, beside `embedding_dim=`. `model_version=` is omitted when the cache did not record a revision.
- **`mif-mcp`**: `ingest_mif_document` returns `model`, `model_version` (omitted when unknown), and `normalized` beside `embedding_dim`.

## [0.10.0] - 2026-10-08

Aligns mif-rs with MIF specification **1.4.2** (which carries the 1.4.0 schema and id rules unchanged; its schemas are byte-identical to 1.4.1's and 1.4.0's).

### Added

- **`mif-core`**: concept-URN helpers for MIF 1.4.0's `urn:mif:<uuid>` id form (spec §6.1). `concept_urn`/`concept_uuid` derive a deterministic UUIDv5 from a stable name in the namespace `uuid5(NAMESPACE_URL, "https://mif-spec.dev")`, the one the MIF repo's `scripts/migrate_0_1_to_1_0.py` uses, so other MIF tools derive the same id from the same name. `is_concept_urn` checks the form.
- **`mif-schema`**: `MIF_SPEC_VERSION` (`"1.4.2"`) names the MIF release the vendored schemas come from. `src/schemas/VENDOR.json` records that release's mirror URL (`https://mif-spec.dev/schema/1.4.2/`) and each file's sha256, and a unit test keeps the lock, the constant, and the embedded files in step.
- **CI**: a `schema-drift` job in `ci-checks.yml` (`just schema-drift` locally) compares the vendored schemas with the immutable `https://mif-spec.dev/schema/<version>/` mirror, and notes when mif-spec.dev's `latest` is newer than the pin.

- **`mif-rh`**/**`mif-rh-cli`**: `harness_falsify`'s one-round rule gains an explicit `regate` override — `falsify`/`falsify_with_now` take a new `regate: bool` parameter, and `mif-rh-cli harness falsify` gains a `--regate` flag — that bypasses `already_graded()`'s short-circuit for a single invocation and force-regrades a finding that already carries a verdict, logging a distinct `falsification-gate: regated (...)` line (parallel to the existing `run`/`skipped` lines) rather than silently skipping. A finding that was never graded behaves identically whether or not `regate` is set. **Breaking** for direct callers of `mif_rh::falsify`/`falsify_with_now`: pass `false` to keep prior behavior (#119).

### Changed

- **`mif-schema`**: the vendored schemas are MIF 1.4.2's (was 1.3.0; only `mif.schema.json` changed, in 1.4.0). **Breaking**: a concept `@id` must be `urn:mif:<uuid>`, so slug or structured ids such as `urn:mif:my-note` or `urn:mif:memory:test-001` no longer validate. A document carrying only the deprecated `memoryType` now satisfies the type requirement.
- **`mif-rh`**/**`mif-rh-cli`**: `wrap_source` and the report, blog and book renderers mint `urn:mif:<uuid>` ids, a UUIDv5 of `source:<namespace>:<slug>` or `<channel>:<namespace>:<slug>` (new public `source_concept_urn`/`rendered_concept_urn`). **Breaking**: these replace the structured `urn:mif:source:…`, `urn:mif:report:…`, `urn:mif:blog:…` and `urn:mif:book:…` ids, which MIF 1.4.0 rejects. Consumers that parsed the namespace or slug out of a source id should read `extensions.harness.source.namespace`/`.slug`, which the envelope now carries; rendered artifacts already carry `slug`.
- **`mif-schema`**: the MIF pin targets the coordinated MIF **1.4.2** release (`MIF_SPEC_VERSION`, `VENDOR.json` `mifSpecVersion`/`source` → `https://mif-spec.dev/schema/1.4.2/`). MIF 1.4.1 shipped without release artifacts; 1.4.2's schemas are byte-identical to 1.4.1's, so every vendored file's sha256 is unchanged.
- **`mif-schema`**/**`mif-cli`**/**`mif-mcp`**: `Level` and the `--level`/`level` docs state that per-document validation is necessary but not sufficient for MIF 1.4.0 Level 1, which also requires an OKF bundle (spec §13.1).

### Fixed

- **Container image**: the Chainguard `glibc-dynamic` runtime base moves to the digest carrying glibc 2.44-r8, fixing CVE-2026-8674, CVE-2026-86805, CVE-2026-89092 and CVE-2026-95818, which failed the image Trivy gate on `main`.
- **CI**: the Scorecard `posture` job sets `publish-results: false`; the OpenSSF publish API rejected the job's env vars, failing `quality-gates` on every push to `main`.
- **Deps**: `rustls` 0.23.41 → 0.23.45 (and `rustls-webpki` 0.103.15) for RUSTSEC-2026-0285, TLS 1.3 handshake messages accepted across encryption-level boundaries.
- **`mif-rh`**: `resolve_finding` now honors a finding's `ontology.id` against the topic's `extends` chain instead of exact-matching only the type-declaring pack's own id. Previously, naming a correctly topic-bound descendant pack (e.g. `ontology.id: software-engineering`) failed to resolve an entity type it only inherits from a shared base layer (`engineering-base`) via `extends`, while naming the un-bound base layer directly (`ontology.id: engineering-base`) resolved successfully even though that base layer is outside the topic's bound set. **Breaking behavior change**: any finding relying on the latter workaround (pinning an un-bound `*-base` id directly) now reports `unresolved` instead of validating — this was always out of contract per `resolve-ontology.sh`'s own documented rule ("an ontology.id outside the topic's bound set -> non-zero"), but code previously accepted it anyway. `resolved_ontology` continues to name the schema-declaring pack (e.g. `engineering-base@0.1.0`), never the pinned `ontology.id`, matching this crate's existing convention for implicit resolution (#135).
- **`mif-rh`**: `topic_metadata` (backing `mif-rh-cli harness topic-metadata`) no longer emits a `TITLE` with leading/trailing whitespace — a registered title carrying an upstream 80-character cutoff's trailing space (which landed in the generated README's H1 and failed markdownlint MD009) is trimmed on read, and a title over the 80-character budget is now truncated on a word boundary with a `…` marker so truncated titles stay distinguishable. A title that is absent or sanitizes to nothing (e.g. a whitespace-only value) falls back to the topic id rather than blanking the README H1 (#86).

## [0.9.0] - 2026-07-16

### Fixed

- **`mif-rh`**: `rewrite_doc_version` (used by `bump_version`'s family-doc updater) no longer deletes everything after the version on a `**Version:**` row — trailing cells like `| **Kind:** methodology` are preserved; only the leading semver token is replaced (#104).
- **`mif-rh`**: `read_source_content` now takes `content: Option<&str>` instead of `content: &str` — an explicitly provided value, including an empty one, is taken as the content and refused immediately with `EmptySourceContent` when blank, instead of falling through to a stdin read that blocks forever on a pipe that never reaches EOF. **Breaking** for direct callers of this published function: wrap a previously-passed `&str` in `Some(..)`, and pass `None` (not `""`) to opt into the stdin fallback (#105).

## [0.8.0] - 2026-07-13

### Added

- **`mif-store`**: `multi_root_top_k_similar`, `multi_root_get`, and `multi_root_stats` free functions (plus `RootedMatch`/`MultiRootStats` result types) let a query span a project-local vector store root and any number of additional roots, merge-ranked by cosine similarity. Each additional root fails closed if it cannot be opened or queried; a not-yet-created root is treated as empty.
- **`mif-cli`**: `search`, `find-similar`, and `corpus-stats` gain a repeatable `--extra-db-path` flag for multi-root queries; single-root behavior is unchanged, and multi-root output additionally shows which root each match/row came from.
- **`mif-mcp`**: `search_documents`, `find_similar_documents`, and `corpus_stats` gain a matching `extra_db_paths` array parameter, kept in lockstep with `mif-cli`; single-root JSON output is byte-for-byte unchanged (#99).

### Fixed

- **`mif-rh`**: `render_report`/`render_blog`/`render_book` no longer silently drop an artifact's `subtitle` field — it now projects into the `report` channel's `description` frontmatter and renders as a lede blockquote under the H1 in the `blog`/`book` channels (#81, #85).

### Documentation

- Corrected stale crate/tool counts in `AGENTS.md` and `CLAUDE.md` (workspace has grown to 12 crates; `mif-mcp` now exposes nine tools, not six) (#100).

## [0.7.0] - 2026-07-11

### Added

- **`mif-rh`**: `reconcile_changelog_links(root, check)` reconciles a harness `CHANGELOG.md`'s dated-section heading brackets and footer compare-links against real `v*` git tags — a section is bracketed with a compare-link once a real tag exists for it (or it's still awaiting its first release), and loses both once superseded by a later tagged release without ever getting its own tag. Repo URL for generated links is parsed from the existing `[Unreleased]` footer entry rather than hardcoded, so it works against any harness instance's actual remote (research-harness-template#397).
- **`mif-rh-cli`**: new `harness reconcile-changelog-links [--check] [--root <path>]` subcommand exposing the above.

## [0.6.1] - 2026-07-10

### Fixed

- **`mif-rh`**: `falsify()`'s fixture entries that supply an explicit verdict but omit `attempted_at` now default to the injected wall-clock `now` instead of a fixed `1970-01-01T00:00:00Z` placeholder — the old default read as maximally stale to freshness projections and was nonsensical audit-trail provenance on its own terms. `falsify()`'s original 2-argument public signature is preserved (delegating to `chrono::Utc::now()`); a new `falsify_with_now()` takes the injected clock explicitly for deterministic callers and tests (research-harness-template#359, #73).

## [0.6.0] - 2026-07-09

### Added

- **`mif-rh-cli ontology fetch --refresh`**: an id already pinned in `ontologies.lock.json` at a version different from the registry's current one is now left untouched, with a warning naming the drift, unless `--refresh` is passed to advance it deliberately. Previously `fetch` always vendored the registry's current version unconditionally, silently overwriting an existing pin (research-harness-template#270, mif-rs#60, #62).
- **`mif-rh-cli ontology check-pin-safety [ids...]`**: for each pinned ontology id the registry has since moved past, diffs the vendored and registry schema's required-field lists per entity type and warns only when a stamped finding is actually missing a newly required field — narrower than the plain version-drift warning `fetch` already emits, closing research-harness-template#270's proposed fix #2 (research-harness-template#270, mif-rs#61, #67).
- **`mif-cli validate --level 1|2|3`** (and `validate_mif_document`'s matching `level` MCP parameter): an L1/L2/L3 MIF level-floor overlay on top of core-schema validation — L2 additionally requires `namespace`/`modified`/`temporal`, L3 additionally requires `provenance` and a non-null `temporal.validFrom` (#40, #65).
- **`mif-cli roundtrip`/`emit-jsonld`/`emit-markdown`** (and matching `mif-mcp` tools `roundtrip_mif_document`/`emit_jsonld_document`/`emit_markdown_document`): standalone, pure markdown<->JSON-LD conversion and round-trip-fidelity proof, needing no database or embedding model (#41, #66).

### Fixed

- **`ontology fetch`**: the mutated `index_sha256`/`source` trust-root fields were not persisted to `ontologies.lock.json` when every requested id was left pinned-and-skipped (no per-id write occurred to do it), silently dropping a deliberate re-pin in that case.
- **`mif-rh-cli`/`mif-cli` free-text args**: `synthesize-corpus --preserved-insights`, `wrap-source --title`/`--content`, `suggest-type`'s `TEXT` positional, and `search`'s `QUERY` positional now accept a value starting with `-` (e.g. an authored Markdown bullet), instead of clap misparsing it as an unrecognized flag (#69, #70, #71).

### Changed

- **`sysinfo` dependency**: relaxed the exact `=0.38.4` pin, whose comment claimed `sysinfo >=0.38` needed a newer Rust than this workspace's MSRV — disproven, since a Dependabot bump to 0.38.4 already passed the MSRV Check CI job — to `0.38.4` (Cargo's caret range, `>=0.38.4, <0.39.0`), allowing patch updates (#56, #64).

## [0.5.0] - 2026-07-07

### Added

- **`mif-rh-cli ontology` subcommand surface** (`fetch`, `sync`, `lock-check`, `sync-registry`, `author`): on-demand ontology pack vendoring, cataloging, lock-file drift checking, registry sync, and drafting a new ontology from expansion clusters or a topic's ontology map — the compiled-engine replacement for research-harness-template's `fetch-ontology.sh`, `sync-packs.sh`, `check-ontology-lock.sh`, `sync-registry-ontologies.sh`, and `author-ontology.sh` (research-harness-template#276, Story #277, mif-rs#58).
- **`mif-rh-cli harness` subcommand surface**: corpus/concordance synthesis (`build-concordance`, `reconcile-session`, `topic-metadata`, `synthesize-corpus`, `import-corpus`, `synthesize-artifact`), validation gates (`assert-graph-mif`, `check-citation-integrity`, `check-shippable-typing`, `falsify`, `check-relationship-targets`, `validate-concordance`, `check-ontology-registry`), graph/index/membership/rendering (`build-graph`, `build-index`, `resolve-membership`, `render-artifact`), versioning/release orchestration (`goal-version`, `bump-version`, `check-version-bump`, `mif-project`), and feature toggles/packaging (`site-toggle-primary`, `site-toggle-plugin`, `pack-toggle`, `wrap-source`) — the compiled-engine replacement for the remaining jq-based scripts audited in research-harness-template#274 (Stories #282, #287, #293, #298, #302, mif-rs#58).

### Fixed

- **`mif-rh-cli` Windows crash**: the growing `HarnessCommand` subcommand enum's clap-derive expansion overflowed Windows' small default main-thread stack even for a trivial invocation; the real work now runs on a thread with an explicit larger stack, matching the standard fix for this class of issue.

### Changed

- **MSRV bumped from 1.92 to 1.95**, a potentially breaking change for consumers on an older toolchain. Unblocks taking `rusqlite` 0.40.1 (previously pinned to `=0.39.0`), whose transitive `libsqlite3-sys` 0.38.1 dependency requires the `cfg_select!` macro, stable since Rust 1.95 (#55).

## [0.4.0] - 2026-07-06

### Added

- **`mif-rh-cli calibrate --confusions`**: exports a ranked confusion matrix (gold/top1/count/finding_ids) from a calibration run, the grounding input for human-curating MIF ADR-020's `negative_examples` field (#42).
- **`negative_examples` scoring**: the `negative-demotion-v1` policy-gated demotion gate scores curated `negative_examples` in the candidate pipeline (`mif-ontology::confidence::negative_demotes`, `mif-rh::suggest`). A candidate whose query similarity to any curated negative example meets or exceeds its positive score is barred from tier 1; demotion never reorders candidate ranking, only gates its confidence tier (#43).

### Fixed

- **CI**: the workspace `cargo publish` retries until the publish plan drains, instead of failing on transient registry propagation delays (#33).

## [0.3.1] - 2026-07-05

### Fixed

- **Container chain: central signer pin bumped** — v0.3.0's four image
  attest legs died in the pinned central `sign-and-attest` workflow,
  whose SBOM action attempted a release attach under the caller's
  read-only token; the org fixed the central workflow and this release
  bumps the five pinned references to the fixed SHA. Source code is
  identical to v0.3.0. The v0.3.0 GitHub release and crates.io channels
  are fully attested; its container images remain unattested because
  tag-triggered runs are locked to the workflow content at the tag.

## [0.3.0] - 2026-07-04

### Added

- **mif-rh**: harness-ontology engine crate family (#20-#29), the Rust
  implementation of rht's ontology classification pipeline:
  - `mif-rh`: deterministic resolve/review classification with byte-parity
    against rht's bash implementation (fail-closed parity gate in CI against
    a pinned rht checkout), SQLite finding index with semantic search, a
    tier-2 suggestion queue, tier-3 miss recording with mutual-similarity
    clustering, and `stamped-quantile-v1` threshold calibration
  - `mif-rh-cli`: `resolve`, `review` (`--suggest`, `--strict`,
    `--followup`), `suggest-type`, `calibrate`, `expansion-candidates`,
    plus binary-level parity tests and a Windows relationship-script
    failure-path test
  - `mif-rh-mcp`: MCP server exposing the engine read-only, with explicit
    problem+json errors (`corpus_stats` now fails loudly on a missing
    reports directory instead of returning zeroes)
- **mif-ontology**: confidence-tiered entity-type classification capability
  (MIF ADR-020): `EntityType` with `aliases`/`exemplars`/
  `negative_examples` and `embedding_doc()`, `ConfidenceTier`,
  `CalibrationConfig` (recalibratable artifact, fail-closed
  `CalibrationInvalid`), `assign_tier` (TAC-KBP floor+margin gate),
  `SimilarityBand`, and mutual-similarity clustering
- **mif-embed**: public `MODEL_ID` constant naming the pinned embedding
  model
- M2 review-performance benchmark harness (`just bench-review`; 4,354
  findings in 2.02 s seeded result) and the M3 cross-topic search eval
  over rht's known-similar-pairs fixture, both wired fail-closed in CI
- ADRs 0019 (mif-rh crates packaged in this workspace) and 0020
  (mif-rh-mcp stdio-only transport)

## [0.2.0] - 2026-07-04

### Added

- **ingest**: MIF document ingestion, embedding, and semantic search pipeline
  (#6), spanning four new crates:
  - `mif-problem`: shared RFC 9457 Problem Details envelope (`ProblemDetails`,
    `ToProblem` trait, `OutputFormat`), adopted workspace-wide across every
    crate's error enum — `--format pretty|json` on `mif-cli`, always-JSON on
    `mif-mcp`
  - `mif-frontmatter`: markdown-frontmatter <-> JSON-LD projection, generalized
    to a full generic field pass-through (`FrontmatterShape` distinguishes the
    v1.0 `id`/`type` shorthand from already-`@id`-shaped frontmatter)
  - `mif-embed`: local, offline-after-first-fetch sentence embeddings via
    `candle` (`sentence-transformers/all-MiniLM-L6-v2`)
  - `mif-store`: SQLite vector store (`rusqlite`, bundled) with
    brute-force cosine-similarity ranking
- **cli**: `mif-cli` gains `ingest`, `search`, `find-similar`, and
  `corpus-stats` subcommands
- **mcp**: `mif-mcp` gains matching `ingest_mif_document`, `search_documents`,
  `find_similar_documents`, and `corpus_stats` tools
- **hooks**: Add `lefthook.yml` git hooks mirroring this repo's own CI (#9) —
  pre-commit runs `cargo fmt --all -- --check`; pre-push runs the full CI
  parity sequence (fmt, clippy `-D warnings`, test, doc, `cargo deny check`).
  Run `lefthook install` after cloning.

### Fixed

- **ci**: Bump the `reusable-trivy.yml` pin to pick up a Trivy CLI version fix
  (v0.72.0) after Trivy 0.70.0 crashed scanning a malformed CVE-2026-6791
  record in the live `trivy-db` (#7)
- **trivy**: Add a `.trivyignore` entry for CVE-2026-6791, an unfixed glibc
  vulnerability in the Chainguard `glibc-dynamic` base image with no available
  fixed build yet, verified against the real published image (#8)

## [0.1.2] - 2026-06-24

### Added

- **errors**: Dual-consumer (human + LLM-agent) error output following the RFC 9457 Problem Details model
  - `ProblemDetails` serializable envelope carrying the five standard members (`type`, `title`, `status`, `detail`, `instance`) plus the `retry_after`, `suggested_fix`, and `code_actions` agent extensions and an optional `exit_code`
  - `Applicability` markers (`machine_applicable` / `maybe_incorrect` / `has_placeholders` / `unspecified`) on every suggested fix and code action
  - `Error::to_problem()` maps each variant to a distinct, version-embedded type URI derived from the configurable `ERROR_TYPE_BASE_URI`; the occurrence `instance` URN tracks the crate name
  - `OutputFormat` + `Error::render()` dual renderer; the binary selects JSON vs pretty via `--format` and stderr `IsTerminal` detection (pretty output is byte-identical to the prior `Error: {e}` line)
  - Per-type problem documentation under `docs/reference/errors/` (dereferenceable type URIs) and a "Dual-Consumer Error Output" explanation doc
- **fuzz**: Add a minimal cargo-fuzz harness targeting the public `process()` parser
- **docs**: Add an end-to-end "Attested Delivery" guide — which `modeled-information-format/.github` reusables run, the `publish` gate, the build → sign → verify chain, and a downstream adoption runbook
- **docs-site**: Add Astro Starlight documentation site at `site/`
  - Browsable, searchable pages deployed to GitHub Pages
  - Auto-generated content from `docs/` markdown, `.github/workflows/*.yml`, and `CLAUDE.md` reference sections
  - Embedded rustdoc API reference at `/api/`
  - Pagefind full-text search, Mermaid diagram support, OG/Twitter social meta
  - Content generation scripts with freshness checking (`npm run check:freshness`)
  - Splash landing page with feature cards and sidebar navigation
- **workflows**: Add `docs-freshness.md` gh-aw workflow for weekly staleness detection
- **ci**: Add template-init workflow for automatic repo renaming
- Add ADR validation and viewer workflows
- Add production-ready CI/CD and deployment workflows
- Add security & quality workflows with comprehensive docs
- Add comprehensive testing enhancements
- Add packaging & distribution for all major platforms
- Add UX enhancements and automation workflows
- Add advanced security and observability features
- Add community and governance files
- Add editor, devcontainer, and VS Code configuration
- Add GitHub config, Copilot setup, and CodeQL workflow
- Add documentation structure and ADR-0002
- Add justfile for local CI parity
- **commands**: Add `/spec-orchestrator` slash command for parallel agent team orchestration
  - Phase-based workflow: bootstrap, discovery, synthesis, execution, verification, cleanup
  - `jq`-based inventory processing to conserve agent context windows
  - Just-in-time teammate spawning with staleness prevention and heartbeat monitoring
  - Anti-takeover rules preventing the orchestrator from writing code itself
  - Mnemonic blackboard storage for persistent, project-isolated work directory
- **commands**: Add `/init-project` toolchain verification (Phase 1.5) requiring rustup over Homebrew
- Add `template-sync` recipe to justfile for syncing shared tooling from upstream

### Changed

- **ci**: Decouple the GitHub Release from the external-publish gate — any pushed tag now produces an attested GitHub Release (binaries + SBOM + source snapshot); `publish = false` gates only crates.io, the container image, and Homebrew
- **release**: Align the `/release` skill with the current attested workflows (source-snapshot and gate-attestation jobs; 8 release assets)
- **workflows**: Replace rustdoc+mdBook docs-deploy workflow with Astro Starlight site deployment
  - Builds Node.js site alongside rustdoc, embeds API docs at `/api/`
  - Triggers on `docs/**`, `site/**`, `CLAUDE.md`, and `Cargo.toml` changes

### Security

- **deps**: Force `esbuild` >= 0.28.1 in the docs site (GHSA-gv7w-rqvm-qjhr RCE via `NPM_CONFIG_REGISTRY`, GHSA-g7r4-m6w7-qqqr Windows dev-server path traversal)
- **docker**: Pin Dockerfile base images by digest (OpenSSF Scorecard Pinned-Dependencies, Trivy DS-0001) and add a `docker` Dependabot ecosystem to keep them fresh
- **ci**: Harden GitHub Actions token permissions to least privilege across all workflows (OpenSSF Scorecard Token-Permissions)
- **ci**: Scope the Trivy supply-chain scan away from the dev-only docs site, clearing license-classification noise from the code-scanning hub

### Build

- Add `serde` and `serde_json` runtime dependencies for JSON envelope serialization
- Bump thiserror 2.0.18 and proptest 1.10.0
- Bump taiki-e/install-action to v2.67.25

### CI/CD

- Use GitHub API for signed changelog commits
- Consolidate CI/release into unified pipeline
- Disable Docker Hub and crates.io publish triggers

### Documentation

- Rewrite Copilot Jumpstart prompts for 500-char limit
- Update project docs, rustfmt config, and tests
- Add commit signing guidance for contributors
- Add rustup toolchain setup guidance to GETTING-STARTED.md, README.md, and CONTRIBUTING.md (not Homebrew)
- Add 90% code coverage requirement across all metrics to CLAUDE.md
- Update documentation to reflect current codebase
- Add comprehensive deployment guide
- Add Copilot Jumpstart prompts for template users

### Fixed

- **docs**: Fix the GitHub Pages base path so the published site renders styled (assets were 404ing) and base-prefix internal navigation links
- **docs**: Align workflow-reference coverage with the actual workflows (remove stale reference pages) and regenerate all pages so committed content matches the generators
- Rename copilot-setup-steps job ID
- Add cargo deny check and rustls constraints to jumpstart prompts
- **workflows**: Correct SHAs, disable heavy triggers, fix SLSA structure
- **docs**: Add backticks to x86_64 in README for clippy doc_markdown lint
- **docker**: Keep Cargo.lock in Docker context and fix FROM casing
- **ci**: Correct git-cliff-action SHA in release and changelog workflows
- **ci**: Fix release asset upload and ARM64 strip
- **ci**: Rename binaries to unique asset names before upload
- **ci**: Add shell: bash to release upload step for Windows compat

### Refactored

- Rename src directory to crates

## [0.1.0] - 2026-02-07

### Added

- Update mif-rs
- Add Claude Code agents for development workflow

### CI/CD

- Add dependabot auto-merge workflow
- Update MSRV check to Rust 1.92

### Documentation

- Add MIT LICENSE file
- Fix LICENSE links in README for rustdoc
- Update copilot-instructions.md

### Fixed

- Update deny.toml to cargo-deny v2 format
- Update dtolnay/rust-toolchain action to v1
- Restore commit SHA pinning for rust-toolchain action

### Miscellaneous

- Update GitHub Actions and dependencies to December 2025 latest
- Update Rust dependencies to December 2025 latest versions
- **deps**: Bump the github-actions group with 2 updates
- **deps**: Bump taiki-e/install-action in the github-actions group
- **deps**: Bump taiki-e/install-action in the github-actions group
- **deps**: Bump actions/cache from 4.2.3 to 5.0.2
- **deps**: Bump taiki-e/install-action in the github-actions group
- **deps**: Bump actions/checkout from 4.2.2 to 6.0.2 (#15)
- **deps**: Bump taiki-e/install-action in the github-actions group (#14)
- **deps**: Bump the github-actions group with 2 updates (#16)

### Refactored

- Simplify code and update to Rust 1.92 best practices
