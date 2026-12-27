//! The archive: one SQLite database with one owner.
//!
//! [`Store`] holds the exclusive lock on a data directory and the only
//! connection that writes to it. Every write method takes `&mut self`, so two
//! writes can never overlap. [`Store::reader`] gives out cheap, cloneable
//! [`Reader`]s, which see committed data only.
//!
//! An open store always has a current run. Opening one closes whatever the
//! previous run left open and records the time nobody was collecting;
//! [`Store::close`] records a clean stop. A store dropped without `close` is
//! treated like a crash the next time it is opened.
//!
//! Callers pass the time in, so tests and replays need no clock.

mod migrations;
mod retention;
mod runs;
mod writer;

use std::fs::{DirBuilder, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use sqlx::sqlite::{
    SqliteAutoVacuum, SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous,
};
use sqlx::{ConnectOptions as _, Connection as _, Sqlite, SqliteConnection, Transaction};

use crate::config::Storage;
use crate::error::{Error, ErrorCode, ErrorDetail, StorageProblem};
use crate::profile::{Profile, ProfileId};
use crate::query::Reader;
use crate::time::Timestamp;

pub use retention::{Pruned, Reclaimed};
pub use runs::{HEARTBEAT_INTERVAL, Heartbeat};
pub use writer::{Delivery, StoredProperties};

/// The database, inside the data directory.
pub const DATABASE_FILE: &str = "history.sqlite";
/// The ownership lock, inside the data directory. The file is never removed;
/// only a held lock means anything.
pub const LOCK_FILE: &str = "history.lock";
/// Where copies made before an upgrade are kept, inside the data directory.
pub const BACKUP_DIR: &str = "backups";

const READERS: u32 = 4;

/// Reports the free bytes of the file system that holds a directory.
pub type FreeSpace = Arc<dyn Fn(&Path) -> io::Result<u64> + Send + Sync>;

/// How the archive behaves.
#[derive(Clone)]
pub struct Options {
    /// Retention and the free-space floor.
    pub storage: Storage,
    /// How long a write waits for a locked database.
    pub busy_timeout: Duration,
    /// How long one query may run before it returns what it has.
    pub query_budget: Duration,
    pub free_space: FreeSpace,
}

impl Options {
    #[must_use]
    pub fn new(storage: Storage) -> Self {
        Self {
            storage,
            busy_timeout: Duration::from_secs(2),
            query_budget: Duration::from_secs(2),
            free_space: Arc::new(|directory| fs4::available_space(directory)),
        }
    }
}

/// The owner of an archive.
pub struct Store {
    writer: SqliteConnection,
    reader: Reader,
    /// The configured profiles, which are the ones being collected.
    profiles: Vec<ProfileId>,
    run: i64,
    heartbeat: Timestamp,
    data_dir: PathBuf,
    options: Options,
    _lock: File,
}

impl Store {
    /// Take ownership of the archive in `data_dir`, creating or upgrading it
    /// as needed, and start a run that collects `profiles`.
    ///
    /// ## Errors
    ///
    /// `mqtt.storage.busy` when another process owns the directory,
    /// `mqtt.profile.origin_changed` when an archived profile ID now names a
    /// different broker, and `mqtt.storage.failed` when the archive cannot be
    /// used. None of these alters existing history.
    pub async fn open(
        data_dir: &Path,
        options: Options,
        profiles: &[Profile],
        at: Timestamp,
    ) -> Result<Self, Error> {
        create_private_dir(data_dir).map_err(unusable)?;
        let lock = lock(&data_dir.join(LOCK_FILE))?;
        let path = data_dir.join(DATABASE_FILE);
        // SQLite gives its journal files the permissions of the database.
        private_file().create(true).truncate(false).open(&path).map_err(unusable)?;

        let mut writer = SqliteConnectOptions::new()
            .filename(&path)
            .busy_timeout(options.busy_timeout)
            .auto_vacuum(SqliteAutoVacuum::Incremental)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Full)
            .foreign_keys(true)
            .connect()
            .await
            .map_err(failure)?;
        check_pragmas(&mut writer).await?;
        migrations::run(&mut writer, &migrations::MIGRATOR, &data_dir.join(BACKUP_DIR), at).await?;
        let run = runs::start(&mut writer, profiles, at).await?;

        let read_only = SqliteConnectOptions::new()
            .filename(&path)
            .read_only(true)
            .busy_timeout(options.busy_timeout)
            .pragma("query_only", "ON");
        let pool = SqlitePoolOptions::new()
            .max_connections(READERS)
            .acquire_timeout(options.query_budget.max(Duration::from_millis(100)))
            .connect_lazy_with(read_only);
        Ok(Self {
            writer,
            reader: Reader::new(pool, data_dir.to_path_buf(), options.clone()),
            profiles: profiles.iter().map(|profile| profile.id.clone()).collect(),
            run,
            heartbeat: at,
            data_dir: data_dir.to_path_buf(),
            options,
            _lock: lock,
        })
    }

    #[must_use]
    pub fn reader(&self) -> Reader {
        self.reader.clone()
    }

    /// Record a clean stop, then release the archive. Readers given out
    /// earlier stop working.
    pub async fn close(mut self, at: Timestamp) -> Result<(), Error> {
        self.stop_run(at).await?;
        self.reader.close().await;
        self.checkpoint().await?;
        self.writer.close().await.map_err(failure)
    }

    pub(crate) async fn begin(&mut self) -> Result<Transaction<'_, Sqlite>, Error> {
        begin(&mut self.writer).await
    }
}

