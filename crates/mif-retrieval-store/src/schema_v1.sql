CREATE TABLE index_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE sources (path TEXT PRIMARY KEY, doc_id TEXT NOT NULL, content_hash TEXT NOT NULL);
CREATE TABLE doc_meta (
  id TEXT PRIMARY KEY, acl_scope TEXT NOT NULL, source TEXT NOT NULL,
  title TEXT, namespace TEXT, concept_type TEXT, entity_type TEXT,
  ontology_id TEXT, ontology_version TEXT, summary TEXT,
  created TEXT, modified TEXT, valid_from TEXT, valid_until TEXT, recorded_at TEXT, ttl TEXT, lapses_at TEXT,
  decay_model TEXT, half_life TEXT, decay_strength REAL, last_reinforced TEXT, last_accessed TEXT,
  access_count INTEGER, reinforcement_history TEXT,
  trust_level TEXT, confidence REAL, source_type TEXT, release TEXT,
  content_hash TEXT NOT NULL, pii_findings INTEGER NOT NULL DEFAULT 0, indexed_at TEXT NOT NULL);
CREATE INDEX doc_meta_scope_ns ON doc_meta (acl_scope, namespace);
CREATE INDEX doc_meta_validity ON doc_meta (valid_from, valid_until);
CREATE TABLE sections (doc_id TEXT NOT NULL, ord INTEGER NOT NULL, heading TEXT, text TEXT NOT NULL,
  start_line INTEGER NOT NULL, end_line INTEGER NOT NULL, PRIMARY KEY (doc_id, ord));
CREATE TABLE passages (id INTEGER PRIMARY KEY, doc_id TEXT NOT NULL, ord INTEGER NOT NULL,
  section INTEGER, heading TEXT, header TEXT NOT NULL, body TEXT NOT NULL,
  dim INTEGER NOT NULL, vector BLOB NOT NULL, UNIQUE (doc_id, ord));
CREATE VIRTUAL TABLE passage_fts USING fts5(header, body, content='passages', content_rowid='id',
  tokenize = 'unicode61');
CREATE TRIGGER passages_ai AFTER INSERT ON passages BEGIN
  INSERT INTO passage_fts (rowid, header, body) VALUES (new.id, new.header, new.body); END;
CREATE TRIGGER passages_ad AFTER DELETE ON passages BEGIN
  INSERT INTO passage_fts (passage_fts, rowid, header, body)
  VALUES ('delete', old.id, old.header, old.body); END;
CREATE TRIGGER passages_au AFTER UPDATE ON passages BEGIN
  INSERT INTO passage_fts (passage_fts, rowid, header, body)
  VALUES ('delete', old.id, old.header, old.body);
  INSERT INTO passage_fts (rowid, header, body) VALUES (new.id, new.header, new.body); END;
CREATE TABLE edges (origin_doc TEXT NOT NULL, origin TEXT NOT NULL, ord INTEGER NOT NULL,
  derived INTEGER NOT NULL DEFAULT 0, src_id TEXT NOT NULL, dst_id TEXT, dst_raw TEXT NOT NULL,
  type TEXT NOT NULL, strength REAL NOT NULL, role TEXT,
  valid_from TEXT, valid_until TEXT, metadata TEXT, indexed_at TEXT NOT NULL,
  PRIMARY KEY (origin_doc, origin, ord, derived));
CREATE INDEX edges_src_type ON edges (src_id, type);
CREATE INDEX edges_dst_type ON edges (dst_id, type);
CREATE INDEX edges_dangling ON edges (dst_raw) WHERE dst_id IS NULL;
CREATE TABLE entities (urn TEXT PRIMARY KEY, entity_type TEXT NOT NULL, name TEXT NOT NULL,
  source_doc TEXT);
CREATE TABLE aliases (id INTEGER PRIMARY KEY, alias TEXT NOT NULL, target TEXT NOT NULL,
  kind TEXT NOT NULL, source_doc TEXT, UNIQUE (alias, target));
CREATE VIRTUAL TABLE alias_fts USING fts5(alias, content='aliases', content_rowid='id',
  tokenize = 'unicode61');
CREATE TRIGGER aliases_ai AFTER INSERT ON aliases BEGIN
  INSERT INTO alias_fts (rowid, alias) VALUES (new.id, new.alias); END;
CREATE TRIGGER aliases_ad AFTER DELETE ON aliases BEGIN
  INSERT INTO alias_fts (alias_fts, rowid, alias) VALUES ('delete', old.id, old.alias); END;
CREATE TRIGGER aliases_au AFTER UPDATE ON aliases BEGIN
  INSERT INTO alias_fts (alias_fts, rowid, alias) VALUES ('delete', old.id, old.alias);
  INSERT INTO alias_fts (rowid, alias) VALUES (new.id, new.alias); END;
CREATE TABLE entity_mentions (doc_id TEXT NOT NULL, entity_urn TEXT NOT NULL, role TEXT,
  PRIMARY KEY (doc_id, entity_urn));
CREATE TABLE entity_merges (merge_id TEXT PRIMARY KEY, kept TEXT NOT NULL, merged TEXT NOT NULL,
  evidence TEXT NOT NULL, tier TEXT NOT NULL, status TEXT NOT NULL,
  proposed_at TEXT NOT NULL, accepted_at TEXT, reversed_at TEXT);
CREATE TABLE citations (doc_id TEXT NOT NULL, ord INTEGER NOT NULL, url TEXT NOT NULL,
  title TEXT, role TEXT, citation_type TEXT, relevance REAL, PRIMARY KEY (doc_id, ord));
