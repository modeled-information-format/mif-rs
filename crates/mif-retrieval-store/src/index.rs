//! Opening the index file.

use std::path::Path;
use std::time::{Duration, Instant};

use rusqlite::{Connection, ErrorCode, OpenFlags, Transaction};

use crate::StoreError;
use crate::schema::{SCHEMA_VERSION, is_ours, migrate, version};

/// How long a connection waits for another process's write to finish.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// An open index file.
#[derive(Debug)]
pub struct Index {
    pub(crate) conn: Connection,
    version: i64,
}

impl Index {
    /// Opens the index at `path` for writing, creating it when there is none
    /// and applying pending migrations (Requirement 3.1).
    ///
    /// A file that cannot be written is opened as it is, without migrating
    /// (Requirement 3.2); [`Index::schema_version`] then tells what it holds.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let error = |source| open_error(path, source);
        let mut conn = connect(path, OpenFlags::default())?;
        match prepare(&mut conn) {
            Err(source) if is_read_only(&source) => {},
            result => result.map_err(error)?,
        }
        Self::opened(path, conn)
    }

    /// Opens the index at `path` as [`Index::open`] does. When there is none,
    /// the file and the folders above it are made for the user alone: an index
    /// holds the text of the documents. The files that `SQLite` puts beside it
    /// get the same permissions.
    ///
    /// On Windows they get the permissions of the folder that they are made in.
    pub fn create(path: &Path) -> Result<Self, StoreError> {
        create_private(path).map_err(|source| StoreError::Create {
            path: path.display().to_string(),
            source,
        })?;
        Self::open(path)
    }

    /// Opens the index at `path` for reading only: nothing is created,
    /// migrated, or written, whatever a later statement asks.
    pub fn open_read_only(path: &Path) -> Result<Self, StoreError> {
        let conn = connect(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        conn.pragma_update(None, "query_only", true)
            .map_err(|source| open_error(path, source))?;
        Self::opened(path, conn)
    }

    fn opened(path: &Path, conn: Connection) -> Result<Self, StoreError> {
        let version = version(&conn).map_err(|source| open_error(path, source))?;
        if version == 0 {
            return Err(StoreError::NotAnIndex {
                path: path.display().to_string(),
            });
        }
        Ok(Self { conn, version })
    }

    /// Has all that is read from now on come from one build: the one that is there at
    /// the first reading. The index is then for reading only, until it is closed.
    ///
    /// # Errors
    ///
    /// Fails when the index cannot be read.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use std::path::Path;
    /// # use mif_retrieval_store::{Index, StoreError};
    /// # fn main() -> Result<(), StoreError> {
    /// let index = Index::open_read_only(Path::new("index.db"))?;
    /// index.hold_build()?;
    /// // Both are of one build, also when another process writes one in between.
    /// let (meta, made_by) = (index.index_meta()?, index.made_by()?);
    /// # Ok(())
    /// # }
    /// ```
    pub fn hold_build(&self) -> Result<(), StoreError> {
        Ok(self.conn.execute_batch("BEGIN DEFERRED")?)
    }

    /// Has all that is read while the answer is held come from one build, unless
    /// [`Index::hold_build`] already sees to that.
    pub(crate) fn reading(&self) -> Result<Option<Transaction<'_>>, StoreError> {
        let is_free = self.conn.is_autocommit();
        Ok(is_free
            .then(|| self.conn.unchecked_transaction())
            .transpose()?)
    }

    /// The file's schema version, which is below [`SCHEMA_VERSION`] only for an
    /// older file that cannot be written or was opened for reading.
    pub const fn schema_version(&self) -> i64 {
        self.version
    }

    /// Checks the file's structure, and that the full-text tables match the
    /// rows they index (Requirement 2.6). Needs an index opened for writing.
    pub fn check(&self) -> Result<(), StoreError> {
        let state: String = self
            .conn
            .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))
            .map_err(|source| damaged_or(source, StoreError::Sqlite))?;
        if state != "ok" {
            return Err(StoreError::Damaged(state));
        }
        for table in ["passage_fts", "alias_fts"] {
            // A rank of 1 compares the index with the content table as well.
            let sql = format!("INSERT INTO {table} ({table}, rank) VALUES ('integrity-check', 1)");
            self.conn
                .execute(&sql, [])
                .map_err(|source| damaged_or(source, StoreError::Sqlite))?;
        }
        Ok(())
    }
}

