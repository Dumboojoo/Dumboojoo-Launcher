//! Mods: themes, language packs and scripts from the folder `mods`.
//!
//! A mod is only ever data. Themes are checked value by value, language packs are only
//! texts, and scripts run in an engine of their own that can do almost nothing.

mod color;
pub mod engine;
mod files;
mod install;
mod language;
mod manifest;
mod script;
mod theme;
mod watch;

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use self::{
    language::Language,
    manifest::{Manifest, one_line},
    script::{GameInfo, Host, Message, Panel, Script, Storage, View},
    theme::Theme,
};
pub use self::{manifest::Permission, script::Place, theme::Asset, watch::Watcher};
use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    library::{Game, Library, now},
    playtime::Running,
    settings,
    state::AppState,
};

/// The interface asks for everything again after this.
const CHANGED: &str = "mods-changed";
const PANEL: &str = "mod-panel";
const NOTE: &str = "mod-note";
/// Starts the app without any mods.
pub const SAFE_MODE: &str = "--safe-mode";

/// Nobody can tell this early that the interface hangs.
const HASTY: Duration = Duration::from_secs(2);

/// What the user agreed to, for the id of every mod that is switched on.
pub type Approved = BTreeMap<String, Approval>;

/// Folder and author belong to it, because anyone can use the id of another mod.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Approval {
    pub folder: String,
    pub author: String,
    pub permissions: Vec<Permission>,
    /// Whether the user was asked about a script. Even one without permissions needs that.
    #[serde(default)]
    pub script: bool,
}

pub struct Mods {
    pub folder: PathBuf,
    /// Exists while a start with mods is not finished. If it is there at the next start,
    /// something went wrong.
    marker: PathBuf,
    inner: Mutex<Inner>,
    watcher: Mutex<Option<Watcher>>,
}

#[derive(Default)]
struct Inner {
    started: bool,
    /// When the start with mods began.
    marked: Option<Instant>,
    /// The interface has worked with these mods at least for a moment.
    drawn: bool,
    safe_mode: Option<SafeMode>,
    approved: Approved,
    list: Vec<Mod>,
    scripts: HashMap<String, RunningScript>,
    /// Scripts that stopped, together with the code that did it.
    failed: HashMap<String, (String, AppError)>,
    view: Option<View>,
    playing: Vec<Running>,
    /// Tells a script from the one that ran before it.
    runs: u64,
}

struct RunningScript {
    run: u64,
    code: String,
    permissions: Vec<Permission>,
    script: Script,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SafeMode {
    Chosen,
    /// The last start with mods was never finished.
    Crashed,
}

struct Mod {
    folder: PathBuf,
    content: AppResult<Content>,
    /// Known even if something else in the mod is wrong.
    manifest: Option<Manifest>,
}

#[derive(Default)]
struct Content {
    theme: Option<Theme>,
    languages: Vec<Language>,
    script: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Status {
    Off,
    On,
    /// Switched on, but it wants more than the user has agreed to.
    Asks,
    /// Its script has failed.
    Stopped,
    Broken,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModInfo {
    /// The name of its folder. Unlike the id, it is always there and never twice.
    folder: String,
    id: Option<String>,
    name: String,
    version: String,
    author: String,
    description: String,
    permissions: Vec<Permission>,
    has_theme: bool,
    has_script: bool,
    languages: Vec<String>,
    enabled: bool,
    status: Status,
    problem: Option<AppError>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModList {
    mods: Vec<ModInfo>,
    safe_mode: Option<SafeMode>,
}

/// What themes and language packs change in every window.
#[derive(Debug, Serialize)]
pub struct Look {
    theme: Option<Theme>,
    languages: Vec<Language>,
}

#[derive(Debug, Serialize)]
pub struct Installed {
    id: String,
    replaced: bool,
}

#[derive(Serialize, Clone)]
struct PanelOf<'a> {
    #[serde(rename = "mod")]
    id: &'a str,
    name: &'a str,
    #[serde(flatten)]
    panel: Panel,
}

impl Mod {
    /// Without `everything`, a mod that is only listed cannot do any harm.
    fn read(folder: PathBuf, everything: bool) -> Self {
        match manifest::read(&folder) {
            Ok(manifest) => Self {
                content: if everything {
                    Content::read(&folder, &manifest)
                } else {
                    Ok(Content::default())
                },
                folder,
                manifest: Some(manifest),
            },
            Err(error) => Self {
                folder,
                content: Err(error),
                manifest: None,
            },
        }
    }

    fn folder_name(&self) -> String {
        files::name(&self.folder)
    }

    fn id(&self) -> Option<&str> {
        self.manifest.as_ref().map(|manifest| manifest.id.as_str())
    }

    fn name(&self) -> String {
        self.manifest.as_ref().map_or_else(
            || one_line(&self.folder_name()),
            |manifest| manifest.name.clone(),
        )
    }

    /// What the user has agreed to for exactly this mod.
    fn approval<'a>(&self, approved: &'a Approved) -> Option<&'a Approval> {
        let manifest = self.manifest.as_ref()?;
        approved.get(&manifest.id).filter(|approval| {
            approval.folder == self.folder_name() && approval.author == manifest.author
        })
    }

