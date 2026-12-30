//! Everything that differs between operating systems.
//!
//! Each system has its own file with the same functions. The rest of the code
//! only uses what is exported here and never checks the system itself.

use std::path::{Path, PathBuf};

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
    CAN_RUN_AS_ADMIN, CAN_SET_WORKING_DIR, GAME_FILE_EXTENSIONS, NAME, check_game_file,
    configure_window, open, path_key, start,
};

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
