//! Everything the interface can ask for. Kept thin: the work is done elsewhere.

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
};

use serde::Serialize;
use tauri::State;
use tauri_plugin_opener::reveal_item_in_dir;

use crate::{
    brand,
    errors::{AppError, AppResult, Cause, ErrorCode, redact},
    library::{Collection, Game, GameChanges, GameForm, Library, images::ImageKind},
    logging, platform,
    settings::{self, Settings},
    sources::{self, FoundGame, LaunchPlan, SourceId},
    state::AppState,
};

type AppStateRef<'a> = State<'a, AppState>;

/// Logs every error, and turns a bug into an error message instead of a crash.
fn guarded<T>(work: impl FnOnce() -> AppResult<T>) -> AppResult<T> {
    catch_unwind(AssertUnwindSafe(work))
        .unwrap_or_else(|_| Err(AppError::new(ErrorCode::Internal, Cause::Unknown)))
        .inspect_err(AppError::log)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    name: &'static str,
    author: &'static str,
    version: String,
    repository_url: &'static str,
    platform: &'static str,
    can_run_as_admin: bool,
    can_set_working_dir: bool,
    game_file_extensions: &'static [&'static str],
}

#[tauri::command]
pub fn app_info(app: tauri::AppHandle) -> AppInfo {
    AppInfo {
        name: brand::APP_NAME,
        author: brand::AUTHOR,
        version: app.package_info().version.to_string(),
        repository_url: brand::REPOSITORY_URL,
        platform: platform::NAME,
        can_run_as_admin: platform::CAN_RUN_AS_ADMIN,
        can_set_working_dir: platform::CAN_SET_WORKING_DIR,
        game_file_extensions: platform::GAME_FILE_EXTENSIONS,
    }
}

/// Opens the database, so that a problem is known before anything is shown.
#[tauri::command(async)]
pub fn startup_check(state: AppStateRef) -> AppResult<()> {
    guarded(|| state.with_db(|_| Ok(())))
}

#[tauri::command(async)]
pub fn get_settings(state: AppStateRef) -> AppResult<Settings> {
    guarded(|| state.with_db(settings::load))
}

