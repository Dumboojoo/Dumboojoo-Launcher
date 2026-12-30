//! macOS and Linux: asks the system for controllers directly.

use std::time::Duration;

use gilrs::{Axis, EventType, Gamepad, Gilrs, GilrsBuilder};
use tauri::AppHandle;

use super::{Controllers, Input, Style, pad::Button, style};

/// While nobody listens, old events are thrown away this often.
pub const IDLE: Duration = Duration::from_secs(1);
pub const WAIT: Duration = Duration::from_millis(10);

/// The connection stays open once it exists: gilrs leaves threads and open files
/// behind whenever one is closed.
pub struct Source(Option<Gilrs>);

impl Source {
    pub fn new(_app: &AppHandle) -> Self {
        Self(None)
    }

    pub fn begin(&mut self, _controllers: &Controllers) -> bool {
        if self.0.is_none() {
            self.0 = GilrsBuilder::new()
                // Would run a thread of its own for something nobody uses.
                .with_force_feedback(false)
                .build()
                .inspect_err(|error| log::warn!("Controllers cannot be read: {error}"))
                .ok();
        }
        self.discard();
        self.0.is_some()
    }

    #[allow(clippy::unused_self)]
    pub fn end(&self) {}

    pub fn discard(&mut self) {
        if let Some(gilrs) = &mut self.0 {
            while gilrs.next_event().is_some() {}
        }
    }

    pub fn connected(&self) -> Option<Style> {
        let gilrs = self.0.as_ref()?;
        gilrs
            .gamepads()
            .next()
            .map(|(_, gamepad)| style_of(&gamepad))
    }

    /// Never waits inside gilrs: with a stick that trembles, that takes forever.
    pub fn next(&mut self, controllers: &Controllers, wait: Duration) -> Vec<(Input, Style)> {
        controllers.pause(wait);
        let mut all = Vec::new();
        if let Some(gilrs) = &mut self.0 {
            while let Some(event) = gilrs.next_event() {
                let style = style_of(&gilrs.gamepad(event.id));
                all.extend(input(event.event).map(|input| (input, style)));
            }
        }
        all
    }
}

fn input(event: EventType) -> Option<Input> {
    Some(match event {
        EventType::ButtonPressed(button, _) => Input::Press(known(button)?),
        EventType::ButtonReleased(button, _) => Input::Release(known(button)?),
        EventType::AxisChanged(Axis::LeftStickX, x, _) => Input::Stick(Some(x), None),
        EventType::AxisChanged(Axis::LeftStickY, y, _) => Input::Stick(None, Some(y)),
        EventType::Disconnected => Input::Unplugged,
        _ => return None,
    })
}

fn known(button: gilrs::Button) -> Option<Button> {
    use gilrs::Button as Raw;
    Some(match button {
        Raw::DPadUp => Button::Up,
        Raw::DPadDown => Button::Down,
        Raw::DPadLeft => Button::Left,
        Raw::DPadRight => Button::Right,
        Raw::South => Button::South,
        Raw::East => Button::East,
        Raw::West => Button::West,
        Raw::North => Button::North,
        Raw::LeftTrigger => Button::LeftShoulder,
        Raw::RightTrigger => Button::RightShoulder,
        Raw::Start => Button::Menu,
        _ => return None,
    })
}

fn style_of(gamepad: &Gamepad<'_>) -> Style {
    style(
        gamepad.vendor_id(),
        &format!("{} {}", gamepad.name(), gamepad.os_name()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_buttons_it_needs() {
        assert_eq!(known(gilrs::Button::Start), Some(Button::Menu));
        assert_eq!(known(gilrs::Button::Mode), None);
        assert_eq!(input(EventType::Connected), None);
        assert_eq!(input(EventType::Disconnected), Some(Input::Unplugged));
    }
}
