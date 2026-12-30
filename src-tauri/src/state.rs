use std::{
    path::PathBuf,
    sync::{Mutex, PoisonError, atomic::AtomicBool},
};

use rusqlite::Connection;

use crate::{
    artwork::{Picks, key::KeyStore},
    controller::Controllers,
    db,
    errors::AppResult,
    library::images::ImageStore,
    mods::Mods,
    playtime::Tracker,
    shortcut::QuickShortcut,
    tray::Tray,
};

pub struct AppState {
    pub data_dir: PathBuf,
    pub log_dir: PathBuf,
    artwork_dir: PathBuf,
    pub tracker: Tracker,
    pub picks: Picks,
    pub key: KeyStore,
    pub controllers: Controllers,
    /// The full-screen mode for controllers is open.
    pub big_screen: AtomicBool,
    /// The window was closed and the app goes on in the background.
    pub closed: AtomicBool,
    pub shortcut: QuickShortcut,
    pub tray: Tray,
    pub mods: Mods,
    /// Only one search for missing pictures runs at a time.
    pub artwork_search: Mutex<()>,
    /// Only one search for the sizes of all games runs at a time.
    pub measuring: Mutex<()>,
    connection: Mutex<Option<Connection>>,
}

impl AppState {
    pub fn new(data_dir: PathBuf, log_dir: PathBuf) -> Self {
        Self {
            artwork_dir: data_dir.join("artwork"),
            mods: Mods::new(&data_dir),
            data_dir,
            log_dir,
            tracker: Tracker::default(),
            picks: Picks::default(),
            key: KeyStore::default(),
            controllers: Controllers::default(),
            big_screen: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            shortcut: QuickShortcut::default(),
            tray: Tray::default(),
            artwork_search: Mutex::new(()),
            measuring: Mutex::new(()),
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
