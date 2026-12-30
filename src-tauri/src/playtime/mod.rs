//! Measures how long games run. Only works while something was started: without a
//! running game the thread sleeps and costs nothing.

mod matching;
mod watch;

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    sync::{Condvar, Mutex, MutexGuard, PoisonError, atomic::Ordering},
    thread,
    time::Duration,
};

use serde::Serialize;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use tauri::{AppHandle, Emitter, Manager};

use self::{
    matching::{Process, Target, holds_any},
    watch::{Phase, START_LIMIT, START_LIMIT_LAUNCHER, Step, slept_at},
};
use crate::{
    errors::{AppError, AppResult},
    library::{Game, Library, now},
    platform, show_main_window,
    sources::SourceId,
    state::AppState,
};

/// Sent to the interface whenever a game starts or ends.
const EVENT: &str = "playing";
/// A game was started here, but its program never appeared.
const NOT_MEASURED: &str = "not-measured";
/// File systems and processes round their times differently.
const TOLERANCE: i64 = 3;

struct Watched {
    game: i64,
    target: Target,
    phase: Phase,
    session: Option<i64>,
    /// It was seen at least once.
    seen: bool,
    /// What the library knows about the programs of the game.
    noted: String,
}

#[derive(Default)]
pub struct Tracker {
    watched: Mutex<Vec<Watched>>,
    changed: Condvar,
    resumed: Mutex<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Running {
    pub game_id: i64,
    pub started_at: i64,
}

#[derive(Clone, Serialize)]
struct Playing {
    running: Vec<Running>,
    /// Games whose playtime has changed.
    changed: Vec<Game>,
}

impl Tracker {
    fn lock(&self) -> MutexGuard<'_, Vec<Watched>> {
        self.watched.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for a game that was started at `since` to appear. `games` are all games
    /// of the library.
    pub fn expect(&self, game: &Game, games: &[Game], since: i64, root: Option<u32>) {
        let target = target(game, games).started(since - TOLERANCE, root);
        let mut watched = self.lock();
        if watched
            .iter()
            .any(|one| one.game == game.id && one.session.is_some())
        {
            return;
        }
        watched.retain(|one| one.game != game.id);
        let limit = match game.source {
            SourceId::Manual => START_LIMIT,
            SourceId::Steam | SourceId::Epic => START_LIMIT_LAUNCHER,
        };
        watched.push(Watched {
            game: game.id,
            target,
            phase: Phase::Waiting {
                until: now() + limit,
            },
            session: None,
            seen: false,
            noted: String::new(),
        });
        self.changed.notify_all();
    }

    pub fn running(&self) -> Vec<Running> {
        running(&self.lock())
    }

    /// No game runs or is about to start. One that has just ended is only watched in case
    /// it comes back.
    pub fn is_idle(&self) -> bool {
        is_idle(&self.lock())
    }

    pub fn is_playing(&self, game: i64) -> bool {
        let watched = self.lock();
        watched
            .iter()
            .any(|one| one.game == game && one.session.is_some())
    }

    /// Replaces the library while nothing is measured, because its numbers mean other
    /// games afterwards. `None` if a game is running.
    ///
    /// Everybody who needs this list and the database takes the list first.
    pub fn while_idle<T>(&self, work: impl FnOnce() -> AppResult<T>) -> Option<AppResult<T>> {
        let mut watched = self.lock();
        if !is_idle(&watched) {
            return None;
        }
        let result = work();
        if result.is_ok() {
            watched.clear();
        }
        Some(result)
    }

    /// Stops measuring, for example because a helper program never ends.
    pub fn stop(&self, app: &AppHandle, game: i64) -> AppResult<()> {
        let stopped = {
            let mut watched = self.lock();
            let index = watched.iter().position(|one| one.game == game);
            index.map(|index| watched.swap_remove(index))
        };
        let ended = stopped.and_then(|one| one.session).map(|session| {
            app.state::<AppState>().with_db(|db| {
                let library = Library::new(db);
                library.end_session(session, now())?;
                library.game(game)
            })
        });
        // The interface must never go on showing a game that is no longer watched.
        let (changed, result) = match ended.transpose() {
            Ok(game) => (game.into_iter().collect(), Ok(())),
            Err(error) => (Vec::new(), Err(error)),
        };
        self.announce(app, changed);
        result
    }

    /// A removed game takes its sessions with it.
    pub fn forget(&self, app: &AppHandle, game: i64) {
        self.lock().retain(|one| one.game != game);
        self.announce(app, Vec::new());
    }

