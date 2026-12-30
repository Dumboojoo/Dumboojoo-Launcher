//! The user's games and collections.

mod collections;
mod games;
pub mod images;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub use collections::Collection;
pub use games::GameChanges;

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
    /// The user's own pictures. They win over the ones from the source.
    pub cover_image: Option<String>,
    pub hero_image: Option<String>,
    pub source_cover: Option<String>,
    pub source_hero: Option<String>,
    /// What the source reports, `None` if it reports nothing.
    pub source_playtime_minutes: Option<u32>,
    /// Unix time in seconds.
    pub added_at: i64,
    pub last_played_at: Option<i64>,
    pub collections: Vec<i64>,
}

/// What to do with an image when a game is saved.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ImageChange {
    #[default]
    Keep,
    Remove,
    Replace {
        path: PathBuf,
    },
}

/// The form for adding and editing a game.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameForm {
    pub name: String,
    pub launch_args: String,
    pub working_dir: Option<PathBuf>,
    pub run_as_admin: bool,
    #[serde(default)]
    pub cover: ImageChange,
    #[serde(default)]
    pub hero: ImageChange,
}

/// All database access for games and collections goes through this.
pub struct Library<'a> {
    connection: &'a rusqlite::Connection,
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
