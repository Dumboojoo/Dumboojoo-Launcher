//! Everything the interface can ask for. Kept thin: the work is done elsewhere.

pub mod artwork;
pub mod games;
pub mod import;
pub mod mods;
pub mod playtime;
pub mod profile;
pub mod statistics;
pub mod storage;
pub mod transfer;
pub mod updates;
pub mod window;

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
};

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::{
    brand,
    errors::{AppError, AppResult, Cause, ErrorCode, redact},
    logging,
    mods::{Mods, SAFE_MODE},
    platform,
    playtime::Tracker,
    settings::{self, Settings},
    state::AppState,
};

type AppStateRef<'a> = State<'a, AppState>;

/// Logs every error, and turns a bug into an error message instead of a crash.
fn guarded<T>(work: impl FnOnce() -> AppResult<T>) -> AppResult<T> {
    catch_unwind(AssertUnwindSafe(work))
        .unwrap_or_else(|_| Err(AppError::new(ErrorCode::Internal, Cause::Unknown)))
        .inspect_err(AppError::log)
}

/// For work that takes minutes. Other commands share a few threads, one per processor,
/// and would have to wait for it.
async fn in_background<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&AppState) -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    let task = tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        guarded(|| work(&state))
    });
    task.await.unwrap_or_else(|error| {
        Err(AppError::new(ErrorCode::Internal, Cause::Unknown).details(error))
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    name: &'static str,
    author: &'static str,
    version: String,
    repository_url: &'static str,
    platform: &'static str,
    can_run_as_admin: bool,
    can_set_working_dir: bool,
    can_keep_running: bool,
    can_update: bool,
    has_menu_bar: bool,
    game_file_extensions: &'static [&'static str],
}

#[tauri::command(async)]
pub fn app_info(app: AppHandle) -> AppInfo {
    AppInfo {
        name: brand::APP_NAME,
        author: brand::AUTHOR,
        version: app.package_info().version.to_string(),
        repository_url: brand::REPOSITORY_URL,
        platform: platform::NAME,
        can_run_as_admin: platform::CAN_RUN_AS_ADMIN,
        can_set_working_dir: platform::CAN_SET_WORKING_DIR,
        can_keep_running: platform::has_tray(),
        can_update: crate::updates::are_possible(&app),
        has_menu_bar: platform::HAS_MENU_BAR,
        game_file_extensions: platform::GAME_FILE_EXTENSIONS,
    }
}

/// Opens the database, so that a problem is known before anything is shown.
#[tauri::command(async)]
pub fn startup_check(app: AppHandle, state: AppStateRef) -> AppResult<()> {
    guarded(|| {
        state.with_db(|_| Ok(()))?;
        // Without the measuring, everything else still works.
        if let Err(error) = Tracker::start(&app) {
            error.log();
        }
        // The same goes for mods.
        let safe_mode = std::env::args().any(|one| one == SAFE_MODE);
        if let Err(error) = Mods::start(&app, safe_mode) {
            error.log();
        }
        let keys = state.with_db(settings::quick_shortcut)?;
        state.shortcut.restore(&app, keys);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn get_settings(state: AppStateRef) -> AppResult<Settings> {
    guarded(|| state.with_db(settings::load))
}

/// Begun and not finished: the next start goes on with the first steps.
#[tauri::command(async)]
pub fn set_welcome_open(state: AppStateRef, open: bool) -> AppResult<()> {
    guarded(|| state.with_db(|db| settings::set_welcome_open(db, open)))
}

#[tauri::command(async)]
pub fn set_language(state: AppStateRef, language: String) -> AppResult<()> {
    guarded(|| state.with_db(|db| settings::set_language(db, &language)))
}

#[tauri::command(async)]
pub fn open_log_file(state: AppStateRef) -> AppResult<()> {
    guarded(|| {
        let file = state.log_dir.join(logging::FILE_NAME);
        platform::open(file.as_os_str()).map_err(|error| folder_error(&file, error))
    })
}

#[tauri::command(async)]
pub fn open_data_folder(state: AppStateRef) -> AppResult<()> {
    guarded(|| {
        let folder = &state.data_dir;
        platform::open(folder.as_os_str()).map_err(|error| folder_error(folder, error))
    })
}

fn folder_error(path: &Path, error: impl ToString) -> AppError {
    AppError::new(ErrorCode::FolderOpen, Cause::Unknown)
        .path(path)
        .details(error)
}

#[tauri::command(async)]
pub fn set_cover_colors(state: AppStateRef, enabled: bool) -> AppResult<()> {
    guarded(|| state.with_db(|db| settings::set_cover_colors(db, enabled)))
}

/// Takes no address from the interface, so nothing else can be opened with it.
#[tauri::command(async)]
pub fn open_repository() -> AppResult<()> {
    guarded(|| open_page(brand::REPOSITORY_URL))
}

fn open_page(url: &str) -> AppResult<()> {
    platform::open(url.as_ref()).map_err(|error| {
        AppError::new(ErrorCode::LinkOpen, Cause::Unknown)
            .with("url", url)
            .details(error)
    })
}

#[tauri::command(async)]
pub fn report_frontend_error(message: String) {
    let short: String = message.chars().take(2000).collect();
    log::error!("Interface: {}", redact(&short));
}