/// Start a transaction that already holds the write lock.
///
/// One that began by reading could not wait for the lock later: SQLite then
/// reports a locked database at once, whatever the busy timeout says.
async fn begin(writer: &mut SqliteConnection) -> Result<Transaction<'_, Sqlite>, Error> {
    let mut tx = writer.begin().await.map_err(failure)?;
    // Any write takes the lock, even one that matches nothing.
    sqlx::query("DELETE FROM runs WHERE 0").execute(&mut *tx).await.map_err(failure)?;
    Ok(tx)
}

async fn check_pragmas(writer: &mut SqliteConnection) -> Result<(), Error> {
    let journal: String =
        sqlx::query_scalar("PRAGMA journal_mode").fetch_one(&mut *writer).await.map_err(failure)?;
    let synchronous: i64 =
        sqlx::query_scalar("PRAGMA synchronous").fetch_one(&mut *writer).await.map_err(failure)?;
    let foreign_keys: i64 =
        sqlx::query_scalar("PRAGMA foreign_keys").fetch_one(&mut *writer).await.map_err(failure)?;
    // SQLite keeps the old journal mode, without an error, where WAL cannot
    // work, such as on some network file systems.
    if (journal.as_str(), synchronous, foreign_keys) == ("wal", 2, 1) {
        Ok(())
    } else {
        Err(storage_error(StorageProblem::Unusable, None))
    }
}

fn lock(path: &Path) -> Result<File, Error> {
    let file = private_file().create(true).truncate(false).open(path).map_err(unusable)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(storage_error(StorageProblem::Owned, None)),
        Err(TryLockError::Error(error)) => Err(unusable(error)),
    }
}

/// Create `path` and any missing parent for this user alone. Windows
/// directories inherit their parent's access list instead. An existing
/// directory is left as it is.
fn create_private_dir(path: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

/// Options for a file that only this user may read, because it holds broker
/// payloads.
fn private_file() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
}

/// Commit, distinguishing a commit that certainly did not happen from one
/// that may have.
pub(crate) async fn commit(transaction: Transaction<'_, Sqlite>) -> Result<(), Error> {
    transaction.commit().await.map_err(|error| match sqlite_code(&error) {
        Some(code) => commit_failure(code),
        None => storage_error(StorageProblem::OutcomeUnknown, None),
    })
}

