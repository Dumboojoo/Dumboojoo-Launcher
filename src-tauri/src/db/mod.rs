//! Opens the SQLite database and brings it to the current schema.

mod backup;

use std::{fs, path::Path, sync::LazyLock, time::Duration};

use rusqlite::Connection;
use rusqlite_migration::{M, Migrations, SchemaVersion};

use crate::errors::{AppError, AppResult, Cause, ErrorCode, database_cause};

/// Never edit a migration that was released. Add a new one instead.
const STEPS: &[M<'static>] = &[
    M::up(include_str!("../../migrations/001_initial.sql")),
    M::up(include_str!("../../migrations/002_sources.sql")),
    M::up(include_str!("../../migrations/003_source_dates.sql")),
    M::up(include_str!(
        "../../migrations/004_playtime_and_artwork.sql"
    )),
    M::up(include_str!(
        "../../migrations/005_profile_goals_and_sizes.sql"
    )),
];

static MIGRATIONS: LazyLock<Migrations<'static>> = LazyLock::new(|| Migrations::from_slice(STEPS));

pub fn open(database: &Path, backups: &Path) -> AppResult<Connection> {
    if let Some(folder) = database.parent() {
        fs::create_dir_all(folder)
            .map_err(|error| AppError::from_io(ErrorCode::DatabaseOpen, &error).path(folder))?;
    }
    let open_error = |error: rusqlite::Error| {
        AppError::new(ErrorCode::DatabaseOpen, database_cause(&error))
            .path(database)
            .details(error)
    };
    let mut connection = Connection::open(database).map_err(open_error)?;
    connection
        .busy_timeout(Duration::from_secs(5))
        .map_err(open_error)?;
    connection
        .execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;")
        .map_err(open_error)?;

    // Rebuilding a table would otherwise delete everything that refers to it.
    // Has no effect inside a transaction, so it is set before and after.
    connection
        .pragma_update(None, "foreign_keys", false)
        .map_err(open_error)?;
    migrate(&mut connection, backups)?;
    connection
        .pragma_update(None, "foreign_keys", true)
        .map_err(open_error)?;
    Ok(connection)
}

/// Writes a checked copy of the whole database. `target` must not exist.
pub fn snapshot(connection: &Connection, target: &Path) -> AppResult<()> {
    backup::copy(connection, target)
}

fn migrate(connection: &mut Connection, backups: &Path) -> AppResult<()> {
    let current: usize = connection
        .query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
        .map(|version| usize::try_from(version).unwrap_or(0))
        .map_err(|error| {
            AppError::new(ErrorCode::DatabaseOpen, database_cause(&error)).details(error)
        })?;
    let latest = STEPS.len();

    if current > latest {
        return Err(
            AppError::new(ErrorCode::DatabaseTooNew, Cause::SelfExplanatory)
                .details(format!("schema {current}, this version knows {latest}")),
        );
    }
    if current == latest {
        return Ok(());
    }
    // A new database has nothing worth saving.
    if current > 0 {
        backup::create(connection, backups, current)?;
    }
    MIGRATIONS.to_latest(connection).map_err(|error| {
        AppError::new(ErrorCode::DatabaseMigration, Cause::Unknown).details(error)
    })?;
    log::info!("Database schema updated from {current} to {latest}");
    debug_assert!(matches!(
        MIGRATIONS.current_version(connection),
        Ok(SchemaVersion::Inside(_))
    ));
    Ok(())
}

#[cfg(test)]
pub fn open_in_memory() -> Connection {
    let mut connection = Connection::open_in_memory().unwrap();
    connection
        .pragma_update(None, "foreign_keys", false)
        .unwrap();
    MIGRATIONS.to_latest(&mut connection).unwrap();
    connection
        .pragma_update(None, "foreign_keys", true)
        .unwrap();
    connection
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_are_valid() {
        MIGRATIONS.validate().unwrap();
    }

    #[test]
    fn creates_and_reopens_a_database() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("data").join("library.db");
        let backups = dir.path().join("backups");
        drop(open(&file, &backups).unwrap());
        drop(open(&file, &backups).unwrap());
        assert!(!backups.exists(), "nothing changed, so no backup is needed");
    }

    #[test]
    fn upgrades_the_first_version_and_keeps_a_backup() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("library.db");
        let backups = dir.path().join("backups");
        let old = Connection::open(&file).unwrap();
        old.execute_batch(include_str!("../../migrations/001_initial.sql"))
            .unwrap();
        old.execute_batch(
            "INSERT INTO games (id, source, source_id, name, added_at) VALUES (1, 'manual', 'a', 'A', 5);
             INSERT INTO collections VALUES (1, 'C');
             INSERT INTO collection_games VALUES (1, 1);
             PRAGMA user_version = 1;",
        )
        .unwrap();
        drop(old);

        let connection = open(&file, &backups).unwrap();
        let kept: (String, i64) = connection
            .query_row(
                "SELECT name, (SELECT count(*) FROM collection_games) FROM games",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(kept, ("A".to_owned(), 1));
        assert_eq!(fs::read_dir(&backups).unwrap().count(), 1);
    }

    #[test]
    fn refuses_a_newer_database_without_touching_it() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("library.db");
        let connection = open(&file, dir.path()).unwrap();
        connection.pragma_update(None, "user_version", 999).unwrap();
        drop(connection);
        let error = open(&file, dir.path()).unwrap_err();
        assert_eq!(error.code, ErrorCode::DatabaseTooNew);
        let version: i64 = Connection::open(&file)
            .unwrap()
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, 999);
    }

    #[test]
    fn reports_a_damaged_database_and_keeps_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("library.db");
        let garbage = vec![b'x'; 8192];
        fs::write(&file, &garbage).unwrap();
        let error = open(&file, dir.path()).unwrap_err();
        assert_eq!(error.code, ErrorCode::DatabaseOpen);
        assert_eq!(error.cause, Cause::DatabaseDamaged);
        assert_eq!(fs::read(&file).unwrap(), garbage);
    }
}
