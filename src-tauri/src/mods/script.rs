//! The launcher's side of a script: starts its process, hands over what happens, and
//! decides about everything the script asks for.
//!
//! The process itself is in `engine.rs`. Nothing it sends is trusted: every call is
//! checked here against the permissions of the mod.

use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{
    engine::{self, FromEngine, Reason, ToEngine},
    manifest::{Permission, one_line},
};
use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    sources::SourceId,
};

pub const MAX_SCRIPT: u64 = 1024 * 1024;
/// More than the longest message, in case its JSON is mostly escapes.
const MAX_LINE: u64 = 2 * 1024 * 1024;
const MAX_STORAGE: usize = 64 * 1024;
const MAX_ELEMENTS: usize = 40;
const MAX_ITEMS: usize = 50;
const MAX_LETTERS: usize = 300;
/// Notifications in a minute. More would only cover each other.
const MAX_NOTES: usize = 3;
const MINUTE: Duration = Duration::from_secs(60);

/// What a script may know about a game. No paths, and nothing about the account.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameInfo {
    pub id: i64,
    pub name: String,
    pub source: SourceId,
    pub favorite: bool,
    pub playtime_minutes: u32,
    pub last_played_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    pub place: Place,
    /// Only on the page of a game.
    pub game: Option<GameInfo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Home,
    Game,
    Statistics,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Panel {
    pub place: Place,
    pub game: Option<i64>,
    pub title: String,
    pub content: Vec<Element>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Element {
    Text { text: String },
    Stat { label: String, value: String },
    Progress { label: String, value: f64 },
    List { items: Vec<String> },
    Button { label: String, action: u32 },
}

pub type Storage = BTreeMap<String, Value>;

/// Everything outside of the engine.
pub trait Host: Send + 'static {
    fn games(&self) -> Result<Vec<GameInfo>, AppError>;
    fn notify(&self, text: String);
    fn panel(&self, panel: Panel);
    fn load(&self) -> Result<Storage, AppError>;
    fn save(&self, storage: &Storage) -> Result<(), AppError>;
    /// The script has stopped because of this.
    fn failed(&self, error: AppError);
}

#[derive(Debug, Clone)]
pub enum Message {
    Event {
        name: &'static str,
        data: Value,
    },
    /// `None` if no page with areas is open.
    Show(Option<View>),
    Click(u32),
}

/// A running script. Its process ends when this is dropped.
pub struct Script {
    messages: Sender<Message>,
    stopped: Arc<AtomicBool>,
    process: Option<Process>,
}

type Process = Arc<Mutex<Child>>;

/// The two ends of the engine, and its process if it has one.
struct Engine {
    input: Box<dyn Write + Send>,
    output: Box<dyn BufRead + Send>,
    process: Option<Process>,
}

impl Script {
    pub fn start(
        code: String,
        permissions: Vec<Permission>,
        host: impl Host,
    ) -> std::io::Result<Self> {
        let mut command = Command::new(std::env::current_exe()?);
        command
            .arg(engine::ARGUMENT)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command.spawn()?;
        let ends = child.stdin.take().zip(child.stdout.take());
        let process = Arc::new(Mutex::new(child));
        let Some((input, output)) = ends else {
            return Err(std::io::Error::other("the process has no input or output"));
        };
        let engine = Engine {
            input: Box::new(input),
            output: Box::new(BufReader::new(output)),
            process: Some(process),
        };
        Self::with(engine, code, permissions, host)
    }

    fn with(
        mut engine: Engine,
        code: String,
        permissions: Vec<Permission>,
        host: impl Host,
    ) -> std::io::Result<Self> {
        let (messages, inbox) = mpsc::channel();
        let stopped = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stopped);
        let process = engine.process.clone();
        let mut desk = Desk::new(host, permissions);
        thread::Builder::new().name("mod".into()).spawn(move || {
            let result = desk.serve(&mut engine, code, &inbox);
            // Also collects the process, so that none is left behind.
            let ending = engine.process.as_ref().and_then(end);
            if let Err(error) = result
                && !flag.load(Ordering::Relaxed)
            {
                desk.host.failed(error.unwrap_or_else(|| lost(ending)));
            }
        })?;
        Ok(Self {
            messages,
            stopped,
            process,
        })
    }

    /// Never waits. A script that has already stopped does not listen any more.
    pub fn send(&self, message: Message) {
        let _ = self.messages.send(message);
    }
}

