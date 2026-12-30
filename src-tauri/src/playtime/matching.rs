//! Decides which running programs belong to a game.
//!
//! Many games start a small program that opens the real game and then ends, or are
//! started by another launcher. So it is not enough to follow the started file.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use crate::platform;

/// A running program. The start time tells two programs with the same id apart.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Process {
    pub id: u32,
    pub parent: Option<u32>,
    pub started_at: i64,
    /// File name only, always known.
    pub name: String,
    /// Not known for some protected programs.
    pub file: Option<PathBuf>,
    /// The Steam game this program was started for, if the system tells.
    pub steam_app: Option<String>,
}

type Key = (u32, i64);

impl Process {
    fn key(&self) -> Key {
        (self.id, self.started_at)
    }

    /// Without folder and ending, in small letters.
    fn short_name(&self) -> String {
        let name = self.name.to_lowercase();
        name.strip_suffix(".exe").unwrap_or(&name).to_owned()
    }
}

/// Programs that games open but that go on without them.
const NOT_GAMES: &[&str] = &[
    "battle.net",
    "brave",
    "chrome",
    "chromium",
    "cmd",
    "conhost",
    "discord",
    "eabackgroundservice",
    "eadesktop",
    "ealauncher",
    "ealocalhostsvc",
    "epicgameslauncher",
    "explorer",
    "firefox",
    "galaxyclient",
    "iexplore",
    "msedge",
    "msedgewebview2",
    "opera",
    "origin",
    "originwebhelperservice",
    "rockstarservice",
    "rundll32",
    "safari",
    "socialclubhelper",
    "steam",
    "steam_osx",
    "steamservice",
    "steamwebhelper",
    "ubisoftconnect",
    "ubisoftgamelauncher",
    "ubisoftgamelauncher64",
    "upc",
    "uplay",
    "uplaywebcore",
    "vivaldi",
    "werfault",
    "xdg-open",
];

