//! Mods: installing, switching on and off, and their areas in the interface.

use std::{fs, path::PathBuf};

use tauri::AppHandle;

use super::{AppStateRef, folder_error, guarded, in_background, open_page};
use crate::{
    brand,
    errors::{AppError, AppResult, ErrorCode},
    mods::{self, Installed, Look, ModList, Permission, Place},
    platform,
};

#[tauri::command(async)]
pub fn list_mods(state: AppStateRef) -> ModList {
    state.mods.list()
}

#[tauri::command(async)]
pub fn mod_look(state: AppStateRef) -> Look {
    state.mods.look()
}

/// From a folder or a zip file. The mod stays off until the user has seen what it wants.
#[tauri::command]
pub async fn install_mod(app: AppHandle, path: PathBuf) -> AppResult<Installed> {
    let handle = app.clone();
    in_background(app, move |state| state.mods.install(&handle, &path)).await
}

#[tauri::command(async)]
pub fn enable_mod(
    app: AppHandle,
    state: AppStateRef,
    id: String,
    permissions: Vec<Permission>,
    script: bool,
) -> AppResult<()> {
    guarded(|| state.mods.enable(&app, &id, &permissions, script))
}

#[tauri::command(async)]
pub fn disable_mod(app: AppHandle, state: AppStateRef, id: String) -> AppResult<()> {
    guarded(|| state.mods.disable(&app, &id))
}

#[tauri::command(async)]
pub fn remove_mod(app: AppHandle, state: AppStateRef, folder: String) -> AppResult<()> {
    guarded(|| state.mods.remove(&app, &folder))
}

#[tauri::command(async)]
pub fn reload_mods(app: AppHandle, state: AppStateRef) -> AppResult<()> {
    guarded(|| {
        state.mods.watch(&app, true);
        state.mods.refresh(&app)
    })
}

#[tauri::command(async)]
pub fn set_safe_mode(app: AppHandle, state: AppStateRef, enabled: bool) -> AppResult<()> {
    guarded(|| state.mods.set_safe_mode(&app, enabled))
}

#[tauri::command(async)]
pub fn mods_ready(state: AppStateRef, finished: bool) {
    state.mods.drawn();
    if finished {
        state.mods.ready();
    }
}

#[tauri::command(async)]
pub fn open_mods_folder(app: AppHandle, state: AppStateRef) -> AppResult<()> {
    guarded(|| {
        state.mods.watch(&app, true);
        let folder = &state.mods.folder;
        fs::create_dir_all(folder)
            .map_err(|error| AppError::from_io(ErrorCode::FolderOpen, &error).path(folder))?;
        platform::open(folder.as_os_str()).map_err(|error| folder_error(folder, error))
    })
}

#[tauri::command(async)]
pub fn open_mod_guide() -> AppResult<()> {
    guarded(|| {
        open_page(&format!(
            "{}/blob/main/docs/MODDING.md",
            brand::REPOSITORY_URL
        ))
    })
}

/// Without a place, no page with areas is open. The areas themselves come as events.
#[tauri::command(async)]
pub fn show_mod_panels(
    state: AppStateRef,
    place: Option<Place>,
    game: Option<i64>,
) -> AppResult<()> {
    guarded(|| {
        let view = place
            .map(|place| state.with_db(|db| mods::view(db, place, game)))
            .transpose()?;
        state.mods.show(view);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn click_mod_button(state: AppStateRef, id: String, action: u32) {
    state.mods.click(&id, action);
}
