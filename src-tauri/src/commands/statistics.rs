//! What was played when, and goals.

use chrono::Local;

use super::{AppStateRef, guarded};
use crate::{
    errors::AppResult,
    history::{History, Statistics, YearReview},
    library::{GoalBook, GoalForm, Library, now},
    state::AppState,
};

fn history(state: &AppState) -> AppResult<History<Local>> {
    let sessions = state.with_db(|db| Library::new(db).sessions())?;
    Ok(History::new(sessions, Local))
}

#[tauri::command(async)]
pub fn statistics(state: AppStateRef) -> AppResult<Statistics> {
    guarded(|| Ok(history(&state)?.statistics(Local::now().date_naive())))
}

#[tauri::command(async)]
pub fn year_review(state: AppStateRef, year: i32) -> AppResult<YearReview> {
    guarded(|| Ok(history(&state)?.year(year)))
}

/// Every goal with its progress. Stores what was reached and tells it once.
#[tauri::command(async)]
pub fn goal_book(state: AppStateRef) -> AppResult<GoalBook> {
    guarded(|| {
        let history = history(&state)?;
        state.with_db(|db| Library::new(db).goal_book(&history, now()))
    })
}

#[tauri::command(async)]
pub fn add_goal(state: AppStateRef, game: i64, form: GoalForm) -> AppResult<()> {
    guarded(|| state.with_db(|db| Library::new(db).add_goal(game, &form, now())))
}

#[tauri::command(async)]
pub fn update_goal(state: AppStateRef, id: i64, form: GoalForm) -> AppResult<()> {
    guarded(|| state.with_db(|db| Library::new(db).update_goal(id, &form)))
}

#[tauri::command(async)]
pub fn delete_goal(state: AppStateRef, id: i64) -> AppResult<()> {
    guarded(|| state.with_db(|db| Library::new(db).delete_goal(id)))
}

#[tauri::command(async)]
pub fn set_goal_done(state: AppStateRef, id: i64, done: bool) -> AppResult<()> {
    guarded(|| state.with_db(|db| Library::new(db).set_goal_done(id, done, now())))
}
