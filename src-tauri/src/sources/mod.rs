//! Where games come from.
//!
//! Every source implements [`GameSource`]. Adding another launcher means adding
//! one module and one line in [`source`]; nothing else has to change.

mod epic;
mod manual;
mod steam;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    library::{Game, Pictures},
    platform::Program,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceId {
    /// Single games without a launcher.
    Manual,
    Steam,
    Epic,
}

impl SourceId {
    /// The launcher the games belong to. Names are never translated.
    pub const fn launcher(self) -> &'static str {
        match self {
            Self::Manual => "",
            Self::Steam => "Steam",
            Self::Epic => "Epic Games",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Steam => "steam",
            Self::Epic => "epic",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "manual" => Some(Self::Manual),
            "steam" => Some(Self::Steam),
            "epic" => Some(Self::Epic),
            _ => None,
        }
    }
}

/// A game as the source describes it, before it is in the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundGame {
    pub source: SourceId,
    /// Identifies the game within its source and prevents duplicates.
    pub source_id: String,
    pub name: String,
    /// The source had no title, so the name is only the one of the folder.
    pub name_is_guess: bool,
    pub exec_path: Option<PathBuf>,
    pub install_dir: Option<PathBuf>,
    /// `None` if the source does not know. That is not the same as "never played".
    pub stats: Option<Stats>,
    /// Pictures that belong to the source. They are copied, never moved.
    pub pictures: Pictures<PathBuf>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    pub playtime_minutes: u32,
    pub last_played_at: Option<i64>,
}

/// A user of the other launcher on this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Account {
    pub id: String,
    pub name: String,
}

/// What a source needs to know to find games. Each one uses what applies to it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Request<'a> {
    /// The file the user picked.
    pub file: Option<&'a Path>,
    /// The account whose playtimes should be used.
    pub account: Option<&'a str>,
}

/// Everything that was found. A problem with one game does not stop the others.
#[derive(Debug, Default)]
pub struct Scan {
    pub games: Vec<FoundGame>,
    pub problems: Vec<AppError>,
    pub accounts: Vec<Account>,
    /// The account that was used, `None` if the user has to choose.
    pub account: Option<String>,
}

/// How a game is started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchPlan {
    Program(Program),
    /// A link that another launcher understands.
    Link(String),
}

/// Achievements of one user in one game.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Achievements {
    pub unlocked: usize,
    pub total: usize,
    pub list: Vec<Achievement>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Achievement {
    /// `None` for a hidden one that is still locked, so nothing is given away.
    pub name: Option<String>,
    pub description: Option<String>,
    pub unlocked: bool,
    /// Unix time in seconds, if the source knows it.
    pub unlocked_at: Option<i64>,
    /// Share of all players in percent, if the source knows it.
    pub rarity: Option<f64>,
}

pub trait GameSource: Sync {
    fn discover(&self, request: &Request) -> AppResult<Scan>;

    /// Checks that the game can be started and describes how.
    fn launch_plan(&self, game: &Game) -> AppResult<LaunchPlan>;

    /// A link that opens the other launcher, where the game can be uninstalled.
    fn manage_link(&self, _game: &Game) -> Option<String> {
        None
    }

    /// Whether the game's files are still where they were.
    fn is_present(&self, game: &Game) -> bool;

    /// Where another launcher keeps the game now. `None` if that is unknown or nothing has
    /// changed.
    fn folder_now(&self, _game: &Game) -> Option<PathBuf> {
        None
    }

    /// Current playtimes by `source_id`, for sources that count them.
    fn stats(&self, _account: Option<&str>) -> AppResult<Option<HashMap<String, Stats>>> {
        Ok(None)
    }

    /// `None` if there is nothing reliable on this computer.
    fn achievements(
        &self,
        _game: &Game,
        _account: Option<&str>,
        _language: &str,
    ) -> AppResult<Option<Achievements>> {
        Ok(None)
    }
}

pub fn source(id: SourceId) -> &'static dyn GameSource {
    match id {
        SourceId::Manual => &manual::ManualSource,
        SourceId::Steam => &steam::SteamSource,
        SourceId::Epic => &epic::EpicSource,
    }
}

fn not_installed(game: &Game, launcher: &str) -> AppError {
    let on_a_missing_drive = game
        .install_dir
        .as_deref()
        .is_some_and(|folder| Cause::for_missing_path(folder) == Cause::DriveMissing);
    let cause = if on_a_missing_drive {
        Cause::DriveMissing
    } else {
        Cause::NotInstalled
    };
    AppError::new(ErrorCode::GameLaunchLink, cause)
        .with("game", &game.name)
        .with("launcher", launcher)
}
