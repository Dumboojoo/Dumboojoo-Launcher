//! The quick start, the full-screen mode and going on in the background.

use std::sync::atomic::Ordering;

use tauri::{AppHandle, Manager, WebviewWindow};

use super::{AppStateRef, guarded};
use crate::{
    controller,
    errors::{AppError, AppResult, Cause, ErrorCode},
    menu, platform, quick, settings, shortcut, show_main_window,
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

/// Sent again whenever the language changes, too. Only macOS has such a menu.
#[tauri::command(async)]
pub fn set_menu_labels(app: AppHandle, labels: menu::Labels) -> AppResult<()> {
    guarded(|| {
        if !platform::HAS_MENU_BAR {
            return Ok(());
        }
        menu::show(&app, &labels)
            .map_err(|error| AppError::new(ErrorCode::Internal, Cause::Unknown).details(error))
    })
}

/// Everything was put away for an update that did not work.
pub fn show_again(app: &AppHandle) {
    let state = app.state::<AppState>();
    let shown = state
        .with_db(settings::load)
        .and_then(|settings| update_tray(app, settings.keep_running, None));
    if let Err(error) = shown {
        error.log();
    }
    show_main_window(app);
}

/// Windows would show the symbol of an app that has ended until the mouse is over it.
pub fn hide_tray(app: &AppHandle) {
    if let Err(error) = update_tray(app, false, None) {
        error.log();
    }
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
