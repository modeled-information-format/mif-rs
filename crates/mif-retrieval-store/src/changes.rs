//! The log of which documents each build changed.

use std::collections::BTreeMap;
use std::str::FromStr;

use mif_retrieval_core::{DocId, Instant, Principal};
use rusqlite::{Connection, OptionalExtension, named_params, params};

use crate::meta::{scopes, stored};
use crate::{Index, StoreError, Writer};

/// The schema version that has the log.
const SINCE_VERSION: i64 = 2;
/// The changes that the log keeps.
const KEPT: i64 = 10_000;

/// What happened to a document, as a scope sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    /// It is new.
    Added,
    /// Its content is another.
    Updated,
    /// It is gone.
    Removed,
}

impl ChangeKind {
    /// The kind by name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Updated => "updated",
            Self::Removed => "removed",
        }
    }
}

impl FromStr for ChangeKind {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, String> {
        let all = [Self::Added, Self::Updated, Self::Removed];
        let found = all.into_iter().find(|kind| kind.as_str() == name);
        found.ok_or_else(|| format!("'{name}' is no change"))
    }
}

/// A change of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocChange {
    /// The build that made it.
    pub build: i64,
    /// Its number among the changes of that build that the principal may see,
    /// from 1.
    pub n: i64,
    /// When it was made.
    pub at: Instant,
    /// The document.
    pub id: DocId,
    /// What happened.
    pub change: ChangeKind,
}

/// How a document is listed, and which content it has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Content {
    /// Its path in the bundle.
    pub source: String,
    /// Its title.
    pub title: Option<String>,
    /// The hash of its file.
    pub hash: String,
}

/// What the log covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeLog {
    /// The log's identifier, which a new index file does not share.
    pub id: String,
    /// The number of the last build.
    pub build: i64,
    /// The last build whose changes are no longer kept; 0 when all are.
    pub dropped: i64,
}

/// What a document was before a set of changes: its scope and its hash.
pub type Before = BTreeMap<String, (String, String)>;

