CREATE TABLE entity_records (path TEXT PRIMARY KEY, urn TEXT NOT NULL, entity_type TEXT NOT NULL,
  name TEXT, aliases TEXT NOT NULL, text TEXT NOT NULL, acl_scope TEXT NOT NULL);
CREATE INDEX entity_records_scope ON entity_records (acl_scope, urn);
