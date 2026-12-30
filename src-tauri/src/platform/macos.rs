use std::{
    env,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use tauri::{Runtime, TitleBarStyle, WebviewWindowBuilder};

pub use super::unix::{awake_seconds, path_key, size_on_disk};
use super::{
    EpicFolders, Program, StartError, has_extension, missing_cause, unix::split_arguments,
};
use crate::errors::Cause;

/// Whether the menus of an app are at the top of the screen.
pub const HAS_MENU_BAR: bool = true;
pub const NAME: &str = "macos";
/// Windows programs can be chosen too, so that the launcher can explain why they do not run.
pub const GAME_FILE_EXTENSIONS: &[&str] = &["app", "exe"];
pub const CAN_RUN_AS_ADMIN: bool = false;
/// macOS starts apps itself and always uses its own working folder.
pub const CAN_SET_WORKING_DIR: bool = false;
pub const QUICK_SHORTCUT: &str = "Super+Shift+Space";
/// The menu bar always shows a menu.
pub const TRAY_CLICK_OPENS: bool = false;
pub const EPIC_MISSING: Cause = Cause::LauncherMissing;
pub const READS_COMMANDS: bool = false;

pub fn has_global_shortcuts() -> bool {
    true
}

pub fn update_obstacle() -> Option<crate::updates::Obstacle> {
    use crate::updates::{Obstacle, is_writable};
    let program = std::env::current_exe().ok()?;
    let place = program.to_string_lossy();
    // macOS moves an app from the internet to a secret place until the user has moved it.
    if place.contains("/AppTranslocation/") {
        return Some(Obstacle::WrongPlace);
    }
    let Some(bundle) = program.ancestors().find(|one| has_extension(one, "app")) else {
        return Some(Obstacle::Package);
    };
    match bundle.parent() {
        Some(folder) if is_writable(folder) => None,
        // The downloaded image cannot be changed, unlike another drive with apps on it.
        _ if place.starts_with("/Volumes/") => Some(Obstacle::WrongPlace),
        _ => Some(Obstacle::Locked),
    }
}

pub fn has_tray() -> bool {
    true
}

pub fn running_steam_app() -> Option<u32> {
    None
}

/// Folders that hold many programs, so they never belong to a single game.
pub fn shared_folders() -> Vec<PathBuf> {
    let home = env::home_dir().unwrap_or_default();
    vec![
        "/Applications".into(),
        "/System".into(),
        "/Library".into(),
        "/Users/Shared".into(),
        home.join("Applications"),
        home.join("Library"),
        home.join("Library/Application Support"),
    ]
}

/// Where other drives are, also the ones in the network. The link to the system drive
/// is left out.
pub fn mounts() -> Vec<PathBuf> {
    fs::read_dir("/Volumes")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .collect()
}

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

/// Opens a file, folder or web address with the program the system has set for it.
pub fn open(target: &OsStr) -> Result<(), String> {
    let output = Command::new("/usr/bin/open")
        .arg(target)
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
}

/// Hands a link such as `steam://…` to the launcher it belongs to.
pub fn open_link(link: &str) -> Result<(), StartError> {
    open(link.as_ref()).map_err(|error| {
        let nobody = error.contains("No application") || error.contains("-10814");
        let cause = if nobody {
            Cause::LauncherMissing
        } else {
            Cause::Unknown
        };
        StartError::new(cause, error)
    })
}

fn application_support(path: &str) -> Vec<PathBuf> {
    env::home_dir()
        .map(|home| home.join("Library/Application Support").join(path))
        .into_iter()
        .collect()
}

pub fn steam_candidates() -> Vec<PathBuf> {
    application_support("Steam")
}

/// Steam's list of libraries has the real folders here.
pub fn steam_library(_root: &Path, listed: PathBuf) -> PathBuf {
    listed
}

pub fn epic_candidates() -> EpicFolders {
    EpicFolders {
        data: application_support("com.epicgames.eglv2"),
        manifests: application_support("Epic/EpicGamesLauncher/Data/Manifests"),
    }
}

/// Keeps the native window buttons; the interface draws the rest of the bar.
pub fn configure_window<'a, R: Runtime, M: tauri::Manager<R>>(
    builder: WebviewWindowBuilder<'a, R, M>,
) -> WebviewWindowBuilder<'a, R, M> {
    builder
        .title_bar_style(TitleBarStyle::Overlay)
        .hidden_title(true)
}

/// `open` hands the app to macOS and returns at once, so its result can be awaited.
/// macOS starts the game itself, so its process id is not known.
pub fn start(program: &Program) -> Result<Option<u32>, StartError> {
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
        return Ok(None);
    }
    Err(StartError::new(
        Cause::Unknown,
        String::from_utf8_lossy(&output.stderr).trim(),
    ))
}
