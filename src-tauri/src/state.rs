use std::{
    path::PathBuf,
    sync::{Mutex, PoisonError},
};

use rusqlite::Connection;

use crate::{db, errors::AppResult, library::images::ImageStore};

pub struct AppState {
    pub data_dir: PathBuf,
    pub log_dir: PathBuf,
    artwork_dir: PathBuf,
    connection: Mutex<Option<Connection>>,
}

impl AppState {
    pub fn new(data_dir: PathBuf, log_dir: PathBuf) -> Self {
        Self {
            artwork_dir: data_dir.join("artwork"),
            data_dir,
            log_dir,
            connection: Mutex::new(None),
        }
    }

    pub fn images(&self) -> ImageStore<'_> {
        ImageStore::new(&self.artwork_dir)
    }

    /// Opens the database on first use. If that fails, the error is reported and
    /// the next call tries again, so the user can fix the problem and retry.
    pub fn with_db<T>(&self, work: impl FnOnce(&Connection) -> AppResult<T>) -> AppResult<T> {
        let mut slot = self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let connection = match slot.take() {
            Some(connection) => connection,
            None => db::open(
                &self.data_dir.join("library.db"),
                &self.data_dir.join("backups"),
            )?,
        };
        work(slot.insert(connection))
    }
}
