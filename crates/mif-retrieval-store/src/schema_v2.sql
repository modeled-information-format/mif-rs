DROP TABLE alias_fts;
DROP TABLE aliases;
DROP TABLE entities;
DROP TABLE IF EXISTS entity_types;
CREATE TABLE entities (urn TEXT NOT NULL, source_doc TEXT NOT NULL, entity_type TEXT,
  name TEXT NOT NULL, defined INTEGER NOT NULL, text TEXT NOT NULL,
  dim INTEGER NOT NULL, vector BLOB NOT NULL, PRIMARY KEY (urn, source_doc));
CREATE INDEX entities_source ON entities (source_doc);
CREATE TABLE entity_types (ontology_id TEXT NOT NULL, name TEXT NOT NULL, text TEXT NOT NULL,
  dim INTEGER NOT NULL, vector BLOB NOT NULL, PRIMARY KEY (ontology_id, name));
CREATE TABLE aliases (id INTEGER PRIMARY KEY, alias TEXT NOT NULL, target TEXT NOT NULL,
  kind TEXT NOT NULL, source_doc TEXT, UNIQUE (alias, target, source_doc));
CREATE INDEX aliases_source ON aliases (source_doc);
CREATE VIRTUAL TABLE alias_fts USING fts5(alias, content='aliases', content_rowid='id',
  tokenize = 'unicode61');
CREATE TRIGGER aliases_ai AFTER INSERT ON aliases BEGIN
  INSERT INTO alias_fts (rowid, alias) VALUES (new.id, new.alias); END;
CREATE TRIGGER aliases_ad AFTER DELETE ON aliases BEGIN
  INSERT INTO alias_fts (alias_fts, rowid, alias) VALUES ('delete', old.id, old.alias); END;
CREATE TRIGGER aliases_au AFTER UPDATE ON aliases BEGIN
  INSERT INTO alias_fts (alias_fts, rowid, alias) VALUES ('delete', old.id, old.alias);
  INSERT INTO alias_fts (rowid, alias) VALUES (new.id, new.alias); END;
CREATE TABLE doc_changes (build INTEGER NOT NULL, ord INTEGER NOT NULL, at TEXT NOT NULL,
  doc_id TEXT NOT NULL, acl_scope TEXT NOT NULL, change TEXT NOT NULL, PRIMARY KEY (build, ord));
CREATE INDEX doc_changes_scope ON doc_changes (acl_scope, build, ord);
INSERT INTO index_meta (key, value) VALUES
  ('change_log', lower(hex(randomblob(8)))), ('build', '0'), ('dropped', '0');
