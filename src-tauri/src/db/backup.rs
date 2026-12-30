//! A verified copy of the database, made before every schema change.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use rusqlite::{Connection, OpenFlags};

use crate::errors::{AppError, AppResult, Cause, ErrorCode, database_cause};

const KEEP: usize = 5;
const PREFIX: &str = "library-";
const SUFFIX: &str = ".db";

pub fn create(connection: &Connection, folder: &Path, version: usize) -> AppResult<PathBuf> {
    let io_error =
        |error: std::io::Error| AppError::from_io(ErrorCode::DatabaseBackup, &error).path(folder);

    fs::create_dir_all(folder).map_err(io_error)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_millis());
    let target = folder.join(format!("{PREFIX}{stamp:015}-v{version}{SUFFIX}"));
    // An interrupted copy must never look like a finished backup.
    let partial = target.with_extension("partial");

    copy(connection, &partial)?;
    fs::rename(&partial, &target).map_err(io_error)?;
    remove_old(folder);
    Ok(target)
}

/// Only a copy that can be read counts.
pub fn copy(connection: &Connection, target: &Path) -> AppResult<()> {
    let failed = |cause: Cause, details: &dyn std::fmt::Display| {
        AppError::new(ErrorCode::DatabaseBackup, cause)
            .path(target)
            .details(details)
    };
    let sql_error = |error: rusqlite::Error| failed(database_cause(&error), &error);
    connection
        .execute("VACUUM INTO ?1", [target.to_string_lossy()])
        .map_err(sql_error)?;
    let verdict = check(target).map_err(sql_error)?;
    if verdict == "ok" {
        Ok(())
    } else {
        Err(failed(Cause::DatabaseDamaged, &verdict))
    }
}

fn check(file: &Path) -> rusqlite::Result<String> {
    Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY)?.query_row(
        "PRAGMA integrity_check",
        [],
        |row| row.get(0),
    )
}

/// Only files this module created are considered.
fn remove_old(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let mut backups: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.starts_with(PREFIX) && name.ends_with(SUFFIX)
        })
        .map(|entry| entry.path())
        .collect();
    backups.sort();
    let surplus = backups.len().saturating_sub(KEEP);
    for old in backups.into_iter().take(surplus) {
        if let Err(error) = fs::remove_file(&old) {
            log::warn!("Could not remove an old backup: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_the_data_and_keeps_only_recent_backups() {
        let dir = tempfile::tempdir().unwrap();
        let connection = Connection::open(dir.path().join("live.db")).unwrap();
        connection
            .execute_batch("CREATE TABLE t (x INTEGER); INSERT INTO t VALUES (42);")
            .unwrap();
        let folder = dir.path().join("backups");
        fs::create_dir_all(&folder).unwrap();
        for number in 0..7 {
            fs::write(folder.join(format!("library-{number:015}-v1.db")), "old").unwrap();
        }
        fs::write(folder.join("my-own-file.db"), "keep").unwrap();

        let backup = create(&connection, &folder, 1).unwrap();

        let value: i64 = Connection::open(&backup)
            .unwrap()
            .query_row("SELECT x FROM t", [], |row| row.get(0))
            .unwrap();
        assert_eq!(value, 42);
        assert!(folder.join("my-own-file.db").exists());
        assert_eq!(fs::read_dir(&folder).unwrap().count(), KEEP + 1);
    }
}
