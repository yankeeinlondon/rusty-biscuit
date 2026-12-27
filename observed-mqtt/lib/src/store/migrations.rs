//! Creating and upgrading the archive's schema.

use std::path::Path;

use sqlx::SqliteConnection;
use sqlx::migrate::Migrator;

use super::{create_private_dir, failure, private_file, storage_error, unusable};
use crate::error::{Error, StorageProblem};
use crate::time::Timestamp;

pub(super) static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// Bring the database to the newest schema in `migrator`.
///
/// Refuses, before changing anything, a database that a newer version wrote,
/// whose recorded migrations differ from ours, or that is not ours at all. An
/// upgrade first writes a complete copy into `backups`. Each migration is one
/// transaction, so a failed one leaves the schema as it was.
pub(super) async fn run(
    db: &mut SqliteConnection,
    migrator: &Migrator,
    backups: &Path,
    at: Timestamp,
) -> Result<(), Error> {
    let applied = applied(db).await?;
    let newest = migrator.iter().map(|migration| migration.version).max().unwrap_or(0);
    for (version, checksum) in &applied {
        if *version > newest {
            return Err(storage_error(StorageProblem::SchemaNewer, None));
        }
        let ours = migrator.iter().find(|migration| migration.version == *version);
        if ours.is_none_or(|ours| *ours.checksum != **checksum) {
            return Err(storage_error(StorageProblem::SchemaUnrecognized, None));
        }
    }
    let current = applied.iter().map(|(version, _)| *version).max();
    match current {
        Some(current) if current == newest => return Ok(()),
        Some(current) => back_up(db, backups, current, at).await?,
        None => {}
    }
    migrator
        .run(&mut *db)
        .await
        .map_err(|_| storage_error(StorageProblem::MigrationFailed, None))
}

/// The migrations recorded in the database; none for an empty one.
async fn applied(db: &mut SqliteConnection) -> Result<Vec<(i64, Vec<u8>)>, Error> {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite!_%' ESCAPE '!'",
    )
    .fetch_all(&mut *db)
    .await
    .map_err(failure)?;
    if tables.is_empty() {
        return Ok(Vec::new());
    }
    if !tables.iter().any(|table| table == "_sqlx_migrations") {
        return Err(storage_error(StorageProblem::SchemaUnrecognized, None));
    }
    let applied: Vec<(i64, Vec<u8>)> =
        sqlx::query_as("SELECT version, checksum FROM _sqlx_migrations ORDER BY version")
            .fetch_all(&mut *db)
            .await
            .map_err(failure)?;
    // An interrupted first start leaves only the empty bookkeeping table.
    if applied.is_empty() && tables.len() > 1 {
        return Err(storage_error(StorageProblem::SchemaUnrecognized, None));
    }
    Ok(applied)
}

