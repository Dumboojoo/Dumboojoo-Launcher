//! Windows: the page asks the browser for controllers and sends what has changed.
//!
//! Windows only gives input to the program in front, and there that is the browser
//! inside the window and not this one. The page may only look while it is told to.

use std::{collections::HashMap, time::Duration};

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use super::{Controllers, Input, Style, emit, pad::Button, style};
use crate::state::AppState;

const LISTEN: &str = "controller-listen";
/// Nothing arrives while nobody listens, so there is nothing to do.
pub const IDLE: Duration = Duration::from_secs(60);
pub const WAIT: Duration = Duration::from_millis(30);

/// Everything that is pressed on one controller.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    index: u32,
    name: String,
    connected: bool,
    pressed: Vec<Button>,
    /// Right and up are positive.
    x: f32,
    y: f32,
}

impl Snapshot {
    fn changes(&self, before: &Self) -> Vec<Input> {
        if !self.connected {
            return vec![Input::Unplugged];
        }
        let released = before
            .pressed
            .iter()
            .filter(|one| !self.pressed.contains(one));
        let pressed = self
            .pressed
            .iter()
            .filter(|one| !before.pressed.contains(one));
        let mut changes: Vec<Input> = released
            .map(|one| Input::Release(*one))
            .chain(pressed.map(|one| Input::Press(*one)))
            .collect();
        if (self.x, self.y) != (before.x, before.y) {
            changes.push(Input::Stick(Some(self.x), Some(self.y)));
        }
        changes
    }

    fn style(&self) -> Style {
        style(None, &self.name)
    }
}

pub struct Source {
    app: AppHandle,
    last: HashMap<u32, Snapshot>,
}

impl Source {
    pub fn new(app: &AppHandle) -> Self {
        Self {
            app: app.clone(),
            last: HashMap::new(),
        }
    }

    pub fn begin(&mut self, controllers: &Controllers) -> bool {
        self.last.clear();
        drop(controllers.take_snapshots(Duration::ZERO));
        tell_page(&self.app, true);
        true
    }

    pub fn end(&self) {
        tell_page(&self.app, false);
    }

    pub fn discard(&mut self) {
        self.last.clear();
    }

    pub fn connected(&self) -> Option<Style> {
        self.last.values().next().map(Snapshot::style)
    }

    pub fn next(&mut self, controllers: &Controllers, wait: Duration) -> Vec<(Input, Style)> {
        let mut all = Vec::new();
        for snapshot in controllers.take_snapshots(wait) {
            let before = self.last.remove(&snapshot.index).unwrap_or_default();
            let style = snapshot.style();
            all.extend(
                snapshot
                    .changes(&before)
                    .into_iter()
                    .map(|one| (one, style)),
            );
            if snapshot.connected {
                self.last.insert(snapshot.index, snapshot);
            }
        }
        all
    }
}

fn tell_page(app: &AppHandle, listen: bool) {
    // A page that is still loading misses the event and asks later.
    let controllers = &app.state::<AppState>().controllers;
    controllers.change(|gate| gate.page_reads = listen);
    emit(app, LISTEN, listen);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pressed(pressed: &[Button]) -> Snapshot {
        Snapshot {
            connected: true,
            pressed: pressed.to_vec(),
            ..Snapshot::default()
        }
    }

    #[test]
    fn finds_what_has_changed() {
        let before = pressed(&[Button::South, Button::Up]);
        let after = pressed(&[Button::Up, Button::Menu]);
        assert_eq!(
            after.changes(&before),
            [Input::Release(Button::South), Input::Press(Button::Menu)]
        );
        assert_eq!(after.changes(&after), []);
        let stick = Snapshot {
            x: 0.5,
            ..after.clone()
        };
        assert_eq!(stick.changes(&after), [Input::Stick(Some(0.5), Some(0.0))]);
        assert_eq!(Snapshot::default().changes(&after), [Input::Unplugged]);
    }

    #[test]
    fn understands_what_the_page_sends() {
        let snapshot: Snapshot = serde_json::from_str(
            r#"{"index":1,"name":"DualSense Wireless Controller (STANDARD GAMEPAD Vendor: 054c Product: 0ce6)",
                "connected":true,"pressed":["leftShoulder","south"],"x":0,"y":-1}"#,
        )
        .unwrap();
        assert_eq!(snapshot.pressed, [Button::LeftShoulder, Button::South]);
        assert_eq!(snapshot.style(), Style::Playstation);
    }
}
