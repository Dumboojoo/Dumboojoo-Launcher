//! Where games come from.
//!
//! Every source implements [`GameSource`]. Adding another launcher means adding
//! one module and one line in [`source`]; nothing else has to change.

mod manual;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{errors::AppResult, library::Game, platform::Program};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceId {
    /// Single games without a launcher.
    Manual,
}

impl SourceId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "manual" => Some(Self::Manual),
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
    pub exec_path: Option<PathBuf>,
    pub install_dir: Option<PathBuf>,
}

/// How a game is started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchPlan {
    Program(Program),
}

pub trait GameSource: Sync {
    /// Finds games. `selection` is a file the user picked, for sources that need one.
    fn discover(&self, selection: Option<&Path>) -> AppResult<Vec<FoundGame>>;

    /// Checks that the game can be started and describes how.
    fn launch_plan(&self, game: &Game) -> AppResult<LaunchPlan>;

    /// Whether the game's files are still where they were.
    fn is_present(&self, game: &Game) -> bool;
}

pub fn source(id: SourceId) -> &'static dyn GameSource {
    match id {
        SourceId::Manual => &manual::ManualSource,
    }
}
