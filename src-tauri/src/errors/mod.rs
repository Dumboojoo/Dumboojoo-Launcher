//! One error type for everything the interface can show.
//!
//! Rust never writes sentences for the user. It reports what failed (`code`),
//! why (`cause`) and the names involved (`params`); the language files turn that
//! into text. `details` is technical and stays untranslated.

mod redact;

use std::{collections::BTreeMap, io, path::Path};

use serde::Serialize;

pub use redact::redact;

/// What did not work. Shown to the user as the error code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    DatabaseOpen,
    DatabaseTooNew,
    DatabaseBackup,
    DatabaseMigration,
    DatabaseAccess,
    GameNotFound,
    GameFileInvalid,
    GameDuplicate,
    GameNameEmpty,
    GameLaunch,
    /// Starting through another launcher, such as Steam.
    GameLaunchLink,
    /// It was started already.
    GameAlreadyRunning,
    LaunchPaused,
    /// Nothing at all could be read from another launcher.
    SourceScan,
    SourceFile,
    SourceFolder,
    GameImport,
    ImageImport,
    /// Looking for pictures on SteamGridDB.
    ArtworkOnline,
    KeyDelete,
    GoalNameEmpty,
    /// The size of a game on the drive.
    SizeMeasure,
    /// The folder for that size.
    SizeFolder,
    LauncherOpen,
    CollectionNameEmpty,
    CollectionDuplicate,
    FolderOpen,
    LinkOpen,
    SettingInvalid,
    ShortcutSet,
    /// The symbol next to the clock.
    TrayShow,
    /// A mod in the folder cannot be used.
    ModRead,
    ModInstall,
    /// Switching it on or off, or removing it.
    ModChange,
    /// Its script was stopped.
    ModScript,
    /// Saving the library in a file.
    BackupExport,
    /// Reading such a file.
    BackupImport,
    /// Asking for a new version.
    UpdateCheck,
    UpdateInstall,
    Internal,
}

/// Why it did not work. `Unknown` is shown honestly as "cause unknown".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
// Some causes can only happen on one operating system.
#[allow(dead_code)]
pub enum Cause {
    Unknown,
    /// The message already says everything there is to say.
    SelfExplanatory,
    FileNotFound,
    FolderNotFound,
    DriveMissing,
    PermissionDenied,
    DiskFull,
    WindowsFileElsewhere,
    WrongFileType,
    NotExecutable,
    WorkingDirMissing,
    ArgumentsInvalid,
    ElevationRequired,
    ElevationCancelled,
    ImageUnreadable,
    ImageTooLarge,
    LauncherMissing,
    /// Epic only has a preview for Linux, which needs its own explanation.
    EpicLinuxMissing,
    NotInstalled,
    /// It was in the list a moment ago, but not when the import ran.
    GameVanished,
    DataUnreadable,
    DatabaseDamaged,
    DatabaseBusy,
    Offline,
    ServiceProblem,
    TooManyRequests,
    KeyMissing,
    KeyRejected,
    /// It holds more than one game, for example the whole drive.
    FolderTooBroad,
    FolderWithoutGame,
    /// Another program already uses it.
    ShortcutTaken,
    ShortcutInvalid,
    /// The file mod.json.
    ManifestMissing,
    ManifestInvalid,
    /// Made for a newer version of the app.
    ModNeedsUpdate,
    ModDuplicate,
    /// It is already in the folder for mods.
    ModAlreadyThere,
    /// Its folder holds files that no installation has put there.
    ModHasOwnFiles,
    ModFileMissing,
    ModFileInvalid,
    ModTooLarge,
    /// It was in the list a moment ago.
    ModGone,
    ArchiveInvalid,
    ThemeInvalid,
    /// Text would disappear in the background.
    ThemeHardToRead,
    LanguageInvalid,
    ScriptError,
    ScriptTooSlow,
    ScriptTooBig,
    BackupInvalid,
    /// Made by a newer version of the app.
    BackupTooNew,
    /// Not possible while a game runs.
    GameRunning,
    /// The app is busy with pictures or sizes.
    StillWorking,
    /// Its signature is wrong.
    UpdateUntrusted,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub code: ErrorCode,
    pub cause: Cause,
    pub params: BTreeMap<&'static str, String>,
    pub details: String,
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    pub fn new(code: ErrorCode, cause: Cause) -> Self {
        Self {
            code,
            cause,
            params: BTreeMap::new(),
            details: String::new(),
        }
    }

