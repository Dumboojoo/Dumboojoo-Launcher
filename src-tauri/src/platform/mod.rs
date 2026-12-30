//! Everything that differs between operating systems.
//!
//! Each system has its own file with the same functions. The rest of the code
//! only uses what is exported here and never checks the system itself.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use crate::errors::Cause;

#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod current;

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod current;

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod current;

#[cfg(unix)]
mod unix;

pub use current::{
    CAN_RUN_AS_ADMIN, CAN_SET_WORKING_DIR, EPIC_MISSING, GAME_FILE_EXTENSIONS, NAME,
    STEAM_APP_IN_COMMAND, check_game_file, configure_window, open, open_link, path_key,
    running_steam_app, start, steam_library,
};

/// Folders of all Steam installations.
pub fn steam_folders() -> Vec<PathBuf> {
    existing(current::steam_candidates())
        .into_iter()
        .filter(|folder| folder.join("steamapps").is_dir() || folder.join("SteamApps").is_dir())
        .collect()
}

/// Where the Epic launchers keep their lists of installed games.
#[derive(Debug, Clone, Default)]
pub struct EpicFolders {
    /// The new launcher, since October 2026.
    pub data: Vec<PathBuf>,
    /// The old one.
    pub manifests: Vec<PathBuf>,
}

pub fn epic_folders() -> EpicFolders {
    let candidates = current::epic_candidates();
    EpicFolders {
        data: existing(candidates.data),
        manifests: existing(candidates.manifests),
    }
}

/// Several candidates can lead to the same folder through links.
fn existing(candidates: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    candidates
        .into_iter()
        .filter(|folder| folder.is_absolute() && folder.is_dir())
        .filter(|folder| seen.insert(path_key(folder)))
        .collect()
}

/// A program the launcher starts itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub file: PathBuf,
    /// Exactly as typed by the user.
    pub arguments: String,
    pub working_dir: Option<PathBuf>,
    pub as_admin: bool,
}

#[derive(Debug)]
pub struct StartError {
    pub cause: Cause,
    pub details: String,
}

impl StartError {
    fn new(cause: Cause, details: impl ToString) -> Self {
        Self {
            cause,
            details: details.to_string(),
        }
    }
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .is_some_and(|found| found.eq_ignore_ascii_case(extension))
}

/// Tells a missing file apart from one that may not be read.
fn missing_cause(path: &Path) -> Option<Cause> {
    match path.try_exists() {
        Ok(true) => None,
        Ok(false) => Some(Cause::for_missing_path(path)),
        Err(error) => Some(Cause::from_io(&error)),
    }
}