    /// The content, if the user has agreed to everything it wants.
    fn active(&self, approved: &Approved) -> Option<(&Manifest, &Content)> {
        let (manifest, content) = (self.manifest.as_ref()?, self.content.as_ref().ok()?);
        let approval = self.approval(approved)?;
        let mut wanted = manifest.permissions.iter();
        let agreed = wanted.all(|wanted| approval.permissions.contains(wanted))
            && (approval.script || manifest.script.is_none());
        agreed.then_some((manifest, content))
    }
}

impl Content {
    fn read(folder: &Path, manifest: &Manifest) -> AppResult<Self> {
        let theme = manifest.theme.as_deref();
        let script = manifest.script.as_deref();
        Ok(Self {
            theme: theme.map(|file| theme::read(folder, file)).transpose()?,
            languages: manifest
                .languages
                .iter()
                .map(|file| language::read(folder, file))
                .collect::<AppResult<_>>()?,
            script: script
                .map(|file| manifest::read_text(&files::inside(folder, file)?, script::MAX_SCRIPT))
                .transpose()?,
        })
    }
}

fn scan(folder: &Path, everything: bool) -> Vec<Mod> {
    let mut folders: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        // Links are neither files nor folders here.
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter(|entry| {
            let name = entry.file_name();
            !name.to_string_lossy().starts_with(install::TEMPORARY)
        })
        .map(|entry| entry.path())
        .collect();
    folders.sort();
    let found: Vec<Mod> = folders
        .into_iter()
        .map(|folder| Mod::read(folder, everything))
        .collect();
    let mut count = HashMap::new();
    for id in found.iter().filter_map(Mod::id) {
        *count.entry(id.to_owned()).or_insert(0) += 1;
    }
    found
        .into_iter()
        .map(|mut found| {
            // Nobody can tell which of them the user means, so none of them is used.
            if let Some(id) = found.id()
                && count.get(id).is_some_and(|count| *count > 1)
            {
                let details = format!("another mod has the id {id} as well");
                found.content =
                    Err(AppError::new(ErrorCode::ModRead, Cause::ModDuplicate).details(details));
            }
            let name = found.name();
            found.content = found.content.map_err(|error| error.with("mod", name));
            found
        })
        .collect()
}

impl Inner {
    fn info(&self, one: &Mod) -> ModInfo {
        let manifest = one.manifest.as_ref();
        let id = one.id();
        let enabled = one.approval(&self.approved).is_some()
            && !matches!(&one.content, Err(error) if error.cause == Cause::ModDuplicate);
        let failed = id
            .and_then(|id| self.failed.get(id))
            .map(|(_, error)| error);
        let (status, problem) = match &one.content {
            Err(error) => (Status::Broken, Some(error)),
            Ok(_) if !enabled => (Status::Off, None),
            Ok(_) if one.active(&self.approved).is_none() => (Status::Asks, None),
            Ok(_) if failed.is_some() => (Status::Stopped, failed),
            Ok(_) => (Status::On, None),
        };
        let text = |part: fn(&Manifest) -> &String| manifest.map(part).cloned().unwrap_or_default();
        ModInfo {
            folder: one.folder_name(),
            id: id.map(str::to_owned),
            name: one.name(),
            version: text(|manifest| &manifest.version),
            author: text(|manifest| &manifest.author),
            description: text(|manifest| &manifest.description),
            permissions: manifest
                .map(|manifest| manifest.permissions.clone())
                .unwrap_or_default(),
            has_theme: manifest.is_some_and(|manifest| manifest.theme.is_some()),
            has_script: manifest.is_some_and(|manifest| manifest.script.is_some()),
            languages: one.content.as_ref().map_or_else(
                |_| Vec::new(),
                |content| {
                    let names = content.languages.iter();
                    names.map(|one| one.name.clone()).collect()
                },
            ),
            enabled,
            status,
            problem: problem.cloned(),
        }
    }

