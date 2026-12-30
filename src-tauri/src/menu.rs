//! The menu bar of macOS. Without one of its own, the app would show an English one.
//! Only used there, but it can be built everywhere, so that mistakes show up early.

use serde::Deserialize;
use tauri::{
    AppHandle,
    menu::{AboutMetadata, Menu, PredefinedMenuItem as Item, Submenu},
};

use crate::brand;

/// The words come from the language files, like all others.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Labels {
    about: String,
    services: String,
    hide: String,
    hide_others: String,
    show_all: String,
    quit: String,
    edit: String,
    undo: String,
    redo: String,
    cut: String,
    copy: String,
    paste: String,
    select_all: String,
    window: String,
    minimize: String,
    zoom: String,
    fullscreen: String,
    close: String,
}

/// Without the entries for editing, copying with the keyboard would not work on macOS.
pub fn show(app: &AppHandle, words: &Labels) -> tauri::Result<()> {
    let line = || Item::separator(app);
    let about = AboutMetadata {
        name: Some(brand::APP_NAME.into()),
        version: Some(app.package_info().version.to_string()),
        ..AboutMetadata::default()
    };
    let main = Submenu::with_items(
        app,
        brand::APP_NAME,
        true,
        &[
            &Item::about(app, Some(&words.about), Some(about))?,
            &line()?,
            &Item::services(app, Some(&words.services))?,
            &line()?,
            &Item::hide(app, Some(&words.hide))?,
            &Item::hide_others(app, Some(&words.hide_others))?,
            &Item::show_all(app, Some(&words.show_all))?,
            &line()?,
            &Item::quit(app, Some(&words.quit))?,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        &words.edit,
        true,
        &[
            &Item::undo(app, Some(&words.undo))?,
            &Item::redo(app, Some(&words.redo))?,
            &line()?,
            &Item::cut(app, Some(&words.cut))?,
            &Item::copy(app, Some(&words.copy))?,
            &Item::paste(app, Some(&words.paste))?,
            &Item::select_all(app, Some(&words.select_all))?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        &words.window,
        true,
        &[
            &Item::minimize(app, Some(&words.minimize))?,
            &Item::maximize(app, Some(&words.zoom))?,
            &Item::fullscreen(app, Some(&words.fullscreen))?,
            &line()?,
            &Item::close_window(app, Some(&words.close))?,
        ],
    )?;
    app.set_menu(Menu::with_items(app, &[&main, &edit, &window])?)
        .map(drop)
}
