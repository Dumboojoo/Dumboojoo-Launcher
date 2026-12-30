//! Pictures of games: choosing, suggestions from SteamGridDB, and colours.

use std::{iter, path::PathBuf, sync::TryLockError, thread, time::Duration};

use serde::Serialize;
use tauri::{AppHandle, ipc::Channel};

use super::{AppStateRef, guarded, in_background, open_page};
use crate::{
    artwork::{
        import_online,
        key::KeyStatus,
        steamgriddb::{Client, KEY_PAGE, Match},
    },
    errors::{AppError, AppResult, Cause, ErrorCode},
    library::{
        Game, GameForm, Library, PictureChange, PictureKind, Pictures,
        colors::{Colors, main_colors},
    },
    settings,
    sources::SourceId,
    state::AppState,
};

/// Gives the service time between two games.
const PAUSE: Duration = Duration::from_millis(250);
/// If the best picture is broken, the next ones are tried.
const ATTEMPTS: usize = 3;
/// After so many games in a row with problems, the service itself has one.
const MAX_TROUBLES: usize = 5;

/// The user's own pictures and those from a source or from the web.
#[derive(Debug, Clone, Default)]
pub struct Artwork {
    pub own: Pictures,
    pub source: Pictures,
}

impl Artwork {
    pub fn of(game: &Game) -> Self {
        Self {
            own: game.pictures.clone(),
            source: game.source_pictures.clone(),
        }
    }

    fn contains(&self, name: &String) -> bool {
        self.own
            .iter()
            .chain(self.source.iter())
            .any(|other| other == name)
    }
}

/// Copies new pictures, saves the game, then deletes whatever is no longer used.
/// If anything fails, the new copies are removed and the old ones stay.
pub fn save_with_pictures(
    state: &AppState,
    form: &GameForm,
    current: Artwork,
    save: impl FnOnce(&Artwork) -> AppResult<Game>,
) -> AppResult<Game> {
    let mut wanted = current.clone();
    let mut added = Vec::new();
    let saved = form
        .pictures
        .iter()
        .try_for_each(|(kind, change)| {
            match change {
                PictureChange::Replace { pick } => {
                    let name = state.picks.import(&state.images(), pick, *kind)?;
                    added.push(name.clone());
                    wanted.own.set(*kind, Some(name));
                }
                PictureChange::Remove if wanted.own.get(*kind).is_some() => {
                    wanted.own.set(*kind, None);
                }
                PictureChange::Remove => wanted.source.set(*kind, None),
            }
            Ok(())
        })
        .and_then(|()| save(&wanted));
    match &saved {
        Ok(_) => delete_pictures(
            state,
            current
                .own
                .iter()
                .chain(current.source.iter())
                .filter(|name| !wanted.contains(name)),
        ),
        Err(_) => delete_pictures(state, added.iter()),
    }
    saved
}

/// Deletes pictures that are in `old` but not in `used`.
pub fn delete_unused(state: &AppState, old: &Pictures, used: &Pictures) {
    let unused = old
        .iter()
        .filter(|name| used.iter().all(|other| other != *name));
    delete_pictures(state, unused);
}

/// Leftovers cost nothing but space, so problems are only written down.
pub fn delete_pictures<'a>(state: &AppState, names: impl Iterator<Item = &'a String>) {
    for name in names {
        state.images().delete(name);
        if let Err(error) = state.with_db(|db| Library::new(db).forget_picture_colors(name)) {
            error.log();
        }
    }
}

/// Prepares a picture file for the form. Returns an id for the preview and for saving.
#[tauri::command(async)]
pub fn pick_picture(state: AppStateRef, path: PathBuf) -> AppResult<String> {
    guarded(|| state.picks.add_file(path))
}

#[derive(Serialize)]
pub struct Suggestions {
    /// Games with a similar name, so the user can correct a wrong guess.
    matches: Vec<Match>,
    chosen: Option<u64>,
    pictures: Vec<String>,
}

#[tauri::command(async)]
pub fn suggest_pictures(
    state: AppStateRef,
    kind: PictureKind,
    id: Option<i64>,
    name: String,
    chosen: Option<u64>,
) -> AppResult<Suggestions> {
    guarded(|| {
        let client = client(&state)?
            .ok_or_else(|| AppError::new(ErrorCode::ArtworkOnline, Cause::KeyMissing))?;
        // While the user looks at other pictures of a game, it is not searched again.
        let matches = match (chosen, id) {
            (Some(_), _) => Vec::new(),
            (None, Some(id)) => {
                let game = state.with_db(|db| Library::new(db).game(id))?;
                client.find(game.source, &game.source_id, &name)?
            }
            (None, None) => client.find(SourceId::Manual, "", &name)?,
        };
        let chosen = chosen.or_else(|| matches.first().map(|game| game.id));
        let pictures = match chosen {
            Some(game) => client.pictures(game, kind)?,
            None => Vec::new(),
        };
        Ok(Suggestions {
            matches,
            chosen,
            pictures: state.picks.add_online(pictures),
        })
    })
}

/// `None` if the user has not switched it on or there is no key.
fn client(state: &AppState) -> AppResult<Option<Client>> {
    if !state.with_db(settings::load)?.steam_grid_db {
        return Ok(None);
    }
    state.key.get().map(|key| Client::new(&key)).transpose()
}

