//! New versions of the app.

use tauri::{AppHandle, Manager, State, ipc::Channel};

use super::{AppStateRef, guarded, open_page};
use crate::{
    brand,
    errors::{AppError, AppResult},
    settings,
    state::AppState,
    updates::{self, NewVersion, Progress},
};

/// `None` if this is the newest version.
#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> AppResult<Option<NewVersion>> {
    let state: State<AppState> = app.state();
    state.updates.check(&app).await.inspect_err(AppError::log)
}

#[tauri::command]
pub async fn install_update(app: AppHandle, on_progress: Channel<Progress>) -> AppResult<bool> {
    let state: State<AppState> = app.state();
    let progress = move |step| {
        // The interface only shows it. Whether it listens changes nothing.
        let _ = on_progress.send(step);
    };
    state
        .updates
        .install(&app, progress)
        .await
        .inspect_err(AppError::log)
}

#[tauri::command(async)]
pub fn stop_update(state: AppStateRef) {
    state.updates.stop_download();
}

/// The version an update has just brought, once.
#[tauri::command(async)]
pub fn finished_update(app: AppHandle, state: AppStateRef) -> AppResult<Option<String>> {
    let current = app.package_info().version.to_string();
    guarded(|| updates::result(&state, &current))
}

#[tauri::command(async)]
pub fn set_check_updates(state: AppStateRef, enabled: bool) -> AppResult<()> {
    guarded(|| state.with_db(|db| settings::set_check_updates(db, enabled)))
}

#[tauri::command(async)]
pub fn open_download_page() -> AppResult<()> {
    guarded(|| open_page(brand::DOWNLOAD_URL))
}