/// Launchers whose programs have names that games use too, such as "Launcher".
const NOT_GAME_FOLDERS: &[&str] = &[r"\rockstar games\launcher\", r"\battle.net\"];

/// Helpers in the folder of a game that can stay open after it.
const HELPERS: &[&str] = &[
    "crashhandler",
    "crashpad",
    "crashreport",
    "crashsender",
    "dxsetup",
    "vc_redist",
    "vcredist",
];

/// What is known about a game before it runs.
#[derive(Debug, Clone, Default)]
pub struct Target {
    /// Keys of folders that contain only this game.
    folders: Vec<String>,
    /// Keys of the file the user chose.
    files: Vec<String>,
    /// On macOS a game is a folder. These are the keys of its programs.
    apps: Vec<String>,
    /// How macOS names the copy of a downloaded app that was never moved.
    app_copy: Option<String>,
    /// Its name, for programs whose path cannot be read.
    file_name: Option<String>,
    steam_app: Option<String>,
    /// Programs from before do not count, they are some other tool in the folder.
    since: i64,
    known: HashSet<Key>,
    /// The program the launcher started itself.
    root: Option<u32>,
}

impl Target {
    pub fn new(
        install_dir: Option<&Path>,
        exec_path: Option<&Path>,
        steam_app: Option<&str>,
    ) -> Self {
        let mut folders = Vec::new();
        let mut files = Vec::new();
        let mut apps = Vec::new();
        let mut app_copy = None;
        if let Some(folder) = install_dir.filter(|folder| is_own_folder(folder)) {
            folders.extend(keys(folder));
        }
        if let Some(file) = exec_path {
            // On macOS a game is a folder that looks like a file.
            if file.is_dir() {
                folders.extend(keys(file));
                apps.extend(folders_in(file));
                app_copy = file
                    .file_name()
                    .map(|name| format!("/d/{}/", name.to_string_lossy()));
            } else {
                files.extend(keys(file));
            }
        }
        Self {
            folders,
            files,
            apps,
            app_copy,
            file_name: exec_path
                .and_then(Path::file_name)
                .map(|name| name.to_string_lossy().to_lowercase()),
            steam_app: steam_app.map(str::to_owned),
            ..Self::default()
        }
    }

    /// For a game that is started now.
    pub fn started(mut self, at: i64, root: Option<u32>) -> Self {
        self.since = at;
        self.root = root;
        self
    }

    /// For a game that was running when the launcher was closed. Only the very same
    /// programs count, and what they have started since. Anything else would be a
    /// new session nobody has seen the start of.
    pub fn resume(&mut self, since: i64, known: &str, processes: &[Process]) -> bool {
        self.since = i64::MAX;
        self.known = known
            .split(',')
            .filter_map(|entry| {
                let (id, started_at) = entry.split_once(':')?;
                Some((id.parse().ok()?, started_at.parse().ok()?))
            })
            .collect();
        let files = std::mem::take(&mut self.files);
        let apps = std::mem::take(&mut self.apps);
        let steam_app = self.steam_app.take();
        let running = self.is_running(processes);
        self.files = files;
        self.apps = apps;
        self.steam_app = steam_app;
        self.since = since;
        running
    }

    /// The programs of the game as text, for `resume`.
    pub fn known(&self) -> String {
        let mut known: Vec<_> = self.known.iter().collect();
        known.sort_unstable();
        let entries: Vec<String> = known
            .iter()
            .map(|(id, started_at)| format!("{id}:{started_at}"))
            .collect();
        entries.join(",")
    }

    pub fn is_steam_app(&self, app: u32) -> bool {
        self.steam_app
            .as_ref()
            .is_some_and(|own| *own == app.to_string())
    }

    /// Whether the game is running. Remembers its programs, so that whatever they
    /// start is found even after they have ended.
    pub fn is_running(&mut self, processes: &[Process]) -> bool {
        let mut known: HashSet<Key> = processes
            .iter()
            .filter(|process| self.known.contains(&process.key()) || self.matches(process))
            .map(Process::key)
            .collect();
        // Parents that have ended still count for one more round.
        let mut parents: HashSet<Key> = self.known.union(&known).copied().collect();
        loop {
            let found: Vec<Key> = processes
                .iter()
                .filter(|process| !known.contains(&process.key()))
                .filter(|process| is_game(process))
                .filter(|process| {
                    parents.iter().any(|(id, started_at)| {
                        process.parent == Some(*id) && process.started_at >= *started_at
                    })
                })
                .map(Process::key)
                .collect();
            if found.is_empty() {
                break;
            }
            known.extend(&found);
            parents.extend(found);
        }
        if known.is_empty() {
            return false;
        }
        self.known = known;
        true
    }

    fn matches(&self, process: &Process) -> bool {
        if self.steam_app.is_some() && process.steam_app == self.steam_app {
            return true;
        }
        if self.root == Some(process.id) && process.started_at >= self.since {
            return true;
        }
        let Some(file) = &process.file else {
            return process.started_at >= self.since
                && self.file_name.as_deref() == Some(&process.name.to_lowercase());
        };
        let file = quick_key(file);
        // The chosen file is the game, even if it was already running.
        if self.files.contains(&file) {
            return true;
        }
        if !is_game(process) {
            return false;
        }
        if self.apps.iter().any(|app| is_inside(&file, app)) {
            return true;
        }
        let is_copy = || {
            self.app_copy.as_ref().is_some_and(|copy| {
                file.split_once("/AppTranslocation/")
                    .is_some_and(|(_, rest)| rest.contains(copy.as_str()))
            })
        };
        process.started_at >= self.since
            && (self.folders.iter().any(|folder| is_inside(&file, folder)) || is_copy())
    }
}

fn is_game(process: &Process) -> bool {
    let name = process.short_name();
    let in_launcher = || {
        process.file.as_ref().is_some_and(|file| {
            let file = file.to_string_lossy().to_lowercase();
            NOT_GAME_FOLDERS.iter().any(|folder| file.contains(folder))
        })
    };
    !NOT_GAMES.contains(&name.as_str())
        && !HELPERS.iter().any(|helper| name.contains(helper))
        && !in_launcher()
}

/// Works on keys. A folder is not inside itself.
fn is_inside(file: &str, folder: &str) -> bool {
    file.strip_prefix(folder)
        .is_some_and(|rest| rest.starts_with(['/', '\\']))
}

/// Whether one of these files lies in the folder.
pub fn holds_any<'a>(folder: &Path, mut files: impl Iterator<Item = &'a Path>) -> bool {
    let folders = keys(folder);
    files.any(|file| {
        let files = keys(file);
        files
            .iter()
            .any(|file| folders.iter().any(|folder| is_inside(file, folder)))
    })
}

fn folders_in(app: &Path) -> Vec<String> {
    keys(app)
        .into_iter()
        .map(|app| quick_key(Path::new(&format!("{app}/Contents/MacOS"))))
        .collect()
}

