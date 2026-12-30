//! Turns what a controller reports into single presses. Knows nothing about real
//! devices, so all of it can be tested.

use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};

/// Named by position, because Xbox and PlayStation print different signs on them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Button {
    Up,
    Down,
    Left,
    Right,
    South,
    East,
    West,
    North,
    LeftShoulder,
    RightShoulder,
    Menu,
}

impl Button {
    fn is_direction(self) -> bool {
        matches!(self, Self::Up | Self::Down | Self::Left | Self::Right)
    }
}

/// Nothing counts right after listening starts. The press that ended a game must not
/// start the next one.
const SETTLE: Duration = Duration::from_millis(300);
const REPEAT_AFTER: Duration = Duration::from_millis(420);
const REPEAT_EVERY: Duration = Duration::from_millis(110);
/// The stick has to come back further than it went, so that it does not flicker.
const STICK_ON: f32 = 0.6;
const STICK_OFF: f32 = 0.4;

pub struct Pad {
    ready_at: Instant,
    held: BTreeSet<Button>,
    stick: (f32, f32),
    stick_direction: Option<Button>,
    repeat: Option<(Button, Instant)>,
}

impl Pad {
    pub fn new(now: Instant) -> Self {
        Self {
            ready_at: now + SETTLE,
            held: BTreeSet::new(),
            stick: (0.0, 0.0),
            stick_direction: None,
            repeat: None,
        }
    }

    /// Returns the button if this is a new press.
    pub fn press(&mut self, button: Button, now: Instant) -> Option<Button> {
        if !self.held.insert(button) || now < self.ready_at {
            return None;
        }
        self.repeat = button
            .is_direction()
            .then_some((button, now + REPEAT_AFTER));
        Some(button)
    }

    pub fn release(&mut self, button: Button) {
        self.held.remove(&button);
        if self.repeat.is_some_and(|(repeated, _)| repeated == button) {
            self.repeat = None;
        }
    }

    /// `None` keeps the last value of that direction. Up is positive.
    pub fn move_stick(&mut self, x: Option<f32>, y: Option<f32>, now: Instant) -> Option<Button> {
        self.stick = (x.unwrap_or(self.stick.0), y.unwrap_or(self.stick.1));
        let next = self.direction();
        if next == self.stick_direction {
            return None;
        }
        if let Some(last) = self.stick_direction {
            self.release(last);
        }
        self.stick_direction = next;
        next.and_then(|direction| self.press(direction, now))
    }

    fn direction(&self) -> Option<Button> {
        let (x, y) = self.stick;
        let limit = |button| {
            if self.stick_direction == Some(button) {
                STICK_OFF
            } else {
                STICK_ON
            }
        };
        let (button, value) = if x.abs() > y.abs() {
            let button = if x > 0.0 { Button::Right } else { Button::Left };
            (button, x.abs())
        } else {
            let button = if y > 0.0 { Button::Up } else { Button::Down };
            (button, y.abs())
        };
        (value >= limit(button)).then_some(button)
    }

    /// A direction that is held down moves on by itself.
    pub fn tick(&mut self, now: Instant) -> Option<Button> {
        let (button, at) = self.repeat?;
        if now < at {
            return None;
        }
        self.repeat = Some((button, now + REPEAT_EVERY));
        Some(button)
    }

    /// After a controller was unplugged nothing is held any more.
    pub fn clear(&mut self) {
        self.held.clear();
        self.stick = (0.0, 0.0);
        self.stick_direction = None;
        self.repeat = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(start: Instant, millis: u64) -> Instant {
        start + Duration::from_millis(millis)
    }

    fn ready() -> (Pad, Instant) {
        let start = Instant::now();
        (Pad::new(start), start + SETTLE)
    }

    #[test]
    fn a_press_counts_once() {
        let (mut pad, now) = ready();
        assert_eq!(pad.press(Button::South, now), Some(Button::South));
        assert_eq!(pad.press(Button::South, now), None);
        assert_eq!(pad.tick(after(now, 5000)), None);
        pad.release(Button::South);
        assert_eq!(pad.press(Button::South, now), Some(Button::South));
    }

    #[test]
    fn ignores_what_is_pressed_while_a_game_closes() {
        let start = Instant::now();
        let mut pad = Pad::new(start);
        assert_eq!(pad.press(Button::South, after(start, 50)), None);
        assert_eq!(pad.press(Button::Down, after(start, 60)), None);
        // Still held when listening begins: only a new press counts.
        let later = after(start, 2000);
        assert_eq!(pad.press(Button::South, later), None);
        assert_eq!(pad.tick(later), None);
        pad.release(Button::South);
        assert_eq!(pad.press(Button::South, later), Some(Button::South));
    }

    #[test]
    fn directions_repeat_while_held() {
        let (mut pad, now) = ready();
        assert_eq!(pad.press(Button::Down, now), Some(Button::Down));
        assert_eq!(pad.tick(after(now, 400)), None);
        assert_eq!(pad.tick(after(now, 420)), Some(Button::Down));
        assert_eq!(pad.tick(after(now, 500)), None);
        assert_eq!(pad.tick(after(now, 530)), Some(Button::Down));
        pad.release(Button::Down);
        assert_eq!(pad.tick(after(now, 5000)), None);
    }

    #[test]
    fn the_stick_works_like_the_cross() {
        let (mut pad, now) = ready();
        assert_eq!(pad.move_stick(Some(0.5), None, now), None);
        assert_eq!(pad.move_stick(Some(0.7), None, now), Some(Button::Right));
        assert_eq!(pad.move_stick(Some(0.45), None, now), None);
        assert_eq!(pad.tick(after(now, 420)), Some(Button::Right));
        assert_eq!(pad.move_stick(Some(0.3), None, now), None);
        assert_eq!(pad.tick(after(now, 5000)), None);
        assert_eq!(pad.move_stick(None, Some(-1.0), now), Some(Button::Down));
        assert_eq!(pad.move_stick(None, Some(1.0), now), Some(Button::Up));
    }

    #[test]
    fn unplugging_ends_a_held_direction() {
        let (mut pad, now) = ready();
        pad.move_stick(Some(1.0), None, now);
        pad.clear();
        assert_eq!(pad.tick(after(now, 5000)), None);
        assert_eq!(pad.move_stick(Some(1.0), None, now), Some(Button::Right));
    }
}
