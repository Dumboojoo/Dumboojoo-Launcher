//! The symbol next to the clock or in the menu bar. It only exists if the user wants
//! the app to go on running after its window was closed.

use std::sync::{Mutex, PoisonError};

use serde::Deserialize;
use tauri::{
    AppHandle,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

use crate::{brand, platform, quick, show_main_window};

const ID: &str = "main";
const OPEN: &str = "tray-open";
const QUICK: &str = "tray-quick";
const QUIT: &str = "tray-quit";

/// The words come from the language files, like all others.
#[derive(Debug, Clone, Deserialize)]
pub struct Labels {
    open: String,
    quick: String,
    quit: String,
}

#[derive(Default)]
pub struct Tray(Mutex<Option<Labels>>);

impl Tray {
    /// Shows the symbol, or gives it other words after the language was changed.
    /// Without words it can only be shown once the interface has sent some.
    pub fn update(
        &self,
        app: &AppHandle,
        wanted: bool,
        labels: Option<Labels>,
    ) -> tauri::Result<()> {
        let labels = {
            let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            if labels.is_some() {
                *known = labels;
            }
            known.clone()
        };
        match (labels, app.tray_by_id(ID)) {
            (Some(labels), Some(icon)) if wanted => icon.set_menu(Some(menu(app, &labels)?)),
            (Some(labels), None) if wanted && platform::has_tray() => create(app, &labels),
            (_, Some(_)) if !wanted => {
                app.remove_tray_by_id(ID);
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

/// Without a symbol there is no way back, so the window must not just disappear.
pub fn is_shown(app: &AppHandle) -> bool {
    app.tray_by_id(ID).is_some()
}

/// Registered once for the whole app. A symbol would leave its own behind when it goes.
pub fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        OPEN => show_main_window(app),
        QUICK => quick::show(app),
        QUIT => app.exit(0),
        _ => {}
    }
}

fn menu(app: &AppHandle, labels: &Labels) -> tauri::Result<Menu<tauri::Wry>> {
    let item = |id, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    Menu::with_items(
        app,
        &[
            &item(OPEN, &labels.open)?,
            &item(QUICK, &labels.quick)?,
            &PredefinedMenuItem::separator(app)?,
            &item(QUIT, &labels.quit)?,
        ],
    )
}

fn create(app: &AppHandle, labels: &Labels) -> tauri::Result<()> {
    let mut tray = TrayIconBuilder::with_id(ID)
        .tooltip(brand::APP_NAME)
        .menu(&menu(app, labels)?)
        .show_menu_on_left_click(!platform::TRAY_CLICK_OPENS)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
                && platform::TRAY_CLICK_OPENS
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app).map(drop)
}