impl Drop for Script {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
        if let Some(process) = &self.process {
            let _ = process
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .kill();
        }
    }
}

/// Gives the process a moment to end on its own and returns its last word.
fn end(process: &Process) -> Option<i32> {
    // Only for a moment each time, so that nobody has to wait who wants to end it.
    let child = || process.lock().unwrap_or_else(PoisonError::into_inner);
    let until = Instant::now() + Duration::from_millis(500);
    while Instant::now() < until {
        let news = child().try_wait();
        match news {
            Ok(Some(status)) => return status.code(),
            Ok(None) => thread::sleep(Duration::from_millis(10)),
            Err(_) => break,
        }
    }
    let mut child = child();
    let _ = child.kill();
    child.wait().ok().and_then(|status| status.code())
}

/// The process has ended without saying why.
fn lost(ending: Option<i32>) -> AppError {
    let (cause, details) = match ending {
        Some(engine::TOO_SLOW) => (Cause::ScriptTooSlow, "the script did not stop".to_owned()),
        ending => (
            Cause::ScriptError,
            format!("the engine of the script has ended: {ending:?}"),
        ),
    };
    AppError::new(ErrorCode::ModScript, cause).details(details)
}

/// Everything about a script that must not be in its own hands.
struct Desk<H: Host> {
    host: H,
    permissions: Vec<Permission>,
    storage: Option<Storage>,
    unsaved: bool,
    /// When the last ones were shown.
    notes: Vec<Instant>,
    /// When the next timer is due.
    wait: Option<Duration>,
    /// A problem of the app, not of the script.
    trouble: Option<AppError>,
}

/// `None` if the connection was lost.
type Failed = Option<AppError>;

impl<H: Host> Desk<H> {
    fn new(host: H, permissions: Vec<Permission>) -> Self {
        Self {
            host,
            permissions,
            storage: None,
            unsaved: false,
            notes: Vec::new(),
            wait: None,
            trouble: None,
        }
    }