async fn back_up(
    db: &mut SqliteConnection,
    backups: &Path,
    schema: i64,
    at: Timestamp,
) -> Result<(), Error> {
    create_private_dir(backups).map_err(unusable)?;
    let path = backups.join(format!("history-schema{schema}-{}.sqlite", at.as_micros()));
    let name = path.to_str().ok_or_else(|| storage_error(StorageProblem::Unusable, None))?;
    // `VACUUM INTO` accepts an existing file only while it is empty. Creating
    // it here gives it private permissions from the start.
    let file = private_file().create_new(true).open(&path).map_err(unusable)?;
    sqlx::query("VACUUM INTO ?").bind(name).execute(db).await.map_err(failure)?;
    file.sync_all().map_err(unusable)
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;
    use std::path::PathBuf;

    use sqlx::Connection as _;
    use sqlx::migrate::{Migration, MigrationType};
    use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection};

    use super::*;
    use crate::error::ErrorDetail;

    struct Archive {
        dir: tempfile::TempDir,
        db: SqliteConnection,
    }

    impl Archive {
        async fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let options = SqliteConnectOptions::new()
                .filename(dir.path().join("history.sqlite"))
                .create_if_missing(true);
            Self { db: SqliteConnection::connect_with(&options).await.unwrap(), dir }
        }

        async fn run(&mut self, migrator: &Migrator) -> Result<(), StorageProblem> {
            let at = Timestamp::from_micros(7).unwrap();
            run(&mut self.db, migrator, &self.dir.path().join("backups"), at).await.map_err(|error| {
                match error.detail() {
                    Some(ErrorDetail::Storage { problem, .. }) => *problem,
                    other => panic!("untyped failure: {other:?}"),
                }
            })
        }

        async fn schema(&mut self) -> Vec<String> {
            sqlx::query_scalar("SELECT name FROM sqlite_schema ORDER BY name")
                .fetch_all(&mut self.db)
                .await
                .unwrap()
        }

        fn backups(&self) -> Vec<PathBuf> {
            match std::fs::read_dir(self.dir.path().join("backups")) {
                Ok(entries) => entries.map(|entry| entry.unwrap().path()).collect(),
                Err(_) => Vec::new(),
            }
        }
    }

    /// The shipped migrations followed by one more.
    fn with_second(sql: &'static str) -> Migrator {
        let mut migrations: Vec<Migration> = MIGRATOR.iter().cloned().collect();
        let version = migrations.last().unwrap().version + 1;
        migrations.push(Migration::new(version, "next".into(), MigrationType::Simple, sql.into(), false));
        Migrator { migrations: Cow::Owned(migrations), ..Migrator::DEFAULT }
    }

    #[tokio::test]
    async fn an_empty_file_is_created_once_and_then_left_alone() {
        let mut archive = Archive::new().await;
        archive.run(&MIGRATOR).await.unwrap();
        let schema = archive.schema().await;
        assert!(schema.iter().any(|name| name == "messages"));
        archive.run(&MIGRATOR).await.unwrap();
        assert_eq!(archive.schema().await, schema);
        assert!(archive.backups().is_empty());
    }

    #[tokio::test]
    async fn an_altered_newer_or_foreign_schema_is_refused_unchanged() {
        let mut altered = Archive::new().await;
        altered.run(&MIGRATOR).await.unwrap();
        sqlx::query("UPDATE _sqlx_migrations SET checksum = x'00'").execute(&mut altered.db).await.unwrap();
        assert_eq!(altered.run(&MIGRATOR).await, Err(StorageProblem::SchemaUnrecognized));

        let mut newer = Archive::new().await;
        newer.run(&with_second("CREATE TABLE next (id INTEGER)")).await.unwrap();
        let schema = newer.schema().await;
        assert_eq!(newer.run(&MIGRATOR).await, Err(StorageProblem::SchemaNewer));
        assert_eq!(newer.schema().await, schema);

        let mut foreign = Archive::new().await;
        sqlx::query("CREATE TABLE somebody_elses (id INTEGER)").execute(&mut foreign.db).await.unwrap();
        assert_eq!(foreign.run(&MIGRATOR).await, Err(StorageProblem::SchemaUnrecognized));
        assert_eq!(foreign.schema().await, ["somebody_elses"]);
    }

    #[tokio::test]
    async fn a_failed_upgrade_rolls_back_and_leaves_a_usable_backup() {
        let mut archive = Archive::new().await;
        archive.run(&MIGRATOR).await.unwrap();
        sqlx::query("INSERT INTO profiles (id, origin) VALUES ('venice', 'mqtt://v:1')")
            .execute(&mut archive.db)
            .await
            .unwrap();
        let schema = archive.schema().await;

        let broken = with_second("CREATE TABLE half (id INTEGER); INSERT INTO missing VALUES (1);");
        assert_eq!(archive.run(&broken).await, Err(StorageProblem::MigrationFailed));
        assert_eq!(archive.schema().await, schema);
        archive.run(&MIGRATOR).await.unwrap();

        let [backup] = &archive.backups()[..] else { panic!("expected one backup") };
        let options = SqliteConnectOptions::new().filename(backup).read_only(true);
        let mut copy = SqliteConnection::connect_with(&options).await.unwrap();
        let profiles: Vec<String> =
            sqlx::query_scalar("SELECT id FROM profiles").fetch_all(&mut copy).await.unwrap();
        assert_eq!(profiles, ["venice"]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(std::fs::metadata(backup).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }

    #[tokio::test]
    async fn a_first_start_interrupted_before_the_schema_can_be_repeated() {
        let mut archive = Archive::new().await;
        let none = Migrator { migrations: Cow::Borrowed(&[]), ..Migrator::DEFAULT };
        none.run(&mut archive.db).await.unwrap();
        assert_eq!(archive.schema().await[0], "_sqlx_migrations");
        archive.run(&MIGRATOR).await.unwrap();
        assert!(archive.schema().await.iter().any(|name| name == "messages"));
    }
}
