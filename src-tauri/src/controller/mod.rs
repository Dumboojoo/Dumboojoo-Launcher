//! Reads controllers, but only while the launcher is in front and no game runs.
//! Whatever arrives at any other time is thrown away, because it is meant for a game.

#[cfg(not(windows))]
mod device;
mod pad;
#[cfg(windows)]
mod page;

use std::{
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

#[cfg(not(windows))]
use self::device::{IDLE, Source, WAIT};
use self::pad::{Button, Pad};
#[cfg(windows)]
pub use self::page::Snapshot;
#[cfg(windows)]
use self::page::{IDLE, Source, WAIT};
use crate::{MAIN_WINDOW, state::AppState};

const PRESS: &str = "controller-press";
const STATUS: &str = "controller-status";
/// A started game needs a moment until it is in front.
const LAUNCH_PAUSE: Duration = Duration::from_secs(12);
/// Some systems only report connected controllers a moment after they were asked.
const SEARCH: Duration = Duration::from_secs(2);

/// Decides which signs the button hints show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Style {
    Xbox,
    Playstation,
    Other,
}

/// What a source reports. How it gets there differs between systems.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Input {
    Press(Button),
    Release(Button),
    /// Right and up. `None` has not changed.
    Stick(Option<f32>, Option<f32>),
    Unplugged,
}

#[derive(Debug, Clone, Copy, Serialize)]
struct Press {
    button: Button,
    style: Style,
}

/// For an interface that has just started.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Status {
    connected: Option<Style>,
    /// The page should read the controllers right now. Always `false` outside Windows.
    listening: bool,
}

#[derive(Debug, Default)]
struct Gate {
    focused: bool,
    playing: bool,
    launched_at: Option<Instant>,
    connected: Option<Style>,
    page_reads: bool,
    #[cfg(windows)]
    snapshots: Vec<Snapshot>,
}

impl Gate {
    fn is_starting(&self, now: Instant) -> bool {
        self.launched_at
            .is_some_and(|at| now.duration_since(at) < LAUNCH_PAUSE)
    }

    fn is_open(&self, now: Instant) -> bool {
        self.focused && !self.playing && !self.is_starting(now)
    }
}

/// The only place that decides whether a controller may operate the launcher.
#[derive(Default)]
pub struct Controllers {
    gate: Mutex<Gate>,
    changed: Condvar,
}

