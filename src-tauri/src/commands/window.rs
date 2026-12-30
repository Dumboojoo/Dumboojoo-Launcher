//! The quick start, the full-screen mode and going on in the background.

use std::sync::atomic::Ordering;

use tauri::{AppHandle, Manager, WebviewWindow};

use super::{AppStateRef, guarded};
use crate::{
    controller,
    errors::{AppError, AppResult, Cause, ErrorCode},
    quick, settings, shortcut, show_main_window,
    state::AppState,
    tray::Labels,
};

#[tauri::command(async)]
pub fn controller(state: AppStateRef) -> controller::Status {
    state.controllers.status()
}

/// Only used on Windows, see `controller::page`.
#[tauri::command(async)]
pub fn controller_input(state: AppStateRef, snapshot: serde_json::Value) {
    #[cfg(windows)]
    match serde_json::from_value(snapshot) {
        Ok(snapshot) => state.controllers.feed(snapshot),
        Err(error) => log::warn!("The page sent something odd: {error}"),
    }
    #[cfg(not(windows))]
    drop((state, snapshot));
}

#[tauri::command(async)]
pub fn set_big_screen(window: WebviewWindow, state: AppStateRef, enabled: bool) -> AppResult<()> {
    guarded(|| {
        window
            .set_fullscreen(enabled)
            .map_err(|error| AppError::new(ErrorCode::Internal, Cause::Unknown).details(error))?;
        state.big_screen.store(enabled, Ordering::Relaxed);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn quit(app: AppHandle) {
    app.exit(0);
}

#[tauri::command(async)]
pub fn show_main(app: AppHandle) {
    show_main_window(&app);
}

#[tauri::command(async)]
pub fn open_quick_start(app: AppHandle) {
    quick::show(&app);
}

#[tauri::command(async)]
pub fn hide_quick_start(app: AppHandle) {
    quick::hide(&app);
}

#[tauri::command(async)]
pub fn quick_shortcut(state: AppStateRef) -> shortcut::Status {
    state.shortcut.status()
}

/// `None` switches the shortcut off.
#[tauri::command(async)]
pub fn set_quick_shortcut(
    app: AppHandle,
    state: AppStateRef,
    keys: Option<String>,
) -> AppResult<shortcut::Status> {
    guarded(|| {
        state.shortcut.change(&app, keys.clone())?;
        state.with_db(|db| settings::set_quick_shortcut(db, keys.as_deref()))?;
        Ok(state.shortcut.status())
    })
}

#[tauri::command(async)]
pub fn set_keep_running(app: AppHandle, state: AppStateRef, enabled: bool) -> AppResult<()> {
    guarded(|| {
        update_tray(&app, enabled, None)?;
        state.with_db(|db| settings::set_keep_running(db, enabled))
    })
}

/// The interface sends the words again whenever the language changes.
#[tauri::command(async)]
pub fn set_tray_labels(app: AppHandle, state: AppStateRef, labels: Labels) -> AppResult<()> {
    guarded(|| {
        let wanted = state.with_db(settings::load)?.keep_running;
        update_tray(&app, wanted, Some(labels))
    })
}

/// Symbols may only be changed on the main thread.
fn update_tray(app: &AppHandle, wanted: bool, labels: Option<Labels>) -> AppResult<()> {
    let failed = |error: String| AppError::new(ErrorCode::TrayShow, Cause::Unknown).details(error);
    let (sender, receiver) = std::sync::mpsc::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let tray = &handle.state::<AppState>().tray;
        let _ = sender.send(tray.update(&handle, wanted, labels));
    })
    .map_err(|error| failed(error.to_string()))?;
    receiver
        .recv()
        .map_err(|error| failed(error.to_string()))?
        .map_err(|error| failed(error.to_string()))
}
