use std::{ffi::OsStr, path::Path, process::Command};

use tauri::{Runtime, TitleBarStyle, WebviewWindowBuilder};

pub use super::unix::path_key;
use super::{Program, StartError, has_extension, missing_cause, unix::split_arguments};
use crate::errors::Cause;

pub const NAME: &str = "macos";
/// Windows programs can be chosen too, so that the launcher can explain why they do not run.
pub const GAME_FILE_EXTENSIONS: &[&str] = &["app", "exe"];
pub const CAN_RUN_AS_ADMIN: bool = false;
/// macOS starts apps itself and always uses its own working folder.
pub const CAN_SET_WORKING_DIR: bool = false;

pub fn check_game_file(path: &Path) -> Result<(), Cause> {
    if let Some(cause) = missing_cause(path) {
        return Err(cause);
    }
    if has_extension(path, "exe") {
        return Err(Cause::WindowsFileElsewhere);
    }
    if !has_extension(path, "app") || !path.join("Contents").is_dir() {
        return Err(Cause::WrongFileType);
    }
    Ok(())
}

/// Keeps the native window buttons; the interface draws the rest of the bar.
/// Opens a file, folder or web address with the program the system has set for it.
pub fn open(target: &OsStr) -> Result<(), String> {
    tauri_plugin_opener::open_path(target, None::<&str>).map_err(|error| error.to_string())
}

pub fn configure_window<'a, R: Runtime, M: tauri::Manager<R>>(
    builder: WebviewWindowBuilder<'a, R, M>,
) -> WebviewWindowBuilder<'a, R, M> {
    builder
        .title_bar_style(TitleBarStyle::Overlay)
        .hidden_title(true)
}

/// `open` hands the app to macOS and returns at once, so its result can be awaited.
pub fn start(program: &Program) -> Result<(), StartError> {
    let arguments = split_arguments(&program.arguments)?;
    let mut command = Command::new("/usr/bin/open");
    command.arg("-a").arg(&program.file);
    if !arguments.is_empty() {
        command.arg("--args").args(arguments);
    }
    let output = command
        .output()
        .map_err(|error| StartError::new(Cause::from_io(&error), error))?;
    if output.status.success() {
        return Ok(());
    }
    Err(StartError::new(
        Cause::Unknown,
        String::from_utf8_lossy(&output.stderr).trim(),
    ))
}