/// Looks for the pictures a game does not have yet, once per game. Every finished
/// game is sent to the interface at once.
#[tauri::command]
pub async fn load_missing_pictures(app: AppHandle, on_game: Channel<Game>) -> AppResult<usize> {
    in_background(app, move |state| {
        // The interface asks again when the running search is done.
        let _turn = match state.artwork_search.try_lock() {
            Ok(turn) => turn,
            Err(TryLockError::Poisoned(turn)) => turn.into_inner(),
            Err(TryLockError::WouldBlock) => return Ok(0),
        };
        let mut improved = 0;
        let mut troubles = 0;
        for listed in state.with_db(|db| Library::new(db).games())? {
            // The whole search can take minutes, so every game is read again. It can
            // have been removed or renamed.
            let Ok(game) = state.with_db(|db| Library::new(db).game(listed.id)) else {
                continue;
            };
            let missing = |kind: &PictureKind| game.picture(*kind).is_none();
            if game.artwork_searched || !PictureKind::ALL.iter().any(missing) {
                continue;
            }
            let mut found = None;
            let result = search(state, &game, &mut found);
            if let Some(game) = found {
                improved += 1;
                let _ = on_game.send(game);
            }
            match result {
                Ok(true) => {
                    troubles = 0;
                    state.with_db(|db| Library::new(db).finish_artwork_search(&game))?;
                }
                Ok(false) => break,
                // This game gets another chance next time, and must not stop the others.
                Err(error) if error.cause == Cause::ServiceProblem && troubles < MAX_TROUBLES => {
                    error.log();
                    troubles += 1;
                }
                Err(error) => return Err(error),
            }
            thread::sleep(PAUSE);
        }
        Ok(improved)
    })
    .await
}

/// Stores every picture as soon as it is there, so nothing is lost when the launcher
/// is closed. `found` is the game with its new pictures. Returns whether to go on:
/// the user can switch the search off at any time.
fn search(state: &AppState, game: &Game, found: &mut Option<Game>) -> AppResult<bool> {
    let Some(service) = client(state)? else {
        return Ok(false);
    };
    let Some(certain) = service.find_certain(game)? else {
        return Ok(true);
    };
    let mut trouble = None;
    for kind in PictureKind::ALL {
        if game.picture(kind).is_some() {
            continue;
        }
        if client(state)?.is_none() {
            return Ok(false);
        }
        for picture in service.pictures(certain.id, kind)?.iter().take(ATTEMPTS) {
            let name = match import_online(&state.images(), picture, kind) {
                Ok(name) => name,
                // Only this one picture is broken.
                Err(error)
                    if matches!(error.cause, Cause::ImageUnreadable | Cause::ImageTooLarge) =>
                {
                    error.log();
                    continue;
                }
                // The others can still work.
                Err(error) if error.cause == Cause::ServiceProblem => {
                    trouble = Some(error);
                    continue;
                }
                Err(error) => return Err(error),
            };
            let filled = state.with_db(|db| Library::new(db).fill_picture(game, kind, &name));
            match filled {
                Ok(Some(game)) => *found = Some(game),
                // The user was faster, or the game is gone.
                _ => delete_pictures(state, iter::once(&name)),
            }
            break;
        }
    }
    if let Some(error) = trouble {
        return Err(error);
    }
    Ok(true)
}

#[tauri::command(async)]
pub fn set_steam_grid_db(state: AppStateRef, enabled: bool) -> AppResult<()> {
    guarded(|| state.with_db(|db| settings::set_steam_grid_db(db, enabled)))
}

/// The key itself is never sent to the interface.
#[tauri::command(async)]
pub fn artwork_key_status(state: AppStateRef) -> AppResult<KeyStatus> {
    guarded(|| Ok(state.key.status()))
}

/// Tests a typed key, or the stored one if none was typed.
#[tauri::command(async)]
pub fn test_artwork_key(state: AppStateRef, key: Option<String>) -> AppResult<()> {
    guarded(|| {
        let key = match key {
            Some(key) => clean_key(&key)?,
            None => state
                .key
                .get()
                .ok_or_else(|| AppError::new(ErrorCode::ArtworkOnline, Cause::KeyMissing))?,
        };
        Client::new(&key)?.test()
    })
}

/// Only stores a key that works.
#[tauri::command(async)]
pub fn save_artwork_key(state: AppStateRef, key: String) -> AppResult<KeyStatus> {
    guarded(|| {
        let key = clean_key(&key)?;
        Client::new(&key)?.test()?;
        Ok(state.key.set(&key))
    })
}

fn clean_key(typed: &str) -> AppResult<String> {
    let key = typed.trim();
    let plausible =
        !key.is_empty() && key.len() <= 200 && key.bytes().all(|letter| letter.is_ascii_graphic());
    if plausible {
        Ok(key.to_owned())
    } else {
        Err(AppError::new(ErrorCode::ArtworkOnline, Cause::KeyRejected))
    }
}

#[tauri::command(async)]
pub fn delete_artwork_key(state: AppStateRef) -> AppResult<KeyStatus> {
    guarded(|| state.key.delete())
}

#[tauri::command(async)]
pub fn open_artwork_key_page() -> AppResult<()> {
    guarded(|| open_page(KEY_PAGE))
}

/// The colours of the cover, or of the background if there is no cover. Worked out
/// once per picture. `None` if the picture has no clear colour.
#[tauri::command(async)]
pub fn game_colors(state: AppStateRef, id: i64) -> AppResult<Option<Colors>> {
    guarded(|| {
        let game = state.with_db(|db| Library::new(db).game(id))?;
        let Some(picture) = game
            .picture(PictureKind::Cover)
            .or_else(|| game.picture(PictureKind::Hero))
        else {
            return Ok(None);
        };
        if let Some(known) = state.with_db(|db| Library::new(db).picture_colors(picture))? {
            return Ok(known);
        }
        // A picture that cannot be opened is not remembered as grey.
        let Some(image) = state.images().open(picture) else {
            return Ok(None);
        };
        let colors = main_colors(&image);
        state.with_db(|db| Library::new(db).set_picture_colors(picture, colors.as_ref()))?;
        Ok(colors)
    })
}