#[tauri::command(async)]
pub fn set_language(state: AppStateRef, language: String) -> AppResult<()> {
    guarded(|| state.with_db(|db| settings::set_language(db, &language)))
}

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
        let checked: Vec<(Game, bool)> = games
            .into_iter()
            .map(|game| {
                let missing = !sources::source(game.source).is_present(&game);
                (game, missing)
            })
            .collect();
        state.with_db(|db| {
            let library = Library::new(db);
            for (game, missing) in &checked {
                if game.missing != *missing {
                    library.set_missing_at(game, *missing)?;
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
        save_with_images(&state, &form, &GameChanges::default(), |changes| {
            state.with_db(|db| Library::new(db).add(&found, &form, changes))
        })
    })
}

#[tauri::command(async)]
pub fn update_game(state: AppStateRef, id: i64, form: GameForm) -> AppResult<Game> {
    guarded(|| {
        let game = state.with_db(|db| Library::new(db).game(id))?;
        let current = GameChanges {
            cover_image: game.cover_image,
            hero_image: game.hero_image,
        };
        save_with_images(&state, &form, &current, |changes| {
            state.with_db(|db| Library::new(db).update(id, &form, changes))
        })
    })
}

/// Copies new pictures, saves the game, then deletes whatever is no longer used.
/// If saving fails, the new copies are removed and the old ones stay.
fn save_with_images(
    state: &AppState,
    form: &GameForm,
    current: &GameChanges,
    save: impl FnOnce(&GameChanges) -> AppResult<Game>,
) -> AppResult<Game> {
    let images = state.images();
    let discard = |unused: &GameChanges, used: &GameChanges| {
        let used = [&used.cover_image, &used.hero_image];
        for name in [&unused.cover_image, &unused.hero_image] {
            if let Some(file) = name
                && !used.contains(&name)
            {
                images.delete(file);
            }
        }
    };

    let mut changes = GameChanges {
        cover_image: images.apply(
            &form.cover,
            current.cover_image.as_deref(),
            ImageKind::Cover,
        )?,
        hero_image: None,
    };
    let saved = images
        .apply(&form.hero, current.hero_image.as_deref(), ImageKind::Hero)
        .and_then(|hero| {
            changes.hero_image = hero;
            save(&changes)
        });
    match &saved {
        Ok(_) => discard(current, &changes),
        Err(_) => discard(&changes, current),
    }
    saved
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
        .discover(Some(path))?
        .into_iter()
        .next()
        .ok_or_else(|| AppError::new(ErrorCode::GameFileInvalid, Cause::WrongFileType).path(path))
}

#[tauri::command(async)]
pub fn remove_game(state: AppStateRef, id: i64) -> AppResult<()> {
    guarded(|| {
        let game = state.with_db(|db| Library::new(db).remove(id))?;
        for image in [game.cover_image, game.hero_image].into_iter().flatten() {
            state.images().delete(&image);
        }
        Ok(())
    })
}

#[tauri::command(async)]
pub fn set_favorite(state: AppStateRef, id: i64, favorite: bool) -> AppResult<()> {
    guarded(|| state.with_db(|db| Library::new(db).set_favorite(id, favorite)))
}

#[tauri::command(async)]
pub fn launch_game(state: AppStateRef, id: i64) -> AppResult<Game> {
    guarded(|| {
        let game = state.with_db(|db| Library::new(db).game(id))?;
        let source = sources::source(game.source);
        let plan = source.launch_plan(&game).inspect_err(|_| {
            let missing = !source.is_present(&game);
            // The launch error matters more to the user than a failed note about it.
            let _ = state.with_db(|db| Library::new(db).set_missing(id, missing));
        })?;
        match plan {
            LaunchPlan::Program(program) => platform::start(&program).map_err(|error| {
                AppError::new(ErrorCode::GameLaunch, error.cause)
                    .with("game", &game.name)
                    .path(&program.file)
                    .details(error.details)
            })?,
        }
        state.with_db(|db| Library::new(db).mark_played(id))
    })
}

#[tauri::command(async)]
pub fn open_game_folder(state: AppStateRef, id: i64) -> AppResult<()> {
    guarded(|| {
        let game = state.with_db(|db| Library::new(db).game(id))?;
        let Some(target) = game.exec_path.or(game.install_dir) else {
            return Err(AppError::new(ErrorCode::FolderOpen, Cause::Unknown));
        };
        if !target.exists() {
            return Err(
                AppError::new(ErrorCode::FolderOpen, Cause::for_missing_path(&target))
                    .path(&target),
            );
        }
        reveal_item_in_dir(&target).map_err(|error| folder_error(&target, error))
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

#[tauri::command(async)]
pub fn open_log_file(state: AppStateRef) -> AppResult<()> {
    guarded(|| {
        let file = state.log_dir.join(logging::FILE_NAME);
        platform::open(file.as_os_str()).map_err(|error| folder_error(&file, error))
    })
}

#[tauri::command(async)]
pub fn open_data_folder(state: AppStateRef) -> AppResult<()> {
    guarded(|| {
        let folder = &state.data_dir;
        platform::open(folder.as_os_str()).map_err(|error| folder_error(folder, error))
    })
}

fn folder_error(path: &Path, error: impl ToString) -> AppError {
    AppError::new(ErrorCode::FolderOpen, Cause::Unknown)
        .path(path)
        .details(error)
}

/// Takes no address from the interface, so nothing else can be opened with it.
#[tauri::command(async)]
pub fn open_repository() -> AppResult<()> {
    guarded(|| {
        platform::open(brand::REPOSITORY_URL.as_ref()).map_err(|error| {
            AppError::new(ErrorCode::LinkOpen, Cause::Unknown)
                .with("url", brand::REPOSITORY_URL)
                .details(error)
        })
    })
}

#[tauri::command(async)]
pub fn report_frontend_error(message: String) {
    let short: String = message.chars().take(2000).collect();
    log::error!("Interface: {}", redact(&short));
}
