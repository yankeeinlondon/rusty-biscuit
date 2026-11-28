//! Layout 1, and the identity checks a connection passes before it changes
//! anything: a file that is not a Tree Hugger database of this layout is
//! refused byte-identical.

use std::path::Path;

use rusqlite::{Connection, ErrorCode, OpenFlags, TransactionBehavior};

use super::{APPLICATION_ID, BUSY_TIMEOUT, LAYOUT_VERSION, StoreError};

/// The layout of every projection's rows and digest. A marker of another
/// revision is not trusted. Revision 2: an aliased import's row holds the
/// original name, not the alias.
pub(super) const PROJECTION_REVISION: i64 = 2;

/// A projection table. The discriminant is its stored code in
/// `projection.projection`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Projection {
    Declared = 1,
    Import = 2,
    Export = 3,
    ImplMember = 4,
    Used = 5,
}

impl Projection {
    pub(super) const ALL: [Projection; 5] = [
        Projection::Declared,
        Projection::Import,
        Projection::Export,
        Projection::ImplMember,
        Projection::Used,
    ];

    pub(super) fn code(self) -> i64 {
        self as i64
    }

    pub(super) fn table(self) -> &'static str {
        match self {
            Projection::Declared => "declared_name",
            Projection::Import => "import_name",
            Projection::Export => "export_name",
            Projection::ImplMember => "impl_member",
            Projection::Used => "used_name",
        }
    }
}

const TABLES: &str = "
CREATE TABLE meta (
    key TEXT PRIMARY KEY,
    value INTEGER NOT NULL
);
CREATE TABLE analysis (
    key BLOB PRIMARY KEY CHECK (length(key) = 32),
    language TEXT NOT NULL,
    generation INTEGER NOT NULL,
    coverage BLOB NOT NULL,
    last_used INTEGER NOT NULL
) WITHOUT ROWID;
CREATE INDEX analysis_last_used ON analysis (last_used);
CREATE TABLE section (
    analysis_key BLOB NOT NULL REFERENCES analysis (key) ON DELETE CASCADE,
    kind INTEGER NOT NULL,
    wire_version INTEGER NOT NULL,
    generation INTEGER NOT NULL,
    length INTEGER NOT NULL,
    checksum BLOB NOT NULL,
    payload BLOB NOT NULL,
    PRIMARY KEY (analysis_key, kind)
) WITHOUT ROWID;
CREATE TABLE declared_name (
    analysis_key BLOB NOT NULL REFERENCES analysis (key) ON DELETE CASCADE,
    name TEXT NOT NULL,
    kind INTEGER NOT NULL,
    scope INTEGER NOT NULL
);
CREATE INDEX declared_name_key ON declared_name (analysis_key, name);
CREATE INDEX declared_name_lookup ON declared_name (name, analysis_key);
CREATE TABLE import_name (
    analysis_key BLOB NOT NULL REFERENCES analysis (key) ON DELETE CASCADE,
    source TEXT,
    name TEXT NOT NULL
);
CREATE INDEX import_name_key ON import_name (analysis_key);
CREATE INDEX import_name_lookup ON import_name (name, analysis_key);
CREATE TABLE export_name (
    analysis_key BLOB NOT NULL REFERENCES analysis (key) ON DELETE CASCADE,
    name TEXT NOT NULL
);
CREATE INDEX export_name_key ON export_name (analysis_key);
CREATE INDEX export_name_lookup ON export_name (name, analysis_key);
CREATE TABLE impl_member (
    analysis_key BLOB NOT NULL REFERENCES analysis (key) ON DELETE CASCADE,
    type_name TEXT NOT NULL,
    member TEXT NOT NULL
);
CREATE INDEX impl_member_key ON impl_member (analysis_key);
CREATE INDEX impl_member_lookup ON impl_member (type_name, analysis_key);
CREATE TABLE used_name (
    analysis_key BLOB NOT NULL REFERENCES analysis (key) ON DELETE CASCADE,
    name TEXT NOT NULL
);
CREATE INDEX used_name_key ON used_name (analysis_key, name);
CREATE INDEX used_name_lookup ON used_name (name, analysis_key);
CREATE TABLE projection (
    analysis_key BLOB NOT NULL REFERENCES analysis (key) ON DELETE CASCADE,
    projection INTEGER NOT NULL,
    revision INTEGER NOT NULL,
    generation INTEGER NOT NULL,
    cardinality INTEGER NOT NULL,
    digest BLOB NOT NULL,
    PRIMARY KEY (analysis_key, projection)
) WITHOUT ROWID;
CREATE TABLE package (
    id INTEGER PRIMARY KEY,
    root BLOB NOT NULL UNIQUE,
    generation INTEGER NOT NULL,
    last_used INTEGER NOT NULL
);
CREATE TABLE file (
    package_id INTEGER NOT NULL REFERENCES package (id) ON DELETE CASCADE,
    path BLOB NOT NULL,
    analysis_key BLOB NOT NULL REFERENCES analysis (key),
    PRIMARY KEY (package_id, path)
) WITHOUT ROWID;
CREATE INDEX file_analysis ON file (analysis_key);
";

