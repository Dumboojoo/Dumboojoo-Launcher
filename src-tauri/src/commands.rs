//! Everything the interface can ask for. Kept thin: the work is done elsewhere.

use std::{
    collections::HashMap,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
};

use serde::Serialize;
use tauri::{State, ipc::Channel};
use tauri_plugin_opener::reveal_item_in_dir;

use crate::{
    brand,
    errors::{AppError, AppResult, Cause, ErrorCode, redact},
    library::{
        Collection, Game, GameChanges, GameForm, Library,
        images::{ImageKind, ImageStore},
    },
    logging, platform,
    settings::{self, Settings},
    sources::{self, Account, FoundGame, LaunchPlan, Request, Scan, SourceId},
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
        Ok(_) => discard(&images, current, &changes),
        Err(_) => discard(&images, &changes, current),
    }
    saved
}

/// Deletes pictures that are in `unused` but not in `used`.
fn discard(images: &ImageStore, unused: &GameChanges, used: &GameChanges) {
    let used = [&used.cover_image, &used.hero_image];
    for name in [&unused.cover_image, &unused.hero_image] {
        if let Some(file) = name
            && !used.contains(&name)
        {
            images.delete(file);
        }
    }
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportCandidate {
    source_id: String,
    name: String,
    playtime_minutes: Option<u32>,
    /// Already in the library, so importing only updates it.
    known: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    games: Vec<ImportCandidate>,
    problems: Vec<AppError>,
    accounts: Vec<Account>,
    account: Option<String>,
}

/// Looks for installed games of another launcher. Changes nothing.
#[tauri::command(async)]
pub fn scan_source(
    state: AppStateRef,
    source: SourceId,
    account: Option<String>,
) -> AppResult<ImportPreview> {
    guarded(|| {
        let scan = scan(&state, source, account)?;
        scan.problems.iter().for_each(AppError::log);
        let games = state.with_db(|db| {
            let library = Library::new(db);
            scan.games
                .iter()
                .map(|game| {
                    Ok(ImportCandidate {
                        source_id: game.source_id.clone(),
                        name: game.name.clone(),
                        playtime_minutes: game.stats.map(|stats| stats.playtime_minutes),
                        known: library.find(source, &game.source_id)?.is_some(),
                    })
                })
                .collect()
        })?;
        Ok(ImportPreview {
            games,
            problems: scan.problems,
            accounts: scan.accounts,
            account: scan.account,
        })
    })
}

fn scan(state: &AppState, source: SourceId, account: Option<String>) -> AppResult<Scan> {
    let account = match account {
        Some(account) => Some(account),
        None => state.with_db(settings::steam_account)?,
    };
    sources::source(source).discover(&Request {
        account: account.as_deref(),
        ..Request::default()
    })
}

#[derive(Clone, Serialize)]
pub struct ImportProgress {
    done: usize,
    total: usize,
}

#[derive(Serialize)]
pub struct ImportProblem {
    game: String,
    error: AppError,
}

#[derive(Serialize)]
pub struct ImportReport {
    imported: usize,
    problems: Vec<ImportProblem>,
}

/// Imports the chosen games one by one. If one fails, the others continue.
#[tauri::command(async)]
pub fn import_games(
    state: AppStateRef,
    source: SourceId,
    account: Option<String>,
    // Ids with the names from the list, for games that are gone by now.
    mut chosen: HashMap<String, String>,
    on_progress: Channel<ImportProgress>,
) -> AppResult<ImportReport> {
    guarded(|| {
        let scan = scan(&state, source, account)?;
        if source == SourceId::Steam
            && let Some(account) = &scan.account
        {
            state.with_db(|db| settings::set_steam_account(db, account))?;
        }
        let games: Vec<FoundGame> = scan
            .games
            .into_iter()
            .filter(|game| chosen.remove(&game.source_id).is_some())
            .collect();

        let mut report = ImportReport {
            imported: 0,
            problems: Vec::new(),
        };
        if !chosen.is_empty() {
            report
                .problems
                .extend(scan.problems.into_iter().map(|error| ImportProblem {
                    game: String::new(),
                    error,
                }));
        }
        for name in chosen.into_values() {
            let error = AppError::new(ErrorCode::GameImport, Cause::GameVanished)
                .with("game", &name)
                .with("launcher", source.launcher());
            error.log();
            report.problems.push(ImportProblem { game: name, error });
        }
        for (index, game) in games.iter().enumerate() {
            // Only fails if the window is gone, and then nobody needs it.
            let _ = on_progress.send(ImportProgress {
                done: index,
                total: games.len(),
            });
            let mut problems = Vec::new();
            match import_game(&state, game, &mut problems) {
                Ok(()) => report.imported += 1,
                Err(error) => problems.push(error),
            }
            report.problems.extend(problems.into_iter().map(|error| {
                error.log();
                ImportProblem {
                    game: game.name.clone(),
                    error,
                }
            }));
        }
        Ok(report)
    })
}

/// A broken picture is reported, but the game is imported without it.
fn import_game(state: &AppState, found: &FoundGame, problems: &mut Vec<AppError>) -> AppResult<()> {
    let known = state.with_db(|db| Library::new(db).find(found.source, &found.source_id))?;
    let current = known.map_or_else(GameChanges::default, |game| GameChanges {
        cover_image: game.source_cover,
        hero_image: game.source_hero,
    });
    let images = state.images();
    let mut refresh = |picture: &Option<PathBuf>, current: &Option<String>, kind: ImageKind| {
        images
            .refresh(picture.as_deref(), current.as_deref(), kind)
            .unwrap_or_else(|error| {
                problems.push(error);
                current.clone()
            })
    };
    let pictures = GameChanges {
        cover_image: refresh(&found.cover, &current.cover_image, ImageKind::Cover),
        hero_image: refresh(&found.hero, &current.hero_image, ImageKind::Hero),
    };
    let saved = state.with_db(|db| Library::new(db).import(found, &pictures));
    match &saved {
        Ok(_) => discard(&images, &current, &pictures),
        Err(_) => discard(&images, &pictures, &current),
    }
    saved.map(drop)
}

#[tauri::command(async)]
pub fn remove_game(state: AppStateRef, id: i64) -> AppResult<()> {
    guarded(|| {
        let game = state.with_db(|db| Library::new(db).remove(id))?;
        for image in [
            game.cover_image,
            game.hero_image,
            game.source_cover,
            game.source_hero,
        ]
        .into_iter()
        .flatten()
        {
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
            LaunchPlan::Link(link) => platform::open_link(&link).map_err(|error| {
                AppError::new(ErrorCode::GameLaunchLink, error.cause)
                    .with("game", &game.name)
                    .with("launcher", game.source.launcher())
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