    /// Writes down that games were still running when the launcher was closed.
    pub fn note_all(&self, state: &AppState) {
        let sessions: Vec<i64> = self.lock().iter().filter_map(|one| one.session).collect();
        if sessions.is_empty() {
            return;
        }
        let noted = state.with_db(|db| {
            sessions
                .iter()
                .try_for_each(|session| Library::new(db).touch_session(*session, now()))
        });
        if let Err(error) = noted {
            error.log();
        }
    }

    /// Continues or closes sessions from before a restart, and starts measuring.
    pub fn start(app: &AppHandle) -> AppResult<()> {
        let state = app.state::<AppState>();
        let tracker = &state.tracker;
        let mut resumed = tracker
            .resumed
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if *resumed {
            return Ok(());
        }
        let sessions = state.with_db(|db| Library::new(db).open_sessions())?;
        if !sessions.is_empty() {
            let processes = Scanner::new().map(|mut scanner| scanner.scan());
            let games = state.with_db(|db| Library::new(db).games())?;
            for open in sessions {
                let game = games.iter().find(|game| game.id == open.game);
                let mut target = game.map(|game| target(game, &games));
                let still_running =
                    target
                        .as_mut()
                        .zip(processes.as_deref())
                        .is_some_and(|(target, processes)| {
                            target.resume(open.started_at, &open.processes, processes)
                        });
                let Some(target) = target.filter(|_| still_running) else {
                    state.with_db(|db| Library::new(db).end_session(open.id, open.last_seen_at))?;
                    continue;
                };
                let now = now();
                let slept = open
                    .last_seen_awake
                    .zip(platform::awake_seconds())
                    .and_then(|(then, awake)| slept_at(open.last_seen_at, then, now, awake));
                let watched = match slept {
                    None => Watched {
                        game: open.game,
                        target,
                        phase: Phase::playing(open.started_at, now),
                        session: Some(open.id),
                        seen: true,
                        noted: open.processes,
                    },
                    Some(end) => Watched {
                        game: open.game,
                        target,
                        phase: Phase::playing(now, now),
                        session: Some(state.with_db(|db| {
                            let library = Library::new(db);
                            library.end_session(open.id, end)?;
                            library.start_session(open.game, now)
                        })?),
                        seen: true,
                        noted: String::new(),
                    },
                };
                tracker.lock().push(watched);
            }
        }
        *resumed = true;
        state.controllers.set_playing(!tracker.running().is_empty());
        let app = app.clone();
        thread::Builder::new()
            .name("playtime".into())
            .spawn(move || run(&app))
            .map(drop)
            .map_err(|error| AppError::from_io(crate::errors::ErrorCode::Internal, &error))
    }

