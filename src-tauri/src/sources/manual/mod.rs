//! Single games: one program file picked by the user.

mod naming;

use std::path::Path;

use super::{FoundGame, GameSource, LaunchPlan, Request, Scan, SourceId};
use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    library::{Game, Pictures},
    platform::{self, Program},
};

pub struct ManualSource;

impl GameSource for ManualSource {
    fn discover(&self, request: &Request) -> AppResult<Scan> {
        let Some(file) = request.file else {
            return Ok(Scan::default());
        };
        platform::check_game_file(file)
            .map_err(|cause| AppError::new(ErrorCode::GameFileInvalid, cause).path(file))?;
        let suggestion = naming::suggest(file);
        let game = FoundGame {
            source: SourceId::Manual,
            source_id: platform::path_key(file),
            name: suggestion.name,
            name_is_guess: false,
            exec_path: Some(file.to_path_buf()),
            install_dir: suggestion.folder,
            stats: None,
            pictures: Pictures::default(),
        };
        Ok(Scan {
            games: vec![game],
            ..Scan::default()
        })
    }

    fn launch_plan(&self, game: &Game) -> AppResult<LaunchPlan> {
        let failed = |cause: Cause, path: &Path| {
            AppError::new(ErrorCode::GameLaunch, cause)
                .with("game", &game.name)
                .path(path)
        };
        let file = game.exec_path.as_deref().unwrap_or(Path::new(""));
        platform::check_game_file(file).map_err(|cause| failed(cause, file))?;

        // Many games only find their data when started from their own folder.
        let working_dir = game
            .working_dir
            .as_deref()
            .filter(|_| platform::CAN_SET_WORKING_DIR)
            .or_else(|| file.parent());
        if let Some(folder) = working_dir
            && !folder.is_dir()
        {
            return Err(failed(Cause::WorkingDirMissing, folder));
        }
        Ok(LaunchPlan::Program(Program {
            file: file.to_path_buf(),
            arguments: game.launch_args.clone(),
            working_dir: working_dir.map(Path::to_path_buf),
            as_admin: game.run_as_admin && platform::CAN_RUN_AS_ADMIN,
        }))
    }

    fn is_present(&self, game: &Game) -> bool {
        game.exec_path.as_deref().is_some_and(Path::exists)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn discover(file: &Path) -> AppResult<Scan> {
        ManualSource.discover(&Request {
            file: Some(file),
            ..Request::default()
        })
    }

    #[test]
    fn a_missing_file_is_reported_with_its_path() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("gone.exe");
        let error = discover(&file).unwrap_err();
        assert_eq!(error.code, ErrorCode::GameFileInvalid);
        assert_eq!(error.cause, Cause::FileNotFound);
        assert!(error.params["path"].contains("gone.exe"));
    }

    #[cfg(not(windows))]
    #[test]
    fn windows_programs_are_explained_elsewhere() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("game.exe");
        std::fs::write(&file, "MZ").unwrap();
        let error = discover(&file).unwrap_err();
        assert_eq!(error.cause, Cause::WindowsFileElsewhere);
    }
}
