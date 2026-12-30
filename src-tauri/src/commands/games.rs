//! The library: games, starting them, and collections.

use std::{
    path::{Path, PathBuf},
    sync::TryLockError,
};

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_opener::reveal_item_in_dir;

use super::{
    AppStateRef,
    artwork::{Artwork, delete_pictures, save_with_pictures},
    folder_error, guarded,
};
use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    library::{Collection, Game, GameForm, Library, PictureKind, now},
    platform,
    sources::{self, Achievements, FoundGame, LaunchPlan, Request, SourceId},
};

#[tauri::command(async)]
pub fn list_games(state: AppStateRef) -> AppResult<Vec<Game>> {
    guarded(|| state.with_db(|db| Library::new(db).games()))
}

/// Checks which games lost their files and returns the ids of those.
#[tauri::command(async)]
pub fn check_game_files(state: AppStateRef) -> AppResult<Vec<i64>> {
    guarded(|| {
        let games = state.with_db(|db| Library::new(db).games())?;
        // Slow drives must not keep the database locked.
        let checked: Vec<(Game, bool, Option<PathBuf>)> = games
            .into_iter()
            .map(|game| {
                let source = sources::source(game.source);
                let missing = !source.is_present(&game);
                let stored = game.install_dir.as_deref().map(platform::path_key);
                // The old folder can still be there, with files that were left behind.
                let folder = (!missing)
                    .then(|| source.folder_now(&game))
                    .flatten()
                    .filter(|folder| stored != Some(platform::path_key(folder)));
                (game, missing, folder)
            })
            .collect();
        state.with_db(|db| {
            let library = Library::new(db);
            for (game, missing, folder) in &checked {
                if game.missing != *missing {
                    library.set_missing_at(game, *missing)?;
                }
                if let Some(folder) = folder {
                    library.set_moved(game, folder)?;
                }
            }
            let games = library.games()?;
            Ok(games
                .iter()
                .filter(|game| game.missing)
                .map(|game| game.id)
                .collect())
        })
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameFileSuggestion {
    path: PathBuf,
    name: String,
    install_dir: Option<PathBuf>,
}

/// Fails if the file cannot be used or is already in the library.
#[tauri::command(async)]
pub fn inspect_game_file(state: AppStateRef, path: PathBuf) -> AppResult<GameFileSuggestion> {
    guarded(|| {
        let found = find_manual(&path)?;
        state.with_db(|db| Library::new(db).ensure_new(&found, None))?;
        Ok(GameFileSuggestion {
            path,
            name: found.name,
            install_dir: found.install_dir,
        })
    })
}

#[tauri::command(async)]
pub fn add_game(state: AppStateRef, path: PathBuf, form: GameForm) -> AppResult<Game> {
    guarded(|| {
        let found = find_manual(&path)?;
        // Checked before any picture is copied.
        state.with_db(|db| Library::new(db).ensure_new(&found, None))?;
        save_with_pictures(&state, &form, Artwork::default(), |artwork| {
            state.with_db(|db| Library::new(db).add(&found, &form, &artwork.own))
        })
    })
}

#[tauri::command(async)]
pub fn update_game(state: AppStateRef, id: i64, form: GameForm) -> AppResult<Game> {
    guarded(|| {
        let game = state.with_db(|db| Library::new(db).game(id))?;
        save_with_pictures(&state, &form, Artwork::of(&game), |artwork| {
            state.with_db(|db| {
                let library = Library::new(db);
                // The search for pictures can have found some in the meantime.
                let mut source = library.game(id)?.source_pictures;
                for kind in PictureKind::ALL {
                    if artwork.source.get(kind).is_none()
                        && game.source_pictures.get(kind).is_some()
                    {
                        source.set(kind, None);
                    }
                }
                library.update(id, &form, &artwork.own, &source)
            })
        })
    })
}

#[tauri::command(async)]
pub fn relocate_game(state: AppStateRef, id: i64, path: PathBuf) -> AppResult<Game> {
    guarded(|| {
        let found = find_manual(&path)?;
        state.with_db(|db| Library::new(db).relocate(id, &found))
    })
}

fn find_manual(path: &Path) -> AppResult<FoundGame> {
    sources::source(SourceId::Manual)
        .discover(&Request {
            file: Some(path),
            ..Request::default()
        })?
        .games
        .into_iter()
        .next()
        .ok_or_else(|| AppError::new(ErrorCode::GameFileInvalid, Cause::WrongFileType).path(path))
}

#[tauri::command(async)]
pub fn remove_game(app: AppHandle, state: AppStateRef, id: i64) -> AppResult<()> {
    guarded(|| {
        let game = state.with_db(|db| Library::new(db).remove(id))?;
        state.tracker.forget(&app, id);
        delete_pictures(
            &state,
            game.pictures.iter().chain(game.source_pictures.iter()),
        );
        Ok(())
    })
}

/// `None` if the source keeps nothing reliable about this game.
#[tauri::command(async)]
pub fn game_achievements(
    state: AppStateRef,
    id: i64,
    language: String,
) -> AppResult<Option<Achievements>> {
    guarded(|| {
        let (game, account) = state.with_db(|db| {
            Ok((
                Library::new(db).game(id)?,
                crate::settings::steam_account(db)?,
            ))
        })?;
        sources::source(game.source).achievements(&game, account.as_deref(), &language)
    })
}

#[tauri::command(async)]
pub fn set_favorite(state: AppStateRef, id: i64, favorite: bool) -> AppResult<()> {
    guarded(|| state.with_db(|db| Library::new(db).set_favorite(id, favorite)))
}

#[tauri::command(async)]
pub fn launch_game(state: AppStateRef, id: i64) -> AppResult<Game> {
    guarded(|| {
        // While the library is replaced, the number would mean another game.
        let launches = state.launches.try_read();
        if matches!(launches, Err(TryLockError::WouldBlock)) {
            return Err(AppError::new(ErrorCode::LaunchPaused, Cause::StillWorking));
        }
        let game = state.with_db(|db| Library::new(db).game(id))?;
        if state.tracker.is_playing(id) {
            return Err(
                AppError::new(ErrorCode::GameAlreadyRunning, Cause::SelfExplanatory)
                    .with("game", &game.name),
            );
        }
        let source = sources::source(game.source);
        let plan = source.launch_plan(&game).inspect_err(|_| {
            let missing = !source.is_present(&game);
            // The launch error matters more to the user than a failed note about it.
            let _ = state.with_db(|db| Library::new(db).set_missing(id, missing));
        })?;
        let started_at = now();
        state.controllers.game_starts();
        let started = match plan {
            LaunchPlan::Program(program) => platform::start(&program).map_err(|error| {
                AppError::new(ErrorCode::GameLaunch, error.cause)
                    .with("game", &game.name)
                    .path(&program.file)
                    .details(error.details)
            }),
            LaunchPlan::Link(link) => platform::open_link(&link).map(|()| None).map_err(|error| {
                AppError::new(ErrorCode::GameLaunchLink, error.cause)
                    .with("game", &game.name)
                    .with("launcher", game.source.launcher())
                    .details(error.details)
            }),
        };
        let process = started.inspect_err(|_| state.controllers.start_failed())?;
        let games = state.with_db(|db| Library::new(db).games())?;
        state.tracker.expect(&game, &games, started_at, process);
        state.with_db(|db| Library::new(db).mark_played(id))
    })
}

#[tauri::command(async)]
pub fn open_game_folder(state: AppStateRef, id: i64) -> AppResult<()> {
    guarded(|| {
        let game = state.with_db(|db| Library::new(db).game(id))?;
        // On macOS a game file is a folder that must not be opened itself.
        let is_bundle = game.exec_path.is_some();
        let Some(target) = game.exec_path.or(game.install_dir) else {
            return Err(AppError::new(ErrorCode::FolderOpen, Cause::Unknown));
        };
        if !target.exists() {
            return Err(
                AppError::new(ErrorCode::FolderOpen, Cause::for_missing_path(&target))
                    .path(&target),
            );
        }
        if target.is_file() || is_bundle {
            reveal_item_in_dir(&target).map_err(|error| folder_error(&target, error))
        } else {
            platform::open(target.as_os_str()).map_err(|error| folder_error(&target, error))
        }
    })
}

#[tauri::command(async)]
pub fn list_collections(state: AppStateRef) -> AppResult<Vec<Collection>> {
    guarded(|| state.with_db(|db| Library::new(db).collections()))
}

#[tauri::command(async)]
pub fn create_collection(state: AppStateRef, name: String) -> AppResult<Collection> {
    guarded(|| state.with_db(|db| Library::new(db).create_collection(&name)))
}

#[tauri::command(async)]
pub fn rename_collection(state: AppStateRef, id: i64, name: String) -> AppResult<Collection> {
    guarded(|| state.with_db(|db| Library::new(db).rename_collection(id, &name)))
}

#[tauri::command(async)]
pub fn delete_collection(state: AppStateRef, id: i64) -> AppResult<()> {
    guarded(|| state.with_db(|db| Library::new(db).delete_collection(id)))
}

#[tauri::command(async)]
pub fn set_game_collections(state: AppStateRef, id: i64, collections: Vec<i64>) -> AppResult<()> {
    guarded(|| state.with_db(|db| Library::new(db).set_game_collections(id, &collections)))
}
