//! Saving the library in a file and reading it again.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, TryLockError},
};

use tauri::AppHandle;

use super::{folder_error, guarded, in_background};
use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    platform,
    state::AppState,
    transfer::{self, About, Prepared},
};

#[tauri::command]
pub async fn export_library(app: AppHandle, path: PathBuf) -> AppResult<About> {
    in_background(app, move |state| export(state, &path)).await
}

fn export(state: &AppState, target: &Path) -> AppResult<About> {
    transfer::export(
        &state.data_dir,
        &state.images(),
        |work| state.with_db(work),
        target,
    )
}

#[tauri::command]
pub async fn inspect_backup(app: AppHandle, path: PathBuf) -> AppResult<About> {
    in_background(app, move |_| transfer::inspect(&path)).await
}

/// Replaces the library. The old one is saved first.
#[tauri::command]
pub async fn import_library(app: AppHandle, path: PathBuf) -> AppResult<()> {
    in_background(app, move |state| {
        let refused = |cause| AppError::new(ErrorCode::BackupImport, cause);
        if !state.tracker.is_idle() {
            return Err(refused(Cause::GameRunning));
        }
        // Both work with the numbers of games, which mean something else afterwards.
        let _pictures = turn(&state.artwork_search)?;
        let _sizes = turn(&state.measuring)?;

        let prepared = transfer::prepare(&state.data_dir, &path)?;
        let backups = state.data_dir.join("backups");
        fs::create_dir_all(&backups)
            .map_err(|error| AppError::from_io(ErrorCode::BackupImport, &error).path(&backups))?;
        let replaced = transfer::place_for_replaced(&backups);
        export(state, &replaced)?;
        if let Err(error) = replace(state, prepared) {
            // The library is still there, so nobody needs the copy.
            let _ = fs::remove_file(&replaced);
            return Err(error);
        }
        transfer::remove_old(&backups);
        log::info!("Library replaced by a backup");
        Ok(())
    })
    .await
}

/// Asks again whether a game runs, because everything before takes its time.
fn replace(state: &AppState, prepared: Prepared) -> AppResult<()> {
    let running = || AppError::new(ErrorCode::BackupImport, Cause::GameRunning);
    let _launches = match state.launches.try_write() {
        Ok(launches) => launches,
        Err(TryLockError::Poisoned(broken)) => broken.into_inner(),
        Err(TryLockError::WouldBlock) => return Err(running()),
    };
    state
        .tracker
        .while_idle(|| state.with_db(|db| prepared.apply(db, &state.images())))
        .unwrap_or_else(|| Err(running()))
}

fn turn(work: &Mutex<()>) -> AppResult<MutexGuard<'_, ()>> {
    match work.try_lock() {
        Ok(turn) => Ok(turn),
        Err(TryLockError::Poisoned(broken)) => Ok(broken.into_inner()),
        Err(TryLockError::WouldBlock) => {
            Err(AppError::new(ErrorCode::BackupImport, Cause::StillWorking))
        }
    }
}

/// Where the libraries are that were replaced.
#[tauri::command(async)]
pub fn open_backups_folder(state: super::AppStateRef) -> AppResult<()> {
    guarded(|| {
        let folder = state.data_dir.join("backups");
        fs::create_dir_all(&folder).map_err(|error| folder_error(&folder, error))?;
        platform::open(folder.as_os_str()).map_err(|error| folder_error(&folder, error))
    })
}