    fn active(&self) -> impl Iterator<Item = (&Manifest, &Content)> {
        self.list
            .iter()
            .filter(|_| self.safe_mode.is_none())
            .filter_map(|one| one.active(&self.approved))
    }

    fn theme(&self) -> Option<&Theme> {
        self.active()
            .find_map(|(_, content)| content.theme.as_ref())
    }

    /// Also for a mod whose `mod.json` cannot be read any more. The id is then the one the
    /// user has agreed to, or the name of the folder, as after every installation.
    fn id_of(&self, one: &Mod) -> String {
        let folder = one.folder_name();
        one.id()
            .or_else(|| {
                let mut approved = self.approved.iter();
                approved
                    .find(|(_, approval)| approval.folder == folder)
                    .map(|(id, _)| id.as_str())
            })
            .unwrap_or(&folder)
            .to_owned()
    }

    fn by_id(&self, id: &str) -> AppResult<&Mod> {
        self.list
            .iter()
            .find(|one| one.id() == Some(id) && one.content.is_ok())
            .ok_or_else(|| AppError::new(ErrorCode::ModChange, Cause::ModGone).details(id))
    }

    /// Starts, stops and replaces scripts, so that they match the list.
    fn update_scripts(&mut self, app: &AppHandle) {
        let wanted: HashMap<String, (String, Vec<Permission>, String)> = self
            .active()
            .filter_map(|(manifest, content)| {
                let code = content.script.clone()?;
                let permissions = manifest.permissions.clone();
                Some((
                    manifest.id.clone(),
                    (code, permissions, manifest.name.clone()),
                ))
            })
            .collect();
        self.scripts.retain(|id, running| {
            wanted.get(id).is_some_and(|(code, permissions, _)| {
                *code == running.code && *permissions == running.permissions
            })
        });
        // A changed script gets a new chance.
        self.failed
            .retain(|id, (code, _)| wanted.get(id).is_some_and(|(new, ..)| new == code));
        for (id, (code, permissions, name)) in wanted {
            if self.scripts.contains_key(&id) || self.failed.contains_key(&id) {
                continue;
            }
            self.runs += 1;
            let run = self.runs;
            let host = AppHost {
                app: app.clone(),
                id: id.clone(),
                name,
                run,
            };
            match Script::start(code.clone(), permissions.clone(), host) {
                Ok(script) => {
                    script.send(Message::Show(self.view.clone()));
                    self.scripts.insert(
                        id,
                        RunningScript {
                            run,
                            code,
                            permissions,
                            script,
                        },
                    );
                }
                Err(error) => {
                    let error = AppError::from_io(ErrorCode::ModScript, &error);
                    self.failed.insert(id, (code, error));
                }
            }
        }
    }
}

impl Mods {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            folder: data_dir.join("mods"),
            marker: data_dir.join("mods-starting"),
            inner: Mutex::default(),
            watcher: Mutex::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Loads all mods, once per start. Problems with them never stop the app.
    pub fn start(app: &AppHandle, safe_mode: bool) -> AppResult<()> {
        let state = app.state::<AppState>();
        let mods = &state.mods;
        let approved = state.with_db(|db| mods.approved(db))?;
        let playing = state.tracker.running();
        {
            let mut inner = mods.lock();
            if inner.started {
                return Ok(());
            }
            inner.started = true;
            inner.playing = playing;
            if approved.is_empty() {
                // Then no mod can be the reason.
                let _ = fs::remove_file(&mods.marker);
            }
            inner.safe_mode = if mods.marker.exists() {
                Some(SafeMode::Crashed)
            } else if safe_mode {
                Some(SafeMode::Chosen)
            } else {
                None
            };
            if inner.safe_mode.is_some() {
                log::info!("Mods are off: {:?}", inner.safe_mode);
            } else if !approved.is_empty() {
                mods.mark(&mut inner);
            }
        }
        install::clean(&mods.folder);
        mods.refresh(app)
    }