/// The layout-1 schema: [`TABLES`] plus, for every projection table, the
/// triggers that delete its completion marker on any row change, so a marker
/// only survives when the writer inserts it after the rows.
pub(super) fn schema_sql() -> String {
    let mut sql = TABLES.to_owned();
    for projection in Projection::ALL {
        let (table, code) = (projection.table(), projection.code());
        sql.push_str(&format!(
            "CREATE TRIGGER {table}_insert AFTER INSERT ON {table} BEGIN \
                 DELETE FROM projection WHERE analysis_key = NEW.analysis_key AND projection = {code}; END;
             CREATE TRIGGER {table}_update AFTER UPDATE ON {table} BEGIN \
                 DELETE FROM projection WHERE analysis_key IN (OLD.analysis_key, NEW.analysis_key) \
                 AND projection = {code}; END;
             CREATE TRIGGER {table}_delete AFTER DELETE ON {table} BEGIN \
                 DELETE FROM projection WHERE analysis_key = OLD.analysis_key AND projection = {code}; END;
"
        ));
    }
    sql
}

/// Deletes every row, children before the rows they reference.
pub(super) const CLEAR: &str = "
DELETE FROM file;
DELETE FROM package;
DELETE FROM declared_name;
DELETE FROM import_name;
DELETE FROM export_name;
DELETE FROM impl_member;
DELETE FROM used_name;
DELETE FROM projection;
DELETE FROM section;
DELETE FROM analysis;
DELETE FROM meta;
";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Access {
    ReadWrite,
    ReadOnly,
}

/// Maps a SQLite failure onto the store's fallback reasons.
pub(super) fn classify(error: rusqlite::Error) -> StoreError {
    if let rusqlite::Error::SqliteFailure(failure, _) = &error {
        match failure.code {
            ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked => {
                return StoreError::Unavailable("database is locked".to_owned());
            }
            ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt => return StoreError::Corrupt(error.to_string()),
            _ => {}
        }
    }
    StoreError::Unavailable(error.to_string())
}

/// Whether a non-empty file is at `path`; `false` when it is absent or
/// zero-length.
pub(super) fn holds_database(path: &Path) -> Result<bool, StoreError> {
    match std::fs::metadata(path) {
        Ok(metadata) => Ok(metadata.len() > 0),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(StoreError::Unavailable(error.to_string())),
    }
}

fn connect(path: &Path, flags: OpenFlags) -> Result<Connection, StoreError> {
    let connection = Connection::open_with_flags(path, flags | OpenFlags::SQLITE_OPEN_NO_MUTEX).map_err(classify)?;
    connection.busy_timeout(BUSY_TIMEOUT).map_err(classify)?;
    Ok(connection)
}

/// `application_id`, `user_version` and whether any schema object exists.
fn identity(connection: &Connection) -> rusqlite::Result<(i32, i32, bool)> {
    let application_id = connection.pragma_query_value(None, "application_id", |row| row.get(0))?;
    let user_version = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let has_schema = connection.query_row("SELECT EXISTS (SELECT 1 FROM sqlite_master)", [], |row| row.get(0))?;
    Ok((application_id, user_version, has_schema))
}

fn check_identity(application_id: i32, user_version: i32) -> Result<(), StoreError> {
    if application_id != APPLICATION_ID {
        return Err(StoreError::Foreign);
    }
    if user_version != LAYOUT_VERSION {
        return Err(StoreError::UnknownLayout(user_version));
    }
    Ok(())
}

/// Session settings only: none of them writes to the file.
fn configure(connection: &Connection) -> Result<(), StoreError> {
    connection.pragma_update(None, "foreign_keys", true).map_err(classify)?;
    connection.pragma_update(None, "synchronous", "NORMAL").map_err(classify)
}

/// Connects to the existing, non-empty database at `path` and verifies its
/// identity before any change.
pub(super) fn connect_verified(path: &Path, access: Access) -> Result<Connection, StoreError> {
    let flags = match access {
        Access::ReadWrite => OpenFlags::SQLITE_OPEN_READ_WRITE,
        Access::ReadOnly => OpenFlags::SQLITE_OPEN_READ_ONLY,
    };
    let connection = connect(path, flags)?;
    let (application_id, user_version, _) = identity(&connection).map_err(classify)?;
    check_identity(application_id, user_version)?;
    configure(&connection)?;
    Ok(connection)
}

/// Creates the schema in the absent or zero-length database at `path`,
/// unless a concurrent opener did so first.
fn initialize(path: &Path) -> Result<Connection, StoreError> {
    let mut connection = connect(path, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(classify)?;
    let (application_id, user_version, has_schema) = identity(&transaction).map_err(classify)?;
    if application_id == 0 && user_version == 0 && !has_schema {
        transaction.execute_batch(&schema_sql()).map_err(classify)?;
        transaction
            .pragma_update(None, "application_id", APPLICATION_ID)
            .map_err(classify)?;
        transaction.pragma_update(None, "user_version", LAYOUT_VERSION).map_err(classify)?;
    } else {
        check_identity(application_id, user_version)?;
    }
    transaction.commit().map_err(classify)?;
    configure(&connection)?;
    Ok(connection)
}

/// Opens the store at `path` for writing: initializes an absent or
/// zero-length file, verifies an existing one, then requires write-ahead
/// logging.
pub(super) fn open(path: &Path) -> Result<Connection, StoreError> {
    let connection = if holds_database(path)? {
        connect_verified(path, Access::ReadWrite)?
    } else {
        initialize(path)?
    };
    let mode: String = connection
        .pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))
        .map_err(classify)?;
    if !mode.eq_ignore_ascii_case("wal") {
        return Err(StoreError::Unavailable(format!("write-ahead logging unavailable: {mode}")));
    }
    Ok(connection)
}
