//! How much space games take up.

use std::{
    path::{Path, PathBuf},
    sync::TryLockError,
};

use serde::Serialize;
use tauri::{AppHandle, ipc::Channel};

use super::{AppStateRef, guarded, in_background};
use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    library::{Game, Library, now},
    platform,
    sources::{self, SourceId},
    state::AppState,
    storage::{self, Drive},
};

/// Until then a stored size is good enough.
const FRESH_SECONDS: i64 = 24 * 60 * 60;

/// The drives with games on them, and how much space those take up.
#[tauri::command(async)]
pub fn list_drives(state: AppStateRef) -> AppResult<Vec<Drive>> {
    guarded(|| {
        let games = state.with_db(|db| Library::new(db).games())?;
        let all = storage::drives();
        let mounts = platform::mounts();
        let located: Vec<(&Game, &Path, usize)> = games
            .iter()
            .filter(|game| !game.missing)
            .filter_map(|game| {
                let folder = location(game)?;
                Some((game, folder, storage::drive_of(&all, &mounts, folder)?))
            })
            .collect();
        let mut drives = Vec::new();
        for (index, mut drive) in all.iter().cloned().enumerate() {
            let here = || located.iter().filter(|(_, _, found)| *found == index);
            if here().next().is_none() {
                continue;
            }
            let sizes: Vec<(String, i64)> = here()
                .filter_map(|(game, folder, _)| {
                    Some((platform::path_key(folder), game.size_bytes?))
                })
                .collect();
            drive.games = storage::sum_distinct(&sizes);
            drives.push(drive);
        }
        Ok(drives)
    })
}

/// Where the game is, even if its folder was not confirmed yet.
fn location(game: &Game) -> Option<&Path> {
    game.size_folder
        .as_deref()
        .or(game.install_dir.as_deref())
        .or(game.exec_path.as_deref())
}

/// What may be measured. The folder of a single game has to be confirmed first.
fn measurable(game: &Game) -> Option<&Path> {
    match game.source {
        SourceId::Manual => game.size_folder.as_deref(),
        SourceId::Steam | SourceId::Epic => game.install_dir.as_deref(),
    }
}

#[derive(Clone, Serialize)]
pub struct Measured {
    done: usize,
    total: usize,
    game: Option<Game>,
}

#[derive(Serialize)]
pub struct SizeProblem {
    #[serde(rename = "gameId")]
    game_id: i64,
    error: AppError,
}

/// Measures all games whose size is unknown or old, one after the other. A game
/// that cannot be measured is reported, the others continue.
#[tauri::command]
pub async fn measure_sizes(
    app: AppHandle,
    again: bool,
    on_progress: Channel<Measured>,
) -> AppResult<Vec<SizeProblem>> {
    in_background(app, move |state| {
        let _turn = match state.measuring.try_lock() {
            Ok(turn) => turn,
            Err(TryLockError::Poisoned(turn)) => turn.into_inner(),
            Err(TryLockError::WouldBlock) => return Ok(Vec::new()),
        };
        let start = now();
        let games: Vec<Game> = state
            .with_db(|db| Library::new(db).games())?
            .into_iter()
            .filter(|game| !game.missing && measurable(game).is_some())
            .filter(|game| {
                again
                    || !game
                        .size_measured_at
                        .is_some_and(|at| (0..FRESH_SECONDS).contains(&(start - at)))
            })
            .collect();
        let mut problems = Vec::new();
        for (index, game) in games.iter().enumerate() {
            let measured = measure(state, game).unwrap_or_else(|error| {
                error.log();
                problems.push(SizeProblem {
                    game_id: game.id,
                    error,
                });
                None
            });
            // Fails if the window is gone, and then nobody needs the rest.
            let progress = Measured {
                done: index + 1,
                total: games.len(),
                game: measured,
            };
            if on_progress.send(progress).is_err() {
                break;
            }
        }
        Ok(problems)
    })
    .await
}

#[tauri::command]
pub async fn measure_size(app: AppHandle, id: i64) -> AppResult<Game> {
    in_background(app, move |state| {
        let game = state.with_db(|db| Library::new(db).game(id))?;
        match measure(state, &game)? {
            Some(game) => Ok(game),
            None => state.with_db(|db| Library::new(db).game(id)),
        }
    })
    .await
}

/// `None` if the game was removed or moved in the meantime.
fn measure(state: &AppState, game: &Game) -> AppResult<Option<Game>> {
    let Some(folder) = measurable(game) else {
        return Ok(None);
    };
    // Can take a while, so the database is not locked meanwhile.
    let size = storage::measure(folder).map_err(|error| {
        let cause = match Cause::from_io(&error) {
            Cause::FileNotFound => Cause::for_missing_folder(folder),
            other => other,
        };
        AppError::new(ErrorCode::SizeMeasure, cause)
            .with("game", &game.name)
            .path(folder)
            .details(error)
    })?;
    state.with_db(|db| Library::new(db).set_size(game, size, now()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderCheck {
    folder: PathBuf,
    /// `None` if the folder can be used.
    problem: Option<AppError>,
    /// Other games of the library in the same folder.
    others: Vec<String>,
}

/// Tells whether a folder can belong to a single game. Without a folder it is the
/// one the game was added from.
#[tauri::command(async)]
pub fn check_size_folder(
    state: AppStateRef,
    id: i64,
    folder: Option<PathBuf>,
) -> AppResult<FolderCheck> {
    guarded(|| {
        let games = state.with_db(|db| Library::new(db).games())?;
        let game = games
            .iter()
            .find(|game| game.id == id)
            .ok_or_else(|| AppError::new(ErrorCode::GameNotFound, Cause::SelfExplanatory))?;
        let file = game.exec_path.clone().unwrap_or_default();
        let folder = folder
            .or_else(|| game.size_folder.clone())
            .or_else(|| game.install_dir.clone())
            .unwrap_or_else(|| file.clone());
        let key = platform::path_key(&folder);
        let others = games
            .iter()
            .filter(|other| other.id != id)
            .filter(|other| {
                location(other)
                    .is_some_and(|place| Path::new(&platform::path_key(place)).starts_with(&key))
            })
            .map(|other| other.name.clone())
            .collect();
        Ok(FolderCheck {
            problem: storage::check_folder(&folder, &file).err(),
            folder,
            others,
        })
    })
}

#[tauri::command(async)]
pub fn set_size_folder(state: AppStateRef, id: i64, folder: PathBuf) -> AppResult<Game> {
    guarded(|| {
        let game = state.with_db(|db| Library::new(db).game(id))?;
        let file = game.exec_path.clone().unwrap_or_default();
        storage::check_folder(&folder, &file).map_err(|error| error.with("game", &game.name))?;
        state.with_db(|db| Library::new(db).set_size_folder(id, &folder))
    })
}

/// Opens Steam or Epic, where the user can uninstall the game.
#[tauri::command(async)]
pub fn open_in_launcher(state: AppStateRef, id: i64) -> AppResult<()> {
    guarded(|| {
        let game = state.with_db(|db| Library::new(db).game(id))?;
        let failed = |cause: Cause| {
            AppError::new(ErrorCode::LauncherOpen, cause).with("launcher", game.source.launcher())
        };
        let link = sources::source(game.source)
            .manage_link(&game)
            .ok_or_else(|| failed(Cause::Unknown))?;
        platform::open_link(&link).map_err(|error| failed(error.cause).details(error.details))
    })
}