    fn announce(&self, app: &AppHandle, changed: Vec<Game>) {
        let playing = Playing {
            running: self.running(),
            changed,
        };
        let state = app.state::<AppState>();
        state.mods.playing(app, &playing.running);
        let over = playing.running.is_empty();
        let ended = state.controllers.set_playing(!over) && over;
        let wanted = state.big_screen.load(Ordering::Relaxed)
            && !state.closed.load(Ordering::Relaxed)
            && !state.controllers.is_starting();
        if ended && wanted {
            // Whoever holds a controller cannot click on a window.
            show_main_window(app);
        }
        if let Err(error) = app.emit(EVENT, playing) {
            log::warn!("Could not tell the interface about a running game: {error}");
        }
    }
}

/// Nobody should wonder later why the playtime has not changed.
fn tell_lost(app: &AppHandle, games: &[i64]) {
    for game in games {
        log::warn!("A started game was not recognised, so it was not measured");
        if let Err(error) = app.emit(NOT_MEASURED, game) {
            log::warn!("Could not tell the interface: {error}");
        }
    }
}

fn is_idle(watched: &[Watched]) -> bool {
    watched.iter().all(|one| one.seen && one.session.is_none())
}

fn running(watched: &[Watched]) -> Vec<Running> {
    watched
        .iter()
        .filter_map(|one| match one.phase {
            Phase::Playing { started_at, .. } => Some(Running {
                game_id: one.game,
                started_at,
            }),
            Phase::Waiting { .. } => None,
        })
        .collect()
}

fn target(game: &Game, games: &[Game]) -> Target {
    let others = || {
        games
            .iter()
            .filter(|other| other.id != game.id)
            .filter_map(|other| other.exec_path.as_deref())
    };
    // If several games share a folder, only the chosen file tells them apart.
    let folder = game
        .install_dir
        .as_deref()
        .filter(|folder| game.source != SourceId::Manual || !holds_any(folder, others()));
    Target::new(
        folder,
        game.exec_path.as_deref(),
        (game.source == SourceId::Steam).then_some(game.source_id.as_str()),
    )
}

fn run(app: &AppHandle) {
    let state = app.state::<AppState>();
    let tracker = &state.tracker;
    let mut scanner = None;
    loop {
        {
            let mut watched = tracker.lock();
            if watched.is_empty() {
                // The list of all programs is only needed while a game runs.
                scanner = None;
            }
            while watched.is_empty() {
                watched = tracker
                    .changed
                    .wait(watched)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        }
        if scanner.is_none() {
            scanner = Scanner::new();
        }
        let Some(scanner) = scanner.as_mut() else {
            // Without the list nothing can be measured, and nothing is made up.
            let watched = std::mem::take(&mut *tracker.lock());
            tell_lost(app, &watched.iter().map(|one| one.game).collect::<Vec<_>>());
            continue;
        };
        let processes = scanner.scan();
        let steam_app = platform::running_steam_app().filter(|_| {
            processes
                .iter()
                .any(|one| one.name.eq_ignore_ascii_case("steam.exe"))
        });

        let mut changed = Vec::new();
        let mut news = false;
        let mut lost = Vec::new();
        let waiting = {
            let mut watched = tracker.lock();
            watched.retain_mut(|one| {
                let seen = one.target.is_running(&processes)
                    || steam_app.is_some_and(|app| one.target.is_steam_app(app));
                let step = one.phase.step(now(), seen);
                news |= !matches!(step, Step::Nothing | Step::Note(_) | Step::GiveUp);
                match apply(&state, one, step) {
                    Ok(game) => changed.extend(game),
                    Err(error) => {
                        error.log();
                        // The next note tries again. After the other steps the state of
                        // the session is unclear, so it ends with what is known.
                        return matches!(step, Step::Nothing | Step::Note(_));
                    }
                }
                if step == Step::GiveUp && !one.seen {
                    lost.push(one.game);
                }
                step != Step::GiveUp
            });
            watched
                .iter()
                .any(|one| matches!(one.phase, Phase::Waiting { .. }))
        };
        if news {
            tracker.announce(app, changed);
        }
        tell_lost(app, &lost);
        let pause = Duration::from_secs(if waiting { 1 } else { 3 });
        let watched = tracker.lock();
        // Wakes up early if another game is started.
        drop(tracker.changed.wait_timeout(watched, pause));
    }
}

/// Writes a step to the library. Returns the game if its playtime has changed.
fn apply(state: &AppState, one: &mut Watched, step: Step) -> AppResult<Option<Game>> {
    let known = one.target.known();
    let news = known != one.noted;
    if step == Step::Nothing && !(news && one.session.is_some()) {
        return Ok(None);
    }
    state.with_db(|db| {
        let library = Library::new(db);
        let end = |session: Option<i64>, at: i64| -> AppResult<Option<Game>> {
            let Some(session) = session else {
                return Ok(None);
            };
            library.end_session(session, at)?;
            library.game(one.game).map(Some)
        };
        let result = match step {
            Step::Nothing | Step::GiveUp => Ok(None),
            Step::Start(at) => {
                one.noted.clear();
                one.session = Some(library.start_session(one.game, at)?);
                one.seen = true;
                Ok(None)
            }
            Step::Note(at) => {
                if let Some(session) = one.session {
                    library.touch_session(session, at)?;
                }
                Ok(None)
            }
            Step::End(at) => end(one.session.take(), at),
            Step::Split { end: at, start } => {
                let game = end(one.session.take(), at)?;
                one.session = Some(library.start_session(one.game, start)?);
                one.noted.clear();
                Ok(game)
            }
        };
        if let Some(session) = one.session
            && known != one.noted
        {
            library.set_session_processes(session, &known)?;
            one.noted = known;
        }
        result
    })
}

/// Lists the running programs of this computer. Nothing of it is stored.
struct Scanner {
    system: System,
    own_id: u32,
}

impl Scanner {
    fn new() -> Option<Self> {
        System::new()
            .map(|system| Self {
                system,
                own_id: std::process::id(),
            })
            .inspect_err(|error| log::error!("Running programs cannot be listed: {error}"))
            .ok()
    }

    fn scan(&mut self) -> Vec<Process> {
        // On macOS and Linux a program can turn into another one.
        let often = if cfg!(windows) {
            UpdateKind::OnlyIfNotSet
        } else {
            UpdateKind::Always
        };
        let mut wanted = ProcessRefreshKind::nothing()
            .with_exe(often)
            .without_tasks();
        if platform::READS_COMMANDS {
            wanted = wanted.with_cmd(often).with_cwd(often);
        }
        self.system
            .refresh_processes_specifics(ProcessesToUpdate::All, true, wanted);
        self.system
            .processes()
            .values()
            .filter(|process| process.pid().as_u32() != self.own_id)
            .map(|process| Process {
                id: process.pid().as_u32(),
                parent: process.parent().map(|parent| parent.as_u32()),
                started_at: process.start_time().cast_signed(),
                name: process.name().to_string_lossy().into_owned(),
                file: windows_file(process.cmd(), process.cwd()).or_else(|| {
                    process
                        .exe()
                        .filter(|file| !file.as_os_str().is_empty())
                        .map(Into::into)
                }),
                steam_app: steam_app(process.cmd()),
            })
            .collect()
    }
}

/// On Linux, a Windows game runs inside another program (Wine). Its own file is only
/// named in the command: `Z:\games\game.exe`, where Z: is the whole computer. Other
/// drives are made up, but such games run in their own folder.
fn windows_file(command: &[OsString], working_dir: Option<&Path>) -> Option<PathBuf> {
    let file = command.first()?.to_str()?.replace('\\', "/");
    let small = file.to_lowercase();
    if !small.ends_with(".exe") {
        return None;
    }
    if let Some(path) = file.strip_prefix("Z:").or_else(|| file.strip_prefix("z:")) {
        return Some(path.into());
    }
    if file.starts_with('/') {
        return Some(file.into());
    }
    // The programs of Wine itself.
    if small.contains(":/windows/") {
        return None;
    }
    let name = file.rsplit('/').next()?;
    Some(working_dir?.join(name))
}

/// On Linux, Steam starts every game through a program that names its number:
/// `reaper SteamLaunch AppId=10 -- …`
fn steam_app(command: &[OsString]) -> Option<String> {
    let start = command.iter().position(|part| part == "SteamLaunch")?;
    command
        .get(start + 1)?
        .to_str()?
        .strip_prefix("AppId=")
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_is_only_replaced_while_no_game_runs() {
        let db = crate::db::open_in_memory();
        let library = Library::new(&db);
        let game = library
            .game(crate::library::test_game(&library, "a"))
            .unwrap();
        let tracker = Tracker::default();
        let failed = || {
            AppError::new(
                crate::errors::ErrorCode::Internal,
                crate::errors::Cause::Unknown,
            )
        };
        assert!(tracker.while_idle(|| Ok(())).is_some());
        tracker.expect(&game, &[], now(), None);
        assert!(tracker.while_idle(|| Ok(())).is_none());
        // It has ended, but could come back.
        tracker.lock()[0].seen = true;
        assert!(tracker.while_idle(|| Err::<(), _>(failed())).is_some());
        assert_eq!(tracker.lock().len(), 1);
        assert!(tracker.while_idle(|| Ok(())).is_some());
        assert!(tracker.lock().is_empty());
    }

    #[test]
    fn sees_a_real_program_start_and_end() {
        let file = std::env::current_exe().unwrap();
        let mut scanner = Scanner::new().unwrap();
        scanner.own_id = 0;
        let processes = scanner.scan();
        let own = processes
            .iter()
            .find(|process| process.id == std::process::id())
            .unwrap();
        assert!(own.started_at <= now() && own.started_at > now() - 3600);
        let mut target = Target::new(None, Some(&file), None).started(now(), None);
        assert!(target.is_running(&processes), "{own:?}");
        scanner.own_id = std::process::id();
        assert!(!target.is_running(&scanner.scan()));
    }

    #[test]
    fn finds_the_file_of_a_windows_game_on_linux() {
        let file = |command: &str, folder: Option<&str>| {
            windows_file(&[command.into(), "-x".into()], folder.map(Path::new))
        };
        let path = |text: &str| Some(PathBuf::from(text));
        assert_eq!(
            file(r"Z:\g\Tiny Farm\a.EXE", None),
            path("/g/Tiny Farm/a.EXE")
        );
        assert_eq!(file("/g/a.exe", None), path("/g/a.exe"));
        let here = Path::new("/g").join("a.exe");
        assert_eq!(file(r"S:\common\a.exe", Some("/g")), Some(here));
        assert_eq!(file(r"C:\windows\system32\services.exe", Some("/g")), None);
        assert_eq!(file(r"S:\common\a.exe", None), None);
        assert_eq!(file("/bin/sh", Some("/g")), None);
        assert_eq!(windows_file(&[], None), None);
    }

    #[test]
    fn reads_the_steam_number_from_a_command() {
        let command = |parts: &[&str]| parts.iter().map(Into::into).collect::<Vec<_>>();
        let reaper = command(&["/steam/reaper", "SteamLaunch", "AppId=10", "--", "game"]);
        assert_eq!(steam_app(&reaper).as_deref(), Some("10"));
        assert_eq!(steam_app(&command(&["game", "SteamLaunch"])), None);
        assert_eq!(steam_app(&[]), None);
    }
}
