//! What is running, and up-to-date playtimes.

use tauri::AppHandle;

use super::{AppStateRef, guarded};
use crate::{
    errors::{AppError, AppResult},
    library::{Game, Library},
    playtime::Running,
    settings,
    sources::{self, SourceId},
};

#[tauri::command(async)]
pub fn running_games(state: AppStateRef) -> Vec<Running> {
    state.tracker.running()
}

#[tauri::command(async)]
pub fn stop_measuring(app: AppHandle, state: AppStateRef, id: i64) -> AppResult<()> {
    guarded(|| state.tracker.stop(&app, id))
}

/// Reads the playtimes Steam has counted since the import. Runs in the background,
/// so a problem is only written to the log file.
#[tauri::command(async)]
pub fn refresh_playtimes(state: AppStateRef) -> AppResult<Vec<Game>> {
    guarded(|| {
        let (has_games, account) = state.with_db(|db| {
            let games = Library::new(db).games()?;
            Ok((
                games.iter().any(|game| game.source == SourceId::Steam),
                settings::steam_account(db)?,
            ))
        })?;
        if !has_games {
            return Ok(Vec::new());
        }
        let stats = sources::source(SourceId::Steam)
            .stats(account.as_deref())
            .inspect_err(AppError::log)
            .unwrap_or_default();
        match stats {
            Some(stats) => {
                state.with_db(|db| Library::new(db).update_stats(SourceId::Steam, &stats))
            }
            None => Ok(Vec::new()),
        }
    })
}
