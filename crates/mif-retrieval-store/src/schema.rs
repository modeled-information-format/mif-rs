//! The schema and its migrations.
//!
//! `PRAGMA user_version` records the version. Each version has one
//! `MIGRATE_Vn_SQL`, and a released one never changes.

use rusqlite::{Connection, TransactionBehavior};

/// The schema version this release writes, and the newest it reads.
pub const SCHEMA_VERSION: i64 = 3;

/// Version 1, as the design gives it.
pub const MIGRATE_V1_SQL: &str = include_str!("schema_v1.sql");

/// Version 2, which adds the log of changed documents, and makes the tables of
/// entities and their names anew for the next build to fill.
pub const MIGRATE_V2_SQL: &str = include_str!("schema_v2.sql");

/// Version 3, which adds the records of entities in `.mif/entities/` for the
/// next build to fill.
pub const MIGRATE_V3_SQL: &str = include_str!("schema_v3.sql");

/// The migrations in order: the one at index `n` leads to version `n + 1`.
const MIGRATIONS: [&str; 3] = [MIGRATE_V1_SQL, MIGRATE_V2_SQL, MIGRATE_V3_SQL];

/// Brings the database to [`SCHEMA_VERSION`] in one immediate transaction. A
/// newer database is left alone.
pub fn migrate(conn: &mut Connection) -> rusqlite::Result<()> {
    if version(conn)? >= SCHEMA_VERSION {
        return Ok(());
    }
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    // Another process may have migrated between the check above and this
    // transaction taking the write lock.
    let at = version(&tx)?;
    let pending = (1..).zip(MIGRATIONS).filter(|(to, _)| *to > at);
    for (to, sql) in pending {
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", to)?;
    }
    tx.commit()
}

/// The schema version of the database, 0 before the first migration.
pub fn version(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("PRAGMA user_version", [], |row| row.get(0))
}

/// Whether the database is ours to use: one of our versions, or empty. The
/// user version alone does not tell, since other programs number theirs too.
pub fn is_ours(conn: &Connection) -> rusqlite::Result<bool> {
    // One transaction, so that another process's first migration falls
    // wholly before or wholly after what is read here.
    let tx = conn.unchecked_transaction()?;
    let count = |sql| tx.query_row(sql, [], |row| row.get::<_, i64>(0));
    let objects = count("SELECT count(*) FROM sqlite_schema")?;
    let tables = count(
        "SELECT count(*) FROM sqlite_schema WHERE type = 'table' \
         AND name IN ('index_meta', 'doc_meta', 'passages', 'edges')",
    )?;
    let version = version(&tx)?;
    Ok(if objects == 0 {
        version == 0
    } else {
        tables == 4 && version > 0
    })
}
