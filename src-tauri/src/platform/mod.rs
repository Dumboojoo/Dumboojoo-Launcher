//! Everything that differs between operating systems.
//!
//! Each system has its own file with the same functions. The rest of the code
//! only uses what is exported here and never checks the system itself.

use std::{
    collections::HashSet,
    fs,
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
    CAN_RUN_AS_ADMIN, CAN_SET_WORKING_DIR, EPIC_MISSING, GAME_FILE_EXTENSIONS, HAS_MENU_BAR, NAME,
    QUICK_SHORTCUT, READS_COMMANDS, TRAY_CLICK_OPENS, awake_seconds, check_game_file,
    configure_window, has_global_shortcuts, has_tray, mounts, open, open_link, path_key,
    running_steam_app, shared_folders, size_on_disk, start, steam_library, update_obstacle,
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

/// Follows all links. What does not exist is added as it is, so that a missing file
/// still lies in its folder.
fn real_path(path: &Path) -> PathBuf {
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    for folder in full.ancestors() {
        let Ok(real) = fs::canonicalize(folder) else {
            continue;
        };
        return match full.strip_prefix(folder) {
            Ok(rest) if !rest.as_os_str().is_empty() => real.join(rest),
            _ => real,
        };
    }
    full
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_still_lies_in_its_folder() {
        let dir = tempfile::tempdir().unwrap();
        let folder = path_key(dir.path());
        let file = path_key(&dir.path().join("gone").join("game.exe"));
        assert!(Path::new(&file).starts_with(&folder), "{file} {folder}");
    }
}