impl Controllers {
    fn lock(&self) -> MutexGuard<'_, Gate> {
        self.gate.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, change: impl FnOnce(&mut Gate)) {
        change(&mut self.lock());
        self.changed.notify_all();
    }

    pub fn set_focused(&self, focused: bool) {
        self.change(|gate| gate.focused = focused);
    }

    /// Returns whether this is news.
    pub fn set_playing(&self, playing: bool) -> bool {
        let mut news = false;
        self.change(|gate| {
            news = gate.playing != playing;
            gate.playing = playing;
            if news && playing {
                // The game is there, so there is nothing left to wait for. The end of
                // a game says nothing, the next one can already be starting.
                gate.launched_at = None;
            }
        });
        news
    }

    pub fn is_starting(&self) -> bool {
        self.lock().is_starting(Instant::now())
    }

    /// Before a game starts, so that not a single press reaches both.
    pub fn game_starts(&self) {
        self.change(|gate| gate.launched_at = Some(Instant::now()));
    }

    pub fn start_failed(&self) {
        self.change(|gate| gate.launched_at = None);
    }

    pub fn status(&self) -> Status {
        let gate = self.lock();
        Status {
            connected: gate.connected,
            listening: gate.page_reads,
        }
    }

    /// The page has seen a change. While the gate is closed, nobody wants to know.
    #[cfg(windows)]
    pub fn feed(&self, snapshot: Snapshot) {
        self.change(|gate| {
            if gate.is_open(Instant::now()) {
                gate.snapshots.push(snapshot);
            }
        });
    }

    #[cfg(windows)]
    fn take_snapshots(&self, wait: Duration) -> Vec<Snapshot> {
        let mut gate = self.lock();
        if gate.snapshots.is_empty() {
            gate = self
                .changed
                .wait_timeout(gate, wait)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        std::mem::take(&mut gate.snapshots)
    }

    fn is_open(&self) -> bool {
        self.lock().is_open(Instant::now())
    }

    /// Waits, but not longer than the limit. Returns whether the gate is open.
    fn opens_within(&self, limit: Duration) -> bool {
        let mut gate = self.lock();
        if !gate.is_open(Instant::now()) {
            // The pause after a start ends without anybody telling.
            let limit = if gate.launched_at.is_some() {
                limit.min(Duration::from_secs(1))
            } else {
                limit
            };
            gate = self
                .changed
                .wait_timeout(gate, limit)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        gate.is_open(Instant::now())
    }

    /// Ends early if the gate changes.
    #[cfg(not(windows))]
    fn pause(&self, wait: Duration) {
        let gate = self.lock();
        if gate.is_open(Instant::now()) {
            drop(self.changed.wait_timeout(gate, wait));
        }
    }

    fn wait_until_closed(&self) {
        let mut gate = self.lock();
        while gate.is_open(Instant::now()) {
            gate = self
                .changed
                .wait(gate)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn report(&self, app: &AppHandle, connected: Option<Style>) {
        {
            let mut gate = self.lock();
            if gate.connected == connected {
                return;
            }
            gate.connected = connected;
        }
        emit(app, STATUS, connected);
    }

    /// Runs as long as the app.
    pub fn start(app: &AppHandle) {
        let app = app.clone();
        let started = thread::Builder::new()
            .name("controller".into())
            .spawn(move || {
                let state = app.state::<AppState>();
                let mut source = Source::new(&app);
                loop {
                    while !state.controllers.opens_within(IDLE) {
                        source.discard();
                    }
                    if source.begin(&state.controllers) {
                        listen(&app, &state.controllers, &mut source);
                        source.end();
                    } else {
                        // The next try is when the user comes back to the launcher.
                        state.controllers.wait_until_closed();
                    }
                }
            });
        if let Err(error) = started {
            log::error!("Controllers cannot be used: {error}");
        }
    }
}

fn emit(app: &AppHandle, event: &str, payload: impl Serialize + Clone) {
    if let Err(error) = app.emit_to(MAIN_WINDOW, event, payload) {
        log::warn!("Could not tell the interface about a controller: {error}");
    }
}

/// Runs until the gate closes.
fn listen(app: &AppHandle, controllers: &Controllers, source: &mut Source) {
    let since = Instant::now();
    let mut pad = Pad::new(since);
    let mut style = Style::Other;
    while controllers.is_open() {
        let connected = source.connected();
        if connected.is_some() || since.elapsed() > SEARCH {
            controllers.report(app, connected);
        }
        let inputs = source.next(controllers, WAIT);
        let now = Instant::now();
        let mut presses = Vec::new();
        for (input, from) in inputs {
            style = from;
            presses.extend(apply(&mut pad, input, now));
        }
        presses.extend(pad.tick(now));
        for button in presses {
            // The gate can have closed while waiting.
            if controllers.is_open() {
                emit(app, PRESS, Press { button, style });
            }
        }
    }
}

fn apply(pad: &mut Pad, input: Input, now: Instant) -> Option<Button> {
    match input {
        Input::Press(button) => pad.press(button, now),
        Input::Release(button) => {
            pad.release(button);
            None
        }
        Input::Stick(x, y) => pad.move_stick(x, y, now),
        Input::Unplugged => {
            pad.clear();
            None
        }
    }
}

fn style(vendor: Option<u16>, name: &str) -> Style {
    const MICROSOFT: u16 = 0x045e;
    const SONY: u16 = 0x054c;
    let name = name.to_lowercase();
    let named = |parts: &[&str]| parts.iter().any(|part| name.contains(part));
    let sony = [
        "playstation",
        "dualshock",
        "dualsense",
        "ps4",
        "ps5",
        "vendor: 054c",
    ];
    if vendor == Some(SONY) || named(&sony) {
        Style::Playstation
    } else if vendor == Some(MICROSOFT) || named(&["xbox", "x-box", "xinput", "vendor: 045e"]) {
        Style::Xbox
    } else {
        Style::Other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listens_only_in_front_and_without_a_game() {
        let controllers = Controllers::default();
        assert!(!controllers.is_open());
        controllers.set_focused(true);
        assert!(controllers.is_open());

        controllers.game_starts();
        assert!(!controllers.is_open());
        controllers.set_playing(true);
        assert!(!controllers.is_open());
        // Even if somebody looks at the launcher while the game runs.
        controllers.set_focused(false);
        controllers.set_focused(true);
        assert!(!controllers.is_open());

        // The end of a game is noticed late, the next one can already be starting.
        controllers.game_starts();
        controllers.set_playing(false);
        assert!(!controllers.is_open());
        controllers.start_failed();
        assert!(controllers.is_open());
        controllers.set_focused(false);
        assert!(!controllers.is_open());
    }

    #[test]
    fn listens_again_if_no_game_appears() {
        let now = Instant::now();
        let gate = Gate {
            focused: true,
            launched_at: Some(now),
            ..Gate::default()
        };
        assert!(!gate.is_open(now + LAUNCH_PAUSE - Duration::from_secs(1)));
        assert!(gate.is_open(now + LAUNCH_PAUSE));

        let controllers = Controllers::default();
        controllers.set_focused(true);
        controllers.game_starts();
        controllers.start_failed();
        assert!(controllers.is_open());
    }

    #[test]
    fn knows_the_big_makers() {
        assert_eq!(
            style(Some(0x054c), "Wireless Controller"),
            Style::Playstation
        );
        assert_eq!(style(None, "DualSense Edge"), Style::Playstation);
        assert_eq!(style(Some(0x045e), ""), Style::Xbox);
        assert_eq!(style(None, "Microsoft X-Box 360 pad"), Style::Xbox);
        assert_eq!(style(Some(0x057e), "Pro Controller"), Style::Other);
    }
}