    /// Makes the folder and watches it, also after someone has deleted it. `again` helps
    /// if another folder has taken its place, which nobody notices otherwise.
    pub fn watch(&self, app: &AppHandle, again: bool) {
        let mut watcher = self.watcher.lock().unwrap_or_else(PoisonError::into_inner);
        if watcher.is_some() && self.folder.is_dir() && !again {
            return;
        }
        // As long as it is watched, Windows does not let go of a deleted folder.
        *watcher = None;
        if let Err(error) = fs::create_dir_all(&self.folder) {
            log::warn!("The folder for mods could not be made: {error}");
            return;
        }
        match watch::start(app, &self.folder) {
            Ok(started) => *watcher = Some(started),
            // There is a button for it as well.
            Err(error) => log::warn!("Changes to mods are not noticed: {error}"),
        }
    }

    fn mark(&self, inner: &mut Inner) {
        inner.marked = Some(Instant::now());
        inner.drawn = false;
        if let Err(error) = fs::write(&self.marker, "") {
            log::warn!("The start with mods could not be marked: {error}");
        }
    }

    /// The interface shows something and reacts.
    pub fn drawn(&self) {
        self.lock().drawn = true;
    }

    /// The app is closed as usual. That is no good sign if the interface never worked,
    /// because then the user had no other choice.
    pub fn closed(&self) {
        let fine = {
            let inner = self.lock();
            let hasty = |marked: Instant| marked.elapsed() < HASTY;
            inner.drawn || inner.marked.is_none_or(hasty)
        };
        if fine {
            self.ready();
        }
    }

    /// Before the app is replaced. Looking for mods again starts them.
    pub fn stop_scripts(&self) {
        self.lock().scripts.clear();
    }

    /// The start with mods has worked.
    pub fn ready(&self) {
        // After a failed start it stays until the user wants the mods back.
        if self.lock().safe_mode != Some(SafeMode::Crashed) && self.marker.exists() {
            let _ = fs::remove_file(&self.marker);
        }
    }

    pub fn set_safe_mode(&self, app: &AppHandle, enabled: bool) -> AppResult<()> {
        {
            let mut inner = self.lock();
            if enabled && inner.safe_mode.is_some() {
                return Ok(());
            }
            inner.safe_mode = enabled.then_some(SafeMode::Chosen);
            // Everything gets a new chance.
            inner.failed.clear();
            if !enabled && !inner.approved.is_empty() {
                self.mark(&mut inner);
            } else if !enabled || inner.drawn {
                let _ = fs::remove_file(&self.marker);
            }
        }
        self.refresh(app)
    }

    /// Reads the folder again and brings everything in line with it.
    pub fn refresh(&self, app: &AppHandle) -> AppResult<()> {
        self.watch(app, false);
        {
            let mut inner = self.lock();
            // Under the lock, so that an older list never replaces a newer one.
            inner.approved = app.state::<AppState>().with_db(|db| self.approved(db))?;
            // Whatever broke the last start is no longer switched on.
            if inner.approved.is_empty() && inner.safe_mode == Some(SafeMode::Crashed) {
                inner.safe_mode = None;
                let _ = fs::remove_file(&self.marker);
            }
            inner.list = scan(&self.folder, inner.safe_mode.is_none());
            inner.update_scripts(app);
        }
        tell(app, CHANGED, ());
        Ok(())
    }

    /// Forgets mods whose folder is gone. Whatever comes in its place asks again.
    fn approved(&self, db: &Connection) -> AppResult<Approved> {
        let mut approved = settings::mods(db)?;
        let before = approved.len();
        approved.retain(|_, approval| self.folder.join(&approval.folder).is_dir());
        if approved.len() < before {
            settings::set_mods(db, &approved)?;
        }
        Ok(approved)
    }

    pub fn list(&self) -> ModList {
        let inner = self.lock();
        ModList {
            mods: inner.list.iter().map(|one| inner.info(one)).collect(),
            safe_mode: inner.safe_mode,
        }
    }

    pub fn look(&self) -> Look {
        let inner = self.lock();
        let mut seen = HashSet::new();
        Look {
            theme: inner.theme().cloned(),
            languages: inner
                .active()
                .flat_map(|(_, content)| &content.languages)
                .filter(|language| seen.insert(&language.code))
                .cloned()
                .collect(),
        }
    }

    /// The picture or font of the active theme. Nothing else of a mod can be loaded.
    pub fn asset(&self, name: &str) -> Option<Asset> {
        let (kind, stamp) = name.split_once('/')?;
        let theme = self.lock().theme().cloned()?;
        let asset = match kind {
            "background" => theme.background,
            "font" => theme.font,
            _ => None,
        };
        asset.filter(|asset| asset.stamp == stamp)
    }