    fn serve(
        &mut self,
        engine: &mut Engine,
        code: String,
        inbox: &Receiver<Message>,
    ) -> Result<(), Failed> {
        self.step(engine, &ToEngine::Script(code))?;
        loop {
            let message = match self.wait {
                Some(wait) => inbox.recv_timeout(wait),
                None => inbox.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            let (name, value) = match message {
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
                Err(RecvTimeoutError::Timeout) => ("tick", Value::Null),
                Ok(message) => self.told(message),
            };
            let step = ToEngine::Step(name.to_owned(), value.to_string());
            self.step(engine, &step)?;
        }
    }

    /// What the script gets to know about it. Without the permission that is nothing.
    fn told(&self, message: Message) -> (&'static str, Value) {
        let may = |permission| self.permissions.contains(&permission);
        match message {
            Message::Event { name, data } if may(Permission::Events) => {
                ("event", serde_json::json!({ "name": name, "data": data }))
            }
            Message::Event { .. } => ("tick", Value::Null),
            Message::Show(view) => {
                let view = view.filter(|view| {
                    may(Permission::Panels) && (view.place != Place::Game || may(Permission::Games))
                });
                ("show", serde_json::json!(view))
            }
            Message::Click(action) => ("click", serde_json::json!(action)),
        }
    }

    /// Hands something to the script and answers its calls until it is done with it.
    fn step(&mut self, engine: &mut Engine, step: &ToEngine) -> Result<(), Failed> {
        engine::send(&mut engine.input, step).map_err(|_| None)?;
        loop {
            match engine::receive(&mut engine.output, MAX_LINE).map_err(|_| None)? {
                FromEngine::Call(name, value) => {
                    let answer = ToEngine::Answer(self.call(&name, &value));
                    engine::send(&mut engine.input, &answer).map_err(|_| None)?;
                }
                FromEngine::Done => break,
                FromEngine::Failed(reason, details) => {
                    let cause = match reason {
                        Reason::Error => Cause::ScriptError,
                        Reason::TooSlow => Cause::ScriptTooSlow,
                        Reason::TooBig => Cause::ScriptTooBig,
                    };
                    let error = AppError::new(ErrorCode::ModScript, cause)
                        .details(engine::shorten(&details));
                    return Err(Some(self.trouble.take().unwrap_or(error)));
                }
            }
        }
        // A script that caught the error of the app must not hide it.
        if let Some(trouble) = self.trouble.take() {
            return Err(Some(trouble));
        }
        self.finish().map_err(Some)
    }

    fn need(&self, permission: Permission) -> Result<(), String> {
        if self.permissions.contains(&permission) {
            return Ok(());
        }
        Err(format!(
            "the permission \"{}\" is missing in mod.json",
            permission.name()
        ))
    }

    fn or_trouble<T>(&mut self, result: AppResult<T>) -> Result<T, String> {
        result.map_err(|error| {
            self.trouble = Some(error);
            "the app could not do this".to_owned()
        })
    }

    fn storage(&mut self) -> Result<&mut Storage, String> {
        self.need(Permission::Storage)?;
        if self.storage.is_none() {
            let loaded = self.host.load();
            self.storage = Some(self.or_trouble(loaded)?);
        }
        self.storage.as_mut().ok_or_else(String::new)
    }

    /// The answer is JSON, or empty for nothing.
    fn call(&mut self, name: &str, value: &str) -> Result<String, String> {
        let nothing = Ok(String::new());
        match name {
            "need" => {
                self.need(read(value)?)?;
                nothing
            }
            "games" => {
                self.need(Permission::Games)?;
                let games = self.host.games();
                write(&self.or_trouble(games)?)
            }
            "notify" => {
                self.need(Permission::Notifications)?;
                let text = cut(&read::<String>(value)?);
                if text.is_empty() {
                    return Err("a notification needs a text".to_owned());
                }
                self.notes.retain(|shown| shown.elapsed() < MINUTE);
                if self.notes.len() < MAX_NOTES {
                    self.notes.push(Instant::now());
                    self.host.notify(text);
                }
                nothing
            }
            "panel" => {
                self.need(Permission::Panels)?;
                let panel = tidy(read(value)?)?;
                if panel.place == Place::Game {
                    self.need(Permission::Games)?;
                }
                self.host.panel(panel);
                nothing
            }
            "load" => {
                let key: String = read(value)?;
                self.storage()?.get(&key).map_or(nothing, write)
            }
            "save" => {
                let (key, value): (String, Value) = read(value)?;
                let storage = self.storage()?;
                let before = if value.is_null() {
                    storage.remove(&key)
                } else {
                    storage.insert(key.clone(), value)
                };
                if write(storage)?.len() > MAX_STORAGE {
                    match before {
                        Some(before) => storage.insert(key, before),
                        None => storage.remove(&key),
                    };
                    return Err(format!("the storage holds {} KB", MAX_STORAGE / 1024));
                }
                self.unsaved = true;
                nothing
            }
            "wait" => {
                let wait: Option<f64> = read(value)?;
                self.wait = wait.map(|milliseconds| {
                    // Never busy, whatever the script says.
                    Duration::from_millis(milliseconds.clamp(1000.0, 86_400_000.0) as u64)
                });
                nothing
            }
            _ => Err("this does not exist".to_owned()),
        }
    }

    /// After every reaction, so that nothing is lost when the app ends.
    fn finish(&mut self) -> AppResult<()> {
        if std::mem::take(&mut self.unsaved)
            && let Some(storage) = &self.storage
        {
            self.host.save(storage)?;
        }
        Ok(())
    }
}

fn read<T: for<'de> Deserialize<'de>>(value: &str) -> Result<T, String> {
    serde_json::from_str(value).map_err(|error| error.to_string())
}

fn write(value: &impl Serialize) -> Result<String, String> {
    serde_json::to_string(value).map_err(|error| error.to_string())
}

fn cut(text: &str) -> String {
    one_line(text).chars().take(MAX_LETTERS).collect()
}

/// Whatever a script sends must still fit into the page.
fn tidy(mut panel: Panel) -> Result<Panel, String> {
    if panel.content.len() > MAX_ELEMENTS {
        return Err(format!("a panel has at most {MAX_ELEMENTS} elements"));
    }
    panel.title = cut(&panel.title);
    for element in &mut panel.content {
        match element {
            Element::Text { text } => *text = cut(text),
            Element::Stat { label, value } => {
                *label = cut(label);
                *value = cut(value);
            }
            Element::Progress { label, value } => {
                *label = cut(label);
                *value = value.clamp(0.0, 1.0);
            }
            Element::List { items } => {
                items.truncate(MAX_ITEMS);
                for item in items {
                    *item = cut(item);
                }
            }
            Element::Button { label, .. } => {
                *label = cut(label);
                if label.is_empty() {
                    return Err("a button needs a label".to_owned());
                }
            }
        }
    }
    Ok(panel)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[derive(Debug, PartialEq)]
    enum Seen {
        Note(String),
        Panel(Panel),
        Saved(Storage),
        Failed(Cause, String),
    }

    struct TestHost(Mutex<Sender<Seen>>);

    impl TestHost {
        fn tell(&self, seen: Seen) {
            let _ = self.0.lock().unwrap().send(seen);
        }
    }

    impl Host for TestHost {
        fn games(&self) -> Result<Vec<GameInfo>, AppError> {
            Ok(vec![game()])
        }
        fn notify(&self, text: String) {
            self.tell(Seen::Note(text));
        }
        fn panel(&self, panel: Panel) {
            self.tell(Seen::Panel(panel));
        }
        fn load(&self) -> Result<Storage, AppError> {
            Ok(Storage::from([("old".to_owned(), Value::from(1))]))
        }
        fn save(&self, storage: &Storage) -> Result<(), AppError> {
            self.tell(Seen::Saved(storage.clone()));
            Ok(())
        }
        fn failed(&self, error: AppError) {
            self.tell(Seen::Failed(error.cause, error.details));
        }
    }

    fn game() -> GameInfo {
        GameInfo {
            id: 7,
            name: "Pong".to_owned(),
            source: SourceId::Manual,
            favorite: false,
            playtime_minutes: 90,
            last_played_at: None,
        }
    }

    const ALL: [Permission; 5] = [
        Permission::Games,
        Permission::Events,
        Permission::Panels,
        Permission::Notifications,
        Permission::Storage,
    ];

    /// The engine runs in a thread here. That it can also be ended is part of the test
    /// with the real app.
    fn start(code: &str, permissions: &[Permission]) -> (Script, mpsc::Receiver<Seen>) {
        let (sender, seen) = mpsc::channel();
        let (from_app, to_engine) = std::io::pipe().unwrap();
        let (from_engine, to_app) = std::io::pipe().unwrap();
        thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(move || engine::run(BufReader::new(from_app), to_app, || {}))
            .unwrap();
        let engine = Engine {
            input: Box::new(to_engine),
            output: Box::new(BufReader::new(from_engine)),
            process: None,
        };
        let host = TestHost(Mutex::new(sender));
        let script = Script::with(engine, code.to_owned(), permissions.to_vec(), host).unwrap();
        (script, seen)
    }

    fn next(seen: &mpsc::Receiver<Seen>) -> Seen {
        seen.recv_timeout(Duration::from_secs(20)).unwrap()
    }

    fn failure(code: &str, permissions: &[Permission]) -> (Cause, String) {
        let (_script, seen) = start(code, permissions);
        match next(&seen) {
            Seen::Failed(cause, details) => (cause, details),
            other => panic!("{code}: {other:?}"),
        }
    }

    fn ended() -> Message {
        Message::Event {
            name: "game-ended",
            data: serde_json::json!({ "game": game(), "minutes": 42 }),
        }
    }

    #[test]
    fn reacts_to_games() {
        let (script, seen) = start(
            "launcher.on('game-ended', ({ game, minutes }) => {
               launcher.notify(`${game.name}: ${minutes} of ${launcher.games()[0].playtimeMinutes}`);
               launcher.storage.set('last', { minutes });
             });",
            &ALL,
        );
        script.send(ended());
        assert_eq!(next(&seen), Seen::Note("Pong: 42 of 90".to_owned()));
        let saved = Storage::from([
            ("last".to_owned(), serde_json::json!({ "minutes": 42 })),
            ("old".to_owned(), Value::from(1)),
        ]);
        assert_eq!(next(&seen), Seen::Saved(saved));
    }

    #[test]
    fn draws_panels_and_hears_clicks() {
        let (script, seen) = start(
            "let clicks = 0;
             launcher.panel('game', 'My\\narea', (game) => [
               `About ${game.name}`,
               { type: 'progress', label: 'p', value: 7 },
               { type: 'button', label: `Clicked ${clicks}`, onClick: () => clicks++ },
             ]);",
            &ALL,
        );
        script.send(Message::Show(Some(View {
            place: Place::Game,
            game: Some(game()),
        })));
        let Seen::Panel(first) = next(&seen) else {
            panic!("no panel");
        };
        assert_eq!((first.game, first.title.as_str()), (Some(7), "My area"));
        assert_eq!(
            first.content[0],
            Element::Text {
                text: "About Pong".to_owned()
            }
        );
        assert_eq!(
            first.content[1],
            Element::Progress {
                label: "p".to_owned(),
                value: 1.0
            }
        );
        let Element::Button { action, .. } = first.content[2] else {
            panic!("no button");
        };
        script.send(Message::Click(action));
        let Seen::Panel(second) = next(&seen) else {
            panic!("no panel");
        };
        let Element::Button { label, action: new } = &second.content[2] else {
            panic!("no button");
        };
        assert_eq!(label, "Clicked 1");
        // An old button does nothing, not even something else.
        assert_ne!(*new, action);
        script.send(Message::Click(action));
        let Seen::Panel(third) = next(&seen) else {
            panic!("no panel");
        };
        assert!(matches!(&third.content[2], Element::Button { label, .. } if label == "Clicked 1"));
    }

    #[test]
    fn only_gets_what_it_was_allowed() {
        for (code, name) in [
            ("launcher.games()", "games"),
            ("launcher.on('game-started', () => {})", "events"),
            ("launcher.panel('home', 'x', () => [])", "panels"),
            ("launcher.notify('x')", "notifications"),
            ("launcher.storage.get('x')", "storage"),
            ("launcher.storage.set('x', 1)", "storage"),
        ] {
            let (cause, details) = failure(code, &[]);
            assert_eq!(cause, Cause::ScriptError);
            assert!(details.contains(&format!("\"{name}\"")), "{details}");
        }
        let (_, details) = failure(
            "launcher.panel('game', 'x', () => [])",
            &[Permission::Panels],
        );
        assert!(details.contains("\"games\""), "{details}");
    }

    #[test]
    fn there_is_no_way_out() {
        let (_script, seen) = start(
            "const names = ['fetch', 'XMLHttpRequest', 'WebSocket', 'require', 'process', 'std', 'os',
               'window', 'document', 'setTimeout', '__TAURI_INTERNALS__', 'host'];
             launcher.notify('found: ' + names.filter((name) => name in globalThis));",
            &ALL,
        );
        assert_eq!(next(&seen), Seen::Note("found:".to_owned()));
        for code in [
            "import('fs').then(() => launcher.notify('x'))",
            "import x from 'fs'",
            "launcher.games = 1",
        ] {
            assert_eq!(failure(code, &ALL).0, Cause::ScriptError, "{code}");
        }
    }

    #[test]
    fn a_hostile_script_only_stops_itself() {
        for code in [
            "while (true) {}",
            "try { while (true) {} } finally { while (true) {} }",
            "/(a+)+$/.test('a'.repeat(40) + 'b')",
            "Promise.resolve().then(() => { while (true) {} })",
            "const again = () => { Promise.resolve().then(again); }; again()",
        ] {
            assert_eq!(failure(code, &ALL).0, Cause::ScriptTooSlow, "{code}");
        }
        for code in [
            "const a = []; while (true) a.push(new Array(1000).fill(1.5))",
            "const a = []; const again = () => { a.push(new Array(1000).fill(1.5));
               Promise.resolve().then(again); }; again()",
            "const a = []; const again = () => { a.push(new Array(1000).fill(1.5));
               return Promise.resolve().then(again); }; again()",
            "const a = ['x'.repeat(2 ** 22).split('')]",
        ] {
            assert_eq!(failure(code, &ALL).0, Cause::ScriptTooBig, "{code}");
        }
        // Each step waits for the next one. A fast computer runs out of memory first.
        let endless = "const again = () => Promise.resolve().then(again); again()";
        let cause = failure(endless, &ALL).0;
        assert!([Cause::ScriptTooBig, Cause::ScriptTooSlow].contains(&cause));
        for code in [
            "const f = () => f() + 1; f()",
            "throw { toString() { while (true) {} } }",
            "Promise.reject(new Error('x'))",
            "launcher.storage.set('x', 'y'.repeat(70000))",
            "launcher.notify('x'.repeat(300000))",
            "const a = {}; a.a = a; launcher.storage.set('x', a)",
            "syntax error",
        ] {
            assert_eq!(failure(code, &ALL).0, Cause::ScriptError, "{code}");
        }
    }

    #[test]
    fn a_handled_rejection_is_fine() {
        let (_script, seen) = start(
            "Promise.reject(1).catch(() => launcher.notify('caught'))",
            &ALL,
        );
        assert_eq!(next(&seen), Seen::Note("caught".to_owned()));
    }

    #[test]
    fn says_nothing_after_it_was_switched_off() {
        let (script, seen) = start("launcher.notify('on'); while (true) {}", &ALL);
        assert_eq!(next(&seen), Seen::Note("on".to_owned()));
        drop(script);
        assert!(seen.recv_timeout(Duration::from_secs(20)).is_err());
    }

    #[test]
    fn hears_nothing_without_the_permission() {
        let view = |place, game| Message::Show(Some(View { place, game }));
        let told = |permissions: &[Permission], message| {
            let host = TestHost(Mutex::new(mpsc::channel().0));
            Desk::new(host, permissions.to_vec()).told(message)
        };
        let nothing = ("tick", Value::Null);
        assert_eq!(
            told(&[Permission::Games, Permission::Panels], ended()),
            nothing
        );
        assert_eq!(told(&[Permission::Events], ended()).0, "event");
        let hidden = ("show", Value::Null);
        let page = || view(Place::Game, Some(game()));
        assert_eq!(told(&[Permission::Panels], page()), hidden);
        assert_eq!(told(&[Permission::Games], page()), hidden);
        assert_eq!(told(&[], view(Place::Home, None)), hidden);
        let (_, shown) = told(&[Permission::Games, Permission::Panels], page());
        assert_eq!(shown["game"]["name"], "Pong");
        let (_, home) = told(&[Permission::Panels], view(Place::Home, None));
        assert_eq!(home["place"], "home");
    }

    #[test]
    fn shows_only_a_few_notifications_a_minute() {
        let (sender, seen) = mpsc::channel();
        let mut desk = Desk::new(TestHost(Mutex::new(sender)), ALL.to_vec());
        for _ in 0..10 {
            desk.call("notify", "\"x\"").unwrap();
            desk.finish().unwrap();
        }
        assert_eq!(seen.try_iter().count(), MAX_NOTES);
    }

    #[test]
    fn a_long_error_is_cut() {
        let (_, details) = failure("throw new Error('x'.repeat(5_000_000))", &ALL);
        assert!(details.len() <= 2000, "{}", details.len());
    }

    #[test]
    fn a_crash_of_the_engine_is_an_error() {
        assert_eq!(lost(Some(engine::TOO_SLOW)).cause, Cause::ScriptTooSlow);
        assert_eq!(lost(None).cause, Cause::ScriptError);
    }

    /// Whatever a broken engine sends, the permissions are checked here.
    #[test]
    fn the_engine_is_not_trusted() {
        let (sender, seen) = mpsc::channel();
        let mut desk = Desk::new(TestHost(Mutex::new(sender)), vec![Permission::Panels]);
        for (name, value) in [
            ("games", "null"),
            ("notify", "\"x\""),
            ("save", "[\"a\", 1]"),
            ("load", "\"a\""),
            (
                "panel",
                r#"{ "place": "game", "game": 1, "title": "x", "content": [] }"#,
            ),
            (
                "panel",
                r#"{ "place": "home", "game": null, "title": "x", "content": [{ "type": "html" }] }"#,
            ),
            ("panel", "nonsense"),
            ("files", "null"),
        ] {
            assert!(desk.call(name, value).is_err(), "{name} {value}");
        }
        assert!(seen.try_recv().is_err());
    }
}