/// With and without links resolved, because systems differ in what they report.
fn keys(path: &Path) -> Vec<String> {
    let mut keys = vec![
        quick_key(path),
        quick_key(Path::new(&platform::path_key(path))),
    ];
    keys.dedup();
    keys
}

/// Cheap enough for every program on the computer, every second.
fn quick_key(path: &Path) -> String {
    let text = path.to_string_lossy();
    let text = text.trim_end_matches(['/', '\\']);
    if cfg!(windows) {
        text.trim_start_matches(r"\\?\")
            .replace('/', r"\")
            .to_lowercase()
    } else {
        text.to_owned()
    }
}

/// Folders such as "Downloads" hold many programs. Only the file itself counts there.
fn is_own_folder(folder: &Path) -> bool {
    let depth = |path: &Path| {
        path.components()
            .filter(|part| matches!(part, std::path::Component::Normal(_)))
            .count()
    };
    if ["/usr", "/bin", "/opt/bin"]
        .iter()
        .any(|system| folder.starts_with(system))
    {
        return false;
    }
    if let Some(home) = std::env::home_dir()
        && let Ok(inside) = folder.strip_prefix(&home)
    {
        return depth(inside) >= 2;
    }
    depth(folder) >= 2
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: &str = if cfg!(windows) {
        r"D:\Games\Tiny Farm"
    } else {
        "/games/store/Tiny Farm"
    };

    fn process(id: u32, parent: u32, started_at: i64, file: &str) -> Process {
        let path = Path::new(GAME).join(file);
        Process {
            id,
            parent: Some(parent),
            started_at,
            name: path.file_name().unwrap().to_string_lossy().into_owned(),
            file: Some(path),
            steam_app: None,
        }
    }

    fn elsewhere(id: u32, parent: u32, started_at: i64, name: &str) -> Process {
        Process {
            file: Some(Path::new(GAME).with_file_name("Tiny Farm 2").join(name)),
            name: name.into(),
            ..process(id, parent, started_at, "x")
        }
    }

    fn target() -> Target {
        Target::new(
            Some(Path::new(GAME)),
            Some(&Path::new(GAME).join("start.exe")),
            None,
        )
        .started(100, Some(7))
    }

    #[test]
    fn follows_a_small_program_that_opens_the_real_game() {
        let mut game = target();
        assert!(!game.is_running(&[elsewhere(3, 1, 200, "other.exe")]));
        assert!(game.is_running(&[process(7, 1, 101, "start.exe")]));
        // The first program has ended, the real game is in another folder.
        let real = elsewhere(8, 7, 105, "real.exe");
        assert!(game.is_running(std::slice::from_ref(&real)));
        assert!(game.is_running(&[real]));
        assert!(!game.is_running(&[]));
    }

    #[test]
    fn finds_programs_in_the_folder_of_the_game() {
        let mut game = target();
        assert!(game.is_running(&[process(50, 1, 130, "bin/game.exe")]));
        // Another game whose folder only starts with the same name.
        assert!(!target().is_running(&[elsewhere(50, 1, 130, "game.exe")]));
        // Something that was already running in that folder.
        assert!(!target().is_running(&[process(50, 1, 20, "bin/tool.exe")]));
        // The chosen file itself was already running.
        assert!(target().is_running(&[process(50, 1, 20, "start.exe")]));
    }

    #[test]
    fn helpers_and_browsers_do_not_keep_a_game_running() {
        let mut game = target();
        assert!(game.is_running(&[process(7, 1, 101, "start.exe")]));
        assert!(!game.is_running(&[
            elsewhere(9, 7, 110, "msedge.exe"),
            process(10, 7, 110, "UnityCrashHandler64.exe"),
            process(11, 1, 110, "vc_redist.x64.exe"),
        ]));
    }

    #[test]
    fn other_launchers_do_not_keep_a_game_running() {
        let mut game = target();
        assert!(game.is_running(&[process(7, 1, 101, "start.exe")]));
        let launcher = |id: u32, file: &str| Process {
            file: Some(file.into()),
            ..elsewhere(id, 7, 110, file.rsplit('\\').next().unwrap())
        };
        assert!(!game.is_running(&[
            elsewhere(9, 7, 110, "upc.exe"),
            elsewhere(10, 7, 110, "EADesktop.exe"),
            launcher(11, r"C:\Program Files\Rockstar Games\Launcher\Launcher.exe"),
            launcher(12, r"C:\ProgramData\Battle.net\Agent\Agent.exe"),
        ]));
        // Many games have a program with that name themselves.
        assert!(target().is_running(&[process(13, 1, 110, "Launcher.exe")]));
    }

    #[test]
    fn an_app_of_macos_counts_even_if_it_was_already_running() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("Tiny Farm.app");
        std::fs::create_dir(&app).unwrap();
        let program = |file: &Path, started_at: i64| Process {
            file: Some(file.into()),
            ..process(50, 1, started_at, "Tiny Farm")
        };
        let target = || Target::new(Some(&app), Some(&app), None).started(100, None);
        let real = PathBuf::from(format!("{}/Contents/MacOS/Tiny Farm", app.display()));
        assert!(target().is_running(&[program(&real, 20)]));
        assert!(!target().resume(100, "", &[program(&real, 130)]));
        let helper = app.join("Contents").join("Helpers").join("tool");
        assert!(!target().is_running(&[program(&helper, 20)]));
        let copy = |name: &str| {
            PathBuf::from(format!(
                "/private/var/folders/x/AppTranslocation/1A/d/{name}/Contents/MacOS/x"
            ))
        };
        // Windows keys have other separators, and there are no such copies.
        if cfg!(unix) {
            assert!(target().is_running(&[program(&copy("Tiny Farm.app"), 130)]));
            assert!(!target().is_running(&[program(&copy("Other.app"), 130)]));
        }
    }

    #[test]
    fn notices_other_games_in_the_same_folder() {
        let game = Path::new(GAME);
        let holds = |file: &Path| holds_any(game, std::iter::once(file));
        assert!(holds(&game.join("bin").join("other.exe")));
        assert!(!holds(&game.with_file_name("Tiny Farm 2").join("a.exe")));
    }

    #[test]
    fn a_reused_process_id_is_another_program() {
        let mut game = target();
        assert!(game.is_running(&[process(7, 1, 101, "start.exe")]));
        assert!(!game.is_running(&[elsewhere(20, 7, 90, "older.exe")]));
    }

    #[test]
    fn a_protected_program_is_found_by_its_name() {
        let hidden = |name: &str| Process {
            file: None,
            ..process(50, 1, 130, name)
        };
        assert!(target().is_running(&[hidden("Start.exe")]));
        assert!(!target().is_running(&[hidden("other.exe")]));
    }

    #[test]
    fn steam_games_are_found_by_their_number() {
        let mut game = Target::new(None, None, Some("10")).started(100, None);
        let with = |app: &str| Process {
            steam_app: Some(app.into()),
            ..elsewhere(50, 1, 130, "reaper")
        };
        assert!(!game.is_running(&[with("11"), elsewhere(51, 1, 130, "x")]));
        assert!(game.is_running(&[with("10")]));
        assert!(game.is_steam_app(10) && !game.is_steam_app(1));
    }

    #[test]
    fn after_a_restart_only_the_same_programs_count() {
        let mut before = target();
        let real = elsewhere(8, 7, 105, "real.exe");
        assert!(before.is_running(&[process(7, 1, 101, "start.exe"), real.clone()]));
        let resumes = |known: &str, processes: &[Process]| target().resume(100, known, processes);
        assert!(resumes(&before.known(), std::slice::from_ref(&real)));
        assert!(resumes(
            &before.known(),
            &[elsewhere(9, 8, 300, "next.exe")]
        ));
        // Started again without the launcher, or the same number after a reboot.
        assert!(!resumes(
            &before.known(),
            &[process(50, 1, 900, "start.exe")]
        ));
        assert!(!resumes(
            &before.known(),
            &[elsewhere(8, 1, 900, "real.exe")]
        ));
        assert!(!resumes("", std::slice::from_ref(&real)));
        assert!(!resumes("broken,1:x,:", &[real]));
    }

    #[test]
    fn shared_folders_are_not_the_folder_of_a_game() {
        assert!(is_own_folder(Path::new(GAME)));
        let home = std::env::home_dir().unwrap();
        assert!(!is_own_folder(&home));
        assert!(!is_own_folder(&home.join("Downloads")));
        assert!(is_own_folder(&home.join("Games").join("Tiny Farm")));
        let shallow = if cfg!(windows) {
            r"D:\Games"
        } else {
            "/Applications"
        };
        assert!(!is_own_folder(Path::new(shallow)));
        assert!(!is_own_folder(Path::new("/usr/local/bin")));
    }
}
