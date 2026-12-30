//! The user's games and collections.

mod collections;
pub mod colors;
mod games;
mod goals;
pub mod images;
mod pictures;
mod profile;
mod sessions;

use std::{collections::HashMap, path::PathBuf};

use serde::{Deserialize, Serialize};

pub use collections::Collection;
pub use goals::{GoalBook, GoalForm};
pub use pictures::{PictureKind, Pictures};
pub use profile::{Profile, ProfileForm};

use crate::sources::SourceId;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub id: i64,
    pub source: SourceId,
    #[serde(skip)]
    pub source_id: String,
    /// The name to show: the user's own one, otherwise the one from the source.
    pub name: String,
    pub source_name: String,
    pub exec_path: Option<PathBuf>,
    pub install_dir: Option<PathBuf>,
    pub launch_args: String,
    pub working_dir: Option<PathBuf>,
    pub run_as_admin: bool,
    pub favorite: bool,
    pub missing: bool,
    /// The user's own pictures. They win over the other ones.
    pub pictures: Pictures,
    /// From the source or found online.
    pub source_pictures: Pictures,
    /// What the source reports, `None` if it reports nothing.
    pub source_playtime_minutes: Option<u32>,
    /// Typed in by the user.
    pub previous_playtime_minutes: u32,
    /// The total to show. If the source knows it, sessions are not added to it.
    pub playtime_minutes: u32,
    #[serde(skip)]
    pub artwork_searched: bool,
    /// Unix time in seconds.
    pub added_at: i64,
    pub last_played_at: Option<i64>,
    pub collections: Vec<i64>,
    /// Only for single games: the folder the user confirmed for measuring.
    pub size_folder: Option<PathBuf>,
    pub size_bytes: Option<i64>,
    pub size_measured_at: Option<i64>,
    /// Some files could not be read, so the real size is larger.
    pub size_partial: bool,
}

/// What to do with a picture when a game is saved.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum PictureChange {
    /// Removes the user's own picture. If there is none, the one from the source.
    Remove,
    /// Uses a picture that was chosen before, see `artwork::Picks`.
    Replace { pick: String },
}

/// The form for adding and editing a game.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameForm {
    pub name: String,
    pub launch_args: String,
    pub working_dir: Option<PathBuf>,
    pub run_as_admin: bool,
    pub previous_playtime_minutes: u32,
    /// Pictures that are not listed stay as they are.
    #[serde(default)]
    pub pictures: HashMap<PictureKind, PictureChange>,
}

/// All database access for games and collections goes through this.
pub struct Library<'a> {
    connection: &'a rusqlite::Connection,
}

impl Game {
    /// The picture to show.
    pub fn picture(&self, kind: PictureKind) -> Option<&String> {
        self.pictures
            .get(kind)
            .or_else(|| self.source_pictures.get(kind))
    }
}

impl<'a> Library<'a> {
    pub fn new(connection: &'a rusqlite::Connection) -> Self {
        Self { connection }
    }
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_secs().cast_signed())
}

/// A single game without anything special, for tests.
#[cfg(test)]
pub fn test_game(library: &Library, key: &str) -> i64 {
    let found = crate::sources::FoundGame {
        source: SourceId::Manual,
        source_id: key.into(),
        name: key.into(),
        name_is_guess: false,
        exec_path: Some(key.into()),
        install_dir: None,
        stats: None,
        pictures: Pictures::default(),
    };
    let form = GameForm {
        name: key.into(),
        launch_args: String::new(),
        working_dir: None,
        run_as_admin: false,
        previous_playtime_minutes: 0,
        pictures: HashMap::new(),
    };
    library.add(&found, &form, &Pictures::default()).unwrap().id
}