    pub fn install(&self, app: &AppHandle, from: &Path) -> AppResult<Installed> {
        self.watch(app, false);
        // Copying can take a while, so it happens before the lock.
        let prepared = install::prepare(&self.folder, from)?;
        let id = prepared.manifest.id.clone();
        let replaced = {
            let inner = self.lock();
            let old = inner.list.iter().find(|one| one.id() == Some(&id));
            prepared.keep(&self.folder, old.map(|one| one.folder.as_path()))?;
            // It may be a completely different one, so the user decides again.
            app.state::<AppState>().with_db(|db| {
                change(db, |approved| {
                    approved.remove(&id);
                })
            })?;
            old.is_some()
        };
        self.refresh(app)?;
        Ok(Installed { id, replaced })
    }

    /// `permissions` and `script` are what the user has seen.
    pub fn enable(
        &self,
        app: &AppHandle,
        id: &str,
        permissions: &[Permission],
        script: bool,
    ) -> AppResult<()> {
        {
            let mut inner = self.lock();
            let has_theme = |one: &Mod| {
                one.manifest
                    .as_ref()
                    .is_some_and(|manifest| manifest.theme.is_some())
            };
            // Two themes at once would only be a mess.
            let others: Vec<String> = if has_theme(inner.by_id(id)?) {
                inner
                    .list
                    .iter()
                    .filter(|one| has_theme(one))
                    .filter_map(|one| one.id().map(str::to_owned))
                    .filter(|other| other != id)
                    .collect()
            } else {
                Vec::new()
            };
            let one = inner.by_id(id)?;
            let approval = Approval {
                folder: one.folder_name(),
                author: one
                    .manifest
                    .as_ref()
                    .map(|manifest| manifest.author.clone())
                    .unwrap_or_default(),
                permissions: permissions.to_vec(),
                script,
            };
            app.state::<AppState>().with_db(|db| {
                change(db, |approved| {
                    approved.retain(|other, _| !others.contains(other));
                    approved.insert(id.to_owned(), approval);
                })
            })?;
            inner.failed.remove(id);
        }
        self.refresh(app)
    }

    pub fn disable(&self, app: &AppHandle, id: &str) -> AppResult<()> {
        app.state::<AppState>().with_db(|db| {
            change(db, |approved| {
                approved.remove(id);
            })
        })?;
        self.refresh(app)
    }

    /// Removes the folder of the mod and everything it has stored.
    pub fn remove(&self, app: &AppHandle, folder: &str) -> AppResult<()> {
        {
            let inner = self.lock();
            let gone = || AppError::new(ErrorCode::ModChange, Cause::ModGone).details(folder);
            let one = inner
                .list
                .iter()
                .find(|one| one.folder_name() == folder)
                .ok_or_else(gone)?;
            fs::remove_dir_all(&one.folder).map_err(|error| {
                AppError::from_io(ErrorCode::ModChange, &error).with("mod", one.name())
            })?;
            // Another mod with the same id keeps the notes, but nobody has agreed to it.
            let id = inner.id_of(one);
            let twice = inner
                .list
                .iter()
                .any(|other| other.id() == Some(&id) && other.folder != one.folder);
            app.state::<AppState>().with_db(|db| {
                change(db, |approved| {
                    approved.remove(&id);
                })?;
                if twice {
                    return Ok(());
                }
                settings::delete_mod_data(db, &id)
            })?;
        }
        self.refresh(app)
    }

    /// A page with areas for mods was opened or left.
    pub fn show(&self, view: Option<View>) {
        let mut inner = self.lock();
        for running in inner.scripts.values() {
            running.script.send(Message::Show(view.clone()));
        }
        inner.view = view;
    }

    pub fn click(&self, id: &str, action: u32) {
        if let Some(running) = self.lock().scripts.get(id) {
            running.script.send(Message::Click(action));
        }
    }