fn commit_failure(code: u32) -> Error {
    match code & 0xff {
        // Refused before anything was written: busy, a constraint, disk full.
        5 | 13 | 19 => classify(code),
        _ => storage_error(StorageProblem::OutcomeUnknown, Some(code)),
    }
}

fn sqlite_code(error: &sqlx::Error) -> Option<u32> {
    error.as_database_error()?.code()?.parse().ok()
}

/// Translate a driver error. The driver's text is dropped, because it can name
/// paths and quote stored data.
pub(crate) fn failure(error: sqlx::Error) -> Error {
    match &error {
        sqlx::Error::PoolTimedOut => storage_error(StorageProblem::Contended, None),
        sqlx::Error::ColumnDecode { .. } | sqlx::Error::Decode(_) => corrupt(),
        _ => match sqlite_code(&error) {
            Some(code) => classify(code),
            None => storage_error(StorageProblem::Unusable, None),
        },
    }
}

fn classify(code: u32) -> Error {
    let problem = match code & 0xff {
        5 | 6 => StorageProblem::Contended,
        9 => return Error::new(ErrorCode::QueryTimeout, "the query ran out of time"),
        11 | 26 => StorageProblem::Corrupt,
        13 => StorageProblem::Full,
        _ => StorageProblem::Unusable,
    };
    storage_error(problem, Some(code))
}

fn unusable(_: io::Error) -> Error {
    storage_error(StorageProblem::Unusable, None)
}

pub(crate) fn corrupt() -> Error {
    storage_error(StorageProblem::Corrupt, None)
}

pub(crate) fn storage_error(problem: StorageProblem, sqlite_code: Option<u32>) -> Error {
    let code = match problem {
        StorageProblem::Owned | StorageProblem::Contended => ErrorCode::StorageBusy,
        StorageProblem::Full => ErrorCode::StorageLowSpace,
        _ => ErrorCode::StorageFailed,
    };
    Error::new(code, problem.to_string()).with_detail(ErrorDetail::Storage { problem, sqlite_code })
}

pub(crate) fn unknown_profile(profile: &ProfileId) -> Error {
    Error::new(ErrorCode::ProfileUnknown, format!("no profile is named {profile}"))
        .with_detail(ErrorDetail::Profile { profile: profile.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outcome(error: Error) -> (ErrorCode, Option<StorageProblem>) {
        let problem = match error.detail() {
            Some(ErrorDetail::Storage { problem, .. }) => Some(*problem),
            _ => None,
        };
        (error.code(), problem)
    }

    /// Extended codes carry the primary code in their low byte.
    #[test]
    fn a_sqlite_failure_maps_to_what_the_caller_can_do() {
        for (code, expected) in [
            (5, (ErrorCode::StorageBusy, Some(StorageProblem::Contended))),
            (517, (ErrorCode::StorageBusy, Some(StorageProblem::Contended))),
            (9, (ErrorCode::QueryTimeout, None)),
            (13, (ErrorCode::StorageLowSpace, Some(StorageProblem::Full))),
            (11, (ErrorCode::StorageFailed, Some(StorageProblem::Corrupt))),
            (26, (ErrorCode::StorageFailed, Some(StorageProblem::Corrupt))),
            (1555, (ErrorCode::StorageFailed, Some(StorageProblem::Unusable))),
        ] {
            assert_eq!(outcome(classify(code)), expected, "{code}");
        }
    }

    /// 1034 is a failed fsync: the commit may already be in the journal.
    #[test]
    fn only_a_commit_that_may_have_happened_has_an_unknown_outcome() {
        let unknown = (ErrorCode::StorageFailed, Some(StorageProblem::OutcomeUnknown));
        assert_eq!(outcome(commit_failure(1034)), unknown);
        assert!(!commit_failure(1034).retryable());
        assert_eq!(outcome(commit_failure(5)).0, ErrorCode::StorageBusy);
        assert_eq!(outcome(commit_failure(787)).1, Some(StorageProblem::Unusable));
    }
}
