//! Taking over games from other launchers.

use std::{collections::HashMap, path::PathBuf};

use serde::Serialize;
use tauri::ipc::Channel;

use super::{AppStateRef, artwork::delete_unused, guarded};
use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    library::{Library, PictureKind, Pictures},
    settings,
    sources::{self, Account, FoundGame, Request, Scan, SourceId},
    state::AppState,
};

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
    let current = known.map(|game| game.source_pictures).unwrap_or_default();
    let mut pictures = Pictures::default();
    for kind in PictureKind::ALL {
        let old = current.get(kind);
        let new = state
            .images()
            .refresh(
                found.pictures.get(kind).map(PathBuf::as_path),
                old.map(String::as_str),
                kind,
            )
            .unwrap_or_else(|error| {
                problems.push(error);
                old.cloned()
            });
        pictures.set(kind, new);
    }
    let saved = state.with_db(|db| {
        let library = Library::new(db);
        // The search for pictures can have filled a gap in the meantime.
        if let Some(game) = library.find(found.source, &found.source_id)? {
            for kind in PictureKind::ALL {
                if found.pictures.get(kind).is_none() {
                    pictures.set(kind, game.source_pictures.get(kind).cloned());
                }
            }
        }
        library.import(found, &pictures)
    });
    match &saved {
        Ok(game) => delete_unused(state, &current, &game.source_pictures),
        Err(_) => delete_unused(state, &pictures, &current),
    }
    saved.map(drop)
}