    /// Tells the scripts which games have started or ended since the last time.
    pub fn playing(&self, app: &AppHandle, running: &[Running]) {
        let mut inner = self.lock();
        let before = std::mem::replace(&mut inner.playing, running.to_vec());
        if inner.scripts.is_empty() {
            return;
        }
        let news = news(&before, running, now());
        if news.is_empty() {
            return;
        }
        let state = app.state::<AppState>();
        for (id, minutes) in news {
            // The game may have been removed meanwhile.
            let Ok(game) = state.with_db(|db| Library::new(db).game(id)) else {
                continue;
            };
            let game = GameInfo::from(game);
            let message = match minutes {
                None => Message::Event {
                    name: "game-started",
                    data: json!({ "game": game }),
                },
                Some(minutes) => Message::Event {
                    name: "game-ended",
                    data: json!({ "game": game, "minutes": minutes }),
                },
            };
            for running in inner.scripts.values() {
                running.script.send(message.clone());
            }
        }
    }

    fn script_failed(&self, app: &AppHandle, host: &AppHost, error: AppError) {
        error.log();
        {
            let mut inner = self.lock();
            // It could have been replaced by a new one in the meantime.
            if inner
                .scripts
                .get(&host.id)
                .is_none_or(|one| one.run != host.run)
            {
                return;
            }
            if let Some(running) = inner.scripts.remove(&host.id) {
                let error = error.with("mod", &host.name);
                inner.failed.insert(host.id.clone(), (running.code, error));
            }
        }
        tell(app, CHANGED, ());
    }

    fn is_running(&self, host: &AppHost) -> bool {
        let inner = self.lock();
        inner
            .scripts
            .get(&host.id)
            .is_some_and(|one| one.run == host.run)
    }
}

fn tell(app: &AppHandle, event: &str, content: impl Serialize + Clone) {
    if let Err(error) = app.emit(event, content) {
        log::warn!("Could not tell the interface about a mod: {error}");
    }
}

fn change(db: &Connection, work: impl FnOnce(&mut Approved)) -> AppResult<()> {
    let mut approved = settings::mods(db)?;
    work(&mut approved);
    settings::set_mods(db, &approved)
}

/// The games that differ between two lists. With minutes if they have ended.
fn news(before: &[Running], after: &[Running], now: i64) -> Vec<(i64, Option<i64>)> {
    let missing_in =
        |list: &[Running], one: &Running| list.iter().all(|other| other.game_id != one.game_id);
    let ended = before
        .iter()
        .filter(|one| missing_in(after, one))
        .map(|one| (one.game_id, Some((now - one.started_at).max(0) / 60)));
    let started = after
        .iter()
        .filter(|one| missing_in(before, one))
        .map(|one| (one.game_id, None));
    ended.chain(started).collect()
}

/// `game` is only for the page of a game.
pub fn view(db: &Connection, place: Place, game: Option<i64>) -> AppResult<View> {
    let game = game.map(|id| Library::new(db).game(id)).transpose()?;
    Ok(View {
        place,
        game: game.map(GameInfo::from),
    })
}

impl From<Game> for GameInfo {
    fn from(game: Game) -> Self {
        Self {
            id: game.id,
            name: game.name,
            source: game.source,
            favorite: game.favorite,
            playtime_minutes: game.playtime_minutes,
            last_played_at: game.last_played_at,
        }
    }
}

/// Connects a script to the app.
struct AppHost {
    app: AppHandle,
    id: String,
    name: String,
    run: u64,
}

impl Host for AppHost {
    fn games(&self) -> AppResult<Vec<GameInfo>> {
        let games = self
            .app
            .state::<AppState>()
            .with_db(|db| Library::new(db).games())?;
        Ok(games.into_iter().map(GameInfo::from).collect())
    }

    fn notify(&self, text: String) {
        tell(&self.app, NOTE, json!({ "name": self.name, "text": text }));
    }

    fn panel(&self, panel: Panel) {
        if self.app.state::<AppState>().mods.is_running(self) {
            let (id, name) = (&self.id, &self.name);
            tell(&self.app, PANEL, PanelOf { id, name, panel });
        }
    }

    fn load(&self) -> AppResult<Storage> {
        self.app
            .state::<AppState>()
            .with_db(|db| settings::mod_data(db, &self.id))
    }

    fn save(&self, storage: &Storage) -> AppResult<()> {
        let state = self.app.state::<AppState>();
        // A mod that was just removed must not leave anything behind.
        if !state.mods.is_running(self) {
            return Ok(());
        }
        state.with_db(|db| settings::set_mod_data(db, &self.id, storage))
    }

