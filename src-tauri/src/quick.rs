//! Quick start: a small search window that a shortcut opens from anywhere.

use std::sync::{
    Mutex, PoisonError,
    atomic::{AtomicBool, Ordering},
};

use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::{MAIN_WINDOW, new_window};

pub const WINDOW: &str = "quick";
/// Starts the app or the running one with the search window. For systems where only
/// the desktop itself can set shortcuts.
pub const ARGUMENT: &str = "--quick";
const OPENED: &str = "quick-opened";
const WIDTH: f64 = 640.0;
const HEIGHT: f64 = 440.0;

/// Two presses in a row must not create two windows.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
/// Another program was in front, and gets the keyboard back afterwards.
static FROM_OUTSIDE: AtomicBool = AtomicBool::new(false);

pub fn show(app: &AppHandle) {
    in_background(app, open);
}

/// The shortcut closes the window again.
pub fn toggle(app: &AppHandle) {
    in_background(app, |app| match window(app) {
        Some(window) if window.is_visible()? => {
            hide(app);
            Ok(())
        }
        _ => open(app),
    });
}

/// Windows must not create a window from inside an event, and on Linux a shortcut must
/// not wait for the main thread. The lock is never taken on the main thread, because
/// the work waits for that one.
fn in_background(
    app: &AppHandle,
    work: impl FnOnce(&AppHandle) -> tauri::Result<()> + Send + 'static,
) {
    let app = app.clone();
    std::thread::spawn(move || {
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        if let Err(error) = work(&app) {
            log::error!("The quick start could not be opened: {error}");
        }
    });
}

pub fn hide(app: &AppHandle) {
    let Some(window) = window(app) else { return };
    // After a click somewhere else, that already has the keyboard.
    let give_back = cfg!(target_os = "macos")
        && FROM_OUTSIDE.load(Ordering::Relaxed)
        && window.is_focused().unwrap_or(false);
    if let Err(error) = window.hide() {
        log::warn!("The quick start could not be closed: {error}");
    }
    if give_back {
        activate_previous(app);
    }
}

/// macOS only activates the program from before if this one hides as a whole.
#[cfg(target_os = "macos")]
fn activate_previous(app: &AppHandle) {
    if let Err(error) = app.hide() {
        log::warn!("The other program could not be activated: {error}");
    }
}

#[cfg(not(target_os = "macos"))]
fn activate_previous(_app: &AppHandle) {}

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(WINDOW)
}

fn open(app: &AppHandle) -> tauri::Result<()> {
    let window = match window(app) {
        Some(window) => window,
        // Only created when it is needed for the first time, to save memory.
        None => new_window(app, WINDOW)
            .inner_size(WIDTH, HEIGHT)
            .resizable(false)
            .maximizable(false)
            .minimizable(false)
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .visible(false)
            .build()?,
    };
    let main_focused = app
        .get_webview_window(MAIN_WINDOW)
        .is_some_and(|main| main.is_focused().unwrap_or(false));
    FROM_OUTSIDE.store(!main_focused, Ordering::Relaxed);
    #[cfg(target_os = "macos")]
    app.show()?;
    window.center()?;
    window.show()?;
    window.set_focus()?;
    window.emit_to(WINDOW, OPENED, ())
}