/// The scope and hash of every document.
pub fn before(conn: &Connection) -> Result<Before, StoreError> {
    let mut query = conn.prepare_cached("SELECT id, acl_scope, content_hash FROM doc_meta")?;
    let rows = query.query_map([], |row| Ok((row.get(0)?, (row.get(1)?, row.get(2)?))))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

impl Index {
    /// What the log of changes covers; none in a file of an older version.
    pub fn change_log(&self) -> Result<Option<ChangeLog>, StoreError> {
        if self.schema_version() < SINCE_VERSION {
            return Ok(None);
        }
        let get = |key: &str| {
            let sql = "SELECT value FROM index_meta WHERE key = ?1";
            let value: Option<String> = self
                .conn
                .query_row(sql, [key], |row| row.get(0))
                .optional()?;
            value.ok_or_else(|| StoreError::Damaged(format!("index_meta.{key} is missing")))
        };
        let number = |key: &str| {
            let damaged = |_| StoreError::Damaged(format!("index_meta.{key} is not readable"));
            get(key)?.parse().map_err(damaged)
        };
        Ok(Some(ChangeLog {
            id: get("change_log")?,
            build: number("build")?,
            dropped: number("dropped")?,
        }))
    }

    /// The mark of the last set of changes that was written, which no other
    /// shares, in a copy of the file either; none if a version that did not
    /// write one wrote it.
    pub fn written(&self) -> Result<Option<String>, StoreError> {
        let sql = "SELECT value FROM index_meta WHERE key = 'written'";
        Ok(self.conn.query_row(sql, [], |row| row.get(0)).optional()?)
    }

    /// At most `limit` changes, in order, of documents in the scopes of `who`,
    /// after the `n`th that they may see of `build`.
    pub fn changes_after(
        &self,
        who: &Principal,
        (build, n): (i64, i64),
        limit: usize,
    ) -> Result<Vec<DocChange>, StoreError> {
        let mut query = self.conn.prepare_cached(
            "SELECT build, n, at, doc_id, change FROM ( \
               SELECT build, ord, at, doc_id, change, \
                 row_number() OVER (PARTITION BY build ORDER BY ord) AS n FROM doc_changes \
               WHERE build >= :build AND acl_scope IN (SELECT value FROM json_each(:scopes))) \
             WHERE build > :build OR n > :n ORDER BY build, ord LIMIT :limit",
        )?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut rows = query.query(named_params! {
            ":build": build, ":n": n, ":scopes": scopes(who), ":limit": limit,
        })?;
        let mut changes = Vec::new();
        while let Some(row) = rows.next()? {
            let text = |column: &str| row.get::<_, String>(column);
            let damaged = |_| StoreError::Damaged("doc_changes is not readable".to_string());
            changes.push(DocChange {
                build: row.get("build")?,
                n: row.get("n")?,
                at: text("at")?.parse().map_err(|_| damaged(String::new()))?,
                id: text("doc_id")?
                    .parse()
                    .map_err(|_| damaged(String::new()))?,
                change: text("change")?.parse().map_err(damaged)?,
            });
        }
        Ok(changes)
    }

    /// The content of every document that `who` may see.
    pub fn contents(&self, who: &Principal) -> Result<BTreeMap<DocId, Content>, StoreError> {
        let mut query = self.conn.prepare_cached(
            "SELECT id, source, title, content_hash FROM doc_meta \
             WHERE acl_scope IN (SELECT value FROM json_each(:scopes))",
        )?;
        let mut rows = query.query(named_params! { ":scopes": scopes(who) })?;
        let mut contents = BTreeMap::new();
        while let Some(row) = rows.next()? {
            let id = row.get::<_, String>(0)?.parse();
            let id = id.map_err(|_| StoreError::Damaged("doc_meta.id".to_string()))?;
            let content = Content {
                source: row.get(1)?,
                title: row.get(2)?,
                hash: row.get(3)?,
            };
            contents.insert(id, content);
        }
        Ok(contents)
    }
}

impl Writer<'_> {
    /// Counts this build, and logs how the documents differ from what they
    /// were when it began. A document that went to another scope is removed
    /// from the one and added to the other.
    pub(crate) fn log_changes(&self) -> Result<(), StoreError> {
        let now = before(&self.tx)?;
        let mut changes: Vec<(&str, &str, ChangeKind)> = Vec::new();
        for (id, (scope, hash)) in &self.before {
            match now.get(id) {
                Some((same, other)) if same == scope => {
                    let updated = (id.as_str(), scope.as_str(), ChangeKind::Updated);
                    changes.extend((hash != other).then_some(updated));
                },
                _ => changes.push((id, scope, ChangeKind::Removed)),
            }
        }
        for (id, (scope, _)) in &now {
            if self.before.get(id).is_none_or(|(was, _)| was != scope) {
                changes.push((id, scope, ChangeKind::Added));
            }
        }
        self.tx.execute(
            "UPDATE index_meta SET value = value + 1 WHERE key = 'build'",
            [],
        )?;
        self.tx.execute(
            "INSERT OR REPLACE INTO index_meta (key, value) \
             VALUES ('written', lower(hex(randomblob(8))))",
            [],
        )?;
        let at = stored(Instant::now());
        let mut insert = self.tx.prepare_cached(
            "INSERT INTO doc_changes (build, ord, at, doc_id, acl_scope, change) \
             SELECT value, ?1, ?2, ?3, ?4, ?5 FROM index_meta WHERE key = 'build'",
        )?;
        for (ord, (id, scope, kind)) in (1_i64..).zip(changes) {
            insert.execute(params![ord, at, id, scope, kind.as_str()])?;
        }
        // Builds go as a whole, so that the log never has a part of one.
        let sql = "SELECT build FROM doc_changes ORDER BY build DESC, ord DESC LIMIT 1 OFFSET ?1";
        let last = self.tx.query_row(sql, [KEPT], |row| row.get::<_, i64>(0));
        if let Some(last) = last.optional()? {
            self.tx
                .execute("DELETE FROM doc_changes WHERE build <= ?1", [last])?;
            self.tx.execute(
                "UPDATE index_meta SET value = ?1 WHERE key = 'dropped'",
                [last.to_string()],
            )?;
        }
        Ok(())
    }
}