/// Makes the file `path` and the folders above it for the user alone, unless
/// they are there.
fn create_private(path: &Path) -> std::io::Result<()> {
    if let Some(folder) = path.parent().filter(|f| !f.as_os_str().is_empty()) {
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(folder)?;
    }
    if path.exists() {
        return Ok(());
    }
    let mut options = std::fs::OpenOptions::new();
    options.append(true).create(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path).map(|_| ())
}

/// Connects to the file and refuses one this release cannot read.
///
/// SQLite reads a write-ahead-logged file only where it can create a
/// shared-memory file beside it. In a folder that cannot be written it is
/// opened as immutable instead, which is sound because nothing can change it
/// there, unless it has a log of writes not yet merged, which that would skip.
fn connect(path: &Path, flags: OpenFlags) -> Result<Connection, StoreError> {
    match checked(path, Connection::open_with_flags(path, flags)) {
        Err(StoreError::Open { source, .. }) if is_read_only(&source) && !has_log(path) => {
            let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI;
            checked(
                path,
                Connection::open_with_flags(immutable_uri(path), flags),
            )
        },
        result => result,
    }
}

fn checked(path: &Path, conn: rusqlite::Result<Connection>) -> Result<Connection, StoreError> {
    let error = |source| open_error(path, source);
    let conn = conn.map_err(error)?;
    conn.busy_timeout(BUSY_TIMEOUT).map_err(error)?;
    refuse_unreadable(path, &conn)?;
    Ok(conn)
}

/// Whether a write-ahead log with content, or one that cannot be looked at,
/// lies beside the file.
fn has_log(path: &Path) -> bool {
    let mut log = path.as_os_str().to_owned();
    log.push("-wal");
    match std::fs::metadata(log) {
        Ok(log) => log.len() > 0,
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
    }
}

/// The URI that opens `path` as a file nothing will change.
fn immutable_uri(path: &Path) -> String {
    let mut uri = String::from("file:");
    for byte in path.as_os_str().as_encoded_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(byte) {
            uri.push(char::from(*byte));
        } else {
            uri.push('%');
            uri.extend(
                [byte >> 4, byte & 15]
                    .map(|digit| char::from_digit(u32::from(digit), 16).unwrap_or('0')),
            );
        }
    }
    uri + "?immutable=1"
}

/// Switches to write-ahead logging, so that readers and the indexer do not
/// block each other, and migrates.
///
/// SQLite refuses that switch at once, without the connection's own wait, when
/// another process is making it too, so it is tried again for as long.
fn prepare(conn: &mut Connection) -> rusqlite::Result<()> {
    let start = Instant::now();
    loop {
        match try_prepare(conn) {
            Err(e) if is_busy(&e) && start.elapsed() < BUSY_TIMEOUT => {
                std::thread::sleep(Duration::from_millis(5));
            },
            result => return result,
        }
    }
}

fn try_prepare(conn: &mut Connection) -> rusqlite::Result<()> {
    if version(conn)? < SCHEMA_VERSION {
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))?;
    }
    migrate(conn)
}

/// Refuses another program's database, and a version newer than this release
/// knows (Requirement 3.3).
fn refuse_unreadable(path: &Path, conn: &Connection) -> Result<(), StoreError> {
    let error = |source| open_error(path, source);
    if !is_ours(conn).map_err(error)? {
        return Err(StoreError::NotAnIndex {
            path: path.display().to_string(),
        });
    }
    let found = version(conn).map_err(error)?;
    if found > SCHEMA_VERSION {
        return Err(StoreError::SchemaTooNew {
            path: path.display().to_string(),
            found,
            supported: SCHEMA_VERSION,
        });
    }
    Ok(())
}

fn open_error(path: &Path, source: rusqlite::Error) -> StoreError {
    let path = path.display().to_string();
    if source.sqlite_error_code() == Some(ErrorCode::NotADatabase) {
        return StoreError::NotAnIndex { path };
    }
    damaged_or(source, |source| StoreError::Open { path, source })
}

/// Damage as [`StoreError::Damaged`], and any other error as `other` makes it.
fn damaged_or(
    source: rusqlite::Error,
    other: impl FnOnce(rusqlite::Error) -> StoreError,
) -> StoreError {
    if source.sqlite_error_code() == Some(ErrorCode::DatabaseCorrupt) {
        return StoreError::Damaged(source.to_string());
    }
    other(source)
}

fn is_read_only(error: &rusqlite::Error) -> bool {
    error.sqlite_error_code() == Some(ErrorCode::ReadOnly)
}

fn is_busy(error: &rusqlite::Error) -> bool {
    error.sqlite_error_code() == Some(ErrorCode::DatabaseBusy)
}