    fn failed(&self, error: AppError) {
        let state = self.app.state::<AppState>();
        state.mods.script_failed(&self.app, self, error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(folder: &Path, name: &str, files: &[(&str, &str)]) {
        let folder = folder.join(name);
        fs::create_dir_all(&folder).unwrap();
        for (file, text) in files {
            fs::write(folder.join(file), text).unwrap();
        }
    }

    fn manifest(id: &str, rest: &str) -> String {
        format!(
            r#"{{ "id": "{id}", "name": "Mod {id}", "version": "1", "author": "A", "apiVersion": 1, {rest} }}"#
        )
    }

    fn inner(folder: &Path) -> Inner {
        Inner {
            list: scan(folder, true),
            ..Inner::default()
        }
    }

    fn approval(folder: &str, permissions: &[Permission]) -> Approval {
        Approval {
            folder: folder.to_owned(),
            author: "A".to_owned(),
            permissions: permissions.to_vec(),
            script: true,
        }
    }

    #[test]
    fn finds_mods_and_their_problems() {
        let dir = tempfile::tempdir().unwrap();
        let theme = manifest("night", r#""theme": "theme.css""#);
        let good = [
            ("mod.json", theme.as_str()),
            ("theme.css", ":root { --dl-bg: #001 }"),
        ];
        write(dir.path(), "a", &good);
        write(dir.path(), "b", &good);
        write(dir.path(), "c", &[("mod.json", "{")]);
        write(
            dir.path(),
            "d",
            &[("mod.json", &manifest("x", r#""script": "main.js""#))],
        );
        write(dir.path(), "e", &[]);
        write(dir.path(), ".new-1", &good);
        fs::write(dir.path().join("readme.txt"), "").unwrap();

        let inner = inner(dir.path());
        let found: Vec<_> = inner
            .list
            .iter()
            .map(|one| inner.info(one))
            .map(|info| {
                (
                    info.folder,
                    info.name,
                    info.problem.map(|error| error.cause),
                )
            })
            .collect();
        let expected = [
            ("a", "Mod night", Some(Cause::ModDuplicate)),
            ("b", "Mod night", Some(Cause::ModDuplicate)),
            ("c", "c", Some(Cause::ManifestInvalid)),
            ("d", "Mod x", Some(Cause::ModFileMissing)),
            ("e", "e", Some(Cause::ManifestMissing)),
        ];
        let expected = expected.map(|(folder, name, cause)| (folder.into(), name.into(), cause));
        assert_eq!(found, expected);
    }

    #[test]
    fn the_examples_work() {
        let list = scan(Path::new("../examples/mods"), true);
        assert_eq!(list.len(), 2);
        for one in list {
            assert!(one.content.is_ok(), "{:?}", one.content.err());
        }
    }

    /// Whoever reads the guide has to find everything, and nothing that does not exist.
    #[test]
    fn the_guide_is_complete() {
        let guide = fs::read_to_string("../docs/MODDING.md").unwrap();
        for name in theme::names() {
            assert!(guide.contains(&format!("`{name}`")), "{name}");
        }
        let documented = guide.split('`').filter(|part| part.starts_with("--dl-"));
        for name in documented {
            assert!(theme::names().any(|known| known == name), "{name}");
        }
    }

    #[test]
    fn needs_a_new_answer_for_new_permissions() {
        let dir = tempfile::tempdir().unwrap();
        let script = manifest(
            "log",
            r#""script": "main.js", "permissions": ["games", "events"]"#,
        );
        write(dir.path(), "log", &[("mod.json", &script), ("main.js", "")]);
        let mut inner = inner(dir.path());
        let status = |inner: &Inner| inner.info(&inner.list[0]).status;
        assert_eq!(status(&inner), Status::Off);
        inner
            .approved
            .insert("log".to_owned(), approval("log", &[Permission::Games]));
        assert_eq!(status(&inner), Status::Asks);
        assert_eq!(inner.active().count(), 0);
        let both = [Permission::Events, Permission::Games];
        // The same id in another folder or by someone else is another mod.
        let mut foreign = approval("log", &both);
        foreign.author = "B".to_owned();
        for other in [approval("other", &both), foreign] {
            inner.approved.insert("log".to_owned(), other);
            assert_eq!(status(&inner), Status::Off);
            assert_eq!(inner.active().count(), 0);
        }
        inner
            .approved
            .insert("log".to_owned(), approval("log", &both));
        assert_eq!(status(&inner), Status::On);
        assert_eq!(inner.active().count(), 1);
        inner.safe_mode = Some(SafeMode::Chosen);
        assert_eq!(inner.active().count(), 0);
    }

    #[test]
    fn only_the_active_theme_can_be_loaded() {
        let dir = tempfile::tempdir().unwrap();
        let mods = Mods::new(dir.path());
        let theme = manifest("night", r#""theme": "theme.css""#);
        let css = ":root { --dl-background: url(a.png) }";
        write(
            &mods.folder,
            "night",
            &[("mod.json", &theme), ("theme.css", css)],
        );
        let picture = mods.folder.join("night").join("a.png");
        image::RgbImage::new(2, 2).save(picture).unwrap();
        *mods.lock() = inner(&mods.folder);
        assert!(mods.look().theme.is_none());
        let agreed = approval("night", &[]);
        mods.lock().approved.insert("night".to_owned(), agreed);
        let stamp = mods.look().theme.unwrap().background.unwrap().stamp;
        assert!(mods.asset(&format!("background/{stamp}")).is_some());
        for wrong in ["background/1", "font/1", "background", "../a.png", ""] {
            assert!(mods.asset(wrong).is_none());
        }
    }

    #[test]
    fn a_failed_start_is_remembered_until_the_user_decides() {
        let dir = tempfile::tempdir().unwrap();
        let mods = Mods::new(dir.path());
        mods.mark(&mut mods.lock());
        mods.lock().safe_mode = Some(SafeMode::Crashed);
        mods.ready();
        assert!(mods.marker.exists());
        mods.lock().safe_mode = None;
        mods.ready();
        assert!(!mods.marker.exists());
    }

    #[test]
    fn closing_a_window_that_never_worked_is_a_failed_start() {
        let dir = tempfile::tempdir().unwrap();
        let mods = Mods::new(dir.path());
        mods.mark(&mut mods.lock());
        mods.lock().marked = Instant::now().checked_sub(HASTY * 2);
        mods.closed();
        assert!(mods.marker.exists());
        mods.drawn();
        mods.closed();
        assert!(!mods.marker.exists());
        // Closed at once, before anything could be seen.
        mods.mark(&mut mods.lock());
        mods.closed();
        assert!(!mods.marker.exists());
    }

    #[test]
    fn a_theme_cannot_become_a_script_in_silence() {
        let dir = tempfile::tempdir().unwrap();
        let files = |rest| [("mod.json", manifest("a", rest)), ("m.js", String::new())];
        let write = |rest| {
            for (file, text) in files(rest) {
                write(dir.path(), "a", &[(file, text.as_str())]);
            }
            let mut inner = inner(dir.path());
            let mut agreed = approval("a", &[]);
            agreed.script = false;
            inner.approved.insert("a".to_owned(), agreed);
            inner.info(&inner.list[0]).status
        };
        super::fs::create_dir_all(dir.path().join("a")).unwrap();
        fs::write(dir.path().join("a/t.css"), ":root { --dl-gap: 20px }").unwrap();
        assert_eq!(write(r#""theme": "t.css""#), Status::On);
        assert_eq!(write(r#""script": "m.js""#), Status::Asks);
    }

    #[test]
    fn finds_the_id_of_a_broken_mod() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "folder", &[("mod.json", "{")]);
        let mut inner = inner(dir.path());
        assert_eq!(inner.id_of(&inner.list[0]), "folder");
        inner
            .approved
            .insert("log".to_owned(), approval("folder", &[]));
        assert_eq!(inner.id_of(&inner.list[0]), "log");
    }

    #[test]
    fn a_mod_that_is_gone_has_to_ask_again() {
        let dir = tempfile::tempdir().unwrap();
        let mods = Mods::new(dir.path());
        let db = crate::db::open_in_memory();
        fs::create_dir_all(mods.folder.join("here")).unwrap();
        let both = Approved::from([
            ("a".to_owned(), approval("here", &[])),
            ("b".to_owned(), approval("gone", &[])),
        ]);
        settings::set_mods(&db, &both).unwrap();
        let left = mods.approved(&db).unwrap();
        assert_eq!(left.keys().collect::<Vec<_>>(), ["a"]);
        assert_eq!(settings::mods(&db).unwrap(), left);
    }

    #[test]
    fn notices_starts_and_ends() {
        let game = |game_id, started_at| Running {
            game_id,
            started_at,
        };
        let before = [game(1, 0), game(2, 60)];
        let after = [game(2, 90), game(3, 600)];
        assert_eq!(news(&before, &after, 610), [(1, Some(10)), (3, None)]);
        assert!(news(&after, &after, 700).is_empty());
    }
}