    pub fn with(mut self, key: &'static str, value: impl ToString) -> Self {
        self.params.insert(key, value.to_string());
        self
    }

    pub fn path(self, path: &Path) -> Self {
        self.with("path", path.display())
    }

    pub fn details(mut self, details: impl ToString) -> Self {
        self.details = redact(&details.to_string());
        self
    }

    pub fn from_io(code: ErrorCode, error: &io::Error) -> Self {
        Self::new(code, Cause::from_io(error)).details(error)
    }

    /// Writes the error to the log file. Game names and full paths stay out.
    pub fn log(&self) {
        log::error!("{:?} ({:?}): {}", self.code, self.cause, self.details);
    }
}

impl Cause {
    pub fn from_io(error: &io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::NotFound => Self::FileNotFound,
            io::ErrorKind::PermissionDenied => Self::PermissionDenied,
            io::ErrorKind::StorageFull => Self::DiskFull,
            _ => Self::Unknown,
        }
    }

    /// Tells a moved file apart from a drive that is not connected.
    pub fn for_missing_path(path: &Path) -> Self {
        match path.ancestors().last() {
            Some(root) if root.has_root() && !root.exists() => Self::DriveMissing,
            _ if mount_point(path).is_some_and(|mount| !mount.exists()) => Self::DriveMissing,
            _ => Self::FileNotFound,
        }
    }

    pub fn for_missing_folder(path: &Path) -> Self {
        match Self::for_missing_path(path) {
            Self::FileNotFound => Self::FolderNotFound,
            other => other,
        }
    }
}

/// The folder under which macOS and Linux show an external drive.
fn mount_point(path: &Path) -> Option<&Path> {
    let below = |folder: &str, depth: usize| {
        let rest = path.strip_prefix(folder).ok()?.components().count();
        path.ancestors().nth(rest.checked_sub(depth)?)
    };
    below("/Volumes", 1)
        .or_else(|| below("/mnt", 1))
        .or_else(|| below("/run/media", 2))
        .or_else(|| below("/media", 2))
}

impl From<rusqlite::Error> for AppError {
    fn from(error: rusqlite::Error) -> Self {
        Self::new(ErrorCode::DatabaseAccess, database_cause(&error)).details(error)
    }
}

pub fn database_cause(error: &rusqlite::Error) -> Cause {
    use rusqlite::ffi::ErrorCode as Sqlite;
    match error.sqlite_error_code() {
        Some(Sqlite::DatabaseCorrupt | Sqlite::NotADatabase) => Cause::DatabaseDamaged,
        Some(Sqlite::DatabaseBusy | Sqlite::DatabaseLocked) => Cause::DatabaseBusy,
        Some(Sqlite::DiskFull) => Cause::DiskFull,
        Some(Sqlite::ReadOnly | Sqlite::PermissionDenied | Sqlite::CannotOpen) => {
            Cause::PermissionDenied
        }
        _ => Cause::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serialises_for_the_interface() {
        let error = AppError::new(ErrorCode::GameLaunch, Cause::FileNotFound).with("game", "Test");
        let json = serde_json::to_value(error).unwrap();
        assert_eq!(json["code"], "GAME_LAUNCH");
        assert_eq!(json["cause"], "file_not_found");
        assert_eq!(json["params"]["game"], "Test");
    }

    #[test]
    fn unknown_io_errors_are_not_guessed() {
        let error = io::Error::other("something odd");
        assert_eq!(Cause::from_io(&error), Cause::Unknown);
    }

    #[test]
    fn knows_where_drives_are_mounted() {
        let mount = |path| mount_point(Path::new(path));
        assert_eq!(mount("/Volumes/Disk/a/b"), Some(Path::new("/Volumes/Disk")));
        assert_eq!(
            mount("/run/media/u/Disk/a"),
            Some(Path::new("/run/media/u/Disk"))
        );
        assert_eq!(mount("/media/u"), None);
        assert_eq!(mount("/home/u/Games"), None);
    }

    #[test]
    fn missing_file_on_an_existing_drive() {
        let dir = tempfile::tempdir().unwrap();
        let cause = Cause::for_missing_path(&dir.path().join("gone.exe"));
        assert_eq!(cause, Cause::FileNotFound);
    }
}
